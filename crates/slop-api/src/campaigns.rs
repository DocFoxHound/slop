// SPDX-License-Identifier: AGPL-3.0-or-later
//! Which of the links we hand out bring people in (decided 2026-12-28): a post, a video's
//! description, the rating badge on a maker's GitHub page.
//!
//! - **A link** is a page's address with `?from=tag`. Staff make tags (Admin → Store); one nobody
//!   made isn't counted. `badge` is SLAPorSLOP's own.
//! - **Opening it** adds one to the tag's total for the day (`campaign_visits`). The website sends
//!   that, keeps the tag in memory only while it's open, and takes it out of the address bar.
//!   Nothing is stored on the visitor's device, and nothing about them is kept: this is a count.
//! - **Signing up** from it keeps the tag with the new account (`users.campaign`), carried through
//!   the sign-in on `oauth_flows` and `pending_signups`. Signing in to an account that's already
//!   there records nothing. It ends when the account closes.
//! - **Staff see** totals for each link: opened, accounts made, and how many of those makers have
//!   put an app in the store.

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{delete, get, post},
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use time::OffsetDateTime;

use crate::{
    AppState, admin,
    admin_web::AdminUser,
    catalog::validate_text,
    error::{ApiError, ApiResult},
    shelves::valid_slug,
    staff::Perm,
};

const MAX_CAMPAIGNS: i64 = 200;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/campaigns/{tag}/visit", post(visit))
        .route("/admin/campaigns", get(admin_list).post(create))
        .route("/admin/campaigns/{tag}", delete(remove))
}

/// Someone opened a link with this tag. The answer is the same whether or not the tag exists.
async fn visit(State(state): State<AppState>, Path(tag): Path<String>) -> ApiResult<StatusCode> {
    if !valid_slug(&tag) {
        return Ok(StatusCode::NO_CONTENT);
    }
    sqlx::query(
        "insert into campaign_visits (tag, day, visits)
         select tag, (now() at time zone 'utc')::date, 1 from campaigns where tag = $1
         on conflict (tag, day) do update set visits = campaign_visits.visits + 1",
    )
    .bind(&tag)
    .execute(&state.db)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize, sqlx::FromRow)]
struct Campaign {
    tag: String,
    name: String,
    path: String,
    /// SLAPorSLOP's own: it can't be removed.
    built_in: bool,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    /// Times the link was opened, ever and in the last 30 days.
    visits: i64,
    visits_30d: i64,
    /// Accounts made from it that are still open.
    signups: i64,
    /// Of those, the ones that have put an app in the store.
    makers: i64,
    /// The address to hand out.
    #[sqlx(skip)]
    link: String,
}

#[derive(Serialize)]
struct Campaigns {
    campaigns: Vec<Campaign>,
}

/// `path` on this server with the tag: before the `#`, after any other query.
fn link(site: &str, path: &str, tag: &str) -> String {
    let (page, hash) = path
        .split_once('#')
        .map_or((path, String::new()), |(p, h)| (p, format!("#{h}")));
    let sep = if page.contains('?') { '&' } else { '?' };
    format!("{}{page}{sep}from={tag}{hash}", site.trim_end_matches('/'))
}

async fn load(state: &AppState) -> ApiResult<Json<Campaigns>> {
    let mut campaigns: Vec<Campaign> = sqlx::query_as(
        "select c.tag, c.name, c.path, c.built_in, c.created_at,
                coalesce((select sum(v.visits) from campaign_visits v where v.tag = c.tag), 0)::bigint as visits,
                coalesce((select sum(v.visits) from campaign_visits v where v.tag = c.tag
                            and v.day > (now() at time zone 'utc')::date - 30), 0)::bigint as visits_30d,
                (select count(*) from users u where u.campaign = c.tag) as signups,
                (select count(*) from users u where u.campaign = c.tag and exists (
                    select 1 from apps a where a.maker_id = u.id and a.new_listing_at is not null)) as makers
         from campaigns c order by c.created_at desc, c.tag",
    )
    .fetch_all(&state.db)
    .await?;
    for c in &mut campaigns {
        c.link = link(state.config.public_url.as_str(), &c.path, &c.tag);
    }
    Ok(Json(Campaigns { campaigns }))
}

async fn admin_list(
    State(state): State<AppState>,
    _admin: AdminUser,
) -> ApiResult<Json<Campaigns>> {
    load(&state).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NewCampaign {
    /// In the link: lowercase letters, digits and dashes. It never changes.
    tag: String,
    /// What staff call it.
    name: String,
    /// The page it opens, `/` when left out.
    #[serde(default)]
    path: String,
}

async fn create(
    State(state): State<AppState>,
    admin: AdminUser,
    Json(b): Json<NewCampaign>,
) -> ApiResult<Json<Campaigns>> {
    admin.need(Perm::Review)?;
    let tag = b.tag.trim();
    if !valid_slug(tag) {
        return Err(ApiError::invalid(
            "tag",
            "2 to 40 lowercase letters, digits and single dashes",
        ));
    }
    let name = validate_text("name", &b.name, 80, false)?;
    let path = match b.path.trim() {
        "" => "/",
        path => path,
    };
    if !path.starts_with('/')
        || path.starts_with("//")
        || path.chars().count() > 200
        || path
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || c == '\\')
    {
        return Err(ApiError::invalid(
            "path",
            "a page here, starting with / (for example /app/castle-rock)",
        ));
    }
    let mut tx = state.db.begin().await?;
    sqlx::query("select pg_advisory_xact_lock(hashtextextended('campaigns', 0))")
        .execute(&mut *tx)
        .await?;
    let count: i64 = sqlx::query_scalar("select count(*) from campaigns")
        .fetch_one(&mut *tx)
        .await?;
    if count >= MAX_CAMPAIGNS {
        return Err(ApiError::invalid(
            "tag",
            format!("SLAPorSLOP keeps at most {MAX_CAMPAIGNS} links: remove one first"),
        ));
    }
    let made = sqlx::query(
        "insert into campaigns (tag, name, path, created_by) values ($1, $2, $3, $4)
         on conflict (tag) do nothing",
    )
    .bind(tag)
    .bind(&name)
    .bind(path)
    .bind(admin.user_id)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if made == 0 {
        return Err(ApiError::invalid(
            "tag",
            "there's already a link with that tag",
        ));
    }
    admin::audit(
        &mut tx,
        &admin.actor,
        "campaign.created",
        &format!("campaign {tag}"),
        json!({ "name": name, "path": path }),
    )
    .await
    .map_err(ApiError::Internal)?;
    tx.commit().await?;
    load(&state).await
}

/// Removes a link and its counts. The address still opens the page; it's no longer counted.
async fn remove(
    State(state): State<AppState>,
    admin: AdminUser,
    Path(tag): Path<String>,
) -> ApiResult<Json<Campaigns>> {
    admin.need(Perm::Review)?;
    let mut tx = state.db.begin().await?;
    let gone: Option<String> =
        sqlx::query_scalar("delete from campaigns where tag = $1 and not built_in returning name")
            .bind(&tag)
            .fetch_optional(&mut *tx)
            .await?;
    let name = gone.ok_or(ApiError::NotFound)?;
    admin::audit(
        &mut tx,
        &admin.actor,
        "campaign.removed",
        &format!("campaign {tag}"),
        json!({ "name": name }),
    )
    .await
    .map_err(ApiError::Internal)?;
    tx.commit().await?;
    load(&state).await
}

#[cfg(test)]
mod tests {
    use super::link;

    #[test]
    fn the_tag_goes_where_the_page_reads_it() {
        let site = "https://slop.example/";
        assert_eq!(
            link(site, "/", "reddit"),
            "https://slop.example/?from=reddit"
        );
        assert_eq!(
            link(site, "/browse/games?sort=new", "x"),
            "https://slop.example/browse/games?sort=new&from=x"
        );
        assert_eq!(
            link(site, "/app/a#reviews", "x"),
            "https://slop.example/app/a?from=x#reviews"
        );
    }
}
