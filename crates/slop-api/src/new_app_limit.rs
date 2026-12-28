// SPDX-License-Identifier: AGPL-3.0-or-later
//! One new app in the store per maker every two weeks (decided 2026-12-28), so nobody floods the
//! store with repositories.
//!
//! - **What counts:** a maker putting a draft in the store the first time (manage.rs `list_app`),
//!   and asking for a private app to go public (frozen.rs). Both stamp `apps.new_listing_at`, and
//!   the maker's next new app waits `new_app_limit.days` from the newest stamp. Releases, updates
//!   and store-page changes of apps already there are never limited. Dedicated servers aren't
//!   counted and don't wait: they have no store entry of their own. An app staff put back after
//!   an appeal isn't new.
//! - **A jam's entry** doesn't wait when staff let that jam's entries skip it, one per maker
//!   (jams.rs), until a week after the jam ends; the next new app waits from it.
//! - **The routes check it** (`claim`, with the maker's row locked so two requests at once can't
//!   both pass), not the functions behind them. Staff's own accounts pass.
//! - **The period** is staff's to set (Admin → Store); 0 switches the limit off.
//! - **Going sooner:** the maker asks from Your apps, saying why (`new_app_requests`; the person,
//!   never an AI agent; one open request, and a day between an answer and the next). Staff with
//!   the review permission allow one more now (`users.new_app_clear_at`: earlier new apps stop
//!   counting, and the one they put in starts the wait again), lift the limit for the account
//!   (`users.new_app_limit_off_at`, which staff can put back), or say no with a note. The maker
//!   is told each time, and every decision is in the audit log.

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, post, put},
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::PgPool;
use time::{Duration, OffsetDateTime, UtcOffset, macros::format_description};
use uuid::Uuid;

use crate::{
    AppState,
    admin_web::AdminUser,
    auth::session::CurrentUser,
    error::{ApiError, ApiResult},
    limits,
    notify::{self, Notice},
    staff::Perm,
};

/// The longest reason or answer.
const WORDS: usize = 2000;
/// After staff answer, how long before the maker can ask again.
const ASK_AGAIN_AFTER: Duration = Duration::days(1);

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/me/new-app-limit", get(mine))
        .route("/me/new-app-limit/request", post(ask).delete(withdraw))
        .route("/admin/new-app-limit", get(admin_get).put(admin_set))
        .route("/admin/new-app-limit/requests/{id}", post(answer))
        .route("/admin/users/{id}/new-app-limit", put(set_account))
}

// ---------------------------------------------------------------------------------------------
// The rule

/// What a maker's next new app waits for.
#[derive(sqlx::FromRow)]
pub struct Wait {
    /// The app the wait counts from: their newest new app.
    slug: String,
    title: String,
    since: OffsetDateTime,
    until: OffsetDateTime,
    days: i32,
}

/// "every 14 days", "every day".
fn every(days: i32) -> String {
    if days == 1 {
        "every day".into()
    } else {
        format!("every {days} days")
    }
}

fn day(at: OffsetDateTime) -> String {
    at.to_offset(UtcOffset::UTC)
        .format(format_description!(
            "[day padding:none] [month repr:long] [year]"
        ))
        .unwrap_or_default()
}

fn day_and_time(at: OffsetDateTime) -> String {
    at.to_offset(UtcOffset::UTC)
        .format(format_description!(
            "[day padding:none] [month repr:long] [year], [hour]:[minute] UTC"
        ))
        .unwrap_or_default()
}

impl Wait {
    /// The refusal, for the maker (and an AI agent telling them).
    pub fn says(&self) -> String {
        format!(
            "You can put one new app in the store {}. Your last was {}, on {}: the next can go in from {}. Updates to apps already in the store aren't limited. To go sooner, ask SLAPorSLOP staff from Your apps on the website.",
            every(self.days),
            self.title,
            day(self.since),
            day_and_time(self.until),
        )
    }
}

/// What `maker` putting a new app in the store waits for now, if anything. `app`: the one going
/// in; one that has gone in before (or asked to), and a dedicated server, never wait.
pub async fn wait_for(
    conn: &mut sqlx::PgConnection,
    maker: Uuid,
    app: Option<Uuid>,
) -> sqlx::Result<Option<Wait>> {
    sqlx::query_as(
        "select a.slug, a.title, a.new_listing_at as since,
                a.new_listing_at + l.days * interval '1 day' as until, l.days
         from new_app_limit l
         join users u on u.id = $1
         join apps a on a.maker_id = u.id
         where l.days > 0 and not u.is_admin and u.new_app_limit_off_at is null
           and a.branch_kind is distinct from 'server'
           and a.id is distinct from $2
           and a.new_listing_at > now() - l.days * interval '1 day'
           and a.new_listing_at > coalesce(u.new_app_clear_at, '-infinity')
           and not exists (select 1 from apps x where x.id = $2
                             and (x.new_listing_at is not null or x.branch_kind = 'server'))
           -- One entry per maker in a jam whose entries don't wait (jams.rs).
           and not exists (select 1 from jam_entries e join jams j on j.id = e.jam_id
                           where e.app_id = $2 and e.gone_at is null and j.published and j.skip_wait
                             and now() >= j.starts_at and now() < j.ends_at + interval '7 days'
                             and not exists (select 1 from jam_entries other join apps o on o.id = other.app_id
                                             where other.jam_id = j.id and o.maker_id = u.id and o.id <> e.app_id
                                               and o.new_listing_at >= j.starts_at))
         order by a.new_listing_at desc
         limit 1",
    )
    .bind(maker)
    .bind(app)
    .fetch_optional(conn)
    .await
}

/// Refuses (409 `new_app_wait`) when `maker` has to wait before `app` goes in the store. Holds
/// the maker's row until the transaction ends, so the caller's stamp on the app (`stamp`, or
/// `admin::put_in_store`) is seen by their next request.
pub async fn claim(tx: &mut sqlx::PgConnection, maker: Uuid, app: Uuid) -> ApiResult<()> {
    sqlx::query("select 1 from users where id = $1 for update")
        .bind(maker)
        .execute(&mut *tx)
        .await?;
    match wait_for(tx, maker, Some(app)).await? {
        Some(wait) => Err(ApiError::NewAppWait(wait.says())),
        None => Ok(()),
    }
}

/// The same refusal without holding anything: before slow checks, to say so early.
pub async fn check(db: &PgPool, maker: Uuid, app: Uuid) -> ApiResult<()> {
    let mut conn = db.acquire().await?;
    match wait_for(&mut conn, maker, Some(app)).await? {
        Some(wait) => Err(ApiError::NewAppWait(wait.says())),
        None => Ok(()),
    }
}

// ---------------------------------------------------------------------------------------------
// The maker's side

#[derive(Serialize, sqlx::FromRow)]
struct MyRequest {
    id: Uuid,
    reason: String,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    /// open, or declined (allowed ones end the wait; withdrawn ones aren't shown).
    status: String,
    /// Staff's answer.
    note: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    decided_at: Option<OffsetDateTime>,
}

#[derive(Serialize)]
struct WaitView {
    /// The app the wait counts from.
    slug: String,
    title: String,
    #[serde(with = "time::serde::rfc3339")]
    since: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    until: OffsetDateTime,
}

#[derive(Serialize)]
struct Mine {
    /// Days between one new app and the next. 0: no limit.
    days: i32,
    /// The limit doesn't apply to this account: staff lifted it, or it's staff's own.
    lifted: bool,
    /// Putting it in the store takes their turn: a new app, or the one asked about when it hasn't
    /// gone in before and isn't a dedicated server.
    counts: bool,
    /// What their next new app (or the one asked about) waits for. Null: it can go in now.
    wait: Option<WaitView>,
    /// While waiting: their latest request to go sooner, open or declined.
    request: Option<MyRequest>,
    /// While waiting: when they may ask (again). Null: now, or a request is open.
    #[serde(with = "time::serde::rfc3339::option")]
    can_ask_at: Option<OffsetDateTime>,
}

/// `app`: the one going in (it doesn't wait if it went in before, or is a dedicated server).
/// None: a new one.
async fn load_mine(db: &PgPool, user_id: Uuid, app: Option<Uuid>) -> sqlx::Result<Mine> {
    let mut conn = db.acquire().await?;
    let (days, lifted): (i32, bool) = sqlx::query_as(
        "select l.days, (u.is_admin or u.new_app_limit_off_at is not null)
         from new_app_limit l, users u where u.id = $1",
    )
    .bind(user_id)
    .fetch_one(&mut *conn)
    .await?;
    let counts = match app {
        Some(id) => {
            sqlx::query_scalar(
                "select new_listing_at is null and branch_kind is distinct from 'server' from apps where id = $1",
            )
            .bind(id)
            .fetch_one(&mut *conn)
            .await?
        }
        None => true,
    };
    let wait = wait_for(&mut conn, user_id, app).await?;
    let mut request = None;
    let mut can_ask_at = None;
    if let Some(w) = &wait {
        let latest: Option<MyRequest> = sqlx::query_as(
            "select id, reason, created_at, status, note, decided_at from new_app_requests
             where user_id = $1 and status in ('open', 'declined') and created_at >= $2
             order by created_at desc limit 1",
        )
        .bind(user_id)
        .bind(w.since)
        .fetch_optional(&mut *conn)
        .await?;
        can_ask_at = latest
            .as_ref()
            .and_then(|r| r.decided_at)
            .map(|at| at + ASK_AGAIN_AFTER)
            .filter(|at| *at > OffsetDateTime::now_utc());
        request = latest;
    }
    Ok(Mine {
        days,
        lifted,
        counts,
        wait: wait.map(|w| WaitView {
            slug: w.slug,
            title: w.title,
            since: w.since,
            until: w.until,
        }),
        request,
        can_ask_at,
    })
}

#[derive(Deserialize)]
struct MineQuery {
    /// One of their own apps (its slug): the answer is for putting that one in the store.
    app: Option<String>,
}

async fn mine(
    State(state): State<AppState>,
    user: CurrentUser,
    Query(q): Query<MineQuery>,
) -> ApiResult<Json<Mine>> {
    let app = match q.app {
        Some(slug) => Some(
            sqlx::query_scalar::<_, Uuid>("select id from apps where slug = $1 and maker_id = $2")
                .bind(slug)
                .bind(user.id)
                .fetch_optional(&state.db)
                .await?
                .ok_or(ApiError::NotFound)?,
        ),
        None => None,
    };
    Ok(Json(load_mine(&state.db, user.id, app).await?))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AskBody {
    /// Why they need to go sooner.
    reason: String,
}

/// The maker asks SLAPorSLOP staff to put a new app in the store ahead of the wait.
async fn ask(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(b): Json<AskBody>,
) -> ApiResult<Json<Mine>> {
    if user.agent.is_some() {
        return Err(ApiError::Refused(
            "Asking SLAPorSLOP staff to go sooner is for the maker, signed in on SLAPorSLOP: an AI agent can't. Tell your maker to ask from Your apps on the website.",
        ));
    }
    let reason = b.reason.trim();
    if reason.is_empty() || reason.chars().count() > WORDS {
        return Err(ApiError::invalid(
            "reason",
            format!("Say why you need to go sooner, in up to {WORDS} characters."),
        ));
    }
    limits::check(&state, user.id, limits::Action::NewAppRequest)?;
    let mut tx = state.db.begin().await?;
    sqlx::query("select 1 from users where id = $1 for update")
        .bind(user.id)
        .execute(&mut *tx)
        .await?;
    let Some(wait) = wait_for(&mut tx, user.id, None).await? else {
        return Err(ApiError::Conflict(
            "You can put a new app in the store now: there's nothing to ask for.".into(),
        ));
    };
    let last: Option<(String, Option<OffsetDateTime>)> = sqlx::query_as(
        "select status, decided_at from new_app_requests
         where user_id = $1 and status in ('open', 'declined') order by created_at desc limit 1",
    )
    .bind(user.id)
    .fetch_optional(&mut *tx)
    .await?;
    match last {
        Some((status, _)) if status == "open" => {
            return Err(ApiError::Conflict(
                "Your request is still waiting for an answer.".into(),
            ));
        }
        Some((_, Some(at))) if at + ASK_AGAIN_AFTER > OffsetDateTime::now_utc() => {
            return Err(ApiError::Conflict(
                "You can ask again a day after the last answer.".into(),
            ));
        }
        _ => {}
    }
    sqlx::query("insert into new_app_requests (id, user_id, reason) values ($1, $2, $3)")
        .bind(Uuid::now_v7())
        .bind(user.id)
        .bind(reason)
        .execute(&mut *tx)
        .await?;
    // Tell the staff who can answer.
    let staff: Vec<Uuid> = sqlx::query_scalar(
        "select distinct u.id from users u join staff_roles r on r.user_id = u.id
         where u.is_admin and u.closed_at is null and r.role in ('owner', 'moderator', 'reviewer')",
    )
    .fetch_all(&mut *tx)
    .await?;
    for id in staff {
        notify::send(
            &mut tx,
            Notice {
                user_id: id,
                category: "ops",
                title: "A maker asks to put a new app in the store sooner".into(),
                body: format!(
                    "{}: their next new app waits until {}.",
                    user.display_name,
                    day(wait.until)
                ),
                link: "/admin?tab=queue&box=newapps".into(),
                collapse_key: Some("new-app-requests".into()),
            },
        )
        .await?;
    }
    tx.commit().await?;
    Ok(Json(load_mine(&state.db, user.id, None).await?))
}

/// The maker takes their open request back.
async fn withdraw(State(state): State<AppState>, user: CurrentUser) -> ApiResult<Json<Mine>> {
    sqlx::query(
        "update new_app_requests set status = 'withdrawn', decided_at = now()
         where user_id = $1 and status = 'open'",
    )
    .bind(user.id)
    .execute(&state.db)
    .await?;
    Ok(Json(load_mine(&state.db, user.id, None).await?))
}

/// The account's requests end with it (account.rs).
pub async fn close_account(tx: &mut sqlx::PgConnection, user_id: Uuid) -> sqlx::Result<()> {
    sqlx::query("delete from new_app_requests where user_id = $1")
        .bind(user_id)
        .execute(tx)
        .await?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Staff

#[derive(Serialize, sqlx::FromRow)]
struct Asked {
    id: Uuid,
    user_id: Uuid,
    maker: String,
    reason: String,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    /// Their apps in the store now.
    apps_in_store: i64,
    /// Earlier requests staff allowed, and turned down.
    allowed_before: i64,
    declined_before: i64,
    /// The app their wait counts from, and when it ends. Null: they could put one in now anyway.
    #[sqlx(skip)]
    last_app: Option<LastApp>,
    #[sqlx(skip)]
    #[serde(with = "time::serde::rfc3339::option")]
    until: Option<OffsetDateTime>,
}

#[derive(Serialize)]
struct LastApp {
    slug: String,
    title: String,
    #[serde(with = "time::serde::rfc3339")]
    at: OffsetDateTime,
}

#[derive(Serialize, sqlx::FromRow)]
struct Lifted {
    user_id: Uuid,
    name: String,
    #[serde(with = "time::serde::rfc3339")]
    since: OffsetDateTime,
}

#[derive(Serialize)]
struct AdminView {
    days: i32,
    #[serde(with = "time::serde::rfc3339")]
    updated_at: OffsetDateTime,
    /// Makers waiting for an answer, oldest first.
    requests: Vec<Asked>,
    /// Accounts the limit is lifted for, newest first.
    lifted: Vec<Lifted>,
}

async fn admin_view(db: &PgPool) -> sqlx::Result<AdminView> {
    let mut conn = db.acquire().await?;
    let (days, updated_at): (i32, OffsetDateTime) =
        sqlx::query_as("select days, updated_at from new_app_limit")
            .fetch_one(&mut *conn)
            .await?;
    let mut requests: Vec<Asked> = sqlx::query_as(
        "select r.id, r.user_id, u.display_name as maker, r.reason, r.created_at,
                (select count(*) from apps a where a.maker_id = u.id and a.status = 'listed'
                   and a.branch_kind is distinct from 'server') as apps_in_store,
                (select count(*) from new_app_requests p where p.user_id = u.id and p.status = 'allowed') as allowed_before,
                (select count(*) from new_app_requests p where p.user_id = u.id and p.status = 'declined') as declined_before
         from new_app_requests r join users u on u.id = r.user_id
         where r.status = 'open' and u.closed_at is null
         order by r.created_at",
    )
    .fetch_all(&mut *conn)
    .await?;
    for r in &mut requests {
        if let Some(w) = wait_for(&mut conn, r.user_id, None).await? {
            r.until = Some(w.until);
            r.last_app = Some(LastApp {
                slug: w.slug,
                title: w.title,
                at: w.since,
            });
        }
    }
    let lifted = sqlx::query_as(
        "select id as user_id, display_name as name, new_app_limit_off_at as since from users
         where new_app_limit_off_at is not null and closed_at is null
         order by new_app_limit_off_at desc",
    )
    .fetch_all(&mut *conn)
    .await?;
    Ok(AdminView {
        days,
        updated_at,
        requests,
        lifted,
    })
}

async fn admin_get(State(state): State<AppState>, _admin: AdminUser) -> ApiResult<Json<AdminView>> {
    Ok(Json(admin_view(&state.db).await?))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetBody {
    days: i32,
}

/// Sets the days between a maker's new apps (0: no limit). Waits already running follow it.
async fn admin_set(
    State(state): State<AppState>,
    admin: AdminUser,
    Json(body): Json<SetBody>,
) -> ApiResult<Json<AdminView>> {
    admin.need(Perm::Review)?;
    if !(0..=365).contains(&body.days) {
        return Err(ApiError::invalid("days", "Give 0 (no limit) to 365 days."));
    }
    let mut tx = state.db.begin().await?;
    sqlx::query("update new_app_limit set days = $1, updated_at = now(), updated_by = $2")
        .bind(body.days)
        .bind(admin.user_id)
        .execute(&mut *tx)
        .await?;
    crate::admin::audit(
        &mut tx,
        &admin.actor,
        "new_app_limit.set",
        "new app limit",
        json!({ "days": body.days }),
    )
    .await
    .map_err(ApiError::Internal)?;
    tx.commit().await?;
    Ok(Json(admin_view(&state.db).await?))
}

/// What staff decide for an account.
#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Allow {
    /// One more new app now; the wait starts again from it.
    Once,
    /// No limit for this account.
    Always,
    /// No (a request), or the limit back on (an account).
    No,
}

fn check_note(note: &str, needed: bool) -> ApiResult<()> {
    if (needed && note.is_empty()) || note.chars().count() > WORDS {
        return Err(ApiError::invalid(
            "note",
            format!("Tell the maker why, in up to {WORDS} characters."),
        ));
    }
    Ok(())
}

/// Applies `allow` to the account, answers its open request (`request`, if any), tells the maker
/// and writes the audit entry.
async fn decide(
    tx: &mut sqlx::PgConnection,
    admin: &AdminUser,
    user_id: Uuid,
    request: Option<Uuid>,
    allow: Allow,
    note: &str,
) -> ApiResult<()> {
    // The wait as it stands, for the maker's notice.
    let wait = wait_for(tx, user_id, None).await?;
    let days: i32 = sqlx::query_scalar("select days from new_app_limit")
        .fetch_one(&mut *tx)
        .await?;
    match allow {
        Allow::Once => {
            sqlx::query("update users set new_app_clear_at = now() where id = $1")
                .bind(user_id)
                .execute(&mut *tx)
                .await?;
        }
        Allow::Always => {
            sqlx::query(
                "update users set new_app_limit_off_at = coalesce(new_app_limit_off_at, now()) where id = $1",
            )
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
        }
        // Turning a request down changes nothing on the account; without one, it puts the limit back.
        Allow::No if request.is_none() => {
            sqlx::query("update users set new_app_limit_off_at = null where id = $1")
                .bind(user_id)
                .execute(&mut *tx)
                .await?;
        }
        Allow::No => {}
    }
    if let Some(id) = request {
        sqlx::query(
            "update new_app_requests
             set status = case when $2::text is null then 'declined' else 'allowed' end,
                 allowed = $2, decided_at = now(), decided_by = $3, note = nullif($4, '')
             where id = $1",
        )
        .bind(id)
        .bind(match allow {
            Allow::Once => Some("once"),
            Allow::Always => Some("always"),
            Allow::No => None,
        })
        .bind(&admin.actor)
        .bind(note)
        .execute(&mut *tx)
        .await?;
    }
    let with_note = |text: String| {
        if note.is_empty() {
            text
        } else {
            format!("{note}\n\n{text}")
        }
    };
    let (title, body) = match allow {
        Allow::Once => (
            "You can put a new app in the store now".to_string(),
            with_note(if days > 0 {
                format!(
                    "SLAPorSLOP staff allowed one more ahead of the wait. The one after it waits {days} {} from when this one goes in.",
                    if days == 1 { "day" } else { "days" }
                )
            } else {
                "SLAPorSLOP staff allowed one more ahead of the wait.".to_string()
            }),
        ),
        Allow::Always => (
            "No wait between your new apps".to_string(),
            with_note(
                "SLAPorSLOP staff lifted the limit on new apps for your account: put them in the store when they're ready."
                    .to_string(),
            ),
        ),
        Allow::No if request.is_some() => (
            "Your next new app still waits".to_string(),
            with_note(match &wait {
                Some(w) => format!(
                    "It can go in the store from {}. You can ask again a day from now.",
                    day_and_time(w.until)
                ),
                None => "You can put a new app in the store now.".to_string(),
            }),
        ),
        Allow::No => (
            "The wait between new apps applies to your account again".to_string(),
            with_note(if days > 0 {
                format!("You can put one new app in the store {}.", every(days))
            } else {
                "There's no wait at the moment.".to_string()
            }),
        ),
    };
    notify::send(
        &mut *tx,
        Notice {
            user_id,
            category: "apps",
            title,
            body,
            link: "/publish".into(),
            collapse_key: None,
        },
    )
    .await?;
    crate::admin::audit(
        &mut *tx,
        &admin.actor,
        match (allow, request.is_some()) {
            (Allow::Once, _) => "new_app_limit.allow_once",
            (Allow::Always, _) => "new_app_limit.lift",
            (Allow::No, true) => "new_app_limit.decline",
            (Allow::No, false) => "new_app_limit.restore",
        },
        &user_id.to_string(),
        json!({ "request": request, "note": note }),
    )
    .await
    .map_err(ApiError::Internal)?;
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AnswerBody {
    /// once: one more new app now. always: no limit for the account. no: the wait stands.
    allow: Allow,
    /// For the maker. Needed when it's no.
    #[serde(default)]
    note: String,
}

/// Staff answer a maker's request to go sooner.
async fn answer(
    State(state): State<AppState>,
    admin: AdminUser,
    Path(id): Path<Uuid>,
    Json(b): Json<AnswerBody>,
) -> ApiResult<StatusCode> {
    admin.need(Perm::Review)?;
    let note = b.note.trim();
    check_note(note, b.allow == Allow::No)?;
    let mut tx = state.db.begin().await?;
    let user_id: Uuid = sqlx::query_scalar(
        "select user_id from new_app_requests where id = $1 and status = 'open' for update",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound)?;
    decide(&mut tx, &admin, user_id, Some(id), b.allow, note).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AccountBody {
    /// once: one more new app now. always: no limit for the account. no: the limit applies again.
    allow: Allow,
    /// Optional, for the maker.
    #[serde(default)]
    note: String,
}

/// Staff set an account's limit without a request: allow one more, lift it, or put it back. An
/// open request from the account is answered by allowing; putting the limit back leaves it open.
async fn set_account(
    State(state): State<AppState>,
    admin: AdminUser,
    Path(id): Path<Uuid>,
    Json(b): Json<AccountBody>,
) -> ApiResult<StatusCode> {
    admin.need(Perm::Review)?;
    let note = b.note.trim();
    check_note(note, false)?;
    let mut tx = state.db.begin().await?;
    sqlx::query_scalar::<_, i32>(
        "select 1 from users where id = $1 and closed_at is null for update",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound)?;
    let open: Option<Uuid> =
        match b.allow {
            Allow::No => None,
            _ => sqlx::query_scalar(
                "select id from new_app_requests where user_id = $1 and status = 'open' for update",
            )
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?,
        };
    decide(&mut tx, &admin, id, open, b.allow, note).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::datetime;

    #[test]
    fn the_refusal_names_the_app_the_dates_and_where_to_ask() {
        let wait = Wait {
            slug: "first".into(),
            title: "First Game".into(),
            since: datetime!(2026-12-28 09:30 UTC),
            until: datetime!(2027-01-11 09:30 UTC),
            days: 14,
        };
        assert_eq!(
            wait.says(),
            "You can put one new app in the store every 14 days. Your last was First Game, on 28 December 2026: the next can go in from 11 January 2027, 09:30 UTC. Updates to apps already in the store aren't limited. To go sooner, ask SLAPorSLOP staff from Your apps on the website."
        );
        assert_eq!(every(1), "every day");
    }
}
