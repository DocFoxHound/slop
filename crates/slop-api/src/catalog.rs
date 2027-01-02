// SPDX-License-Identifier: AGPL-3.0-or-later
//! Catalog: categories, tags, store listings and makers' app drafts (DESIGN §5, §8).
//!
//! Makers can create and edit drafts. Moving a draft into the store happens through Publishing
//! (repo link, build, scans), which isn't built yet.

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    routing::{get, put},
};
use serde::{Deserialize, Serialize};
use sqlx::{Postgres, QueryBuilder};
use time::OffsetDateTime;
use url::Url;
use uuid::Uuid;

use crate::{
    AppState,
    auth::session::{CurrentUser, MaybeUser},
    config::{CatalogRules, Config},
    error::{ApiError, ApiResult, is_unique_violation},
    policy::ViewerPolicy,
};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/categories", get(list_categories))
        .route("/browse", get(browse))
        .route("/apps", get(list_apps).post(create_app))
        .route("/apps/{slug}", get(get_app).patch(update_app))
        .route("/apps/{slug}/similar", get(similar_apps))
        .route("/apps/{slug}/available", get(address_available))
        .route(
            "/apps/{slug}/sandbox-report",
            put(report_sandbox).delete(unreport_sandbox),
        )
        .route("/me/apps", get(my_apps))
        .route("/repos/license", get(detect_license))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "app_kind", rename_all = "snake_case")]
pub enum AppKind {
    Game,
    App,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "app_stage", rename_all = "snake_case")]
pub enum AppStage {
    ComingSoon,
    Beta,
    Released,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "app_status", rename_all = "snake_case")]
pub enum AppStatus {
    Draft,
    Listed,
    Delisted,
}

// ---------------------------------------------------------------------------------------------
// Categories

#[derive(Serialize, Deserialize, sqlx::FromRow)]
struct TagRef {
    slug: String,
    name: String,
}

#[derive(Serialize, sqlx::FromRow)]
pub(crate) struct Category {
    pub(crate) slug: String,
    name: String,
    description: String,
    /// Kids & Family: under this category and its tags the store lists only apps rated at most
    /// this, with none of `excluded_labels` (`push_category_limits`). Absent: no limit.
    #[serde(skip_serializing_if = "Option::is_none")]
    max_age: Option<i16>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    excluded_labels: Vec<String>,
    #[sqlx(json)]
    tags: Vec<TagRef>,
    /// How many apps this viewer finds in it.
    apps: i64,
    /// Whether the store's menus and front page show it: enough apps (`category_min_apps`), or
    /// Games, which the store is mostly about.
    pub(crate) shown: bool,
}

async fn list_categories(
    State(state): State<AppState>,
    MaybeUser(user): MaybeUser,
    headers: HeaderMap,
) -> ApiResult<Json<Vec<Category>>> {
    let policy = ViewerPolicy::resolve(&state.db, &state.config, user.as_ref(), &headers).await?;
    Ok(Json(categories(&state, policy).await?))
}

/// Every category in the store's order, with what this viewer finds in each (the same apps as
/// `GET /apps?category=`).
pub(crate) async fn categories(state: &AppState, policy: ViewerPolicy) -> ApiResult<Vec<Category>> {
    let rules = state.config.catalog;
    // Counted for every category in one pass over the store: this is on nearly every store page,
    // and a count per category took a second with a few thousand apps.
    let mut qb =
        QueryBuilder::new("with there as materialized (select a.id, a.min_age, a.content_labels, ");
    push_has_server(&mut qb, rules, policy);
    qb.push(" as has_server from apps a where a.parent_app_id is null and ");
    push_store_visible(&mut qb, rules, policy);
    qb.push(
        "), tagged as (
             select t.category_id, at.app_id from app_tags at join tags t on t.id = at.tag_id
             union
             select c.id, there.id from categories c, there where there.has_server and c.slug = ",
    )
    .push_bind(SERVERS_CATEGORY)
    .push(
        "), counted as (
             select c.id, count(*) as apps
             from tagged join there on there.id = tagged.app_id join categories c on c.id = tagged.category_id
             where there.min_age <= coalesce(c.max_age, 18) and not (there.content_labels && c.excluded_labels)
             group by c.id)
         select c.slug, c.name, c.description, c.max_age, c.excluded_labels,
                coalesce((select json_agg(json_build_object('slug', t.slug, 'name', t.name) order by t.name)
                          from tags t where t.category_id = c.id), '[]') as tags,
                coalesce(n.apps, 0) as apps,
                c.slug = 'games' or coalesce(n.apps, 0) >= ",
    )
    .push_bind(i64::from(rules.category_min_apps))
    .push(" as shown from categories c left join counted n on n.id = c.id order by c.position");
    Ok(qb.build_query_as().fetch_all(&state.db).await?)
}

// ---------------------------------------------------------------------------------------------
// Store listing and search

/// Appends the conditions that put an app in the store for this viewer: listed, allowed by the
/// viewer's age policy, and not past its stage deadline (DESIGN §8: missed deadline = delisted).
pub(crate) fn push_store_visible(
    qb: &mut QueryBuilder<Postgres>,
    rules: CatalogRules,
    policy: ViewerPolicy,
) {
    push_store_visible_as(qb, rules, policy, "a");
}

/// `push_store_visible` for an `apps` row under another alias (static SQL). A dedicated server is
/// in the store only while its game is too: delisting or freezing the game takes its servers
/// out with it (docs/DEDICATED-SERVERS.md §8).
pub(crate) fn push_store_visible_as(
    qb: &mut QueryBuilder<Postgres>,
    rules: CatalogRules,
    policy: ViewerPolicy,
    t: &'static str,
) {
    push_listed_as(qb, rules, policy, t);
    qb.push(format!(
        " and ({t}.branch_kind is distinct from 'server' or exists (select 1 from apps server_game
            where server_game.id = {t}.parent_app_id and "
    ));
    push_listed_as(qb, rules, policy, "server_game");
    qb.push("))");
}

/// SQL: a game in the store for this viewer that has a dedicated server in it too: what the
/// Servers category lists (docs/DEDICATED-SERVERS.md §3). `a` is the game.
fn push_has_server(qb: &mut QueryBuilder<Postgres>, rules: CatalogRules, policy: ViewerPolicy) {
    push_has_server_for(qb, rules, policy, "a.id");
}

/// `push_has_server` for the game whose id is `game` (static SQL).
fn push_has_server_for(
    qb: &mut QueryBuilder<Postgres>,
    rules: CatalogRules,
    policy: ViewerPolicy,
    game: &'static str,
) {
    qb.push(format!(
        "exists (select 1 from apps listed_server where listed_server.parent_app_id = {game}
                 and listed_server.branch_kind = 'server' and "
    ));
    push_listed_as(qb, rules, policy, "listed_server");
    qb.push(")");
}

/// The app's own conditions for being in the store, whatever it belongs to.
fn push_listed_as(
    qb: &mut QueryBuilder<Postgres>,
    rules: CatalogRules,
    policy: ViewerPolicy,
    t: &'static str,
) {
    qb.push(format!("{t}.status = 'listed' and {t}.visibility = 'public' and {t}.min_age <= "))
        .push_bind(policy.max_min_age)
        .push(format!(
            " and not (({t}.stage = 'coming_soon' and {t}.stage_entered_at < now() - make_interval(days => "
        ))
        .push_bind(rules.coming_soon_days)
        .push(format!(
            ")) or ({t}.stage = 'beta' and {t}.stage_entered_at < now() - make_interval(days => "
        ))
        .push_bind(rules.beta_days)
        .push(")))");
}

/// Keeps out apps the category being browsed (picked by `which`, static SQL ending in a bind,
/// over `categories c`) doesn't take: Kids & Family lists only apps rated 7+ or under without
/// themes that aren't for children (migration 0089). A maker can still tag a 12+ app Kids; the
/// editor warns them, and it just doesn't show here. `a` is `apps`.
fn push_category_limits(qb: &mut QueryBuilder<Postgres>, which: &'static str, value: &str) {
    qb.push(" and not exists (select 1 from categories c ")
        .push(which)
        .push_bind(value.to_string())
        .push(
            " and (a.min_age > coalesce(c.max_age, 18) or a.content_labels && c.excluded_labels))",
        );
}

/// Columns shared by every app summary query. `a` is `apps`.
pub(crate) fn push_summary_columns(qb: &mut QueryBuilder<Postgres>, config: &Config) {
    push_summary_columns_with(qb, config, "");
}

/// Like `push_summary_columns`, with `extra` columns (static SQL, e.g. `", l.added_at"`) added
/// to the select list.
pub(crate) fn push_summary_columns_with(
    qb: &mut QueryBuilder<Postgres>,
    config: &Config,
    extra: &'static str,
) {
    let rules = config.catalog;
    qb.push(
        "select a.slug, a.title, a.summary, a.kind, a.stage, a.status, a.min_age, a.updated_at, a.content_labels,
                (select p.players from pulse_counts p where p.app_id = a.id and a.kind = 'game'
                   and p.bucket > now() - interval '15 minutes' order by p.bucket desc limit 1) as players_now,
                coalesce(array(select t.slug from app_tags at join tags t on t.id = at.tag_id
                               where at.app_id = a.id order by t.slug), '{}') as tags,
                (select ms.thumbnail->>'url' from media_sets ms where ms.id = a.media_set_id) as thumbnail_url,
                (select ms.icon->>'url' from media_sets ms where ms.id = a.media_set_id) as icon_url,
                (select count(*) from votes v where v.app_id = a.id) as vote_count,
                (select case when count(*) >= ",
    )
    .push_bind(crate::votes::MIN_VOTES)
    .push(
        " and sum(v.weight) > 0
                             then round(100 * coalesce(sum(v.weight) filter (where v.vote = 1), 0) / sum(v.weight))::int4 end
                 from votes v where v.app_id = a.id) as not_slop_percent,
                exists (select 1 from jobs j where j.app_id = a.id and j.credited_at is not null) as made_with_people,
                (select count(*) from interests i where i.app_id = a.id) as interested,
                (select p.slug from apps p where p.id = a.parent_app_id and a.branch_kind <> 'server') as branch_of,
                (select p.slug from apps p where p.id = a.parent_app_id and a.branch_kind = 'server') as server_for,
                'browser' = any(a.platforms) as plays_in_browser,
                (a.stage <> 'released' and a.last_commit_at is not null
                 and a.last_commit_at < now() - make_interval(days => ",
    )
    .push_bind(rules.dead_after_days)
    .push(
        ")) as is_dead,
         case a.stage
             when 'coming_soon' then a.stage_entered_at + make_interval(days => ",
    )
    .push_bind(rules.coming_soon_days)
    .push(") when 'beta' then a.stage_entered_at + make_interval(days => ")
    .push_bind(rules.beta_days)
    .push(") end as stage_deadline, ")
    .push(format!(
        "case when {RELEASE_DATE_SHOWN} then to_char(a.release_date, 'YYYY-MM-DD') end as release_date,
         case when {RELEASE_DATE_SHOWN} then a.release_date_precision end as release_date_precision,
         (select e.prize from jam_entries e join jams j on j.id = e.jam_id
          where e.app_id = a.id and e.gone_at is null and e.prize is not null and j.published
          order by j.ends_at desc, j.slug limit 1) as jam_prize"
    ))
    .push(extra)
    .push(" from apps a");
}

/// Today in UTC: release dates are calendar days, the same for everyone.
pub(crate) const TODAY_UTC: &str = "(now() at time zone 'utc')::date";

/// SQL: app `a` has a release date players see: one that hasn't passed (a day once it's over, a
/// month once it is: the last day it covers is today or later). Only Coming soon and Beta apps
/// have one (migration 0104).
pub(crate) const RELEASE_DATE_SHOWN: &str = "(a.release_date is not null
     and (case a.release_date_precision
          when 'month' then (a.release_date + interval '1 month' - interval '1 day')::date
          else a.release_date end) >= (now() at time zone 'utc')::date)";

/// For the maker's own views (their apps, their store page): the release date they gave even
/// once it has passed, with `release_date_passed` so they're asked to update it. Players don't
/// see a date that has passed.
pub(crate) async fn with_own_release_dates(
    db: &sqlx::PgPool,
    apps: &mut [AppSummary],
) -> sqlx::Result<()> {
    let slugs: Vec<&str> = apps.iter().map(|a| a.slug.as_str()).collect();
    let rows: Vec<(String, String, String, bool)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "select a.slug, to_char(a.release_date, 'YYYY-MM-DD'), a.release_date_precision,
                not {RELEASE_DATE_SHOWN}
         from apps a where a.slug = any($1) and a.release_date is not null"
    )))
    .bind(&slugs)
    .fetch_all(db)
    .await?;
    for (slug, date, precision, passed) in rows {
        if let Some(app) = apps.iter_mut().find(|a| a.slug == slug) {
            app.release_date = Some(date);
            app.release_date_precision = Some(precision);
            app.release_date_passed = Some(passed);
        }
    }
    Ok(())
}

#[derive(Clone, Serialize, sqlx::FromRow)]
pub struct AppSummary {
    pub slug: String,
    pub title: String,
    summary: String,
    pub kind: AppKind,
    pub stage: AppStage,
    #[serde(skip_serializing_if = "is_listed")]
    status: AppStatus,
    pub min_age: i16,
    /// Themes players may want to know about (DESIGN §5): romance, suggestive, violence…
    pub content_labels: Vec<String>,
    /// Games: players in Slop Pulse's latest count, if it's recent.
    pub players_now: Option<i32>,
    pub tags: Vec<String>,
    /// The maker's store tile, if they set one (media.rs).
    thumbnail_url: Option<String>,
    /// The app's square icon, once approved (media.rs). Without one, the website crops the
    /// thumbnail, then shows the first letter.
    pub icon_url: Option<String>,
    /// Current 👍/👎 votes (votes.rs).
    pub vote_count: i64,
    /// Weighted % Slaps; null below votes::MIN_VOTES.
    pub not_slop_percent: Option<i32>,
    /// Has a completed, fully paid People job credited (DESIGN §15.4): the "Made with people" badge.
    pub made_with_people: bool,
    /// People who marked it Interested (DESIGN §5): the demand signal for upcoming apps.
    pub interested: i64,
    /// A community branch of this app (DESIGN §9).
    pub branch_of: Option<String>,
    /// A dedicated server for this game (docs/DEDICATED-SERVERS.md): the game's store address.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server_for: Option<String>,
    /// A browser game: it plays on its maker's website, with nothing to download. Where Play
    /// goes is only in the store page (`AppDetail.play_address`), for who may play it.
    pub plays_in_browser: bool,
    /// No commits for a while in Coming soon or Beta. Shown, but never recommended.
    pub is_dead: bool,
    /// When a Coming soon or Beta app must reach its next stage. `None` once released.
    #[serde(with = "time::serde::rfc3339::option")]
    stage_deadline: Option<OffsetDateTime>,
    /// Coming soon or Beta: when its maker expects to release it, `YYYY-MM-DD` (a month: its
    /// first day). Null once it has passed, except in the maker's own views.
    pub release_date: Option<String>,
    /// `day` (an exact day) or `month` (only the month), with `release_date`.
    pub release_date_precision: Option<String>,
    /// The maker's own views only (`with_own_release_dates`): the release date has passed, so
    /// players no longer see it and the maker should update it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[sqlx(skip)]
    pub release_date_passed: Option<bool>,
    /// The newest published jam prize this app won, for store tile winner badges (jams.rs).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jam_prize: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    updated_at: OffsetDateTime,
}

fn is_listed(status: &AppStatus) -> bool {
    *status == AppStatus::Listed
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Sort {
    Recent,
    Title,
    Relevance,
    /// Most players at once over the last 7 days (Slop Pulse), then recently updated.
    Trending,
    /// Most people Interested ("Most anticipated", DESIGN §5).
    Anticipated,
    /// Best rated (weighted % Slaps, with enough votes), then most votes.
    Rating,
    /// Most added to libraries this calendar month ("Popular this month", DESIGN §5), then most
    /// players this month.
    Popular,
    /// Best weighted % Slaps among votes cast or changed in the last 30 days ("Most Slaps
    /// right now").
    NotSlopNow,
    /// Most weighted 👎 Slop votes in the last 30 days ("Fresh slop", for fun).
    FreshSlop,
    /// Most written reviews showing.
    Reviewed,
    /// Released in the last 60 days and in few libraries so far, in an order that changes every
    /// day, so each new app gets seen ("New and barely seen", DESIGN §5).
    BarelySeen,
    /// Coming soon and Beta apps whose release date falls in the next 14 days (a month that
    /// overlaps them counts), by the first day each may come (a month: its 1st); never dead
    /// projects ("Releasing soon", DESIGN §5).
    ReleasingSoon,
    /// Apps with a release date players see first, soonest first, then the rest as `Recent`.
    ReleaseDate,
}

#[derive(Deserialize)]
struct ListQuery {
    q: Option<String>,
    tag: Option<String>,
    category: Option<String>,
    stage: Option<AppStage>,
    kind: Option<AppKind>,
    /// Only apps with the "Made with people" badge.
    #[serde(default)]
    made_with_people: bool,
    /// Community branches instead of apps (DESIGN §9): the store lists branches only here.
    #[serde(default)]
    community: bool,
    /// Runs on this platform ("windows" or "linux"), directly or through a community build
    /// that adds it (DESIGN §5), or plays in the browser ("browser": browser games only).
    platform: Option<String>,
    /// Only Coming soon and Beta (`true`) or only released (`false`).
    upcoming: Option<bool>,
    /// At least this weighted % Slaps (apps without enough votes don't match).
    min_not_slop: Option<i32>,
    /// Earned verdict tag filter: `slap` (80%+), `slop` (<20%), `not_slop` (hide SLOP),
    /// or `not_slap` (hide SLAP).
    verdict: Option<String>,
    /// Has every one of these accessibility features (comma-separated, label.rs `FEATURES`).
    accessibility: Option<String>,
    sort: Option<Sort>,
    limit: Option<i64>,
    offset: Option<i64>,
}

/// Weighted % Slaps that earns the "SLAP" badge (from `votes::MIN_VOTES` votes).
pub const SLAP_MIN_PERCENT: i32 = 80;
/// Weighted % Slaps strictly below this earns the "SLOP" badge (from `votes::MIN_VOTES` votes).
pub const SLOP_BELOW_PERCENT: i32 = 20;

#[derive(Serialize)]
struct AppPage {
    apps: Vec<AppSummary>,
    next_offset: Option<i64>,
}

const MAX_PAGE: i64 = 50;

/// "Barely seen": in fewer libraries than this.
const BARELY_SEEN_LIBRARIES: i64 = 25;

/// "Releasing soon": a release date within this many days from today.
pub(crate) const RELEASING_SOON_DAYS: i32 = 14;

/// Most players at once over the last 7 days (Slop Pulse). `a` is `apps`.
pub(crate) const PLAYERS_THIS_WEEK: &str = "(select coalesce(max(p.players), 0) from pulse_counts p
     where p.app_id = a.id and p.bucket > now() - interval '7 days')";

/// The newest published of browser game `a`'s addresses, withdrawn since or not.
macro_rules! newest_address_release {
    () => {
        "(select p.id from releases p
          where p.app_id = a.id and p.play_address is not null and p.status in ('approved', 'revoked')
          order by p.published_at desc nulls last, p.created_at desc limit 1)"
    };
}

/// The release whose address Play opens for browser game `a` (`apps`), or null: its newest
/// published release with an address. If that one has been withdrawn since, none: a withdrawn
/// address stops Play until its maker publishes a new one, never falling back to an older
/// address (often the same site). Holds don't apply (manage.rs), and pending, rejected
/// and older addresses are never it. The one definition of where Play goes.
pub(crate) const PLAY_RELEASE: &str = concat!(
    "(select q.id from releases q where q.status = 'approved' and q.id = ",
    newest_address_release!(),
    ")"
);

/// `PLAY_RELEASE`'s address: where Play goes for browser game `a` (`apps`), or null.
pub(crate) const PLAY_ADDRESS: &str = concat!(
    "(select q.play_address from releases q where q.status = 'approved' and q.id = ",
    newest_address_release!(),
    ")"
);

/// The address Play opened for browser game `a` (`apps`) until SLAPorSLOP withdrew it, when
/// that's why Play opens none now (`PLAY_ADDRESS` is null); null otherwise.
pub(crate) const WITHDRAWN_PLAY_ADDRESS: &str = concat!(
    "(select q.play_address from releases q where q.status = 'revoked' and q.id = ",
    newest_address_release!(),
    ")"
);

async fn list_apps(
    State(state): State<AppState>,
    MaybeUser(user): MaybeUser,
    headers: HeaderMap,
    Query(query): Query<ListQuery>,
) -> ApiResult<Json<AppPage>> {
    let policy = ViewerPolicy::resolve(&state.db, &state.config, user.as_ref(), &headers).await?;
    let rules = state.config.catalog;
    let limit = query.limit.unwrap_or(24).clamp(1, MAX_PAGE);
    let offset = query.offset.unwrap_or(0).clamp(0, 10_000);
    let search = query.q.as_deref().map(str::trim).filter(|q| !q.is_empty());
    if search.is_some_and(|q| q.chars().count() > 100) {
        return Err(ApiError::invalid("q", "search is too long"));
    }

    let mut qb = QueryBuilder::new("");
    push_summary_columns(&mut qb, &state.config);
    qb.push(" where ");
    push_store_visible(&mut qb, rules, policy);
    qb.push(if query.community {
        // Community builds you can run; mods and dedicated servers show on their game's page.
        " and a.parent_app_id is not null and a.branch_kind not in ('addon', 'server')"
    } else {
        " and a.parent_app_id is null"
    });
    if let Some(q) = search {
        let words: Vec<&str> = q.split_whitespace().take(10).collect();
        qb.push(" and (a.search @@ websearch_to_tsquery('english', ")
            .push_bind(q)
            .push(")");
        if !words.is_empty() {
            qb.push(" or (");
            for (i, word) in words.iter().enumerate() {
                if i > 0 {
                    qb.push(" and ");
                }
                let pat = crate::admin_web::contains_pattern(word);
                qb.push("(a.title ilike ")
                    .push_bind(pat.clone())
                    .push(" or a.slug ilike ")
                    .push_bind(pat.clone())
                    .push(" or a.summary ilike ")
                    .push_bind(pat.clone())
                    .push(
                        " or exists (select 1 from app_tags at join tags t on t.id = at.tag_id
                                     where at.app_id = a.id and (t.name ilike ",
                    )
                    .push_bind(pat.clone())
                    .push(" or t.slug ilike ")
                    .push_bind(pat)
                    .push(")))");
            }
            qb.push(")");
        }
        qb.push(")");
    }
    if let Some(tag) = &query.tag {
        qb.push(" and (exists (select 1 from app_tags at join tags t on t.id = at.tag_id where at.app_id = a.id and t.slug = ")
            .push_bind(tag)
            .push(")");
        // Dedicated Server lists the games that have one, and servers not linked to a game yet.
        if tag == SERVER_TAG {
            qb.push(" or ");
            push_has_server(&mut qb, rules, policy);
        }
        qb.push(")");
        push_category_limits(
            &mut qb,
            "join tags t on t.category_id = c.id where t.slug = ",
            tag,
        );
    }
    if let Some(category) = &query.category {
        qb.push(
            " and (exists (select 1 from app_tags at join tags t on t.id = at.tag_id
                          join categories c on c.id = t.category_id where at.app_id = a.id and c.slug = ",
        )
        .push_bind(category)
        .push(")");
        if category == SERVERS_CATEGORY {
            qb.push(" or ");
            push_has_server(&mut qb, rules, policy);
        }
        qb.push(")");
        push_category_limits(&mut qb, "where c.slug = ", category);
    }
    if let Some(stage) = query.stage {
        qb.push(" and a.stage = ").push_bind(stage);
    }
    if let Some(kind) = query.kind {
        qb.push(" and a.kind = ").push_bind(kind);
    }
    if let Some(platform) = query.platform.as_deref() {
        if !["windows", "linux", "browser"].contains(&platform) {
            return Err(ApiError::invalid(
                "platform",
                "use windows, linux or browser",
            ));
        }
        // The app itself, or one of its community builds this viewer could see in the store.
        // A browser game is ['browser'] alone and has no community builds, so it only ever
        // matches "browser".
        qb.push(" and (")
            .push_bind(platform)
            .push(" = any(a.platforms) or exists (select 1 from apps b where b.parent_app_id = a.id and b.branch_kind <> 'server' and ")
            .push_bind(platform)
            .push(" = any(b.platforms) and ");
        push_store_visible_as(&mut qb, rules, policy, "b");
        qb.push("))");
    }
    match query.upcoming {
        Some(true) => {
            qb.push(" and a.stage <> 'released'");
        }
        Some(false) => {
            qb.push(" and a.stage = 'released'");
        }
        None => {}
    }
    if let Some(min) = query.min_not_slop {
        qb.push(" and (select count(*) >= ")
            .push_bind(crate::votes::MIN_VOTES)
            .push(
            " and sum(v.weight) > 0
                          and 100 * coalesce(sum(v.weight) filter (where v.vote = 1), 0) / nullif(sum(v.weight), 0) >= ",
        )
        .push_bind(f64::from(min.clamp(0, 100)))
        .push(" from votes v where v.app_id = a.id)");
    }
    if let Some(verdict) = query.verdict.as_deref().filter(|v| !v.is_empty()) {
        // Matches `not_slop_percent` in `push_summary_columns` so the earned tag on each tile
        // and the store filter never disagree.
        let (negate, op, threshold) = match verdict {
            "slap" => (false, ">=", SLAP_MIN_PERCENT),
            "slop" => (false, "<", SLOP_BELOW_PERCENT),
            "not_slop" => (true, "<", SLOP_BELOW_PERCENT),
            "not_slap" => (true, ">=", SLAP_MIN_PERCENT),
            _ => {
                return Err(ApiError::invalid(
                    "verdict",
                    "use slap, slop, not_slop or not_slap",
                ));
            }
        };
        qb.push(if negate { " and not exists (" } else { " and exists (" })
            .push("select 1 from votes v where v.app_id = a.id having count(*) >= ")
            .push_bind(crate::votes::MIN_VOTES)
            .push(
                " and sum(v.weight) > 0 and round(100 * coalesce(sum(v.weight) filter (where v.vote = 1), 0) / sum(v.weight))::int4 ",
            )
            .push(op)
            .push(" ")
            .push_bind(threshold)
            .push(")");
    }
    if let Some(list) = query.accessibility.as_deref().filter(|l| !l.is_empty()) {
        let wanted: Vec<String> = list.split(',').map(|f| f.trim().to_string()).collect();
        qb.push(" and a.accessibility @> ")
            .push_bind(crate::label::validate_accessibility(&wanted).map_err(|_| {
                ApiError::invalid("accessibility", "unknown accessibility feature")
            })?);
    }
    if query.made_with_people {
        qb.push(" and exists (select 1 from jobs j where j.app_id = a.id and j.credited_at is not null)");
    }
    match (
        query.sort.unwrap_or(if search.is_some() {
            Sort::Relevance
        } else {
            Sort::Recent
        }),
        search,
    ) {
        (Sort::Relevance, Some(q)) => {
            let contains = crate::admin_web::contains_pattern(q);
            let prefix = format!("{}%", &contains[1..contains.len() - 1]);
            qb.push(" order by (case when lower(a.title) = lower(")
                .push_bind(q)
                .push(") or a.slug = lower(")
                .push_bind(q)
                .push(") then 4 when a.title ilike ")
                .push_bind(prefix.clone())
                .push(" or a.slug ilike ")
                .push_bind(prefix)
                .push(" then 3 when a.title ilike ")
                .push_bind(contains.clone())
                .push(" or a.slug ilike ")
                .push_bind(contains.clone())
                .push(" then 2 when a.summary ilike ")
                .push_bind(contains)
                .push(
                    " then 1 else 0 end) desc, ts_rank(a.search, websearch_to_tsquery('english', ",
                )
                .push_bind(q)
                .push(")) desc, a.updated_at desc, a.slug");
        }
        (Sort::Title, _) => {
            qb.push(" order by lower(a.title), a.slug");
        }
        (Sort::Rating, _) => {
            qb.push(" order by (select case when count(*) >= ")
                .push_bind(crate::votes::MIN_VOTES)
                .push(
                    " then sum(v.weight) filter (where v.vote = 1) / nullif(sum(v.weight), 0) end
                            from votes v where v.app_id = a.id) desc nulls last,
                           (select count(*) from votes v where v.app_id = a.id) desc, a.slug",
                );
        }
        (Sort::Anticipated, _) => {
            qb.push(
                " order by (select count(*) from interests i where i.app_id = a.id) desc, a.updated_at desc, a.slug",
            );
        }
        (Sort::Popular, _) => {
            qb.push(
                " order by (select count(*) from library_entries l
                            where l.app_id = a.id and l.added_at >= date_trunc('month', now())) desc,
                           (select coalesce(max(p.players), 0) from pulse_counts p
                            where p.app_id = a.id and p.bucket >= date_trunc('month', now())) desc, a.updated_at desc, a.slug",
            );
        }
        (Sort::NotSlopNow, _) => {
            qb.push(" and (select count(*) from votes v where v.app_id = a.id and v.updated_at > now() - interval '30 days') >= ")
                .push_bind(crate::votes::MIN_VOTES)
                .push(
                    " order by (select sum(v.weight) filter (where v.vote = 1) / nullif(sum(v.weight), 0)
                                from votes v where v.app_id = a.id and v.updated_at > now() - interval '30 days') desc nulls last,
                               (select count(*) from votes v where v.app_id = a.id) desc, a.slug",
                );
        }
        (Sort::FreshSlop, _) => {
            qb.push(
                " and exists (select 1 from votes v where v.app_id = a.id and v.vote = -1 and v.updated_at > now() - interval '30 days')
                  order by (select sum(v.weight) from votes v
                            where v.app_id = a.id and v.vote = -1 and v.updated_at > now() - interval '30 days') desc, a.slug",
            );
        }
        (Sort::Reviewed, _) => {
            qb.push(
                " order by (select count(*) from app_reviews r where r.app_id = a.id and r.hidden_at is null) desc,
                           a.updated_at desc, a.slug",
            );
        }
        (Sort::BarelySeen, _) => {
            qb.push(
                " and a.stage = 'released' and a.stage_entered_at > now() - interval '60 days'
                  and (select count(*) from library_entries l where l.app_id = a.id) < ",
            )
            .push_bind(BARELY_SEEN_LIBRARIES)
            .push(" order by md5(a.id::text || current_date::text), a.slug");
        }
        (Sort::ReleasingSoon, _) => {
            // By the first day it may come: a month by its 1st, before an exact day on the same.
            qb.push(format!(
                " and a.stage <> 'released' and {RELEASE_DATE_SHOWN}
                  and a.release_date <= {TODAY_UTC} + "
            ))
            .push_bind(RELEASING_SOON_DAYS)
            .push(
                " and not (a.last_commit_at is not null and a.last_commit_at < now() - make_interval(days => ",
            )
            .push_bind(rules.dead_after_days)
            .push(
                ")) order by a.release_date, a.release_date_precision = 'day', lower(a.title), a.slug",
            );
        }
        (Sort::ReleaseDate, _) => {
            qb.push(format!(
                " order by case when {RELEASE_DATE_SHOWN} then a.release_date end nulls last,
                           a.release_date_precision = 'day', a.updated_at desc, a.slug"
            ));
        }
        (Sort::Trending, _) => {
            qb.push(" order by ")
                .push(PLAYERS_THIS_WEEK)
                .push(" desc, a.updated_at desc, a.slug");
        }
        _ => {
            qb.push(" order by a.updated_at desc, a.slug");
        }
    }
    // Fetch one extra row to know whether there's another page.
    qb.push(" limit ")
        .push_bind(limit + 1)
        .push(" offset ")
        .push_bind(offset);

    let mut apps: Vec<AppSummary> = qb.build_query_as().fetch_all(&state.db).await?;
    let next_offset = (apps.len() as i64 > limit).then_some(offset + limit);
    apps.truncate(limit as usize);
    Ok(Json(AppPage { apps, next_offset }))
}

// ---------------------------------------------------------------------------------------------
// Browse: the top of every category, or of every tag in one (DESIGN §5)

#[derive(Deserialize)]
struct BrowseQuery {
    /// One reel per tag of this category. Without it, one reel per category.
    category: Option<String>,
}

#[derive(Serialize)]
struct BrowseReel {
    /// The category's slug, or the tag's.
    slug: String,
    name: String,
    /// Up to `REEL_APPS`; empty when nothing the viewer can see is there yet.
    apps: Vec<AppSummary>,
}

#[derive(Serialize)]
struct BrowsePage {
    /// Every category (in the store's order), or every tag of the category (by name), each once.
    reels: Vec<BrowseReel>,
}

#[derive(sqlx::FromRow)]
struct ReelApp {
    #[sqlx(flatten)]
    app: AppSummary,
    reel: String,
}

/// Apps in each reel.
const REEL_APPS: i64 = 10;

/// One request for a Browse page: a reel per category (`/browse`) or per tag of one category
/// (`/browse/{category}`), each the top `REEL_APPS` most played this week. A quiet week, or a
/// small catalog, fills the rest from Popular this month's ranking (most added to libraries,
/// then most players this month), then the best rated. Apps are in the store as for
/// `list_apps` (the viewer's age view, hidden and delisted apps, missed deadlines), each
/// category's limits apply (Kids & Family, and its tags), and like the front page's popular
/// shelf it leaves out Coming soon apps, dead projects and community branches.
async fn browse(
    State(state): State<AppState>,
    MaybeUser(user): MaybeUser,
    headers: HeaderMap,
    Query(query): Query<BrowseQuery>,
) -> ApiResult<Json<BrowsePage>> {
    let policy = ViewerPolicy::resolve(&state.db, &state.config, user.as_ref(), &headers).await?;
    let rules = state.config.catalog;

    // The reels, in order, even the empty ones: the page lists every category or tag.
    let groups: Vec<(String, String)> = match &query.category {
        None => {
            sqlx::query_as("select slug, name from categories order by position")
                .fetch_all(&state.db)
                .await?
        }
        Some(category) => {
            let exists: bool =
                sqlx::query_scalar("select exists (select 1 from categories where slug = $1)")
                    .bind(category)
                    .fetch_one(&state.db)
                    .await?;
            if !exists {
                return Err(ApiError::NotFound);
            }
            sqlx::query_as(
                "select t.slug, t.name from tags t join categories c on c.id = t.category_id
                 where c.slug = $1 order by t.name",
            )
            .bind(category)
            .fetch_all(&state.db)
            .await?
        }
    };

    // `v`: what may show, with what it's ranked by. `r`: each app's place in each reel it's in
    // (a window over the reels), so the whole page is this one query.
    let mut qb = QueryBuilder::new(
        "with v as (select a.id, a.slug, a.updated_at, a.min_age, a.content_labels, ",
    );
    qb.push(PLAYERS_THIS_WEEK).push(
        " as week,
           (select count(*) from library_entries l
            where l.app_id = a.id and l.added_at >= date_trunc('month', now())) as added,
           (select coalesce(max(p.players), 0) from pulse_counts p
            where p.app_id = a.id and p.bucket >= date_trunc('month', now())) as month_players,
           (select case when count(*) >= ",
    );
    qb.push_bind(crate::votes::MIN_VOTES).push(
        " then sum(vo.weight) filter (where vo.vote = 1) / nullif(sum(vo.weight), 0) end
            from votes vo where vo.app_id = a.id) as rating,
           (select count(*) from votes vo where vo.app_id = a.id) as votes
         from apps a where ",
    );
    push_store_visible(&mut qb, rules, policy);
    qb.push(
        " and a.parent_app_id is null and a.stage <> 'coming_soon'
          and not (a.stage <> 'released' and a.last_commit_at is not null
                   and a.last_commit_at < now() - make_interval(days => ",
    )
    .push_bind(rules.dead_after_days)
    .push(
        "))),
         r as (select m.reel, v.id, row_number() over (partition by m.reel order by v.week desc,
                 v.added desc, v.month_players desc, v.rating desc nulls last, v.votes desc,
                 v.updated_at desc, v.slug) as n
               from (select distinct ",
    )
    .push(if query.category.is_some() {
        "t.slug"
    } else {
        "c.slug"
    })
    .push(
        " as reel, v.id from v join app_tags at on at.app_id = v.id join tags t on t.id = at.tag_id
               join categories c on c.id = t.category_id
               where not (v.min_age > coalesce(c.max_age, 18) or v.content_labels && c.excluded_labels)",
    );
    if let Some(category) = &query.category {
        qb.push(" and c.slug = ").push_bind(category);
    }
    // Servers, and its Dedicated Server reel, also have the games with a dedicated server.
    match query.category.as_deref() {
        None => {
            qb.push(format!(
                " union select '{SERVERS_CATEGORY}', v.id from v where "
            ));
            push_has_server_for(&mut qb, rules, policy, "v.id");
        }
        Some(SERVERS_CATEGORY) => {
            qb.push(format!(" union select '{SERVER_TAG}', v.id from v where "));
            push_has_server_for(&mut qb, rules, policy, "v.id");
        }
        Some(_) => {}
    }
    qb.push(") m join v on v.id = m.id) ");
    push_summary_columns_with(&mut qb, &state.config, ", r.reel");
    qb.push(" join r on r.id = a.id where r.n <= ")
        .push_bind(REEL_APPS)
        .push(" order by r.reel, r.n");
    let rows: Vec<ReelApp> = qb.build_query_as().fetch_all(&state.db).await?;

    let mut by_reel: std::collections::HashMap<String, Vec<AppSummary>> =
        std::collections::HashMap::new();
    for row in rows {
        by_reel.entry(row.reel).or_default().push(row.app);
    }
    let reels = groups
        .into_iter()
        .map(|(slug, name)| BrowseReel {
            apps: by_reel.remove(&slug).unwrap_or_default(),
            slug,
            name,
        })
        .collect();
    Ok(Json(BrowsePage { reels }))
}

// ---------------------------------------------------------------------------------------------
// Similar apps, for an app's page

#[derive(Serialize)]
struct Similar {
    /// Shares the most tags, nudged by how much it's played.
    like_this: Vec<AppSummary>,
    /// The same kind (game or app), most played this week.
    popular: Vec<AppSummary>,
    /// The same kind and few players yet: a different handful each day.
    discover: Vec<AppSummary>,
}

const SIMILAR_EACH: i64 = 6;

/// Three shelves for an app's page. Each app appears once, never the app itself, and never a
/// dead project (DESIGN §8: dead projects are never recommended).
async fn similar_apps(
    State(state): State<AppState>,
    MaybeUser(user): MaybeUser,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> ApiResult<Json<Similar>> {
    let policy = ViewerPolicy::resolve(&state.db, &state.config, user.as_ref(), &headers).await?;
    let (app_id, _) = visible_app(&state, &slug, user.as_ref(), policy).await?;
    let kind: AppKind = sqlx::query_scalar("select kind from apps where id = $1")
        .bind(app_id)
        .fetch_one(&state.db)
        .await?;
    let rules = state.config.catalog;

    // Everything shown so far, so the shelves don't repeat each other.
    let mut seen: Vec<String> = vec![slug.clone()];
    let base = |qb: &mut QueryBuilder<Postgres>, seen: &[String]| {
        push_summary_columns(qb, &state.config);
        qb.push(" where a.parent_app_id is null and ");
        push_store_visible(qb, rules, policy);
        qb.push(" and not (a.stage <> 'released' and a.last_commit_at is not null and a.last_commit_at < now() - make_interval(days => ")
            .push_bind(rules.dead_after_days)
            .push(")) and a.slug <> all(")
            .push_bind(seen.to_vec())
            .push(")");
    };

    // Tag overlap as a cosine (sharing 3 of 3 tags beats 3 of 12), a little for being the same
    // kind, and a little for being played, so a popular match wins a tie.
    let mut qb = QueryBuilder::new("");
    base(&mut qb, &seen);
    qb.push(" and exists (select 1 from app_tags x join app_tags y on y.tag_id = x.tag_id where x.app_id = a.id and y.app_id = ")
        .push_bind(app_id)
        .push(") order by (select count(*) from app_tags x join app_tags y on y.tag_id = x.tag_id where x.app_id = a.id and y.app_id = ")
        .push_bind(app_id)
        .push(")::float8 / sqrt(greatest(1, (select count(*) from app_tags x where x.app_id = a.id)) * greatest(1, (select count(*) from app_tags y where y.app_id = ")
        .push_bind(app_id)
        .push("))) + case when a.kind = ")
        .push_bind(kind)
        .push(" then 0.25 else 0 end + ln(1 + ")
        .push(PLAYERS_THIS_WEEK)
        .push(") * 0.05 desc, a.updated_at desc limit ")
        .push_bind(SIMILAR_EACH);
    let like_this: Vec<AppSummary> = qb.build_query_as().fetch_all(&state.db).await?;
    seen.extend(like_this.iter().map(|a| a.slug.clone()));

    let mut qb = QueryBuilder::new("");
    base(&mut qb, &seen);
    qb.push(" and a.stage <> 'coming_soon' and a.kind = ")
        .push_bind(kind)
        .push(" and ")
        .push(PLAYERS_THIS_WEEK)
        .push(" > 0 order by ")
        .push(PLAYERS_THIS_WEEK)
        .push(" desc, a.updated_at desc limit ")
        .push_bind(SIMILAR_EACH);
    let popular: Vec<AppSummary> = qb.build_query_as().fetch_all(&state.db).await?;
    seen.extend(popular.iter().map(|a| a.slug.clone()));

    // Least played first, shuffled per day and per page so every app gets its turn.
    let mut qb = QueryBuilder::new("");
    base(&mut qb, &seen);
    qb.push(" and a.kind = ")
        .push_bind(kind)
        .push(" order by least(")
        .push(PLAYERS_THIS_WEEK)
        .push(", 10), md5(a.id::text || current_date::text || ")
        .push_bind(&slug)
        .push(") limit ")
        .push_bind(SIMILAR_EACH);
    let discover: Vec<AppSummary> = qb.build_query_as().fetch_all(&state.db).await?;

    Ok(Json(Similar {
        like_this,
        popular,
        discover,
    }))
}

// ---------------------------------------------------------------------------------------------
// Store page

#[derive(Serialize)]
struct Maker {
    display_name: String,
}

#[derive(Serialize)]
struct AppDetail {
    #[serde(flatten)]
    summary: AppSummary,
    description_md: String,
    repo_url: String,
    license_spdx: String,
    /// The builds every release must include: windows, linux, linux-deb, linux-rpm. Or browser
    /// alone: it plays on its maker's website, and each release is a play address.
    platforms: Vec<String>,
    /// A browser game's address Play opens (`PLAY_ADDRESS`), for a viewer who may play it: in
    /// Beta or Released (Coming soon: only its maker). Null otherwise, and before its maker
    /// publishes one. Unpublished and older addresses are never here.
    play_address: Option<String>,
    maker: Maker,
    #[serde(with = "time::serde::rfc3339")]
    stage_entered_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    last_commit_at: Option<OffsetDateTime>,
    tag_details: Vec<TagRef>,
    /// Screenshots and videos, in the maker's order.
    gallery: Vec<crate::media::GalleryItem>,
    /// Creatives credited through People jobs.
    credits: Vec<crate::people::Credit>,
    is_mine: bool,
    /// The viewer marked it Interested.
    is_interested: bool,
    /// The viewer marked it Interested and wants its maker's news under the bell (news.rs).
    interested_news: bool,
    /// For a community branch: the app it branches from, and what it changes (DESIGN §9).
    branch: Option<crate::branches::BranchInfo>,
    /// For an app: its community builds in the store.
    community: Vec<crate::branches::CommunityBuild>,
    /// For a dedicated server: the game it's for, whose page it's shown on (`server_for` in the
    /// summary is its address).
    server_game: Option<crate::branches::ServerFor>,
    /// For a game: its dedicated servers this viewer can see (docs/DEDICATED-SERVERS.md).
    servers: Vec<crate::branches::Server>,
    /// A private app (DESIGN §13): only its owner and the people it's shared with see it.
    private: bool,
    /// The verified official team that publishes it (DESIGN §14): (slug, name).
    official_team: Option<OfficialTeam>,
    /// What it connects to online (servers SLAPorSLOP can't check): own_servers, player_servers,
    /// peer_to_peer, other_services. Empty: it doesn't play online.
    online: Vec<String>,
    /// The maker's servers, by name (`play.example.com`, `api.example.com:7777`).
    online_hosts: Vec<String>,
    /// Sandbox mode: the maker's declaration, whether it's suggested, and player reports.
    #[serde(flatten)]
    sandbox: SandboxInfo,
    /// The viewer reported that it doesn't work in sandbox mode.
    sandbox_reported: bool,
    /// The folder it reads mods from, when its maker named one (DESIGN §9).
    mods_folder: Option<serde_json::Value>,
    /// Accessibility features the maker says it has (label.rs `FEATURES`).
    accessibility: Vec<String>,
    /// Takes bug reports from players (bug_reports.rs).
    bug_reports: bool,
    /// A browser demo running now (demos.rs): where to play it, and until when.
    demo: Option<serde_json::Value>,
    /// Its App of the Month awards, newest first (awards.rs).
    awards: Vec<crate::awards::AppAward>,
    /// Prizes won in published game jams, newest jam first (jams.rs).
    jam_prizes: Vec<crate::jams::JamPrize>,
}

#[derive(Serialize)]
struct OfficialTeam {
    slug: String,
    name: String,
}

#[derive(sqlx::FromRow)]
struct AppExtra {
    id: Uuid,
    maker_id: Uuid,
    description_md: String,
    repo_url: String,
    license_spdx: String,
    platforms: Vec<String>,
    play_address: Option<String>,
    maker_name: String,
    stage_entered_at: OffsetDateTime,
    last_commit_at: Option<OffsetDateTime>,
    store_visible: bool,
    private: bool,
    online: Vec<String>,
    online_hosts: Vec<String>,
    mods_folder: Option<serde_json::Value>,
    accessibility: Vec<String>,
    bug_reports: bool,
}

/// Finds an app the viewer may see: one in the store for them, or their own. Returns its ID and
/// whether it's the viewer's. Anything else is "not found", so private apps can't be discovered.
pub async fn visible_app(
    state: &AppState,
    slug: &str,
    user: Option<&CurrentUser>,
    policy: ViewerPolicy,
) -> ApiResult<(Uuid, bool)> {
    let mut qb = QueryBuilder::new("select a.id, a.maker_id, (");
    push_store_visible(&mut qb, state.config.catalog, policy);
    qb.push(") or ");
    push_shared_with(&mut qb, user.map(|u| u.id));
    qb.push(" from apps a where a.slug = ").push_bind(slug);
    let row: Option<(Uuid, Uuid, bool)> = qb.build_query_as().fetch_optional(&state.db).await?;
    let (id, maker_id, store_visible) = row.ok_or(ApiError::NotFound)?;
    let is_mine = user.is_some_and(|u| u.id == maker_id);
    if !store_visible && !is_mine {
        return Err(ApiError::NotFound);
    }
    Ok((id, is_mine))
}

/// SQL condition: app `a` is a private app shared with the viewer, and has an approved release
/// (DESIGN §13: same requirements as public apps). Checked on every request (SECURITY §12). A
/// private game's dedicated server is shared with whoever its game is, while the game is.
pub(crate) fn push_shared_with(qb: &mut QueryBuilder<Postgres>, viewer: Option<Uuid>) {
    qb.push(
        "(a.visibility = 'private'
          and exists (select 1 from releases r where r.app_id = a.id and r.status = 'approved')
          and (a.frozen_at is null or a.frozen_by is not null or a.frozen_at > now() - interval '14 days')
          and (a.branch_kind is distinct from 'server' or exists (select 1 from apps g
               where g.id = a.parent_app_id and g.visibility = 'private'
                 and exists (select 1 from releases r where r.app_id = g.id and r.status = 'approved')
                 and (g.frozen_at is null or g.frozen_by is not null or g.frozen_at > now() - interval '14 days')))
          and (exists (select 1 from app_shares s where s.app_id = coalesce(case when a.branch_kind = 'server' then a.parent_app_id end, a.id) and s.user_id = ",
    )
    .push_bind(viewer)
    .push(
        ")
               or exists (select 1 from app_team_shares ts join teams t on t.id = ts.team_id
                          join team_members m on m.team_id = t.id
                          where ts.app_id = coalesce(case when a.branch_kind = 'server' then a.parent_app_id end, a.id)
                            and t.kind = 'player' and m.user_id = ",
    )
    .push_bind(viewer)
    .push(")))");
}

/// Private apps have no store page features: no voting, reviews, donations, Interested or branches.
pub async fn is_private<'c>(db: impl sqlx::PgExecutor<'c>, app_id: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar("select visibility = 'private' from apps where id = $1")
        .bind(app_id)
        .fetch_one(db)
        .await
}

/// A browser game (platforms = ['browser']): it plays on its maker's website, its releases are
/// play addresses, and nothing of it is installed, built by Slop Build, watched, held, demoed,
/// modded or synced.
pub async fn plays_in_browser<'c>(
    db: impl sqlx::PgExecutor<'c>,
    app_id: Uuid,
) -> sqlx::Result<bool> {
    sqlx::query_scalar("select 'browser' = any(platforms) from apps where id = $1")
        .bind(app_id)
        .fetch_one(db)
        .await
}

/// Whether app `a` (`apps`) is a dedicated server: linked to its game as one (migration 0094,
/// docs/DEDICATED-SERVERS.md), or, from before that, one of its tags is in the Servers category
/// (Dedicated Server, migration 0093). The Content Policy's rule on code from outside SLAPorSLOP
/// doesn't cover dedicated servers, which may load mods, maps and plugins from other places
/// ("Browser games and dedicated servers"); every other rule does. The one definition of what a
/// dedicated server is.
pub(crate) const IS_DEDICATED_SERVER: &str =
    "(a.branch_kind is not distinct from 'server' or exists (select 1 from app_tags st
     join tags t on t.id = st.tag_id join categories c on c.id = t.category_id
     where st.app_id = a.id and c.slug = 'servers'))";

/// The Servers category and its tag (migration 0093), which list games with a dedicated server.
pub(crate) const SERVERS_CATEGORY: &str = "servers";
pub(crate) const SERVER_TAG: &str = "dedicated-server";

/// `IS_DEDICATED_SERVER` for one app.
pub async fn is_dedicated_server<'c>(
    db: impl sqlx::PgExecutor<'c>,
    app_id: Uuid,
) -> sqlx::Result<bool> {
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "select {IS_DEDICATED_SERVER} from apps a where a.id = $1"
    )))
    .bind(app_id)
    .fetch_one(db)
    .await
}

/// Loads an app's store page. Makers always see their own apps; everyone else only sees apps
/// that are in the store for them.
async fn load_detail(
    state: &AppState,
    slug: &str,
    user: Option<&CurrentUser>,
    policy: ViewerPolicy,
) -> ApiResult<AppDetail> {
    let rules = state.config.catalog;
    let mut qb = QueryBuilder::new(
        "select a.id, a.maker_id, a.description_md, a.repo_url, a.license_spdx, a.platforms, u.display_name as maker_name,
                a.stage_entered_at, a.last_commit_at, a.online, a.online_hosts, a.mods_folder, a.accessibility, a.bug_reports, ",
    );
    qb.push(PLAY_ADDRESS).push(" as play_address, (");
    push_store_visible(&mut qb, rules, policy);
    qb.push(") or ");
    push_shared_with(&mut qb, user.map(|u| u.id));
    qb.push(" as store_visible, a.visibility = 'private' as private from apps a join users u on u.id = a.maker_id where a.slug = ")
        .push_bind(slug);
    let extra: AppExtra = qb
        .build_query_as()
        .fetch_optional(&state.db)
        .await?
        .ok_or(ApiError::NotFound)?;

    let is_mine = user.is_some_and(|u| u.id == extra.maker_id);
    if !extra.store_visible && !is_mine {
        return Err(ApiError::NotFound);
    }

    let mut qb = QueryBuilder::new("");
    push_summary_columns(&mut qb, &state.config);
    qb.push(" where a.id = ").push_bind(extra.id);
    let mut summary: AppSummary = qb.build_query_as().fetch_one(&state.db).await?;
    if is_mine {
        with_own_release_dates(&state.db, std::slice::from_mut(&mut summary)).await?;
    }
    let tag_details = sqlx::query_as(
        "select t.slug, t.name from app_tags at join tags t on t.id = at.tag_id where at.app_id = $1 order by t.slug",
    )
    .bind(extra.id)
    .fetch_all(&state.db)
    .await?;

    let community = crate::branches::community(state, extra.id, &extra.platforms, policy).await?;
    // A Coming soon game isn't playable yet, except by its maker (as there's no Install either).
    let play_address = extra
        .play_address
        .filter(|_| is_mine || summary.stage != AppStage::ComingSoon);
    let in_browser = summary.plays_in_browser;
    // The viewer's Interested mark, if any, and whether it brings the maker's news.
    let news: Option<bool> = match user {
        Some(u) => {
            sqlx::query_scalar("select news from interests where user_id = $1 and app_id = $2")
                .bind(u.id)
                .bind(extra.id)
                .fetch_optional(&state.db)
                .await?
        }
        None => None,
    };
    Ok(AppDetail {
        summary,
        description_md: extra.description_md,
        repo_url: extra.repo_url,
        license_spdx: extra.license_spdx,
        platforms: extra.platforms,
        play_address,
        maker: Maker {
            display_name: extra.maker_name,
        },
        stage_entered_at: extra.stage_entered_at,
        last_commit_at: extra.last_commit_at,
        tag_details,
        gallery: crate::media::gallery(state, extra.id).await?,
        credits: crate::people::credits(&state.db, extra.id).await?,
        is_mine,
        private: extra.private,
        online: extra.online,
        online_hosts: extra.online_hosts,
        mods_folder: extra.mods_folder,
        accessibility: extra.accessibility,
        bug_reports: extra.bug_reports,
        awards: crate::awards::of_app(&state.db, extra.id).await?,
        jam_prizes: crate::jams::prizes_of_app(&state.db, extra.id).await?,
        // A browser game is already played in the browser: it never has a demo (demos.rs).
        demo: match crate::demos::play_link(state, slug).filter(|_| !in_browser) {
            Some(url) => sqlx::query_scalar::<_, OffsetDateTime>(
                "select ends_at from demos where app_id = $1 and status = 'live' and ends_at > now()",
            )
            .bind(extra.id)
            .fetch_optional(&state.db)
            .await?
            .map(|ends| {
                serde_json::json!({ "url": url, "ends_at": ends.format(&time::format_description::well_known::Rfc3339).ok() })
            }),
            None => None,
        },
        sandbox: sandbox_info(&state.db, extra.id).await?,
        sandbox_reported: match user {
            Some(u) => sqlx::query_scalar(
                "select exists (select 1 from sandbox_reports where app_id = $1 and user_id = $2)",
            )
            .bind(extra.id)
            .bind(u.id)
            .fetch_one(&state.db)
            .await?,
            None => false,
        },
        official_team: crate::teams::official_team_of(&state.db, extra.id)
            .await?
            .map(|(slug, name)| OfficialTeam { slug, name }),
        branch: crate::branches::info(&state.db, extra.id).await?,
        community,
        server_game: crate::branches::server_for(&state.db, extra.id).await?,
        servers: crate::branches::servers(state, extra.id, user.map(|u| u.id), policy).await?,
        is_interested: news.is_some(),
        interested_news: news.unwrap_or(false),
    })
}

// ---------------------------------------------------------------------------------------------
// Sandbox mode (DESIGN §10): what players are told about running an app with no access to the
// rest of their computer.

/// Reports from this many players mark an app as having trouble in sandbox mode.
pub(crate) const SANDBOX_TROUBLE_REPORTS: i64 = 3;

#[derive(Serialize, sqlx::FromRow, Debug, Default)]
pub(crate) struct SandboxInfo {
    /// The maker says it keeps local saves only in SLOP_SAVE_DIR and works in sandbox mode.
    pub sandbox_ready: bool,
    /// ...but the source check of its newest release found saves elsewhere, so players aren't
    /// told it works in sandbox mode.
    pub sandbox_mismatch: bool,
    /// Sandbox mode is suggested: it plays online (servers SLAPorSLOP can't check), its newest
    /// release has networking code its store page doesn't declare, or it's a mod that goes
    /// online.
    pub sandbox_suggested: bool,
    /// Enough players reported it doesn't work in sandbox mode.
    pub sandbox_trouble: bool,
}

/// Sandbox mode is for what the SLAPorSLOP app installs and runs: a browser game, which runs on
/// its maker's website, has none of it (all false).
pub(crate) async fn sandbox_info(db: &sqlx::PgPool, app_id: Uuid) -> sqlx::Result<SandboxInfo> {
    sqlx::query_as(
        "with newest as (
             select r.repo_scan from releases r join apps a on a.id = r.app_id
             where r.app_id = $1 and r.status = 'approved' and r.signed_manifest is not null
             order by coalesce(r.id = a.pinned_release_id, false) desc, r.published_at desc
             limit 1)
         select a.sandbox_ready and not b.browser as sandbox_ready,
                a.sandbox_ready and not b.browser
                    and coalesce((select repo_scan ->> 'save_folder' = 'elsewhere' from newest), false)
                    as sandbox_mismatch,
                not b.browser
                    and (cardinality(a.online) > 0
                         or coalesce((select (repo_scan ->> 'online_undeclared')::boolean from newest), false)
                         or coalesce((select (repo_scan ->> 'mod_online')::boolean from newest), false))
                    as sandbox_suggested,
                not b.browser
                    and (select count(*) from sandbox_reports s where s.app_id = a.id) >= $2 as sandbox_trouble
         from apps a, lateral (select 'browser' = any(a.platforms) as browser) b where a.id = $1",
    )
    .bind(app_id)
    .bind(SANDBOX_TROUBLE_REPORTS)
    .fetch_one(db)
    .await
}

/// A player reports that the app doesn't work in sandbox mode. Taking it back is a DELETE.
async fn report_sandbox(
    State(state): State<AppState>,
    user: CurrentUser,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> ApiResult<StatusCode> {
    let policy = ViewerPolicy::resolve(&state.db, &state.config, Some(&user), &headers).await?;
    let (app_id, _) = visible_app(&state, &slug, Some(&user), policy).await?;
    if plays_in_browser(&state.db, app_id).await? {
        return Err(ApiError::Conflict(
            "a browser game has no sandbox mode: it runs on its maker's website".into(),
        ));
    }
    // Only players who've started it: a few new accounts shouldn't be able to put a warning on
    // any store page (security review, 2026-10-22).
    let played: bool = sqlx::query_scalar(
        "select exists (select 1 from user_app_usage where user_id = $1 and app_id = $2)",
    )
    .bind(user.id)
    .bind(app_id)
    .fetch_one(&state.db)
    .await?;
    if !played {
        return Err(ApiError::Conflict(
            "start it from the SLAPorSLOP app first, then tell SLAPorSLOP if it doesn't work in sandbox mode"
                .into(),
        ));
    }
    sqlx::query(
        "insert into sandbox_reports (app_id, user_id) values ($1, $2) on conflict do nothing",
    )
    .bind(app_id)
    .bind(user.id)
    .execute(&state.db)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn unreport_sandbox(
    State(state): State<AppState>,
    user: CurrentUser,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> ApiResult<StatusCode> {
    let policy = ViewerPolicy::resolve(&state.db, &state.config, Some(&user), &headers).await?;
    let (app_id, _) = visible_app(&state, &slug, Some(&user), policy).await?;
    sqlx::query("delete from sandbox_reports where app_id = $1 and user_id = $2")
        .bind(app_id)
        .bind(user.id)
        .execute(&state.db)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn get_app(
    State(state): State<AppState>,
    MaybeUser(user): MaybeUser,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> ApiResult<Json<AppDetail>> {
    let policy = ViewerPolicy::resolve(&state.db, &state.config, user.as_ref(), &headers).await?;
    Ok(Json(
        load_detail(&state, &slug, user.as_ref(), policy).await?,
    ))
}

async fn my_apps(
    State(state): State<AppState>,
    user: CurrentUser,
) -> ApiResult<Json<Vec<AppSummary>>> {
    let mut qb = QueryBuilder::new("");
    push_summary_columns(&mut qb, &state.config);
    qb.push(" where a.maker_id = ").push_bind(user.id);
    // An AI agent's token for some of the maker's apps sees only those.
    if let Some(agent) = user.agent.as_ref().filter(|a| !a.app_ids.is_empty()) {
        qb.push(" and a.id = any(")
            .push_bind(agent.app_ids.clone())
            .push(")");
    }
    qb.push(" order by a.updated_at desc");
    let mut apps: Vec<AppSummary> = qb.build_query_as().fetch_all(&state.db).await?;
    with_own_release_dates(&state.db, &mut apps).await?;
    Ok(Json(apps))
}

// ---------------------------------------------------------------------------------------------
// Licence detection, for the Publish form

#[derive(Deserialize)]
struct LicenseQuery {
    url: String,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct DetectedLicense {
    /// SPDX ID, when the repository has a licence GitHub recognises.
    pub spdx: Option<String>,
    /// The licence's full name, or what GitHub found if it couldn't identify it.
    pub name: Option<String>,
    /// Why nothing was detected.
    pub note: Option<String>,
}

/// Asks GitHub which licence a repository has (its LICENSE file). Signed-in makers only, since
/// it uses the server's GitHub API allowance (and token, for private repositories).
async fn detect_license(
    State(state): State<AppState>,
    _user: CurrentUser,
    Query(q): Query<LicenseQuery>,
) -> ApiResult<Json<DetectedLicense>> {
    let none = |note: &str| {
        Json(DetectedLicense {
            spdx: None,
            name: None,
            note: Some(note.to_string()),
        })
    };
    let Ok(repo_url) = validate_repo_url(&q.url) else {
        return Ok(none("enter the repository's https:// address first"));
    };
    let Some(repo) = slop_provenance::github_repo_path(&repo_url) else {
        return Ok(none(
            "licences can only be detected for GitHub repositories so far",
        ));
    };
    // Each repository is asked about at most once a day, and each account only so often: the
    // lookups share SLAPorSLOP's GitHub allowance with the release watcher (security review,
    // 2026-10-22).
    if let Some(found) = cached_license(&state, &repo) {
        return Ok(Json(found));
    }
    crate::limits::check(&state, _user.id, crate::limits::Action::Lookup)?;
    // With SLAPorSLOP's credentials (its GitHub App, which can read private repositories) only for
    // the repository's owner; anyone else asks as nobody, so this can't reveal a private
    // repository SLAPorSLOP can read (security review, 2026-10-22).
    let owner = crate::repo_owner::assess(&state, _user.id, &repo_url)
        .await
        .is_ok_and(|a| a.ok);
    Ok(Json(ask_license(&state, &repo, owner).await?.0))
}

/// What GitHub said about a repository's licence in the last day, when someone who doesn't own it
/// asked (only what anyone could see is cached for anyone).
pub(crate) fn cached_license(state: &AppState, repo: &str) -> Option<DetectedLicense> {
    let key = repo.to_ascii_lowercase();
    let (at, found) = state
        .license_cache
        .lock()
        .ok()
        .and_then(|c| c.get(&key).cloned())?;
    if at.elapsed() >= std::time::Duration::from_secs(86_400) {
        return None;
    }
    serde_json::from_value(found).ok()
}

/// Asks GitHub which licence `repo` (`owner/name`) has: with SLAPorSLOP's credentials when
/// `credentials` (the repository's owner is asking), otherwise as nobody, and then the answer is
/// cached for a day. Also returns GitHub's status code (200, 404, or what went wrong).
pub(crate) async fn ask_license(
    state: &AppState,
    repo: &str,
    credentials: bool,
) -> ApiResult<(DetectedLicense, u16)> {
    let none = |note: &str| DetectedLicense {
        spdx: None,
        name: None,
        note: Some(note.to_string()),
    };
    #[derive(Deserialize)]
    struct GithubLicense {
        license: Option<LicenseInfo>,
    }
    #[derive(Deserialize)]
    struct LicenseInfo {
        spdx_id: Option<String>,
        name: Option<String>,
    }
    let url = state
        .config
        .releases
        .github_api_base
        .join(&format!("repos/{repo}/license"))
        .map_err(|e| ApiError::Internal(e.into()))?;
    let request = if credentials {
        crate::releases::github_get(state, url).await
    } else {
        state
            .http
            .get(url)
            .header("accept", "application/vnd.github+json")
            .header("user-agent", "slop-api")
    };
    let res = request
        .send()
        .await
        .map_err(|e| ApiError::Internal(e.into()))?;
    match res.status().as_u16() {
        200 => {}
        404 => {
            return Ok((
                none("no licence file found (or the repository isn't visible to SLAPorSLOP)"),
                404,
            ));
        }
        code => {
            return Ok((
                none(&format!(
                    "GitHub answered {code}; pick the licence yourself"
                )),
                code,
            ));
        }
    }
    let found: GithubLicense = res.json().await.map_err(|e| ApiError::Internal(e.into()))?;
    let info = found.license;
    // GitHub says NOASSERTION when there's a licence file it can't identify.
    let spdx = info
        .as_ref()
        .and_then(|l| l.spdx_id.clone())
        .filter(|id| id != "NOASSERTION" && validate_license(id).is_ok());
    let name = info.and_then(|l| l.name);
    let note = spdx.is_none().then(|| {
        "there's a licence file, but GitHub couldn't tell which licence it is".to_string()
    });
    let found = DetectedLicense { spdx, name, note };
    // Only what anyone could see is cached for anyone.
    if !credentials
        && let (Ok(mut cache), Ok(value)) =
            (state.license_cache.lock(), serde_json::to_value(&found))
    {
        if cache.len() > 10_000 {
            cache.clear();
        }
        cache.insert(
            repo.to_ascii_lowercase(),
            (std::time::Instant::now(), value),
        );
    }
    Ok((found, 200))
}

// ---------------------------------------------------------------------------------------------
// Makers: create and edit drafts

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NewApp {
    slug: String,
    title: String,
    summary: String,
    #[serde(default)]
    description_md: String,
    kind: AppKind,
    stage: AppStage,
    repo_url: String,
    license_spdx: String,
    min_age: i16,
    #[serde(default)]
    content_labels: Vec<String>,
    #[serde(default)]
    tags: Vec<String>,
    platforms: Vec<String>,
    /// "public" (the default) or "private" (a private app, DESIGN §13).
    #[serde(default)]
    visibility: Option<String>,
    /// A private repository outside GitHub: a read-only token for it (repo_tokens.rs).
    #[serde(default)]
    repo_token: Option<crate::repo_tokens::Given>,
    #[serde(default)]
    online: Vec<String>,
    #[serde(default)]
    online_hosts: Vec<String>,
    /// Works in sandbox mode: local saves only in SLOP_SAVE_DIR.
    #[serde(default)]
    sandbox_ready: bool,
    /// The folder it reads mods from (DESIGN §9); none: it reads SLOP_MODS, or has no mods.
    #[serde(default)]
    mods_folder: Option<slop_manifest::ModsFolder>,
    /// Accessibility features it has (label.rs `FEATURES`).
    #[serde(default)]
    accessibility: Vec<String>,
    /// Takes bug reports from players (bug_reports.rs); on unless turned off.
    #[serde(default = "yes")]
    bug_reports: bool,
    /// Coming soon or Beta: when the maker expects to release it (`parse_release_date`).
    #[serde(default)]
    release_date: Option<String>,
    /// `day` (the default) or `month`.
    #[serde(default)]
    release_date_precision: Option<String>,
}

fn yes() -> bool {
    true
}

/// Fields a maker can change. Slug, kind and stage aren't editable here: stage changes go
/// through Publishing, since each stage has requirements (DESIGN §8).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AppChanges {
    title: Option<String>,
    summary: Option<String>,
    description_md: Option<String>,
    repo_url: Option<String>,
    license_spdx: Option<String>,
    min_age: Option<i16>,
    content_labels: Option<Vec<String>>,
    tags: Option<Vec<String>>,
    platforms: Option<Vec<String>>,
    online: Option<Vec<String>>,
    online_hosts: Option<Vec<String>>,
    sandbox_ready: Option<bool>,
    /// `null` clears it.
    #[serde(default, deserialize_with = "present")]
    mods_folder: Option<Option<slop_manifest::ModsFolder>>,
    accessibility: Option<Vec<String>>,
    /// Takes bug reports from players (bug_reports.rs).
    bug_reports: Option<bool>,
    /// Coming soon or Beta: when the maker expects to release it (`parse_release_date`).
    /// `null` clears it.
    #[serde(default, deserialize_with = "present")]
    release_date: Option<Option<String>>,
    /// `day` (the default) or `month`, sent with `release_date`.
    release_date_precision: Option<String>,
}

/// A field that was sent, even as `null`: `Some(None)`.
fn present<'de, D, T>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}

fn validate_mods_folder(
    f: Option<slop_manifest::ModsFolder>,
) -> ApiResult<Option<serde_json::Value>> {
    match f {
        None => Ok(None),
        Some(f) if f.is_valid() => Ok(Some(serde_json::to_value(f).expect("serialises"))),
        Some(_) => Err(ApiError::invalid(
            "mods_folder",
            "a folder inside the game's files or its save folder, like mods or Content/Paks/~mods",
        )),
    }
}

/// Content labels makers can set (DESIGN §5); the database checks the same list.
pub const CONTENT_LABELS: [&str; 6] = [
    "romance",
    "suggestive",
    "violence",
    "horror",
    "strong_language",
    "gambling_themes",
];

/// A content label as players read it (the website's names, web/src/format.ts), in lower case
/// for the middle of a sentence: "strong language".
pub(crate) fn content_label_words(label: &str) -> &str {
    match label {
        "suggestive" => "suggestive themes",
        "strong_language" => "strong language",
        "gambling_themes" => "gambling themes",
        other => other,
    }
}

pub(crate) fn validate_content_labels(labels: &[String]) -> ApiResult<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for l in labels {
        if !CONTENT_LABELS.contains(&l.as_str()) {
            return Err(ApiError::invalid(
                "content_labels",
                "use romance, suggestive, violence, horror, strong_language or gambling_themes",
            ));
        }
        if !out.contains(l) {
            out.push(l.clone());
        }
    }
    Ok(out)
}

/// What an app can connect to online; the database checks the same list.
pub const ONLINE: [&str; 4] = [
    "own_servers",
    "player_servers",
    "peer_to_peer",
    "other_services",
];

pub(crate) fn validate_online(kinds: &[String]) -> ApiResult<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for k in kinds {
        if !ONLINE.contains(&k.as_str()) {
            return Err(ApiError::invalid(
                "online",
                "use own_servers, player_servers, peer_to_peer or other_services",
            ));
        }
        if !out.contains(k) {
            out.push(k.clone());
        }
    }
    Ok(out)
}

/// Server names: `host` or `host:port`, lowercase, with a dot (`play.example.com`).
pub(crate) fn validate_online_hosts(hosts: &[String]) -> ApiResult<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for h in hosts {
        let h = h.trim().to_ascii_lowercase();
        if h.is_empty() {
            continue;
        }
        let (name, port) = h.split_once(':').unwrap_or((&h, ""));
        let ok = name.len() <= 253
            && name.contains('.')
            && !name.starts_with(['.', '-'])
            && !name.ends_with(['.', '-'])
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
            && (port.is_empty() || port.parse::<u16>().is_ok_and(|p| p > 0));
        if !ok {
            return Err(ApiError::invalid(
                "online_hosts",
                format!("{h:?} isn't a server name like play.example.com or play.example.com:7777"),
            ));
        }
        if !out.contains(&h) {
            out.push(h);
        }
    }
    if out.len() > 10 {
        return Err(ApiError::invalid("online_hosts", "list up to 10 servers"));
    }
    Ok(out)
}

const MAX_TAGS: usize = 10;

/// How far ahead a release date may be: about three years.
const RELEASE_DATE_MAX_DAYS: i64 = 3 * 365 + 1;

/// A release date a maker gives (DESIGN §8), and its precision: `YYYY-MM-DD` for an exact day
/// (the default), or `month` for only the month, kept as its first day (`YYYY-MM` is fine too).
/// Not in the past (a month: not over yet), in UTC, and at most about three years ahead. Only
/// for Coming soon and Beta apps: `stage` is the app's.
pub(crate) fn parse_release_date(
    text: &str,
    precision: Option<&str>,
    stage: AppStage,
    today: time::Date,
) -> ApiResult<(time::Date, &'static str)> {
    if stage == AppStage::Released {
        return Err(ApiError::invalid(
            "release_date",
            "only Coming soon and Beta apps have a release date: a released app is out already",
        ));
    }
    let month = match precision.map(str::trim) {
        None | Some("day") => false,
        Some("month") => true,
        Some(_) => {
            return Err(ApiError::invalid(
                "release_date_precision",
                "day (an exact day) or month (only the month)",
            ));
        }
    };
    let text = text.trim();
    let full = if month && text.len() == 7 {
        format!("{text}-01")
    } else {
        text.to_string()
    };
    let mut date = time::Date::parse(&full, &time::format_description::well_known::Iso8601::DATE)
        .map_err(|_| {
        ApiError::invalid(
            "release_date",
            if month {
                "a month, YYYY-MM"
            } else {
                "a date, YYYY-MM-DD"
            },
        )
    })?;
    if month {
        date = date.replace_day(1).expect("every month has a 1st");
        if date < today.replace_day(1).expect("every month has a 1st") {
            return Err(ApiError::invalid(
                "release_date",
                "that month is over: give this month or a later one",
            ));
        }
    } else if date < today {
        return Err(ApiError::invalid(
            "release_date",
            "that day has passed: give today or a later day",
        ));
    }
    if date > today + time::Duration::days(RELEASE_DATE_MAX_DAYS) {
        return Err(ApiError::invalid(
            "release_date",
            "at most three years ahead",
        ));
    }
    Ok((date, if month { "month" } else { "day" }))
}

/// `release_date_precision` alone changes nothing: it goes with a date.
fn precision_without_date() -> ApiError {
    ApiError::invalid("release_date_precision", "send release_date with it")
}

#[derive(Serialize)]
struct AddressCheck {
    slug: String,
    available: bool,
    /// A free address like this one, when it's taken.
    suggestion: Option<String>,
}

/// Whether a store address is free, and a free one like it when it isn't: the new-app form asks
/// as the maker types. Signed in, like creating an app.
async fn address_available(
    State(state): State<AppState>,
    _user: CurrentUser,
    Path(slug): Path<String>,
) -> ApiResult<Json<AddressCheck>> {
    // Kept for the website's own pages: not free, with one like it that is.
    if RESERVED_SLUGS.contains(&slug.as_str()) {
        let like = format!("{slug}-2");
        let suggestion = free_address(&state.db, &like).await?.unwrap_or(like);
        return Ok(Json(AddressCheck {
            available: false,
            slug,
            suggestion: Some(suggestion),
        }));
    }
    validate_slug(&slug)?;
    let suggestion = free_address(&state.db, &slug).await?;
    Ok(Json(AddressCheck {
        available: suggestion.is_none(),
        slug,
        suggestion,
    }))
}

/// `None` when `slug` itself is free; otherwise the first free `<slug>-2`, `-3`… (a trailing
/// number is replaced, so `game-2` suggests `game-3`, not `game-2-2`), kept within 60 characters.
pub(crate) async fn free_address(db: &sqlx::PgPool, slug: &str) -> sqlx::Result<Option<String>> {
    let base = match slug.rsplit_once('-') {
        Some((head, tail)) if !head.is_empty() && tail.bytes().all(|b| b.is_ascii_digit()) => head,
        _ => slug,
    };
    let taken: Vec<String> =
        sqlx::query_scalar("select slug from apps where slug = $1 or slug like $2")
            .bind(slug)
            .bind(format!("{base}-%"))
            .fetch_all(db)
            .await?;
    if !taken.iter().any(|t| t == slug) {
        return Ok(None);
    }
    Ok((2..1000).find_map(|n| {
        let tail = format!("-{n}");
        let head = &base[..base.len().min(60 - tail.len())];
        let candidate = format!("{}{tail}", head.trim_end_matches('-'));
        (!taken.contains(&candidate)).then_some(candidate)
    }))
}

/// Addresses the website uses for its own pages under `/publish/` (web/src/main.tsx), so no app
/// can have them: its pages there would be the website's instead.
pub const RESERVED_SLUGS: &[&str] = &["new", "guide", "stats"];

pub(crate) fn validate_slug(slug: &str) -> ApiResult<()> {
    if RESERVED_SLUGS.contains(&slug) {
        return Err(ApiError::invalid(
            "slug",
            "that address is kept for SLAPorSLOP's own pages: choose another",
        ));
    }
    let ok = (3..=60).contains(&slug.len())
        && slug.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        });
    if !ok {
        return Err(ApiError::invalid(
            "slug",
            "use 3 to 60 lowercase letters, numbers and single dashes",
        ));
    }
    Ok(())
}

pub(crate) fn validate_text(
    field: &'static str,
    value: &str,
    max: usize,
    allow_empty: bool,
) -> ApiResult<String> {
    let value = value.trim();
    let len = value.chars().count();
    if (!allow_empty && len == 0) || len > max {
        let min = if allow_empty { 0 } else { 1 };
        return Err(ApiError::invalid(
            field,
            format!("use {min} to {max} characters"),
        ));
    }
    if value
        .chars()
        .any(|c| c.is_control() && c != '\n' && c != '\t' && c != '\r')
    {
        return Err(ApiError::invalid(
            field,
            "contains characters that aren't allowed",
        ));
    }
    Ok(value.to_string())
}

/// Public `https` repo URLs only (DESIGN §8: GitHub, GitLab, Bitbucket or self-hosted).
pub(crate) fn validate_repo_url(value: &str) -> ApiResult<String> {
    validate_repo_url_with(value, false)
}

/// As `validate_repo_url`; servers set up for local testing (plain-http downloads) also take
/// http, for test Git servers on the same machine.
pub(crate) fn validate_repo_url_in(state: &AppState, value: &str) -> ApiResult<String> {
    validate_repo_url_with(value, state.config.releases.allow_http_downloads)
}

fn validate_repo_url_with(value: &str, allow_http: bool) -> ApiResult<String> {
    let invalid = || ApiError::invalid("repo_url", "use the https:// address of the repository");
    let url = Url::parse(value.trim()).map_err(|_| invalid())?;
    if !(url.scheme() == "https" || (allow_http && url.scheme() == "http"))
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || url.path().trim_matches('/').is_empty()
        || url.as_str().len() > 300
    {
        return Err(invalid());
    }
    // By name only: fetches check where a name leads (PublicOnly), which an address written into
    // the URL would skip. Test servers (plain http) use 127.0.0.1.
    if !allow_http && matches!(url.host(), Some(url::Host::Ipv4(_) | url::Host::Ipv6(_))) {
        return Err(ApiError::invalid(
            "repo_url",
            "use the repository's https:// address with its site's name, not an IP address",
        ));
    }
    Ok(url.as_str().trim_end_matches('/').to_string())
}

/// An SPDX licence expression's characters. Whether the licence is OSI-approved is checked by the
/// licence scan (LEGAL-GUIDANCE IP-2), which runs against the repo itself.
pub(crate) fn validate_license(value: &str) -> ApiResult<String> {
    let value = value.trim();
    let ok = (1..=64).contains(&value.len())
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || " .-+()".contains(c));
    if !ok {
        return Err(ApiError::invalid(
            "license_spdx",
            "use an SPDX licence ID, such as MIT or GPL-3.0-only",
        ));
    }
    Ok(value.to_string())
}

/// Windows and/or Linux; Linux comes as a .tar.gz plus at least one package format. Or the
/// browser alone: a game that plays on its maker's website, with nothing to download.
pub(crate) fn validate_platforms(value: &[String]) -> ApiResult<Vec<String>> {
    let invalid = |msg: &str| ApiError::invalid("platforms", msg.to_string());
    if value.iter().any(|p| p == "browser") {
        if value.iter().all(|p| p == "browser") {
            return Ok(vec!["browser".to_string()]);
        }
        return Err(invalid(
            "a browser game plays only in the browser: choose In the browser, or Windows/Linux",
        ));
    }
    const ORDER: [&str; 4] = ["windows", "linux", "linux-deb", "linux-rpm"];
    if let Some(bad) = value.iter().find(|p| !ORDER.contains(&p.as_str())) {
        return Err(invalid(&format!("unknown platform: {bad}")));
    }
    let has = |p: &str| value.iter().any(|v| v == p);
    if !has("windows") && !has("linux") {
        return Err(invalid("choose Windows, Linux or both, or In the browser"));
    }
    if has("linux") && !has("linux-deb") && !has("linux-rpm") {
        return Err(invalid("Linux apps need a .deb or .rpm package, or both"));
    }
    if !has("linux") && (has("linux-deb") || has("linux-rpm")) {
        return Err(invalid("packages come with Linux"));
    }
    Ok(ORDER
        .iter()
        .filter(|p| has(p))
        .map(|p| p.to_string())
        .collect())
}

/// What a browser game can't be (DESIGN §8). Only games play in the browser for now. Its address
/// is public on the web, so it can't be private (refused on `private_field`). Sandbox mode and a
/// mods folder are for what the SLAPorSLOP app installs.
fn browser_game_rules(
    kind: AppKind,
    private: bool,
    private_field: &'static str,
    sandbox_ready: bool,
    mods_folder: bool,
) -> ApiResult<()> {
    if kind != AppKind::Game {
        return Err(ApiError::invalid(
            "platforms",
            "only games can play in the browser for now",
        ));
    }
    if private {
        return Err(ApiError::invalid(
            private_field,
            "a browser game's address is public on the web, so it can't be private",
        ));
    }
    if sandbox_ready {
        return Err(ApiError::invalid(
            "sandbox_ready",
            "sandbox mode is for what the SLAPorSLOP app installs: a browser game runs on its maker's website",
        ));
    }
    if mods_folder {
        return Err(ApiError::invalid(
            "mods_folder",
            "a browser game isn't installed, so it has no folder to read mods from",
        ));
    }
    Ok(())
}

pub(crate) fn validate_min_age(value: i16) -> ApiResult<i16> {
    if ![0, 3, 7, 12, 16, 18].contains(&value) {
        return Err(ApiError::invalid("min_age", "use 0, 3, 7, 12, 16 or 18"));
    }
    Ok(value)
}

/// Resolves tag slugs to IDs, rejecting unknown tags and duplicates.
async fn resolve_tags(db: &sqlx::PgPool, tags: &[String]) -> ApiResult<Vec<i16>> {
    if tags.len() > MAX_TAGS {
        return Err(ApiError::invalid(
            "tags",
            format!("use at most {MAX_TAGS} tags"),
        ));
    }
    let mut unique = tags.to_vec();
    unique.sort();
    unique.dedup();
    if unique.len() != tags.len() {
        return Err(ApiError::invalid("tags", "a tag is listed twice"));
    }
    let found: Vec<(i16, String)> =
        sqlx::query_as("select id, slug from tags where slug = any($1)")
            .bind(&unique)
            .fetch_all(db)
            .await?;
    if let Some(missing) = unique.iter().find(|s| !found.iter().any(|(_, f)| f == *s)) {
        return Err(ApiError::invalid("tags", format!("unknown tag: {missing}")));
    }
    Ok(found.into_iter().map(|(id, _)| id).collect())
}

/// A category that won't list an app tagged with some of its tags (`tag_recommendations`).
#[derive(sqlx::FromRow)]
struct Unlisted {
    slug: String,
    name: String,
    tags: Vec<String>,
    max_age: Option<i16>,
    min_age: i16,
    excluded_labels: Vec<String>,
    clashing: Vec<String>,
}

/// Content labels as players read them, joined with `last` ("horror, strong language or …").
fn label_words(labels: &[String], last: &str) -> String {
    let words: Vec<String> = labels
        .iter()
        .map(|l| match l.as_str() {
            "suggestive" => "suggestive themes".to_string(),
            other => other.replace('_', " "),
        })
        .collect();
    match words.split_last() {
        Some((end, rest)) if !rest.is_empty() => format!("{} {last} {end}", rest.join(", ")),
        _ => words.join(""),
    }
}

/// For the maker and their agent (fixes.rs): tags of a category that won't list the app, e.g.
/// Kids on a 12+ app. Saving is never refused for it (the website's editor warns as it's typed).
pub(crate) async fn tag_recommendations(
    db: &sqlx::PgPool,
    app_id: Uuid,
) -> sqlx::Result<Vec<crate::fixes::Fix>> {
    let rows: Vec<Unlisted> = sqlx::query_as(
        "select c.slug, c.name, array_agg(t.name order by t.name) as tags, c.max_age, a.min_age, c.excluded_labels,
                array(select l from unnest(a.content_labels) l where l = any(c.excluded_labels) order by l) as clashing
         from app_tags at join tags t on t.id = at.tag_id join categories c on c.id = t.category_id
              join apps a on a.id = at.app_id
         where at.app_id = $1
           and (a.min_age > coalesce(c.max_age, 18) or a.content_labels && c.excluded_labels)
         group by c.id, a.min_age, a.content_labels order by c.position",
    )
    .bind(app_id)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|u| {
            let max = u.max_age.unwrap_or(18);
            let why = if u.min_age > max {
                format!("it's rated {}+", u.min_age)
            } else {
                format!("it's labelled {}", label_words(&u.clashing, "and"))
            };
            let without = if u.excluded_labels.is_empty() {
                String::new()
            } else {
                format!(", without {}", label_words(&u.excluded_labels, "or"))
            };
            let tags = u.tags.join(", ");
            crate::fixes::Fix {
                kind: format!("tags:{}", u.slug),
                severity: "recommended",
                problem: format!(
                    "Tagged {tags} ({name}), but {why}: {name} lists only apps rated {max}+ or \
                     under{without}, so it won't show there.",
                    name = u.name,
                ),
                instruction: format!(
                    "If it really is for younger players, check the age rating and content labels \
                     against what the app shows and correct them only if they're wrong \
                     (update_store_page). Otherwise remove the tags {tags} so they don't mislead."
                ),
                guide_section: None,
            }
        })
        .collect())
}

async fn set_tags(tx: &mut sqlx::PgConnection, app_id: Uuid, tag_ids: &[i16]) -> ApiResult<()> {
    sqlx::query("delete from app_tags where app_id = $1")
        .bind(app_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("insert into app_tags (app_id, tag_id) select $1, unnest($2::smallint[])")
        .bind(app_id)
        .bind(tag_ids)
        .execute(&mut *tx)
        .await?;
    Ok(())
}

async fn create_app(
    State(state): State<AppState>,
    user: CurrentUser,
    headers: HeaderMap,
    Json(req): Json<NewApp>,
) -> ApiResult<(StatusCode, Json<AppDetail>)> {
    crate::limits::check(&state, user.id, crate::limits::Action::NewApp)?;
    validate_slug(&req.slug)?;
    let title = validate_text("title", &req.title, 80, false)?;
    let summary = validate_text("summary", &req.summary, 200, false)?;
    let description = validate_text("description_md", &req.description_md, 20_000, true)?;
    let repo_url = validate_repo_url_in(&state, &req.repo_url)?;
    let license = validate_license(&req.license_spdx)?;
    let min_age = validate_min_age(req.min_age)?;
    let content_labels = validate_content_labels(&req.content_labels)?;
    let platforms = validate_platforms(&req.platforms)?;
    let online = validate_online(&req.online)?;
    let online_hosts = validate_online_hosts(&req.online_hosts)?;
    let mods_folder = validate_mods_folder(req.mods_folder.clone())?;
    let release_date = match &req.release_date {
        Some(text) => Some(parse_release_date(
            text,
            req.release_date_precision.as_deref(),
            req.stage,
            OffsetDateTime::now_utc().date(),
        )?),
        None if req.release_date_precision.is_some() => return Err(precision_without_date()),
        None => None,
    };
    let in_browser = platforms == ["browser"];
    if in_browser {
        browser_game_rules(
            req.kind,
            req.visibility.as_deref() == Some("private"),
            "visibility",
            req.sandbox_ready,
            mods_folder.is_some(),
        )?;
    }
    let tag_ids = resolve_tags(&state.db, &req.tags).await?;
    crate::legal::require(&state.db, user.id, "publisher").await?;
    if let Some(t) = &req.repo_token {
        crate::repo_tokens::verify_given(&state, &repo_url, t).await?;
    }
    crate::repo_owner::check_with(&state, user.id, &repo_url, None, req.repo_token.as_ref())
        .await?;

    let visibility = match req.visibility.as_deref() {
        None | Some("public") => "public",
        Some("private") => "private",
        Some(_) => return Err(ApiError::invalid("visibility", "public or private")),
    };

    let app_id = Uuid::now_v7();
    let mut tx = state.db.begin().await?;
    // A browser game has no GitHub release files to watch for (updates.rs).
    let inserted = sqlx::query(
        "insert into apps (id, slug, title, summary, description_md, kind, stage, maker_id, repo_url, license_spdx, min_age,
                           platforms, visibility, content_labels, online, online_hosts, sandbox_ready, mods_folder,
                           accessibility, bug_reports, watch_releases, release_date, release_date_precision)
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20, $21, $22, $23)",
    )
    .bind(app_id)
    .bind(&req.slug)
    .bind(&title)
    .bind(&summary)
    .bind(&description)
    .bind(req.kind)
    .bind(req.stage)
    .bind(user.id)
    .bind(&repo_url)
    .bind(&license)
    .bind(min_age)
    .bind(&platforms)
    .bind(visibility)
    .bind(&content_labels)
    .bind(&online)
    .bind(&online_hosts)
    .bind(req.sandbox_ready)
    .bind(&mods_folder)
    .bind(crate::label::validate_accessibility(&req.accessibility)?)
    .bind(req.bug_reports)
    .bind(!in_browser)
    .bind(release_date.map(|(d, _)| d))
    .bind(release_date.map(|(_, p)| p))
    .execute(&mut *tx)
    .await;
    match inserted {
        Ok(_) => {}
        Err(err) if is_unique_violation(&err) => {
            drop(tx);
            // Taken: say which one is free, for the form and for makers' agents alike.
            let message = match free_address(&state.db, &req.slug).await? {
                Some(free) => format!("that address is taken; {free} is free"),
                None => "that address is taken".to_string(),
            };
            return Err(ApiError::invalid("slug", message));
        }
        Err(err) => return Err(err.into()),
    }
    set_tags(&mut tx, app_id, &tag_ids).await?;
    if let (Some(t), Some(key)) = (&req.repo_token, state.config.releases.repo_token_key) {
        crate::repo_tokens::store(&mut tx, &key, app_id, &repo_url, t, user.id).await?;
    }
    crate::jams::auto_enter_running(&mut tx, app_id).await?;
    tx.commit().await?;

    let policy = ViewerPolicy::resolve(&state.db, &state.config, Some(&user), &headers).await?;
    let detail = load_detail(&state, &req.slug, Some(&user), policy).await?;
    Ok((StatusCode::CREATED, Json(detail)))
}

async fn update_app(
    State(state): State<AppState>,
    user: CurrentUser,
    headers: HeaderMap,
    Path(slug): Path<String>,
    Json(changes): Json<AppChanges>,
) -> ApiResult<Json<AppDetail>> {
    #[derive(sqlx::FromRow)]
    struct Current {
        id: Uuid,
        maker_id: Uuid,
        repo_url: String,
        kind: AppKind,
        stage: AppStage,
        private: bool,
        in_browser: bool,
        /// A community build or mod (DESIGN §9).
        is_branch: bool,
    }
    let mut tx = state.db.begin().await?;
    let current: Option<Current> = sqlx::query_as(
        "select id, maker_id, repo_url, kind, stage, visibility = 'private' as private,
                'browser' = any(platforms) as in_browser, parent_app_id is not null as is_branch
         from apps where slug = $1 for update",
    )
    .bind(&slug)
    .fetch_optional(&mut *tx)
    .await?;
    // Someone else's app looks the same as a missing one, so drafts can't be discovered.
    let current = match current {
        Some(c) if c.maker_id == user.id => c,
        _ => return Err(ApiError::NotFound),
    };
    let (app_id, current_repo) = (current.id, current.repo_url.clone());

    let mut qb: QueryBuilder<Postgres> = QueryBuilder::new("update apps set updated_at = now()");
    if let Some(title) = &changes.title {
        qb.push(", title = ")
            .push_bind(validate_text("title", title, 80, false)?);
    }
    if let Some(summary) = &changes.summary {
        qb.push(", summary = ")
            .push_bind(validate_text("summary", summary, 200, false)?);
    }
    if let Some(description) = &changes.description_md {
        qb.push(", description_md = ").push_bind(validate_text(
            "description_md",
            description,
            20_000,
            true,
        )?);
    }
    let mut repo_moved = false;
    if let Some(repo_url) = &changes.repo_url {
        let repo_url = validate_repo_url_in(&state, repo_url)?;
        if !crate::manage::same_repo(&repo_url, &current_repo) {
            crate::repo_owner::check(&state, user.id, &repo_url, Some(app_id)).await?;
            repo_moved = true;
        }
        // Once players have the app, moving it is checked first (manage.rs).
        if crate::manage::repo_locked(&mut tx, app_id).await?
            && !crate::manage::same_repo(&repo_url, &current_repo)
        {
            return Err(ApiError::Conflict(
                "players already have this app, so moving it to another repository is reviewed \
                 first: request the move under Settings"
                    .into(),
            ));
        }
        qb.push(", repo_url = ").push_bind(repo_url);
    }
    if let Some(license) = &changes.license_spdx {
        qb.push(", license_spdx = ")
            .push_bind(validate_license(license)?);
    }
    // Lowering the rating below what the last published release says goes through a release,
    // which SLAPorSLOP staff check before its maker can publish it (AGE-7); raising it is
    // immediate. Below what SLAPorSLOP staff set it to, it can't go at all.
    if changes.min_age.is_some() || changes.content_labels.is_some() {
        let (floor_age, floor_labels): (Option<i16>, Vec<String>) =
            sqlx::query_as("select min_age_floor, content_labels_floor from apps where id = $1")
                .bind(app_id)
                .fetch_one(&mut *tx)
                .await?;
        let lower_than = |age: i16, labels: &[String]| {
            let lower_age = changes.min_age.is_some_and(|a| a < age);
            let dropped = changes
                .content_labels
                .as_ref()
                .is_some_and(|new| labels.iter().any(|l| !new.contains(l)));
            (lower_age || dropped).then_some(if lower_age {
                "min_age"
            } else {
                "content_labels"
            })
        };
        if let Some(field) = lower_than(floor_age.unwrap_or(0), &floor_labels) {
            return Err(ApiError::invalid(
                field,
                "SLAPorSLOP staff set this rating for the store page, so it can't go lower",
            ));
        }
        let released: Option<(i16, Vec<String>)> = sqlx::query_as(
            "select min_age, content_labels from releases
             where app_id = $1 and status = 'approved' and min_age is not null
             order by published_at desc limit 1",
        )
        .bind(app_id)
        .fetch_optional(&mut *tx)
        .await?;
        if let Some((age, labels)) = released
            && let Some(field) = lower_than(age, &labels)
        {
            return Err(ApiError::invalid(
                field,
                "your latest release has this rating: to lower it, submit a release with the new rating; SLAPorSLOP staff check a lowered rating before you can publish it",
            ));
        }
    }
    // A branch is rated at least as the original, with its content labels (DESIGN §9).
    if (changes.min_age.is_some() || changes.content_labels.is_some())
        && let Some(floor) = crate::branches::rating_floor(&mut tx, app_id).await?
    {
        if let Some(min_age) = changes.min_age {
            floor.check_age(min_age)?;
        }
        if let Some(labels) = &changes.content_labels {
            floor.check_labels(labels)?;
        }
    }
    if let Some(min_age) = changes.min_age {
        qb.push(", min_age = ")
            .push_bind(validate_min_age(min_age)?);
    }
    if let Some(platforms) = &changes.platforms {
        let is_mod: bool = sqlx::query_scalar(
            "select branch_kind is not distinct from 'addon' from apps where id = $1",
        )
        .bind(app_id)
        .fetch_one(&mut *tx)
        .await?;
        if is_mod {
            return Err(ApiError::invalid(
                "platforms",
                "a mod is one .zip for every platform",
            ));
        }
        let platforms = validate_platforms(platforms)?;
        let to_browser = platforms == ["browser"];
        if to_browser != current.in_browser {
            // Its releases are files or addresses, never both: players' apps would be offered
            // an address to install, or Play a build (DESIGN §8).
            let has_releases: bool =
                sqlx::query_scalar("select exists (select 1 from releases where app_id = $1)")
                    .bind(app_id)
                    .fetch_one(&mut *tx)
                    .await?;
            if has_releases {
                return Err(ApiError::Conflict(
                    "a browser game can't become a download, or the reverse, once it has \
                     releases: make a new store page"
                        .into(),
                ));
            }
            if to_browser {
                // No community builds of browser games, or browser community builds, yet.
                if current.is_branch {
                    return Err(ApiError::invalid(
                        "platforms",
                        "a community build can't play in the browser yet: choose Windows, Linux or both",
                    ));
                }
                let has_branches: bool = sqlx::query_scalar(
                    "select exists (select 1 from apps where parent_app_id = $1)",
                )
                .bind(app_id)
                .fetch_one(&mut *tx)
                .await?;
                if has_branches {
                    return Err(ApiError::Conflict(
                        "it has community builds or mods, which need a download to build on, so \
                         it can't become a browser game"
                            .into(),
                    ));
                }
                // What only downloads have goes: sandbox mode, a mods folder, release watching.
                if changes.sandbox_ready.is_none() {
                    qb.push(", sandbox_ready = false");
                }
                if changes.mods_folder.is_none() {
                    qb.push(", mods_folder = null");
                }
                qb.push(", watch_releases = false");
            } else {
                qb.push(", watch_releases = true");
            }
        }
        qb.push(", platforms = ").push_bind(platforms);
    }
    let in_browser = changes
        .platforms
        .as_ref()
        .map_or(current.in_browser, |p| p.iter().any(|p| p == "browser"));
    if in_browser {
        browser_game_rules(
            current.kind,
            current.private,
            "platforms",
            changes.sandbox_ready == Some(true),
            matches!(changes.mods_folder, Some(Some(_))),
        )?;
    }
    if let Some(online) = &changes.online {
        qb.push(", online = ").push_bind(validate_online(online)?);
    }
    if let Some(hosts) = &changes.online_hosts {
        qb.push(", online_hosts = ")
            .push_bind(validate_online_hosts(hosts)?);
    }
    if let Some(ready) = changes.sandbox_ready {
        qb.push(", sandbox_ready = ").push_bind(ready);
    }
    if let Some(on) = changes.bug_reports {
        qb.push(", bug_reports = ").push_bind(on);
    }
    if let Some(features) = &changes.accessibility {
        qb.push(", accessibility = ")
            .push_bind(crate::label::validate_accessibility(features)?);
    }
    if let Some(folder) = &changes.mods_folder {
        qb.push(", mods_folder = ")
            .push_bind(validate_mods_folder(folder.clone())?);
    }
    if let Some(labels) = &changes.content_labels {
        qb.push(", content_labels = ")
            .push_bind(validate_content_labels(labels)?);
    }
    match &changes.release_date {
        Some(Some(text)) => {
            let (date, precision) = parse_release_date(
                text,
                changes.release_date_precision.as_deref(),
                current.stage,
                OffsetDateTime::now_utc().date(),
            )?;
            qb.push(", release_date = ")
                .push_bind(date)
                .push(", release_date_precision = ")
                .push_bind(precision);
        }
        Some(None) => {
            qb.push(", release_date = null, release_date_precision = null");
        }
        None if changes.release_date_precision.is_some() => {
            return Err(precision_without_date());
        }
        None => {}
    }
    qb.push(" where id = ").push_bind(app_id);
    qb.build().execute(&mut *tx).await?;
    if repo_moved {
        // Results on GitHub were agreed for the old repository: they end (commit_status.rs).
        crate::commit_status::forget(&mut tx, app_id, &slug, &user.id.to_string())
            .await
            .map_err(ApiError::Internal)?;
    }

    if let Some(tags) = &changes.tags {
        let tag_ids = resolve_tags(&state.db, tags).await?;
        set_tags(&mut tx, app_id, &tag_ids).await?;
    }
    tx.commit().await?;

    let policy = ViewerPolicy::resolve(&state.db, &state.config, Some(&user), &headers).await?;
    Ok(Json(load_detail(&state, &slug, Some(&user), policy).await?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn platforms() {
        let v =
            |p: &[&str]| validate_platforms(&p.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(
            v(&["linux-rpm", "windows", "linux"]).unwrap(),
            ["windows", "linux", "linux-rpm"]
        );
        assert!(v(&["windows"]).is_ok());
        assert!(v(&[]).is_err());
        assert!(v(&["linux"]).is_err(), "Linux needs a package");
        assert!(v(&["windows", "linux-deb"]).is_err(), "packages need Linux");
        assert!(v(&["mac"]).is_err());
        assert!(
            v(&["any"]).is_err(),
            "only mods are 'any', and branches.rs sets it"
        );

        // A browser game plays only in the browser.
        assert_eq!(v(&["browser"]).unwrap(), ["browser"]);
        assert_eq!(v(&["browser", "browser"]).unwrap(), ["browser"]);
        for mixed in [
            &["browser", "windows"][..],
            &["linux", "linux-deb", "browser"],
            &["browser", "any"],
        ] {
            let Err(ApiError::Invalid { field, message }) = v(mixed) else {
                panic!("{mixed:?} is refused");
            };
            assert_eq!(field, "platforms");
            assert!(message.contains("plays only in the browser"), "{message}");
        }
        let Err(ApiError::Invalid { message, .. }) = v(&[]) else {
            panic!("nothing chosen is refused");
        };
        assert_eq!(message, "choose Windows, Linux or both, or In the browser");
    }

    #[test]
    fn browser_games_are_public_games_without_sandbox_mode_or_mods() {
        let rules = |kind, private, sandbox, mods| {
            browser_game_rules(kind, private, "visibility", sandbox, mods)
                .err()
                .map(|e| match e {
                    ApiError::Invalid { field, .. } => field,
                    other => panic!("{other}"),
                })
        };
        assert_eq!(rules(AppKind::Game, false, false, false), None);
        assert_eq!(rules(AppKind::App, false, false, false), Some("platforms"));
        assert_eq!(rules(AppKind::Game, true, false, false), Some("visibility"));
        assert_eq!(
            rules(AppKind::Game, false, true, false),
            Some("sandbox_ready")
        );
        assert_eq!(
            rules(AppKind::Game, false, false, true),
            Some("mods_folder")
        );
    }

    #[test]
    fn online_hosts() {
        let ok = validate_online_hosts(&[
            " Play.Example.com ".into(),
            "api.example.com:7777".into(),
            "play.example.com".into(),
            "".into(),
        ])
        .unwrap();
        assert_eq!(ok, ["play.example.com", "api.example.com:7777"]);
        for bad in [
            "localhost",
            "http://x.com",
            "x.com/path",
            "x.com:0",
            "x.com:99999",
            "-x.com",
        ] {
            assert!(validate_online_hosts(&[bad.into()]).is_err(), "{bad}");
        }
        assert!(validate_online(&["own_servers".into(), "bogus".into()]).is_err());
    }

    #[test]
    fn slugs() {
        for ok in ["abc", "pixel-dungeon-2", "a1b"] {
            assert!(validate_slug(ok).is_ok(), "{ok}");
        }
        for bad in [
            "ab", "Abc", "a--b", "-abc", "abc-", "a_b", "ünï", "stats", "guide",
        ] {
            assert!(validate_slug(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn repo_urls() {
        assert_eq!(
            validate_repo_url("https://github.com/a/b/").unwrap(),
            "https://github.com/a/b"
        );
        for bad in [
            "http://github.com/a/b",
            "https://github.com",
            "https://user:pw@github.com/a/b",
            "https://github.com/a/b?x=1",
            "git@github.com:a/b.git",
            "javascript:alert(1)",
            "https://10.0.0.5/a/b",
            "https://93.184.215.14/a/b",
            "https://[::1]/a/b",
        ] {
            assert!(validate_repo_url(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn release_dates() {
        let today = time::macros::date!(2026 - 11 - 19);
        let parse = |text: &str, precision: Option<&str>| {
            parse_release_date(text, precision, AppStage::Beta, today)
                .map(|(d, p)| (d.to_string(), p))
                .map_err(|e| match e {
                    ApiError::Invalid { field, .. } => field,
                    other => panic!("{other}"),
                })
        };
        assert_eq!(parse("2026-11-19", None), Ok(("2026-11-19".into(), "day")));
        assert_eq!(
            parse(" 2026-12-05 ", Some("day")),
            Ok(("2026-12-05".into(), "day"))
        );
        // A month is its 1st; this month is fine though its 1st has gone.
        assert_eq!(
            parse("2026-11", Some("month")),
            Ok(("2026-11-01".into(), "month"))
        );
        assert_eq!(
            parse("2027-02-17", Some("month")),
            Ok(("2027-02-01".into(), "month"))
        );
        // About three years ahead at most.
        assert_eq!(parse("2029-11-19", None), Ok(("2029-11-19".into(), "day")));
        assert_eq!(parse("2029-11-20", None), Err("release_date"));
        for bad in ["2026-11-18", "2026-11", "soon", "2026-02-30", ""] {
            assert_eq!(parse(bad, None), Err("release_date"), "{bad}");
        }
        assert_eq!(parse("2026-10", Some("month")), Err("release_date"));
        assert_eq!(
            parse("2026-12-05", Some("week")),
            Err("release_date_precision")
        );
        assert!(matches!(
            parse_release_date("2026-12-05", None, AppStage::Released, today),
            Err(ApiError::Invalid {
                field: "release_date",
                ..
            })
        ));
        assert!(parse_release_date("2026-12-05", None, AppStage::ComingSoon, today).is_ok());
    }

    #[test]
    fn licences() {
        assert!(validate_license("MIT OR Apache-2.0").is_ok());
        assert!(validate_license("GPL-3.0-or-later").is_ok());
        assert!(validate_license("<script>").is_err());
        assert!(validate_license("").is_err());
    }
}
