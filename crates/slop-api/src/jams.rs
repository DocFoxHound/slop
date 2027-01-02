// SPDX-License-Identifier: AGPL-3.0-or-later
//! Build-Offs / game jams (decided 2026-12-28, updated 2027-01-02): SLAPorSLOP sets a theme, the
//! dates and the prizes; every eligible new application submitted while a Build-Off runs is
//! entered automatically, and users may only win one prize across all of their applications.
//!
//! - **Staff make a Build-Off** (Admin → Store) and publish it when it's ready. Everyone then sees
//!   its dates, rules and prizes; the theme stays hidden until it starts, so nobody has a head start.
//! - **Entering:** while a Build-Off runs, every eligible new public app or game submitted or
//!   listed in the store (not in the store before it started, not a dedicated server) is entered
//!   automatically, and makers can also enter any other eligible draft or take an app out until it
//!   ends. Only apps in the store show among the entries.
//! - **The entries** are ordinary store pages, ranked by their rating (votes.rs), so the votes
//!   are the ones that count everywhere, from people who played. An 18+ entry shows only to those
//!   who see 18+ apps.
//! - **Prizes** are staff's to give (`jam_entries.prize`); the maker is told. Users may only win
//!   one prize across all of their applications in a Build-Off.
//! - **The wait between new apps** (new_app_limit.rs) holds for entries too, unless staff let the
//!   Build-Off's entries skip it (`skip_wait`): then one app per maker goes in without waiting, and
//!   the next waits from it as usual. An entry taken out stays on record (`gone_at`), so swapping
//!   it for another doesn't skip the wait twice.

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::HeaderMap,
    routing::{get, post, put},
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::QueryBuilder;
use time::{OffsetDateTime, UtcOffset, macros::format_description};
use uuid::Uuid;

use crate::{
    AppState, admin,
    admin_web::AdminUser,
    auth::session::{CurrentUser, MaybeUser},
    catalog::{self, AppSummary, validate_text},
    error::{ApiError, ApiResult},
    limits,
    notify::{self, Notice},
    policy::ViewerPolicy,
    shelves::valid_slug,
    staff::Perm,
};

const MAX_PRIZES: usize = 20;
/// Entries a jam's page shows.
const MAX_SHOWN: i64 = 500;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/jams", get(list))
        .route("/jams/{slug}", get(one))
        .route("/jams/{slug}/entry", post(enter).delete(leave))
        .route("/admin/jams", get(admin_list).post(create))
        .route("/admin/jams/{slug}", put(update).delete(remove))
        .route("/admin/jams/{slug}/entries/{app}", put(set_prize))
        .route(
            "/admin/jams/{slug}/entries/{app}/shortlist",
            put(set_shortlist),
        )
        .route(
            "/admin/jams/{slug}/entries/{app}/remove",
            post(remove_entry),
        )
}

/// A prize an app won in a published game jam, shown as a badge on its store page (`AppDetail.jam_prizes`).
#[derive(Serialize, sqlx::FromRow)]
pub struct JamPrize {
    pub jam_slug: String,
    pub jam_title: String,
    pub prize: String,
}

/// Automatically enters an eligible newly created or newly listed public app into any currently
/// running, published Build-Offs. Respects prior opt-outs (`on conflict do nothing`), so apps
/// previously taken out by their maker or by staff stay out.
pub(crate) async fn auto_enter_running(
    tx: &mut sqlx::PgConnection,
    app_id: Uuid,
) -> sqlx::Result<()> {
    sqlx::query(
        "insert into jam_entries (jam_id, app_id)
         select j.id, a.id
         from jams j
         join apps a on a.id = $1
         where j.published
           and now() >= j.starts_at
           and now() < j.ends_at
           and a.status <> 'delisted'
           and a.visibility = 'public'
           and a.branch_kind is distinct from 'server'
           and (a.new_listing_at is null or a.new_listing_at >= j.starts_at)
         on conflict (jam_id, app_id) do nothing",
    )
    .bind(app_id)
    .execute(tx)
    .await?;
    Ok(())
}

/// The prizes an app won in published jams, newest jam first.
pub async fn prizes_of_app(db: &sqlx::PgPool, app_id: Uuid) -> sqlx::Result<Vec<JamPrize>> {
    sqlx::query_as(
        "select j.slug as jam_slug, j.title as jam_title, e.prize
         from jam_entries e join jams j on j.id = e.jam_id
         where e.app_id = $1 and e.gone_at is null and e.prize is not null and j.published
         order by j.ends_at desc, j.slug",
    )
    .bind(app_id)
    .fetch_all(db)
    .await
}

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Phase {
    Upcoming,
    Running,
    Ended,
}

fn phase(starts: OffsetDateTime, ends: OffsetDateTime) -> Phase {
    let now = OffsetDateTime::now_utc();
    if now < starts {
        Phase::Upcoming
    } else if now < ends {
        Phase::Running
    } else {
        Phase::Ended
    }
}

#[derive(sqlx::FromRow)]
struct Jam {
    id: Uuid,
    slug: String,
    title: String,
    theme: String,
    about: String,
    rules: String,
    prizes: Vec<String>,
    starts_at: OffsetDateTime,
    ends_at: OffsetDateTime,
    published: bool,
    skip_wait: bool,
}

const JAM: &str = "select id, slug, title, theme, about, rules, prizes, starts_at, ends_at, published, skip_wait from jams";

/// A jam everyone may see.
async fn published(conn: &mut sqlx::PgConnection, slug: &str) -> ApiResult<Jam> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{JAM} where slug = $1 and published"
    )))
    .bind(slug)
    .fetch_optional(conn)
    .await?
    .ok_or(ApiError::NotFound)
}

// ---------------------------------------------------------------------------------------------
// What everyone sees

/// A prize winner in a jam, for the front-page winners banner and jam list.
#[derive(Serialize, sqlx::FromRow)]
struct JamWinnerSummary {
    slug: String,
    title: String,
    prize: String,
}

#[derive(Serialize)]
struct JamSummary {
    slug: String,
    title: String,
    /// Null until it starts.
    theme: Option<String>,
    phase: Phase,
    #[serde(with = "time::serde::rfc3339")]
    starts_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    ends_at: OffsetDateTime,
    /// Entries in the store.
    entries: i64,
    prizes: Vec<String>,
    /// Visible entries in the store that won a prize in this jam.
    winners: Vec<JamWinnerSummary>,
}

impl JamSummary {
    fn new(jam: &Jam, entries: i64, winners: Vec<JamWinnerSummary>) -> Self {
        let phase = phase(jam.starts_at, jam.ends_at);
        Self {
            slug: jam.slug.clone(),
            title: jam.title.clone(),
            theme: (phase != Phase::Upcoming).then(|| jam.theme.clone()),
            phase,
            starts_at: jam.starts_at,
            ends_at: jam.ends_at,
            entries,
            prizes: jam.prizes.clone(),
            winners,
        }
    }
}

#[derive(Serialize)]
struct Jams {
    /// The running ones first (the one ending soonest first), then the next to start, then the
    /// ones that ended, newest first.
    jams: Vec<JamSummary>,
}

/// Appends `join … where …` for a jam's entries that this viewer sees. `a` is `apps`, `e` the entry.
fn push_entries(
    qb: &mut QueryBuilder<sqlx::Postgres>,
    state: &AppState,
    policy: ViewerPolicy,
    jam: Uuid,
) {
    qb.push(" join jam_entries e on e.app_id = a.id where e.gone_at is null and e.jam_id = ")
        .push_bind(jam)
        .push(" and ");
    catalog::push_store_visible(qb, state.config.catalog, policy);
}

async fn list(
    State(state): State<AppState>,
    MaybeUser(user): MaybeUser,
    headers: HeaderMap,
) -> ApiResult<Json<Jams>> {
    let policy = ViewerPolicy::resolve(&state.db, &state.config, user.as_ref(), &headers).await?;
    let rows: Vec<Jam> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{JAM} where published
         order by case when now() >= ends_at then 2 when now() >= starts_at then 0 else 1 end,
                  case when now() >= ends_at then null when now() >= starts_at then ends_at else starts_at end,
                  ends_at desc
         limit 100"
    )))
    .fetch_all(&state.db)
    .await?;
    let mut jams = Vec::new();
    for jam in &rows {
        let mut qb = QueryBuilder::new("select count(*) from apps a");
        push_entries(&mut qb, &state, policy, jam.id);
        let entries: i64 = qb.build_query_scalar().fetch_one(&state.db).await?;
        let mut wq = QueryBuilder::new("select a.slug, a.title, e.prize from apps a");
        push_entries(&mut wq, &state, policy, jam.id);
        wq.push(" and e.prize is not null order by e.entered_at limit 10");
        let winners: Vec<JamWinnerSummary> = wq.build_query_as().fetch_all(&state.db).await?;
        jams.push(JamSummary::new(jam, entries, winners));
    }
    Ok(Json(Jams { jams }))
}

#[derive(Serialize, sqlx::FromRow)]
struct Entry {
    #[sqlx(flatten)]
    #[serde(flatten)]
    app: AppSummary,
    /// What it won.
    prize: Option<String>,
}

#[derive(Clone, Serialize, sqlx::FromRow)]
struct OwnApp {
    slug: String,
    title: String,
    /// In the store, so it shows among the entries.
    in_store: bool,
}

/// The signed-in maker's side of a jam.
#[derive(Serialize)]
struct Mine {
    /// All of the maker's apps currently entered in this jam.
    entries: Vec<OwnApp>,
    /// The first entered app (kept alongside `entries` for backwards compatibility).
    entry: Option<OwnApp>,
    /// Their eligible apps not yet entered. Empty outside the jam's dates.
    can_enter: Vec<OwnApp>,
}

#[derive(Serialize)]
struct JamPage {
    #[serde(flatten)]
    jam: JamSummary,
    about: String,
    rules: String,
    /// One entry per maker goes in the store without the wait between new apps.
    skip_wait: bool,
    /// Winners first, then by rating, by how many voted, and the first to enter.
    apps: Vec<Entry>,
    /// Null when signed out.
    mine: Option<Mine>,
}

/// SQL: app `a` belongs to $1 and can enter jam `j`: not in the store before the jam started, not
/// a dedicated server, not taken down, and not one staff took out of this jam.
const CAN_ENTER: &str = "a.maker_id = $1 and a.status <> 'delisted' and a.branch_kind is distinct from 'server'
    and (a.new_listing_at is null or a.new_listing_at >= j.starts_at)
    and not exists (select 1 from jam_entries out where out.jam_id = j.id and out.app_id = a.id and out.gone_by = 'staff')";

const IN_STORE: &str = "(a.status = 'listed' and a.visibility = 'public')";

async fn load_mine(conn: &mut sqlx::PgConnection, jam: &Jam, user_id: Uuid) -> sqlx::Result<Mine> {
    let entries: Vec<OwnApp> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "select a.slug, a.title, {IN_STORE} as in_store from jam_entries e join apps a on a.id = e.app_id
         where e.jam_id = $2 and a.maker_id = $1 and e.gone_at is null order by e.entered_at"
    )))
    .bind(user_id)
    .bind(jam.id)
    .fetch_all(&mut *conn)
    .await?;
    let entry = entries.first().cloned();
    let can_enter = if phase(jam.starts_at, jam.ends_at) == Phase::Running {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "select a.slug, a.title, {IN_STORE} as in_store from apps a join jams j on j.id = $2
             where {CAN_ENTER}
               and not exists (select 1 from jam_entries cur where cur.jam_id = j.id and cur.app_id = a.id and cur.gone_at is null)
             order by a.created_at desc limit 100"
        )))
        .bind(user_id)
        .bind(jam.id)
        .fetch_all(&mut *conn)
        .await?
    } else {
        Vec::new()
    };
    Ok(Mine {
        entries,
        entry,
        can_enter,
    })
}

async fn page(
    state: &AppState,
    user: Option<&CurrentUser>,
    headers: &HeaderMap,
    slug: &str,
) -> ApiResult<Json<JamPage>> {
    let policy = ViewerPolicy::resolve(&state.db, &state.config, user, headers).await?;
    let mut conn = state.db.acquire().await?;
    let jam = published(&mut conn, slug).await?;
    let mut qb = QueryBuilder::new("select * from (");
    catalog::push_summary_columns_with(
        &mut qb,
        &state.config,
        ", e.prize, e.entered_at as jam_entered_at",
    );
    push_entries(&mut qb, state, policy, jam.id);
    qb.push(
        ") shown order by (prize is null), not_slop_percent desc nulls last, vote_count desc, jam_entered_at limit ",
    )
    .push_bind(MAX_SHOWN);
    let apps: Vec<Entry> = qb.build_query_as().fetch_all(&mut *conn).await?;
    let mine = match user {
        Some(user) => Some(load_mine(&mut conn, &jam, user.id).await?),
        None => None,
    };
    let winners = apps
        .iter()
        .filter_map(|e| {
            e.prize.as_ref().map(|prize| JamWinnerSummary {
                slug: e.app.slug.clone(),
                title: e.app.title.clone(),
                prize: prize.clone(),
            })
        })
        .take(10)
        .collect();
    Ok(Json(JamPage {
        jam: JamSummary::new(&jam, apps.len() as i64, winners),
        about: jam.about,
        rules: jam.rules,
        skip_wait: jam.skip_wait,
        apps,
        mine,
    }))
}

async fn one(
    State(state): State<AppState>,
    MaybeUser(user): MaybeUser,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> ApiResult<Json<JamPage>> {
    page(&state, user.as_ref(), &headers, &slug).await
}

// ---------------------------------------------------------------------------------------------
// Makers

fn person_only(user: &CurrentUser) -> ApiResult<()> {
    if user.agent.is_some() {
        return Err(ApiError::Refused(
            "Entering a jam is for the maker, signed in on SLAPorSLOP: an AI agent can't. Tell your maker to enter from the jam's page.",
        ));
    }
    Ok(())
}

/// The jam while it takes entries, with the maker's row held: one entry each, whatever arrives
/// at once.
async fn running(tx: &mut sqlx::PgConnection, user: &CurrentUser, slug: &str) -> ApiResult<Jam> {
    sqlx::query("select 1 from users where id = $1 for update")
        .bind(user.id)
        .execute(&mut *tx)
        .await?;
    let jam = published(tx, slug).await?;
    match phase(jam.starts_at, jam.ends_at) {
        Phase::Running => Ok(jam),
        Phase::Upcoming => Err(ApiError::Conflict("This jam hasn't started yet.".into())),
        Phase::Ended => Err(ApiError::Conflict("This jam has ended.".into())),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EnterBody {
    /// The maker's app: its slug.
    app: String,
}

async fn enter(
    State(state): State<AppState>,
    user: CurrentUser,
    headers: HeaderMap,
    Path(slug): Path<String>,
    Json(b): Json<EnterBody>,
) -> ApiResult<Json<JamPage>> {
    person_only(&user)?;
    limits::check(&state, user.id, limits::Action::JamEntry)?;
    let mut tx = state.db.begin().await?;
    let jam = running(&mut tx, &user, &slug).await?;
    let app: Option<(Uuid, bool)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "select a.id, ({CAN_ENTER}) from apps a join jams j on j.id = $2
         where a.slug = $3 and a.maker_id = $1"
    )))
    .bind(user.id)
    .bind(jam.id)
    .bind(b.app.trim())
    .fetch_optional(&mut *tx)
    .await?;
    let Some((app_id, allowed)) = app else {
        return Err(ApiError::invalid("app", "choose one of your own apps"));
    };
    let already: bool = sqlx::query_scalar(
        "select exists (select 1 from jam_entries where jam_id = $1 and app_id = $2 and gone_at is null)",
    )
    .bind(jam.id)
    .bind(app_id)
    .fetch_one(&mut *tx)
    .await?;
    if already {
        tx.commit().await?;
        return page(&state, Some(&user), &headers, &slug).await;
    }
    if !allowed {
        return Err(ApiError::invalid(
            "app",
            "that app can't enter this jam: entries are new apps that weren't in the store before it started",
        ));
    }
    sqlx::query(
        "insert into jam_entries (jam_id, app_id) values ($1, $2)
         on conflict (jam_id, app_id) do update set gone_at = null, gone_by = null, shortlisted_at = null, shortlisted_by = null, entered_at = now()",
    )
    .bind(jam.id)
    .bind(app_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    page(&state, Some(&user), &headers, &slug).await
}

#[derive(Deserialize, Default)]
struct LeaveQuery {
    /// Optional app slug to remove just that one entry. Omit to remove all of the maker's entries.
    app: Option<String>,
}

/// The maker takes an entry (or all of their entries) out. It stays in the store.
async fn leave(
    State(state): State<AppState>,
    user: CurrentUser,
    headers: HeaderMap,
    Path(slug): Path<String>,
    Query(q): Query<LeaveQuery>,
) -> ApiResult<Json<JamPage>> {
    person_only(&user)?;
    let mut tx = state.db.begin().await?;
    let jam = running(&mut tx, &user, &slug).await?;
    if let Some(app_slug) = q.app.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        sqlx::query(
            "update jam_entries e set gone_at = now(), gone_by = 'maker', prize = null, shortlisted_at = null, shortlisted_by = null
             from apps a where a.id = e.app_id and a.maker_id = $2 and a.slug = $3 and e.jam_id = $1 and e.gone_at is null",
        )
        .bind(jam.id)
        .bind(user.id)
        .bind(app_slug)
        .execute(&mut *tx)
        .await?;
    } else {
        sqlx::query(
            "update jam_entries e set gone_at = now(), gone_by = 'maker', prize = null, shortlisted_at = null, shortlisted_by = null
             from apps a where a.id = e.app_id and a.maker_id = $2 and e.jam_id = $1 and e.gone_at is null",
        )
        .bind(jam.id)
        .bind(user.id)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    page(&state, Some(&user), &headers, &slug).await
}

// ---------------------------------------------------------------------------------------------
// Staff

#[derive(Serialize, sqlx::FromRow)]
struct AdminEntry {
    slug: String,
    title: String,
    maker_id: Uuid,
    maker: String,
    in_store: bool,
    plays_in_browser: bool,
    vote_count: i64,
    not_slop_percent: Option<i32>,
    #[serde(with = "time::serde::rfc3339")]
    entered_at: OffsetDateTime,
    shortlisted: bool,
    #[serde(with = "time::serde::rfc3339::option")]
    shortlisted_at: Option<OffsetDateTime>,
    prize: Option<String>,
}

#[derive(Serialize)]
struct AdminJam {
    slug: String,
    title: String,
    theme: String,
    about: String,
    rules: String,
    prizes: Vec<String>,
    #[serde(with = "time::serde::rfc3339")]
    starts_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    ends_at: OffsetDateTime,
    published: bool,
    skip_wait: bool,
    phase: Phase,
    entries: Vec<AdminEntry>,
}

#[derive(Serialize)]
struct AdminJams {
    jams: Vec<AdminJam>,
}

async fn load_admin(state: &AppState) -> ApiResult<Json<AdminJams>> {
    let rows: Vec<Jam> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{JAM} order by starts_at desc, slug"
    )))
    .fetch_all(&state.db)
    .await?;
    let mut jams = Vec::new();
    for j in rows {
        let entries = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "select a.slug, a.title, u.id as maker_id, u.display_name as maker, {IN_STORE} as in_store,
                    'browser' = any(a.platforms) as plays_in_browser,
                    (select count(*) from votes v where v.app_id = a.id) as vote_count,
                    (select case when count(*) >= $2 and sum(v.weight) > 0
                                 then round(100 * coalesce(sum(v.weight) filter (where v.vote = 1), 0) / sum(v.weight))::int4 end
                     from votes v where v.app_id = a.id) as not_slop_percent,
                    e.entered_at, e.shortlisted_at is not null as shortlisted, e.shortlisted_at, e.prize
             from jam_entries e join apps a on a.id = e.app_id join users u on u.id = a.maker_id
             where e.jam_id = $1 and e.gone_at is null order by e.entered_at"
        )))
        .bind(j.id)
        .bind(crate::votes::MIN_VOTES)
        .fetch_all(&state.db)
        .await?;
        jams.push(AdminJam {
            phase: phase(j.starts_at, j.ends_at),
            slug: j.slug,
            title: j.title,
            theme: j.theme,
            about: j.about,
            rules: j.rules,
            prizes: j.prizes,
            starts_at: j.starts_at,
            ends_at: j.ends_at,
            published: j.published,
            skip_wait: j.skip_wait,
            entries,
        });
    }
    Ok(Json(AdminJams { jams }))
}

async fn admin_list(
    State(state): State<AppState>,
    _admin: AdminUser,
) -> ApiResult<Json<AdminJams>> {
    load_admin(&state).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct JamBody {
    /// Its address (`/jams/{slug}`). Only when creating.
    slug: Option<String>,
    title: String,
    theme: String,
    #[serde(default)]
    about: String,
    #[serde(default)]
    rules: String,
    /// The first prize first.
    #[serde(default)]
    prizes: Vec<String>,
    #[serde(with = "time::serde::rfc3339")]
    starts_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    ends_at: OffsetDateTime,
    #[serde(default)]
    published: bool,
    #[serde(default)]
    skip_wait: bool,
}

/// Writes a jam's fields; returns what the audit log keeps.
async fn write(tx: &mut sqlx::PgConnection, id: Uuid, b: &JamBody) -> ApiResult<serde_json::Value> {
    let one_line = |field: &'static str, value: &str, max: usize| -> ApiResult<String> {
        let value = validate_text(field, value, max, false)?;
        if value.contains(['\n', '\r']) {
            return Err(ApiError::invalid(field, "keep it to one line"));
        }
        Ok(value)
    };
    let title = one_line("title", &b.title, 80)?;
    let theme = one_line("theme", &b.theme, 200)?;
    let about = validate_text("about", &b.about, 6000, true)?;
    let rules = validate_text("rules", &b.rules, 6000, true)?;
    if b.prizes.len() > MAX_PRIZES {
        return Err(ApiError::invalid(
            "prizes",
            format!("at most {MAX_PRIZES} prizes"),
        ));
    }
    let prizes = b
        .prizes
        .iter()
        .map(|p| one_line("prizes", p, 200))
        .collect::<ApiResult<Vec<_>>>()?;
    if b.ends_at <= b.starts_at {
        return Err(ApiError::invalid(
            "ends_at",
            "it has to end after it starts",
        ));
    }
    sqlx::query(
        "update jams set title = $2, theme = $3, about = $4, rules = $5, prizes = $6, starts_at = $7,
                ends_at = $8, published = $9, skip_wait = $10, updated_at = now()
         where id = $1",
    )
    .bind(id)
    .bind(&title)
    .bind(&theme)
    .bind(&about)
    .bind(&rules)
    .bind(&prizes)
    .bind(b.starts_at)
    .bind(b.ends_at)
    .bind(b.published)
    .bind(b.skip_wait)
    .execute(tx)
    .await?;
    let time = |at: OffsetDateTime| {
        at.to_offset(UtcOffset::UTC)
            .format(format_description!(
                "[year]-[month]-[day] [hour]:[minute] UTC"
            ))
            .unwrap_or_default()
    };
    Ok(json!({
        "title": title, "theme": theme, "starts_at": time(b.starts_at), "ends_at": time(b.ends_at),
        "prizes": prizes, "published": b.published, "skip_wait": b.skip_wait,
    }))
}

async fn create(
    State(state): State<AppState>,
    admin: AdminUser,
    Json(b): Json<JamBody>,
) -> ApiResult<Json<AdminJams>> {
    admin.need(Perm::Review)?;
    let slug = b.slug.as_deref().unwrap_or("").trim();
    if !valid_slug(slug) {
        return Err(ApiError::invalid(
            "slug",
            "2 to 40 lowercase letters, digits and single dashes",
        ));
    }
    let id = Uuid::now_v7();
    let mut tx = state.db.begin().await?;
    // Unpublished and with stand-ins until `write`, in the same transaction.
    let made = sqlx::query(
        "insert into jams (id, slug, title, theme, starts_at, ends_at, created_by)
         values ($1, $2, '-', '-', now(), now() + interval '1 day', $3) on conflict (slug) do nothing",
    )
    .bind(id)
    .bind(slug)
    .bind(admin.user_id)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if made == 0 {
        return Err(ApiError::invalid(
            "slug",
            "there's already a jam at that address",
        ));
    }
    let detail = write(&mut tx, id, &b).await?;
    admin::audit(
        &mut tx,
        &admin.actor,
        "jam.created",
        &format!("jam {slug}"),
        detail,
    )
    .await
    .map_err(ApiError::Internal)?;
    tx.commit().await?;
    load_admin(&state).await
}

async fn update(
    State(state): State<AppState>,
    admin: AdminUser,
    Path(slug): Path<String>,
    Json(b): Json<JamBody>,
) -> ApiResult<Json<AdminJams>> {
    admin.need(Perm::Review)?;
    if b.slug.as_deref().is_some_and(|s| s != slug) {
        return Err(ApiError::invalid("slug", "a jam's address can't change"));
    }
    let mut tx = state.db.begin().await?;
    let id = locked(&mut tx, &slug).await?;
    let detail = write(&mut tx, id, &b).await?;
    admin::audit(
        &mut tx,
        &admin.actor,
        "jam.changed",
        &format!("jam {slug}"),
        detail,
    )
    .await
    .map_err(ApiError::Internal)?;
    tx.commit().await?;
    load_admin(&state).await
}

async fn locked(tx: &mut sqlx::PgConnection, slug: &str) -> ApiResult<Uuid> {
    sqlx::query_scalar("select id from jams where slug = $1 for update")
        .bind(slug)
        .fetch_optional(tx)
        .await?
        .ok_or(ApiError::NotFound)
}

/// Removes a jam and its list of entries. The apps stay in the store.
async fn remove(
    State(state): State<AppState>,
    admin: AdminUser,
    Path(slug): Path<String>,
) -> ApiResult<Json<AdminJams>> {
    admin.need(Perm::Review)?;
    let mut tx = state.db.begin().await?;
    let id = locked(&mut tx, &slug).await?;
    let entries: i64 = sqlx::query_scalar(
        "select count(*) from jam_entries where jam_id = $1 and gone_at is null",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query("delete from jams where id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    admin::audit(
        &mut tx,
        &admin.actor,
        "jam.removed",
        &format!("jam {slug}"),
        json!({ "entries": entries }),
    )
    .await
    .map_err(ApiError::Internal)?;
    tx.commit().await?;
    load_admin(&state).await
}

/// An entry in the jam, held: (jam, jam title, app, its title, maker, prize, shortlisted).
async fn entry(
    tx: &mut sqlx::PgConnection,
    slug: &str,
    app: &str,
) -> ApiResult<(Uuid, String, Uuid, String, Uuid, Option<String>, bool)> {
    sqlx::query_as(
        "select j.id, j.title, a.id, a.title, a.maker_id, e.prize, e.shortlisted_at is not null
         from jam_entries e join jams j on j.id = e.jam_id join apps a on a.id = e.app_id
         where j.slug = $1 and a.slug = $2 and e.gone_at is null for update of e",
    )
    .bind(slug)
    .bind(app)
    .fetch_optional(tx)
    .await?
    .ok_or(ApiError::NotFound)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ShortlistBody {
    shortlisted: bool,
}

/// Staff add or remove an entry from the jam's private judging shortlist.
async fn set_shortlist(
    State(state): State<AppState>,
    admin: AdminUser,
    Path((slug, app)): Path<(String, String)>,
    Json(b): Json<ShortlistBody>,
) -> ApiResult<Json<AdminJams>> {
    admin.need(Perm::Review)?;
    let mut tx = state.db.begin().await?;
    let (jam_id, _, app_id, _, _, _, before) = entry(&mut tx, &slug, &app).await?;
    if before != b.shortlisted {
        sqlx::query(
            "update jam_entries
             set shortlisted_at = case when $3 then coalesce(shortlisted_at, now()) end,
                 shortlisted_by = case when $3 then $4 end
             where jam_id = $1 and app_id = $2",
        )
        .bind(jam_id)
        .bind(app_id)
        .bind(b.shortlisted)
        .bind(admin.user_id)
        .execute(&mut *tx)
        .await?;
        admin::audit(
            &mut tx,
            &admin.actor,
            if b.shortlisted {
                "jam.shortlist"
            } else {
                "jam.unshortlist"
            },
            &app,
            json!({ "jam": slug }),
        )
        .await
        .map_err(ApiError::Internal)?;
    }
    tx.commit().await?;
    load_admin(&state).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PrizeBody {
    /// "First place". Null or empty: nothing.
    prize: Option<String>,
}

async fn set_prize(
    State(state): State<AppState>,
    admin: AdminUser,
    Path((slug, app)): Path<(String, String)>,
    Json(b): Json<PrizeBody>,
) -> ApiResult<Json<AdminJams>> {
    admin.need(Perm::Review)?;
    let prize = validate_text("prize", b.prize.as_deref().unwrap_or(""), 80, true)?;
    if prize.contains(['\n', '\r']) {
        return Err(ApiError::invalid("prize", "keep it to one line"));
    }
    let prize = (!prize.is_empty()).then_some(prize);
    let mut tx = state.db.begin().await?;
    let (jam_id, jam, app_id, title, maker, before, _) = entry(&mut tx, &slug, &app).await?;
    if before != prize {
        if prize.is_some() {
            // Users may only win one prize across all of their applications in a Build-Off.
            sqlx::query("select 1 from users where id = $1 for update")
                .bind(maker)
                .execute(&mut *tx)
                .await?;
            let other: Option<(String, String)> = sqlx::query_as(
                "select a.title, e.prize from jam_entries e join apps a on a.id = e.app_id
                 where e.jam_id = $1 and a.maker_id = $2 and e.app_id <> $3
                   and e.gone_at is null and e.prize is not null
                 limit 1",
            )
            .bind(jam_id)
            .bind(maker)
            .bind(app_id)
            .fetch_optional(&mut *tx)
            .await?;
            if let Some((other_title, other_prize)) = other {
                return Err(ApiError::Conflict(format!(
                    "{other_title} already won a prize in this Build-Off ({other_prize}): users may only win one prize across all of their applications. Clear that prize first to award this one."
                )));
            }
        }
        sqlx::query("update jam_entries set prize = $3 where jam_id = $1 and app_id = $2")
            .bind(jam_id)
            .bind(app_id)
            .bind(&prize)
            .execute(&mut *tx)
            .await?;
        if let Some(prize) = &prize {
            notify::send(
                &mut tx,
                Notice {
                    user_id: maker,
                    category: "apps",
                    title: format!("{title} won in {jam}: {prize}"),
                    body: "Congratulations! SLAPorSLOP staff will be in touch if there's something to send you.".into(),
                    link: format!("/jams/{slug}"),
                    collapse_key: Some(format!("jam-prize:{jam_id}")),
                },
            )
            .await?;
        }
        admin::audit(
            &mut tx,
            &admin.actor,
            "jam.prize",
            &app,
            json!({ "jam": slug, "prize": prize, "before": before }),
        )
        .await
        .map_err(ApiError::Internal)?;
    }
    tx.commit().await?;
    load_admin(&state).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RemoveBody {
    /// Why, for the maker.
    reason: String,
}

/// Staff take an entry out of the jam: it breaks the jam's rules. Its store page isn't touched,
/// and it can't enter this jam again.
async fn remove_entry(
    State(state): State<AppState>,
    admin: AdminUser,
    Path((slug, app)): Path<(String, String)>,
    Json(b): Json<RemoveBody>,
) -> ApiResult<Json<AdminJams>> {
    admin.need(Perm::Review)?;
    let reason = validate_text("reason", &b.reason, 1000, false)?;
    let mut tx = state.db.begin().await?;
    let (jam_id, jam, app_id, title, maker, _, _) = entry(&mut tx, &slug, &app).await?;
    sqlx::query(
        "update jam_entries set gone_at = now(), gone_by = 'staff', prize = null, shortlisted_at = null, shortlisted_by = null where jam_id = $1 and app_id = $2",
    )
    .bind(jam_id)
    .bind(app_id)
    .execute(&mut *tx)
    .await?;
    notify::send(
        &mut tx,
        Notice {
            user_id: maker,
            category: "apps",
            title: format!("{title} is no longer in {jam}"),
            body: format!("SLAPorSLOP staff took it out of the jam: {reason}\n\nIts store page isn't affected."),
            link: format!("/jams/{slug}"),
            collapse_key: None,
        },
    )
    .await?;
    admin::audit(
        &mut tx,
        &admin.actor,
        "jam.entry_removed",
        &app,
        json!({ "jam": slug, "reason": reason }),
    )
    .await
    .map_err(ApiError::Internal)?;
    tx.commit().await?;
    load_admin(&state).await
}
