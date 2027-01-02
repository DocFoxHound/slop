// SPDX-License-Identifier: AGPL-3.0-or-later
//! Friends, blocks and who may message whom (DESIGN §19).
//!
//! - **Friends:** one side asks (from the other's profile), the other accepts. Either can remove
//!   the friendship.
//! - **Connections** are friends, members of the same player team, and the two sides of a People
//!   job. Only connections can message each other, unless someone allows messages from anyone.
//! - **The UK under-18 view:** only connections, and "anyone" is locked off (PRIV-6).
//! - **Blocking** someone ends the friendship, refuses their messages and friend requests, and
//!   hides them from the blocker's chats.
//! - **Finding someone:** by name, from the Friends page. People in the under-18 view aren't
//!   found, nor blocked, closed or suspended accounts; they can still share their profile link.

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{delete, get, post, put},
};
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{
    AppState,
    auth::session::CurrentUser,
    error::{ApiError, ApiResult},
    notify::{self, Notice},
};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/me/friends", get(list).post(request))
        .route("/me/friends/search", get(search))
        .route("/me/friends/{id}", delete(remove))
        .route("/me/friends/{id}/accept", post(accept))
        .route("/me/friends/{id}/join", post(join_friend_game))
        .route("/me/game-invites", post(send_game_invite))
        .route("/me/game-invites/{id}/accept", post(accept_game_invite))
        .route("/me/game-invites/{id}/decline", post(decline_game_invite))
        .route("/me/recent-players/{id}", delete(dismiss_recent_player))
        .route("/me/blocks", get(blocks))
        .route("/me/blocks/{id}", put(block).delete(unblock))
        .route("/me/chat-settings", get(settings).put(save_settings))
        .route("/users/{id}/connection", get(connection))
}

/// SQL: whether user `$a` is in the UK under-18 view (no age check exists yet, AGE-6).
pub(crate) fn under18(user: &str) -> String {
    format!(
        "coalesce((select cp.under18_view_default from users uu join country_policies cp on cp.country_code = uu.country_code
                   where uu.id = {user}), true)"
    )
}

/// Whether two people are connected: friends, members of the same invite-only player team, or
/// the two sides of a People job that went ahead. An open team anyone can join, or a job request
/// that was never accepted, isn't a connection: otherwise joining a team or sending a request
/// would be a way to message anyone (security review, 2026-10-22).
pub async fn connected(conn: &mut PgConnection, a: Uuid, b: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "select exists (select 1 from friends where user_a = least($1, $2) and user_b = greatest($1, $2))
             or exists (select 1 from team_members x join team_members y on y.team_id = x.team_id
                        join teams t on t.id = x.team_id
                        where x.user_id = $1 and y.user_id = $2 and t.kind = 'player'
                          and t.join_policy = 'invite')
             or exists (select 1 from jobs j where ((j.client_id = $1 and j.creative_id = $2)
                                                 or (j.client_id = $2 and j.creative_id = $1))
                          and j.status in ('awaiting_payment', 'in_progress', 'awaiting_sign_off',
                                           'delivered', 'final_files', 'completed'))",
    )
    .bind(a)
    .bind(b)
    .fetch_one(conn)
    .await
}

/// Whether the two are friends (both accepted).
pub(crate) async fn are_friends(conn: &mut PgConnection, a: Uuid, b: Uuid) -> sqlx::Result<bool> {
    friends(conn, a, b).await
}

/// Whether the two are friends (both accepted).
async fn friends(conn: &mut PgConnection, a: Uuid, b: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "select exists (select 1 from friends where user_a = least($1, $2) and user_b = greatest($1, $2))",
    )
    .bind(a)
    .bind(b)
    .fetch_one(conn)
    .await
}

/// Whether either has blocked the other.
pub async fn blocked(conn: &mut PgConnection, a: Uuid, b: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "select exists (select 1 from user_blocks where (user_id = $1 and blocked_id = $2)
                                                  or (user_id = $2 and blocked_id = $1))",
    )
    .bind(a)
    .bind(b)
    .fetch_one(conn)
    .await
}

/// Whether `from` may start a chat with `to`, or add them to one: not blocked, an open account,
/// and friends; or, when neither is in the under-18 view, connected (`connected`) or `to` takes
/// messages from anyone.
pub async fn may_message(conn: &mut PgConnection, from: Uuid, to: Uuid) -> sqlx::Result<bool> {
    if from == to || blocked(conn, from, to).await? {
        return Ok(false);
    }
    let open: bool = sqlx::query_scalar(
        "select exists (select 1 from users where id = $1 and closed_at is null and suspended_at is null)",
    )
    .bind(to)
    .fetch_one(&mut *conn)
    .await?;
    if !open {
        return Ok(false);
    }
    // Friends can always write to each other.
    if friends(conn, from, to).await? {
        return Ok(true);
    }
    // In the under-18 view, only friends: never someone who merely shares a team or a job.
    let minor: bool = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "select {} or {}",
        under18("$1"),
        under18("$2")
    )))
    .bind(from)
    .bind(to)
    .fetch_one(&mut *conn)
    .await?;
    if minor {
        return Ok(false);
    }
    if connected(conn, from, to).await? {
        return Ok(true);
    }
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "select u.chat_from_anyone and not {} and not {} from users u where u.id = $2",
        under18("$1"),
        under18("$2")
    )))
    .bind(from)
    .bind(to)
    .fetch_one(conn)
    .await
}

/// A user from a profile link (…/u/{id}) or an ID.
pub fn parse_user(value: &str) -> ApiResult<Uuid> {
    let value = value.trim().trim_end_matches('/');
    let id = value.rsplit('/').next().unwrap_or(value);
    id.parse()
        .map_err(|_| ApiError::invalid("user", "paste their profile link"))
}

#[derive(Serialize)]
struct PlayingNow {
    slug: String,
    title: String,
    plays_in_browser: bool,
    status: String,
    can_join: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    join_code: Option<String>,
}

#[derive(Serialize, sqlx::FromRow)]
struct Person {
    id: Uuid,
    name: String,
    #[serde(with = "time::serde::rfc3339")]
    since: OffsetDateTime,
    /// Their profile picture (avatars.rs); null: the letter.
    avatar_url: Option<String>,
    #[sqlx(skip)]
    #[serde(skip_serializing_if = "Option::is_none")]
    playing: Option<PlayingNow>,
}

#[derive(Serialize)]
struct IncomingGameInvite {
    id: Uuid,
    app_slug: String,
    app_title: String,
    plays_in_browser: bool,
    from_id: Uuid,
    from_name: String,
    from_avatar_url: Option<String>,
    join_code: String,
    message: String,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    expires_at: OffsetDateTime,
}

#[derive(Serialize)]
struct RecentPlayer {
    id: Uuid,
    name: String,
    avatar_url: Option<String>,
    app_slug: String,
    app_title: String,
    #[serde(with = "time::serde::rfc3339")]
    last_played_at: OffsetDateTime,
    /// friends, requested (you asked), incoming (they asked), or none.
    friend: String,
}

/// The picture column for people listed as `u`.
fn avatar_column() -> String {
    format!("{} as avatar_url", crate::avatars::path_sql("u.id"))
}

fn with_avatars(state: &AppState, mut people: Vec<Person>) -> Vec<Person> {
    for p in &mut people {
        p.avatar_url = crate::avatars::absolute(&state.config, p.avatar_url.take());
    }
    people
}

#[derive(Serialize)]
struct Friends {
    friends: Vec<Person>,
    /// Asking to be your friend.
    incoming: Vec<Person>,
    /// You asked; waiting for them.
    outgoing: Vec<Person>,
    /// The signed-in player's own active joinable session (for showing "Invite to game").
    #[serde(skip_serializing_if = "Option::is_none")]
    my_playing: Option<PlayingNow>,
    /// Pending incoming game invites from friends.
    game_invites: Vec<IncomingGameInvite>,
    /// People recently played with in the last 30 days.
    recent_players: Vec<RecentPlayer>,
}

async fn load_presence_for(
    db: &PgPool,
    user_ids: &[Uuid],
    include_invite_only: bool,
) -> sqlx::Result<std::collections::HashMap<Uuid, PlayingNow>> {
    if user_ids.is_empty() {
        return Ok(std::collections::HashMap::new());
    }
    type Row = (Uuid, String, String, bool, String, Option<String>, String);
    let rows: Vec<Row> = sqlx::query_as(
        "select pr.user_id, a.slug, a.title, 'browser' = any(a.platforms),
                pr.status_text, pr.join_code, pr.joinable_by
         from game_presence pr
         join apps a on a.id = pr.app_id
         where pr.user_id = any($1) and pr.expires_at > now() and a.status <> 'delisted'",
    )
    .bind(user_ids)
    .fetch_all(db)
    .await?;
    let mut map = std::collections::HashMap::with_capacity(rows.len());
    for (uid, slug, title, plays_in_browser, status, join_code, joinable_by) in rows {
        let can_join = join_code.is_some()
            && (joinable_by == "friends" || (include_invite_only && joinable_by == "invite_only"));
        map.insert(
            uid,
            PlayingNow {
                slug,
                title,
                plays_in_browser,
                status,
                can_join,
                join_code: if can_join { join_code } else { None },
            },
        );
    }
    Ok(map)
}

async fn list(State(state): State<AppState>, user: CurrentUser) -> ApiResult<Json<Friends>> {
    let avatar = avatar_column();
    let mut friends: Vec<Person> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "select u.id, u.display_name as name, f.since, {avatar} from friends f
         join users u on u.id = case when f.user_a = $1 then f.user_b else f.user_a end
         where $1 in (f.user_a, f.user_b) and u.closed_at is null order by lower(u.display_name)",
    )))
    .bind(user.id)
    .fetch_all(&state.db)
    .await?;
    let friend_ids: Vec<Uuid> = friends.iter().map(|f| f.id).collect();
    let mut friend_presence = load_presence_for(&state.db, &friend_ids, false).await?;
    for f in &mut friends {
        f.playing = friend_presence.remove(&f.id);
    }
    let my_playing = load_presence_for(&state.db, &[user.id], true)
        .await?
        .remove(&user.id);

    let incoming = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "select u.id, u.display_name as name, r.created_at as since, {avatar} from friend_requests r
         join users u on u.id = r.from_id where r.to_id = $1 and u.closed_at is null order by r.created_at desc",
    )))
    .bind(user.id)
    .fetch_all(&state.db)
    .await?;
    let outgoing = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "select u.id, u.display_name as name, r.created_at as since, {avatar} from friend_requests r
         join users u on u.id = r.to_id where r.from_id = $1 and u.closed_at is null order by r.created_at desc",
    )))
    .bind(user.id)
    .fetch_all(&state.db)
    .await?;

    type InviteRow = (
        Uuid,
        String,
        String,
        bool,
        Uuid,
        String,
        Option<String>,
        String,
        String,
        OffsetDateTime,
        OffsetDateTime,
    );
    let invite_rows: Vec<InviteRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "select i.id, a.slug, a.title, 'browser' = any(a.platforms),
                u.id, u.display_name, {avatar}, i.join_code, i.message, i.created_at, i.expires_at
         from game_invites i
         join apps a on a.id = i.app_id and a.status <> 'delisted'
         join users u on u.id = i.from_user_id and u.closed_at is null and u.suspended_at is null
         where i.to_user_id = $1 and i.status = 'pending' and i.expires_at > now()
           and not exists (select 1 from user_blocks b
                           where (b.user_id = $1 and b.blocked_id = u.id)
                              or (b.user_id = u.id and b.blocked_id = $1))
         order by i.created_at desc
         limit 20"
    )))
    .bind(user.id)
    .fetch_all(&state.db)
    .await?;
    let game_invites = invite_rows
        .into_iter()
        .map(
            |(
                id,
                app_slug,
                app_title,
                plays_in_browser,
                from_id,
                from_name,
                from_avatar,
                join_code,
                message,
                created_at,
                expires_at,
            )| IncomingGameInvite {
                id,
                app_slug,
                app_title,
                plays_in_browser,
                from_id,
                from_name,
                from_avatar_url: crate::avatars::absolute(&state.config, from_avatar),
                join_code,
                message,
                created_at,
                expires_at,
            },
        )
        .collect();

    type RecentRow = (
        Uuid,
        String,
        Option<String>,
        String,
        String,
        OffsetDateTime,
        String,
    );
    let recent_rows: Vec<RecentRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "select u.id, u.display_name, {avatar}, a.slug, a.title, rp.last_played_at,
                case when exists (select 1 from friends where user_a = least($1, u.id) and user_b = greatest($1, u.id)) then 'friends'
                     when exists (select 1 from friend_requests where from_id = $1 and to_id = u.id) then 'requested'
                     when exists (select 1 from friend_requests where from_id = u.id and to_id = $1) then 'incoming'
                     else 'none' end
         from (
             select distinct on (met_user_id) met_user_id, app_id, last_played_at
             from recent_players
             where user_id = $1 and last_played_at > now() - interval '30 days'
             order by met_user_id, last_played_at desc
         ) rp
         join users u on u.id = rp.met_user_id and u.closed_at is null and u.suspended_at is null
         join apps a on a.id = rp.app_id
         where not exists (select 1 from user_blocks b
                           where (b.user_id = $1 and b.blocked_id = u.id)
                              or (b.user_id = u.id and b.blocked_id = $1))
         order by rp.last_played_at desc
         limit 30"
    )))
    .bind(user.id)
    .fetch_all(&state.db)
    .await?;
    let recent_players = recent_rows
        .into_iter()
        .map(
            |(id, name, av, app_slug, app_title, last_played_at, friend)| RecentPlayer {
                id,
                name,
                avatar_url: crate::avatars::absolute(&state.config, av),
                app_slug,
                app_title,
                last_played_at,
                friend,
            },
        )
        .collect();

    Ok(Json(Friends {
        friends: with_avatars(&state, friends),
        incoming: with_avatars(&state, incoming),
        outgoing: with_avatars(&state, outgoing),
        my_playing,
        game_invites,
        recent_players,
    }))
}

#[derive(Deserialize)]
struct SearchQuery {
    q: String,
}

#[derive(Serialize, sqlx::FromRow)]
struct Found {
    id: Uuid,
    name: String,
    #[serde(with = "time::serde::rfc3339")]
    joined: OffsetDateTime,
    avatar_url: Option<String>,
    /// friends, requested (you asked), incoming (they asked), or none.
    friend: String,
}

/// The most people one search shows.
const SEARCH_RESULTS: i64 = 10;

/// People to add, by name: exact matches first, then names that start with it, then the rest.
async fn search(
    State(state): State<AppState>,
    user: CurrentUser,
    Query(q): Query<SearchQuery>,
) -> ApiResult<Json<Vec<Found>>> {
    let q = q.q.trim();
    if q.chars().count() < 2 {
        return Ok(Json(Vec::new()));
    }
    if q.chars().count() > 60 {
        return Err(ApiError::invalid("q", "that's longer than any name"));
    }
    crate::limits::check(&state, user.id, crate::limits::Action::PlayerSearch)?;
    let pattern = crate::admin_web::contains_pattern(q);
    let mut found: Vec<Found> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "select u.id, u.display_name as name, u.created_at as joined, {avatar},
                case when exists (select 1 from friends where user_a = least($1, u.id) and user_b = greatest($1, u.id)) then 'friends'
                     when exists (select 1 from friend_requests where from_id = $1 and to_id = u.id) then 'requested'
                     when exists (select 1 from friend_requests where from_id = u.id and to_id = $1) then 'incoming'
                     else 'none' end as friend
         from users u
         where u.display_name ilike $2 and u.id <> $1
           and u.closed_at is null and u.suspended_at is null and u.merged_into is null
           and not exists (select 1 from user_blocks where (user_id = $1 and blocked_id = u.id)
                                                     or (user_id = u.id and blocked_id = $1))
           and not {minor}
         order by lower(u.display_name) = lower($3) desc, u.display_name ilike $4 desc,
                  lower(u.display_name), u.created_at
         limit {SEARCH_RESULTS}",
        avatar = avatar_column(),
        minor = under18("u.id"),
    )))
    .bind(user.id)
    .bind(&pattern)
    .bind(q)
    .bind(format!("{}%", &pattern[1..pattern.len() - 1]))
    .fetch_all(&state.db)
    .await?;
    for p in &mut found {
        p.avatar_url = crate::avatars::absolute(&state.config, p.avatar_url.take());
    }
    Ok(Json(found))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RequestBody {
    /// A profile link or user ID.
    user: String,
}

/// Friend requests a day, so they can't be used to spam.
const REQUESTS_PER_DAY: i64 = 30;

#[derive(Serialize)]
struct Requested {
    /// "requested", or "friends" when they had already asked you.
    status: &'static str,
}

async fn request(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(b): Json<RequestBody>,
) -> ApiResult<Json<Requested>> {
    crate::limits::check(&state, user.id, crate::limits::Action::FriendRequest)?;
    let to = parse_user(&b.user)?;
    if to == user.id {
        return Err(ApiError::invalid("user", "that's you"));
    }
    let mut tx = state.db.begin().await?;
    let name: Option<String> =
        sqlx::query_scalar("select display_name from users where id = $1 and closed_at is null")
            .bind(to)
            .fetch_optional(&mut *tx)
            .await?;
    // Blocked either way looks the same as no such person.
    if name.is_none() || blocked(&mut tx, user.id, to).await? {
        return Err(ApiError::NotFound);
    }
    let theirs = sqlx::query("delete from friend_requests where from_id = $1 and to_id = $2")
        .bind(to)
        .bind(user.id)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if theirs > 0 {
        make_friends(&mut tx, user.id, to).await?;
        tell(
            &mut tx,
            to,
            &format!("{} accepted your friend request", user.display_name),
            user.id,
        )
        .await?;
        tx.commit().await?;
        return Ok(Json(Requested { status: "friends" }));
    }
    let already: bool = sqlx::query_scalar(
        "select exists (select 1 from friends where user_a = least($1, $2) and user_b = greatest($1, $2))",
    )
    .bind(user.id)
    .bind(to)
    .fetch_one(&mut *tx)
    .await?;
    if already {
        return Ok(Json(Requested { status: "friends" }));
    }
    let today: i64 = sqlx::query_scalar(
        "select count(*) from friend_requests where from_id = $1 and created_at > now() - interval '1 day'",
    )
    .bind(user.id)
    .fetch_one(&mut *tx)
    .await?;
    if today >= REQUESTS_PER_DAY {
        return Err(ApiError::Conflict(
            "that's a lot of friend requests for one day; try again tomorrow".into(),
        ));
    }
    let new = sqlx::query(
        "insert into friend_requests (from_id, to_id) values ($1, $2) on conflict do nothing",
    )
    .bind(user.id)
    .bind(to)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if new > 0 {
        tell(
            &mut tx,
            to,
            &format!("{} wants to be friends", user.display_name),
            user.id,
        )
        .await?;
    }
    tx.commit().await?;
    Ok(Json(Requested {
        status: "requested",
    }))
}

async fn tell(conn: &mut PgConnection, to: Uuid, title: &str, from: Uuid) -> sqlx::Result<()> {
    notify::send(
        conn,
        Notice {
            user_id: to,
            category: "friends",
            title: title.to_string(),
            body: "Friends can message each other in the SLAPorSLOP app.".into(),
            link: format!("/friends#{from}"),
            collapse_key: Some(format!("friend:{from}")),
        },
    )
    .await
}

async fn make_friends(conn: &mut PgConnection, a: Uuid, b: Uuid) -> sqlx::Result<()> {
    sqlx::query(
        "insert into friends (user_a, user_b) values (least($1, $2), greatest($1, $2)) on conflict do nothing",
    )
    .bind(a)
    .bind(b)
    .execute(conn)
    .await?;
    Ok(())
}

async fn accept(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(from): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let mut tx = state.db.begin().await?;
    let found = sqlx::query("delete from friend_requests where from_id = $1 and to_id = $2")
        .bind(from)
        .bind(user.id)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if found == 0 {
        return Err(ApiError::NotFound);
    }
    make_friends(&mut tx, user.id, from).await?;
    tell(
        &mut tx,
        from,
        &format!("{} accepted your friend request", user.display_name),
        user.id,
    )
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Removes a friend, declines their request, or cancels yours.
async fn remove(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(other): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let mut tx = state.db.begin().await?;
    unfriend(&mut tx, user.id, other).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn unfriend(conn: &mut PgConnection, a: Uuid, b: Uuid) -> sqlx::Result<()> {
    sqlx::query("delete from friends where user_a = least($1, $2) and user_b = greatest($1, $2)")
        .bind(a)
        .bind(b)
        .execute(&mut *conn)
        .await?;
    sqlx::query(
        "delete from friend_requests where (from_id = $1 and to_id = $2) or (from_id = $2 and to_id = $1)",
    )
    .bind(a)
    .bind(b)
    .execute(&mut *conn)
    .await?;
    sqlx::query(
        "delete from game_invites where (from_user_id = $1 and to_user_id = $2) or (from_user_id = $2 and to_user_id = $1)",
    )
    .bind(a)
    .bind(b)
    .execute(conn)
    .await?;
    Ok(())
}

async fn blocks(State(state): State<AppState>, user: CurrentUser) -> ApiResult<Json<Vec<Person>>> {
    let blocked = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "select u.id, u.display_name as name, b.created_at as since, {} from user_blocks b
         join users u on u.id = b.blocked_id where b.user_id = $1 order by b.created_at desc",
        avatar_column()
    )))
    .bind(user.id)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(with_avatars(&state, blocked)))
}

async fn block(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(other): Path<Uuid>,
) -> ApiResult<StatusCode> {
    if other == user.id {
        return Err(ApiError::invalid("user", "that's you"));
    }
    let mut tx = state.db.begin().await?;
    let exists: bool = sqlx::query_scalar("select exists (select 1 from users where id = $1)")
        .bind(other)
        .fetch_one(&mut *tx)
        .await?;
    if !exists {
        return Err(ApiError::NotFound);
    }
    sqlx::query(
        "insert into user_blocks (user_id, blocked_id) values ($1, $2) on conflict do nothing",
    )
    .bind(user.id)
    .bind(other)
    .execute(&mut *tx)
    .await?;
    unfriend(&mut tx, user.id, other).await?;
    sqlx::query(
        "delete from recent_players where (user_id = $1 and met_user_id = $2) or (user_id = $2 and met_user_id = $1)",
    )
    .bind(user.id)
    .bind(other)
    .execute(&mut *tx)
    .await?;
    // Their direct chat disappears from the blocker's list (chat.rs leaves blocked people out).
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn unblock(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(other): Path<Uuid>,
) -> ApiResult<StatusCode> {
    sqlx::query("delete from user_blocks where user_id = $1 and blocked_id = $2")
        .bind(user.id)
        .bind(other)
        .execute(&state.db)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize, Deserialize)]
struct ChatSettings {
    /// Accept messages from people you aren't connected to.
    from_anyone: bool,
    /// The UK under-18 view: "anyone" is locked off.
    #[serde(default)]
    locked: bool,
}

async fn load_settings(db: &PgPool, user: Uuid) -> sqlx::Result<ChatSettings> {
    let (from_anyone, locked): (bool, bool) = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "select chat_from_anyone, {} from users where id = $1",
        under18("$1")
    )))
    .bind(user)
    .fetch_one(db)
    .await?;
    Ok(ChatSettings {
        from_anyone: from_anyone && !locked,
        locked,
    })
}

async fn settings(
    State(state): State<AppState>,
    user: CurrentUser,
) -> ApiResult<Json<ChatSettings>> {
    Ok(Json(load_settings(&state.db, user.id).await?))
}

async fn save_settings(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(b): Json<ChatSettings>,
) -> ApiResult<Json<ChatSettings>> {
    let current = load_settings(&state.db, user.id).await?;
    if b.from_anyone && current.locked {
        return Err(ApiError::Conflict(
            "in the under-18 view only friends, teammates and People job partners can message you"
                .into(),
        ));
    }
    sqlx::query("update users set chat_from_anyone = $2 where id = $1")
        .bind(user.id)
        .bind(b.from_anyone)
        .execute(&state.db)
        .await?;
    Ok(Json(load_settings(&state.db, user.id).await?))
}

#[derive(Serialize)]
struct Connection {
    /// friends, requested (you asked), incoming (they asked), or none.
    friend: &'static str,
    blocked: bool,
    /// Whether you may message them.
    can_message: bool,
}

/// The friend and message buttons on someone's profile.
async fn connection(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(other): Path<Uuid>,
) -> ApiResult<Json<Connection>> {
    let mut conn = state.db.acquire().await?;
    let (friends, requested, incoming, blocked_them): (bool, bool, bool, bool) = sqlx::query_as(
        "select exists (select 1 from friends where user_a = least($1, $2) and user_b = greatest($1, $2)),
                exists (select 1 from friend_requests where from_id = $1 and to_id = $2),
                exists (select 1 from friend_requests where from_id = $2 and to_id = $1),
                exists (select 1 from user_blocks where user_id = $1 and blocked_id = $2)",
    )
    .bind(user.id)
    .bind(other)
    .fetch_one(&mut *conn)
    .await?;
    Ok(Json(Connection {
        friend: if friends {
            "friends"
        } else if requested {
            "requested"
        } else if incoming {
            "incoming"
        } else {
            "none"
        },
        blocked: blocked_them,
        can_message: may_message(&mut conn, user.id, other).await?,
    }))
}

// ---------------------------------------------------------------------------------------------
// Game invites, Join game, and Recently played with

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SendInviteBody {
    to_user_id: Uuid,
    /// Optional: defaults to the game the caller is currently playing (`game_presence`).
    app_slug: Option<String>,
    /// Optional: defaults to the join code from the caller's active `game_presence`.
    join_code: Option<String>,
    #[serde(default)]
    message: String,
}

#[derive(Serialize)]
struct SentInvite {
    id: Uuid,
    #[serde(with = "time::serde::rfc3339")]
    expires_at: OffsetDateTime,
}

/// Sends an "Invite to game" from the SLAPorSLOP UI to a friend.
async fn send_game_invite(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(b): Json<SendInviteBody>,
) -> ApiResult<(StatusCode, Json<SentInvite>)> {
    let (app_id, join_code) = match (b.app_slug.as_deref(), b.join_code.as_deref()) {
        (Some(slug), Some(code)) => {
            let app_id: Option<Uuid> =
                sqlx::query_scalar("select id from apps where slug = $1 and status <> 'delisted'")
                    .bind(slug.trim())
                    .fetch_optional(&state.db)
                    .await?;
            let Some(app_id) = app_id else {
                return Err(ApiError::NotFound);
            };
            (app_id, code.to_string())
        }
        _ => {
            let active: Option<(Uuid, Option<String>)> = sqlx::query_as(
                "select app_id, join_code from game_presence where user_id = $1 and expires_at > now()",
            )
            .bind(user.id)
            .fetch_optional(&state.db)
            .await?;
            let Some((app_id, code)) = active else {
                return Err(ApiError::Conflict(
                    "Start a joinable multiplayer session in a game before inviting friends."
                        .into(),
                ));
            };
            let code = b
                .join_code
                .filter(|s| !s.trim().is_empty())
                .or(code)
                .ok_or_else(|| {
                    ApiError::Conflict("Your current game session doesn't have a join code.".into())
                })?;
            (app_id, code)
        }
    };
    let (id, expires_at) = crate::game_signin::create_game_invite(
        &state,
        app_id,
        user.id,
        b.to_user_id,
        &join_code,
        &b.message,
    )
    .await?;
    Ok((StatusCode::CREATED, Json(SentInvite { id, expires_at })))
}

#[derive(Serialize)]
struct JoinTarget {
    app_slug: String,
    app_title: String,
    plays_in_browser: bool,
    play_address: Option<String>,
    join_code: String,
}

async fn load_join_target(db: &PgPool, app_id: Uuid, join_code: String) -> ApiResult<JoinTarget> {
    let row: Option<(String, String, bool, Option<String>)> =
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "select a.slug, a.title, 'browser' = any(a.platforms), {}
             from apps a where a.id = $1 and a.status <> 'delisted'",
            crate::catalog::PLAY_ADDRESS
        )))
        .bind(app_id)
        .fetch_optional(db)
        .await?;
    let Some((app_slug, app_title, plays_in_browser, play_address)) = row else {
        return Err(ApiError::NotFound);
    };
    Ok(JoinTarget {
        app_slug,
        app_title,
        plays_in_browser,
        play_address,
        join_code,
    })
}

async fn accept_game_invite(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<JoinTarget>> {
    let row: Option<(Uuid, String)> = sqlx::query_as(
        "update game_invites
         set status = 'accepted', answered_at = now()
         where id = $1 and to_user_id = $2 and status = 'pending' and expires_at > now()
         returning app_id, join_code",
    )
    .bind(id)
    .bind(user.id)
    .fetch_optional(&state.db)
    .await?;
    let Some((app_id, join_code)) = row else {
        return Err(ApiError::Conflict(
            "This invite has expired or was already answered.".into(),
        ));
    };
    Ok(Json(load_join_target(&state.db, app_id, join_code).await?))
}

async fn decline_game_invite(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let updated = sqlx::query(
        "update game_invites
         set status = 'declined', answered_at = now()
         where id = $1 and to_user_id = $2 and status = 'pending'",
    )
    .bind(id)
    .bind(user.id)
    .execute(&state.db)
    .await?
    .rows_affected();
    if updated == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Joins a friend's live joinable game session ("Join game").
async fn join_friend_game(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(friend_id): Path<Uuid>,
) -> ApiResult<Json<JoinTarget>> {
    let mut conn = state.db.acquire().await?;
    if !friends(&mut conn, user.id, friend_id).await?
        || blocked(&mut conn, user.id, friend_id).await?
    {
        return Err(ApiError::Forbidden);
    }
    let row: Option<(Uuid, String)> = sqlx::query_as(
        "select app_id, join_code from game_presence
         where user_id = $1 and expires_at > now() and joinable_by = 'friends' and join_code is not null",
    )
    .bind(friend_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((app_id, join_code)) = row else {
        return Err(ApiError::Conflict(
            "Your friend's game isn't joinable right now.".into(),
        ));
    };
    Ok(Json(load_join_target(&state.db, app_id, join_code).await?))
}

/// Removes one person from the caller's "Recently played with" list.
async fn dismiss_recent_player(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(met_user_id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    sqlx::query("delete from recent_players where user_id = $1 and met_user_id = $2")
        .bind(user.id)
        .bind(met_user_id)
        .execute(&state.db)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
