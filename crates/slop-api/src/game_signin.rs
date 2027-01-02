// SPDX-License-Identifier: AGPL-3.0-or-later
//! Sign in with SLAPorSLOP, for games (DESIGN §8, SECURITY §8.4.4): a game's own server learns
//! which player it is, so it can make their game account or sign them in without them typing
//! anything. OpenID Connect's authorization code flow, so ready-made sign-in libraries work, with
//! a second way to get a code that needs no browser at all.
//!
//! 1. **The maker turns it on** on the Manage page, and gets an ID and a secret for their game's
//!    server (shown once; a new one can be made any time). Return addresses for the browser are
//!    optional: https, or http to the player's own computer (any port, RFC 8252).
//! 2. **The player says yes once** per game: before its first launch from the SLAPorSLOP app, or
//!    on SLAPorSLOP's sign-in page. "No" is remembered too; either can be changed on the account
//!    page. Nothing is sent to a game the player hasn't said yes to.
//! 3. **A code reaches the game.** Launched from the SLAPorSLOP app, the game gets a one-time code
//!    in `SLOP_SIGNIN_CODE` (pulse.rs `launch`; never for a browser game, whose code would be in
//!    an address). Or the game sends the browser to `/v1/game-signin/authorize`, which comes
//!    straight back with a code when the player is signed in and has said yes, and otherwise
//!    shows the website's page (`/game-signin/{id}`) to sign in and answer.
//! 4. **The game's server swaps the code** at `/v1/game-signin/token`, with its secret, for the
//!    player's ID in this game, name and picture: in the answer, and in a signed ID token.
//!
//! What a game learns: an ID made for this game alone (random, so makers can't match players
//! across games), the name the player shows everyone, and their picture at an address that
//! doesn't name their account. Never their email, account ID, friends, country, age or what they
//! donated (DESIGN §12: apps can't tell who donated). A code works once, for minutes; the swap
//! needs the game's secret; a browser code also needs its PKCE verifier (or the OpenID nonce).

use std::collections::HashMap;

use axum::{
    Json, Router,
    body::Bytes,
    extract::{Path, Query, RawQuery, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    response::{IntoResponse, Redirect, Response},
    routing::{get, post, put},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use time::{Duration, OffsetDateTime};
use url::Url;
use uuid::Uuid;

use crate::{
    AppState,
    agent_oauth::{self, OAuthResult, Return, oauth_error},
    auth::session::{CurrentUser, MaybeUser},
    catalog,
    error::{ApiError, ApiResult},
    policy::ViewerPolicy,
    tokens::{hash_token, new_token, pkce_challenge},
};

/// Game IDs and secrets start with these, so they can be told apart (and secret scanners can find
/// a secret).
pub const CLIENT_PREFIX: &str = "slopgame_";
pub const SECRET_PREFIX: &str = "slopgs_";
/// How long the player has to sign in and answer, from the game sending the browser here.
const REQUEST_LIFETIME: Duration = Duration::minutes(30);
/// How long the game has to swap a code from the browser.
const CODE_LIFETIME: Duration = Duration::minutes(5);
/// How long a launched game has to swap its code: as long as it has to start Slop Pulse (a big
/// game can take minutes to load before it talks to its server).
pub const LAUNCH_CODE_LIFETIME: Duration = Duration::minutes(15);
/// How long an access token reads the player's name and picture.
const ACCESS_LIFETIME: Duration = Duration::hours(1);
/// How long an ID token is valid: it's read at once, when the code is swapped.
const ID_TOKEN_LIFETIME: Duration = Duration::minutes(10);
/// How long a game's live presence ("Playing X", Join game) stays live without a refresh.
pub const PRESENCE_LIFETIME: Duration = Duration::minutes(5);
/// How long a friend-to-friend game invite stays open before expiring.
pub const INVITE_LIFETIME: Duration = Duration::minutes(15);
/// Maximum number of co-players a game can record in one recent-players batch.
const MAX_RECENT_BATCH: usize = 32;
/// How many game invites a player can send per hour (in-game + UI combined).
const INVITES_PER_HOUR: i64 = 30;
/// Return addresses a game may list.
const MAX_RETURNS: usize = 10;
/// The column the private key is sealed for (fields.rs).
const KEY_COLUMN: &str = "game_signin_keys.private_key";

// ---------------------------------------------------------------------------------------------
// Addresses

/// The issuer of ID tokens: its own path, so it's never mistaken for the AI tools' authorization
/// server at the site's root (agent_oauth.rs).
pub fn issuer(state: &AppState) -> String {
    format!("{}/v1/game-signin", agent_oauth::issuer(state))
}

pub fn routes() -> Router<AppState> {
    Router::new()
        // The maker's settings.
        .route(
            "/apps/{slug}/game-signin",
            get(settings).post(turn_on).delete(turn_off),
        )
        .route("/apps/{slug}/game-signin/secret", post(new_secret))
        .route(
            "/apps/{slug}/game-signin/returns",
            axum::routing::put(set_returns),
        )
        // The player's answers.
        .route("/apps/{slug}/signin-choice", get(choice).put(answer))
        .route("/me/game-signins", get(mine))
        // The browser's half.
        .route("/game-signin/authorize", get(authorize))
        .route("/game-signin/requests/{id}", get(request_info))
        .route("/game-signin/requests/{id}/allow", post(allow))
        .route("/game-signin/requests/{id}/deny", post(deny))
}

/// What games' servers and sign-in libraries call: no cookies, so open to any origin.
pub fn client_routes() -> Router<AppState> {
    Router::new()
        .route(
            "/game-signin/.well-known/openid-configuration",
            get(discovery),
        )
        .route("/game-signin/jwks", get(jwks))
        .route("/game-signin/token", post(token))
        .route("/game-signin/userinfo", get(userinfo).post(userinfo))
        .route("/game-signin/friends", get(game_friends))
        .route(
            "/game-signin/presence",
            put(set_presence).delete(clear_presence),
        )
        .route(
            "/game-signin/invites",
            get(list_game_invites).post(send_game_invite),
        )
        .route("/game-signin/recent-players", post(record_recent_players))
        .route("/game-signin/pictures/{player_id}", get(picture))
}

/// CORS for game-facing sign-in & social endpoints (no cookies, Bearer/Basic auth only).
pub fn cors() -> tower_http::cors::CorsLayer {
    tower_http::cors::CorsLayer::new()
        .allow_origin(tower_http::cors::Any)
        .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE])
        .allow_headers([header::CONTENT_TYPE, header::AUTHORIZATION])
}

/// The client endpoints that mutate state (no cookies, so the CSRF check doesn't apply to them).
pub fn is_client_endpoint(method: &Method, path: &str) -> bool {
    matches!(
        (method, path),
        (
            &Method::POST,
            "/v1/game-signin/token"
                | "/v1/game-signin/userinfo"
                | "/v1/game-signin/invites"
                | "/v1/game-signin/recent-players"
        ) | (&Method::PUT | &Method::DELETE, "/v1/game-signin/presence")
    )
}

// ---------------------------------------------------------------------------------------------
// Discovery and keys

async fn discovery(State(state): State<AppState>) -> Json<Value> {
    let base = issuer(&state);
    Json(json!({
        "issuer": base,
        "authorization_endpoint": format!("{base}/authorize"),
        "token_endpoint": format!("{base}/token"),
        "userinfo_endpoint": format!("{base}/userinfo"),
        "friends_endpoint": format!("{base}/friends"),
        "presence_endpoint": format!("{base}/presence"),
        "invites_endpoint": format!("{base}/invites"),
        "recent_players_endpoint": format!("{base}/recent-players"),
        "jwks_uri": format!("{base}/jwks"),
        "scopes_supported": ["openid", "profile"],
        "response_types_supported": ["code"],
        "response_modes_supported": ["query"],
        "grant_types_supported": ["authorization_code"],
        "subject_types_supported": ["pairwise"],
        "id_token_signing_alg_values_supported": ["RS256"],
        "token_endpoint_auth_methods_supported": ["client_secret_basic", "client_secret_post"],
        "code_challenge_methods_supported": ["S256"],
        "claims_supported": ["iss", "sub", "aud", "exp", "iat", "auth_time", "nonce", "name", "picture"],
        "prompt_values_supported": ["none", "login", "consent"],
        "authorization_response_iss_parameter_supported": true,
        "service_documentation": format!("{}/publish/guide#sign-in-with-slaporslop", agent_oauth::issuer(&state)),
    }))
}

/// A signing key: its ID, and the key.
struct Key {
    kid: String,
    key: jsonwebtoken::EncodingKey,
}

/// Every signing key, newest first.
async fn keys(state: &AppState) -> anyhow::Result<Vec<Key>> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "select kid, private_key from game_signin_keys order by created_at desc, kid",
    )
    .fetch_all(&state.db)
    .await?;
    rows.into_iter()
        .map(|(kid, sealed)| {
            let pem = crate::fields::open(state.config.field_key.as_ref(), KEY_COLUMN, &sealed)?;
            let key = jsonwebtoken::EncodingKey::from_rsa_pem(pem.as_bytes())?;
            Ok(Key { kid, key })
        })
        .collect()
}

/// The key ID tokens are signed with now: the newest, made the first time one is needed.
async fn signing_key(state: &AppState) -> anyhow::Result<Key> {
    if let Some(key) = keys(state).await?.into_iter().next() {
        return Ok(key);
    }
    // Made outside the lock (it takes a moment), then kept only if no other instance made one
    // meanwhile.
    let pem = tokio::task::spawn_blocking(new_key_pem).await??;
    let sealed = crate::fields::seal(state.config.field_key.as_ref(), KEY_COLUMN, &pem)?;
    let mut tx = state.db.begin().await?;
    sqlx::query("select pg_advisory_xact_lock(hashtext('game_signin_keys'))")
        .execute(&mut *tx)
        .await?;
    let any: bool = sqlx::query_scalar("select exists (select 1 from game_signin_keys)")
        .fetch_one(&mut *tx)
        .await?;
    if !any {
        sqlx::query("insert into game_signin_keys (kid, private_key) values ($1, $2)")
            .bind(&new_token()[..16])
            .bind(&sealed)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    keys(state)
        .await?
        .into_iter()
        .next()
        .ok_or_else(|| anyhow::anyhow!("no game sign-in key"))
}

/// A new 2048-bit RSA key, as PKCS#8 PEM. RS256, because OpenID Connect requires every provider
/// to offer it, so every sign-in library can check SLAPorSLOP's ID tokens.
fn new_key_pem() -> anyhow::Result<String> {
    use aws_lc_rs::encoding::AsDer;
    let pair = aws_lc_rs::rsa::KeyPair::generate(aws_lc_rs::rsa::KeySize::Rsa2048)
        .map_err(|_| anyhow::anyhow!("couldn't make an RSA key"))?;
    let der = pair
        .as_der()
        .map_err(|_| anyhow::anyhow!("couldn't encode the RSA key"))?;
    let b64 = STANDARD.encode(der.as_ref());
    let mut pem = String::from("-----BEGIN PRIVATE KEY-----\n");
    for line in b64.as_bytes().chunks(64) {
        pem.push_str(std::str::from_utf8(line)?);
        pem.push('\n');
    }
    pem.push_str("-----END PRIVATE KEY-----\n");
    Ok(pem)
}

async fn jwks(State(state): State<AppState>) -> ApiResult<Response> {
    // At least one key is always listed, so a library that reads the keys before its first
    // sign-in finds the one it will need.
    signing_key(&state).await.map_err(ApiError::Internal)?;
    let mut list = Vec::new();
    for Key { kid, key } in keys(&state).await.map_err(ApiError::Internal)? {
        let mut jwk =
            jsonwebtoken::jwk::Jwk::from_encoding_key(&key, jsonwebtoken::Algorithm::RS256)
                .map_err(|e| ApiError::Internal(e.into()))?;
        jwk.common.key_id = Some(kid);
        jwk.common.public_key_use = Some(jsonwebtoken::jwk::PublicKeyUse::Signature);
        list.push(jwk);
    }
    let mut res = Json(jsonwebtoken::jwk::JwkSet { keys: list }).into_response();
    res.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=3600"),
    );
    Ok(res)
}

// ---------------------------------------------------------------------------------------------
// Games and players

/// A game that offers sign-in, by its `client_id`.
struct Client {
    app_id: Uuid,
    slug: String,
    returns: Vec<String>,
}

async fn find_client(state: &AppState, client_id: &str) -> sqlx::Result<Option<Client>> {
    let row: Option<(Uuid, String, Vec<String>)> = sqlx::query_as(
        "select c.app_id, a.slug, c.redirect_uris
         from game_signin_clients c join apps a on a.id = c.app_id
         where c.client_id = $1",
    )
    .bind(client_id)
    .fetch_optional(&state.db)
    .await?;
    Ok(row.map(|(app_id, slug, returns)| Client {
        app_id,
        slug,
        returns,
    }))
}

/// Whether `user` may play `slug` (it's in the store for them, or shared with them), and its ID.
/// A dedicated server signs nobody in: its game does.
async fn playable(
    state: &AppState,
    user: &CurrentUser,
    headers: &HeaderMap,
    slug: &str,
) -> ApiResult<Uuid> {
    let policy = ViewerPolicy::resolve(&state.db, &state.config, Some(user), headers).await?;
    let (app_id, _) = catalog::visible_app(state, slug, Some(user), policy).await?;
    Ok(app_id)
}

/// The player's answer for a game: `Some(true)` yes, `Some(false)` no, `None` not asked yet.
async fn answer_of(
    db: impl sqlx::PgExecutor<'_>,
    app_id: Uuid,
    user_id: Uuid,
) -> sqlx::Result<Option<bool>> {
    sqlx::query_scalar("select allowed from game_players where app_id = $1 and user_id = $2")
        .bind(app_id)
        .bind(user_id)
        .fetch_optional(db)
        .await
}

/// Records the player's answer. A "no" ends what the game had: its unswapped codes and its
/// access tokens.
async fn record_answer(
    db: &sqlx::PgPool,
    app_id: Uuid,
    user_id: Uuid,
    allowed: bool,
) -> sqlx::Result<()> {
    let mut tx = db.begin().await?;
    sqlx::query(
        "insert into game_players (app_id, user_id, player_id, allowed) values ($1, $2, $3, $4)
         on conflict (app_id, user_id) do update
             set allowed = excluded.allowed, answered_at = now()
             where game_players.allowed is distinct from excluded.allowed",
    )
    .bind(app_id)
    .bind(user_id)
    .bind(Uuid::new_v4())
    .bind(allowed)
    .execute(&mut *tx)
    .await?;
    if !allowed {
        forget_player(&mut tx, app_id, user_id).await?;
    }
    tx.commit().await
}

/// Ends what a game holds for a player: unswapped codes and access tokens.
async fn forget_player(
    conn: &mut sqlx::PgConnection,
    app_id: Uuid,
    user_id: Uuid,
) -> sqlx::Result<()> {
    sqlx::query(
        "delete from game_signin_requests where app_id = $1 and user_id = $2 and redeemed_at is null",
    )
    .bind(app_id)
    .bind(user_id)
    .execute(&mut *conn)
    .await?;
    sqlx::query("delete from game_signin_tokens where app_id = $1 and user_id = $2")
        .bind(app_id)
        .bind(user_id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// Whether the game offers sign-in. Dedicated servers never do (DEDICATED-SERVERS.md).
async fn offered(db: &sqlx::PgPool, app_id: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "select exists (select 1 from game_signin_clients c join apps a on a.id = c.app_id
                        where c.app_id = $1 and a.branch_kind is distinct from 'server')",
    )
    .bind(app_id)
    .fetch_one(db)
    .await
}

/// A launch's one-time code (pulse.rs `launch`): only for a game that offers sign-in, to a player
/// who said yes. `None` otherwise.
pub async fn launch_code(
    db: &sqlx::PgPool,
    app_id: Uuid,
    user_id: Uuid,
) -> sqlx::Result<Option<String>> {
    if !offered(db, app_id).await? || answer_of(db, app_id, user_id).await? != Some(true) {
        return Ok(None);
    }
    let code = new_token();
    sqlx::query(
        "insert into game_signin_requests (id, app_id, kind, expires_at, user_id, code_hash)
         values ($1, $2, 'launch', now() + $3, $4, $5)",
    )
    .bind(Uuid::now_v7())
    .bind(app_id)
    .bind(LAUNCH_CODE_LIFETIME)
    .bind(user_id)
    .bind(hash_token(&code))
    .execute(db)
    .await?;
    Ok(Some(code))
}

// ---------------------------------------------------------------------------------------------
// The player's answers

#[derive(Serialize)]
struct Choice {
    /// The game offers Sign in with SLAPorSLOP.
    offered: bool,
    /// `allowed`, `declined`, or absent when not asked yet.
    answer: Option<&'static str>,
}

fn answer_word(a: Option<bool>) -> Option<&'static str> {
    a.map(|yes| if yes { "allowed" } else { "declined" })
}

/// What the Play button asks before a launch: whether to ask the player first.
async fn choice(
    State(state): State<AppState>,
    user: CurrentUser,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> ApiResult<Json<Choice>> {
    let app_id = playable(&state, &user, &headers, &slug).await?;
    Ok(Json(Choice {
        offered: offered(&state.db, app_id).await?,
        answer: answer_word(answer_of(&state.db, app_id, user.id).await?),
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AnswerBody {
    allowed: bool,
}

/// The player answers, before a launch or on the account page. Saying no works even for a game
/// that no longer offers sign-in, or that the player can no longer see.
async fn answer(
    State(state): State<AppState>,
    user: CurrentUser,
    headers: HeaderMap,
    Path(slug): Path<String>,
    Json(body): Json<AnswerBody>,
) -> ApiResult<Json<Choice>> {
    if user.agent.is_some() {
        return Err(ApiError::Forbidden);
    }
    let app_id = if body.allowed {
        let app_id = playable(&state, &user, &headers, &slug).await?;
        if !offered(&state.db, app_id).await? {
            return Err(ApiError::Conflict(
                "this game doesn't sign players in with SLAPorSLOP".into(),
            ));
        }
        app_id
    } else {
        sqlx::query_scalar("select id from apps where slug = $1")
            .bind(&slug)
            .fetch_optional(&state.db)
            .await?
            .ok_or(ApiError::NotFound)?
    };
    record_answer(&state.db, app_id, user.id, body.allowed).await?;
    Ok(Json(Choice {
        offered: offered(&state.db, app_id).await?,
        answer: answer_word(Some(body.allowed)),
    }))
}

#[derive(Serialize, sqlx::FromRow)]
struct MySignin {
    slug: String,
    title: String,
    allowed: bool,
    /// The game still offers sign-in.
    offered: bool,
    #[serde(with = "time::serde::rfc3339")]
    answered_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    last_signin_at: Option<OffsetDateTime>,
}

/// The games the player answered, for the account page.
async fn mine(State(state): State<AppState>, user: CurrentUser) -> ApiResult<Json<Vec<MySignin>>> {
    let rows: Vec<MySignin> = sqlx::query_as(
        "select a.slug, a.title, p.allowed, p.answered_at, p.last_signin_at,
                exists (select 1 from game_signin_clients c where c.app_id = a.id) as offered
         from game_players p join apps a on a.id = p.app_id
         where p.user_id = $1
         order by p.allowed desc, coalesce(p.last_signin_at, p.answered_at) desc",
    )
    .bind(user.id)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(rows))
}

// ---------------------------------------------------------------------------------------------
// The maker's settings

#[derive(Serialize)]
struct Settings {
    on: bool,
    /// The game's ID, for its server and sign-in library.
    client_id: Option<String>,
    /// The last 4 characters of the secret, so the maker can tell which their server has.
    secret_hint: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    secret_made_at: Option<OffsetDateTime>,
    /// Where the browser may come back to.
    return_addresses: Vec<String>,
    /// When the game's server last swapped a code.
    #[serde(with = "time::serde::rfc3339::option")]
    last_used_at: Option<OffsetDateTime>,
    /// Players who said yes.
    players: i64,
    /// For the game's sign-in library: the issuer (its discovery document is under it).
    issuer: String,
    /// Shown once, when it's made.
    #[serde(skip_serializing_if = "Option::is_none")]
    secret: Option<String>,
}

/// The maker's app, by its address; 404 for anyone else's. A dedicated server can't turn it on.
async fn my_app(state: &AppState, user: &CurrentUser, slug: &str) -> ApiResult<Uuid> {
    let row: Option<(Uuid, Uuid, bool)> = sqlx::query_as(
        "select id, maker_id, branch_kind is not distinct from 'server' from apps where slug = $1",
    )
    .bind(slug)
    .fetch_optional(&state.db)
    .await?;
    match row {
        Some((id, maker, false)) if maker == user.id => Ok(id),
        Some((_, maker, true)) if maker == user.id => Err(ApiError::Conflict(
            "a dedicated server doesn't sign players in: its game does".into(),
        )),
        _ => Err(ApiError::NotFound),
    }
}

type ClientRow = (
    String,
    String,
    OffsetDateTime,
    Vec<String>,
    Option<OffsetDateTime>,
);

async fn load_settings(state: &AppState, app_id: Uuid) -> ApiResult<Settings> {
    let row: Option<ClientRow> = sqlx::query_as(
        "select client_id, secret_hint, secret_made_at, redirect_uris, last_used_at
         from game_signin_clients where app_id = $1",
    )
    .bind(app_id)
    .fetch_optional(&state.db)
    .await?;
    let players: i64 = sqlx::query_scalar(
        "select count(*) from game_players p join users u on u.id = p.user_id
         where p.app_id = $1 and p.allowed and u.closed_at is null",
    )
    .bind(app_id)
    .fetch_one(&state.db)
    .await?;
    let issuer = issuer(state);
    Ok(match row {
        Some((client_id, hint, made, returns, used)) => Settings {
            on: true,
            client_id: Some(client_id),
            secret_hint: Some(hint),
            secret_made_at: Some(made),
            return_addresses: returns,
            last_used_at: used,
            players,
            issuer,
            secret: None,
        },
        None => Settings {
            on: false,
            client_id: None,
            secret_hint: None,
            secret_made_at: None,
            return_addresses: Vec::new(),
            last_used_at: None,
            players,
            issuer,
            secret: None,
        },
    })
}

fn new_secret_value() -> (String, String) {
    let secret = format!("{SECRET_PREFIX}{}", new_token());
    let hint: String = secret
        .chars()
        .rev()
        .take(4)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    (secret, hint)
}

async fn settings(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(slug): Path<String>,
) -> ApiResult<Json<Settings>> {
    let app_id = my_app(&state, &user, &slug).await?;
    Ok(Json(load_settings(&state, app_id).await?))
}

/// Turns sign-in on: a new ID and secret (the secret is in this answer only).
async fn turn_on(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(slug): Path<String>,
) -> ApiResult<(StatusCode, Json<Settings>)> {
    if user.agent.is_some() {
        return Err(ApiError::Forbidden);
    }
    let app_id = my_app(&state, &user, &slug).await?;
    let (secret, hint) = new_secret_value();
    let made = sqlx::query(
        "insert into game_signin_clients (app_id, client_id, secret_hash, secret_hint)
         values ($1, $2, $3, $4) on conflict (app_id) do nothing",
    )
    .bind(app_id)
    .bind(format!("{CLIENT_PREFIX}{}", &new_token()[..24]))
    .bind(hash_token(&secret))
    .bind(&hint)
    .execute(&state.db)
    .await?;
    if made.rows_affected() == 0 {
        return Err(ApiError::Conflict(
            "sign-in is already on for this game".into(),
        ));
    }
    tracing::info!(%app_id, by = %user.id, "game sign-in turned on");
    let mut out = load_settings(&state, app_id).await?;
    out.secret = Some(secret);
    Ok((StatusCode::CREATED, Json(out)))
}

/// A new secret: the old one stops working at once.
async fn new_secret(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(slug): Path<String>,
) -> ApiResult<Json<Settings>> {
    if user.agent.is_some() {
        return Err(ApiError::Forbidden);
    }
    let app_id = my_app(&state, &user, &slug).await?;
    let (secret, hint) = new_secret_value();
    let changed = sqlx::query(
        "update game_signin_clients set secret_hash = $2, secret_hint = $3, secret_made_at = now()
         where app_id = $1",
    )
    .bind(app_id)
    .bind(hash_token(&secret))
    .bind(&hint)
    .execute(&state.db)
    .await?;
    if changed.rows_affected() == 0 {
        return Err(ApiError::Conflict("turn sign-in on first".into()));
    }
    tracing::info!(%app_id, by = %user.id, "game sign-in secret replaced");
    let mut out = load_settings(&state, app_id).await?;
    out.secret = Some(secret);
    Ok(Json(out))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReturnsBody {
    return_addresses: Vec<String>,
}

async fn set_returns(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(slug): Path<String>,
    Json(body): Json<ReturnsBody>,
) -> ApiResult<Json<Settings>> {
    if user.agent.is_some() {
        return Err(ApiError::Forbidden);
    }
    let app_id = my_app(&state, &user, &slug).await?;
    let mut returns: Vec<String> = Vec::new();
    for r in body.return_addresses {
        let r = r.trim().to_string();
        if r.is_empty() || returns.contains(&r) {
            continue;
        }
        agent_oauth::check_return(&r).map_err(|e| {
            ApiError::invalid(
                "return_addresses",
                format!("{r}: {}", e.replace("redirect URI", "return address")),
            )
        })?;
        returns.push(r);
    }
    if returns.len() > MAX_RETURNS {
        return Err(ApiError::invalid(
            "return_addresses",
            format!("at most {MAX_RETURNS}"),
        ));
    }
    let changed =
        sqlx::query("update game_signin_clients set redirect_uris = $2 where app_id = $1")
            .bind(app_id)
            .bind(&returns)
            .execute(&state.db)
            .await?;
    if changed.rows_affected() == 0 {
        return Err(ApiError::Conflict("turn sign-in on first".into()));
    }
    Ok(Json(load_settings(&state, app_id).await?))
}

/// Turns it off: the ID and secret stop working, and codes not yet swapped and access tokens end.
/// Players' answers and IDs stay, for if it's turned on again.
async fn turn_off(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(slug): Path<String>,
) -> ApiResult<Json<Settings>> {
    if user.agent.is_some() {
        return Err(ApiError::Forbidden);
    }
    let app_id = my_app(&state, &user, &slug).await?;
    let mut tx = state.db.begin().await?;
    for sql in [
        "delete from game_signin_clients where app_id = $1",
        "delete from game_signin_requests where app_id = $1",
        "delete from game_signin_tokens where app_id = $1",
    ] {
        sqlx::query(sql).bind(app_id).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    tracing::info!(%app_id, by = %user.id, "game sign-in turned off");
    Ok(Json(load_settings(&state, app_id).await?))
}

// ---------------------------------------------------------------------------------------------
// The browser's half

/// The website's page explaining why sign-in can't start (`/game-signin?problem=…`): when the
/// game or its return address is wrong, so nothing may be sent back to it.
fn problem_page(state: &AppState, problem: &str) -> Response {
    Redirect::to(&format!(
        "{}/game-signin?problem={problem}",
        agent_oauth::issuer(state)
    ))
    .into_response()
}

/// Sends the browser back to the game with these answers, and `iss` (RFC 9207).
fn back_to_game(state: &AppState, redirect_uri: &str, pairs: &[(&str, &str)]) -> String {
    let mut url = Url::parse(redirect_uri).expect("checked return address");
    {
        let mut q = url.query_pairs_mut();
        for (k, v) in pairs {
            q.append_pair(k, v);
        }
        q.append_pair("iss", &issuer(state));
    }
    url.into()
}

/// A short value the game passes through (`state`, `nonce`): printable, at most 500 characters.
fn passthrough_ok(v: &str) -> bool {
    v.len() <= 500 && !v.chars().any(char::is_control)
}

async fn authorize(
    State(state): State<AppState>,
    MaybeUser(user): MaybeUser,
    headers: HeaderMap,
    RawQuery(query): RawQuery,
) -> Response {
    let query = query.unwrap_or_default();
    let mut params: HashMap<String, String> = HashMap::new();
    let mut repeated = false;
    for (k, v) in url::form_urlencoded::parse(query.as_bytes()) {
        repeated |= params.insert(k.to_string(), v.to_string()).is_some();
    }
    let get = |k: &str| params.get(k).map(String::as_str).filter(|v| !v.is_empty());

    // Until the game and its return address check out, nothing goes back to it.
    let Some(client_id) = get("client_id") else {
        return problem_page(&state, "client");
    };
    let client = match find_client(&state, client_id).await {
        Ok(Some(c)) => c,
        Ok(None) => return problem_page(&state, "client"),
        Err(err) => return ApiError::from(err).into_response(),
    };
    let redirect_uri = match get("redirect_uri") {
        Some(r) => r.to_string(),
        None if client.returns.len() == 1 => client.returns[0].clone(),
        None => return problem_page(&state, "redirect"),
    };
    if repeated || !agent_oauth::return_matches(&client.returns, &redirect_uri) {
        return problem_page(&state, "redirect");
    }

    let game_state = get("state").map(str::to_string);
    let fail = |code: &str, description: &str| {
        let mut pairs = vec![("error", code), ("error_description", description)];
        if let Some(s) = &game_state {
            pairs.push(("state", s.as_str()));
        }
        Redirect::to(&back_to_game(&state, &redirect_uri, &pairs)).into_response()
    };
    if get("response_type") != Some("code") {
        return fail(
            "unsupported_response_type",
            "only response_type=code is supported",
        );
    }
    if game_state.as_deref().is_some_and(|s| !passthrough_ok(s)) {
        return fail("invalid_request", "state is too long");
    }
    let nonce = get("nonce").map(str::to_string);
    if nonce.as_deref().is_some_and(|n| !passthrough_ok(n)) {
        return fail("invalid_request", "nonce is too long");
    }
    // A code someone slipped into the game's return is refused by PKCE, or by OpenID's nonce
    // (OAuth 2.1 §7.5.1): one of them is required.
    let challenge = match (get("code_challenge"), get("code_challenge_method")) {
        (Some(c), Some("S256"))
            if c.len() == 43
                && c.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') =>
        {
            Some(c.to_string())
        }
        (None, None) if nonce.is_some() => None,
        (None, None) => {
            return fail(
                "invalid_request",
                "a PKCE code_challenge (S256) or an OpenID nonce is required",
            );
        }
        _ => {
            return fail(
                "invalid_request",
                "code_challenge must be S256 (code_challenge_method=S256)",
            );
        }
    };
    let prompt: Vec<&str> = get("prompt").unwrap_or("").split_whitespace().collect();
    let silent = prompt.contains(&"none");
    let ask_anyway = prompt
        .iter()
        .any(|p| matches!(*p, "login" | "consent" | "select_account"));
    if silent && ask_anyway {
        return fail(
            "invalid_request",
            "prompt=none can't be combined with others",
        );
    }

    // Signed in, allowed before and able to play it: straight back with a code.
    let player = match &user {
        Some(u) if u.agent.is_none() && !u.suspended => {
            let playable = playable(&state, u, &headers, &client.slug).await.is_ok();
            let allowed = match answer_of(&state.db, client.app_id, u.id).await {
                Ok(a) => a == Some(true),
                Err(err) => return ApiError::from(err).into_response(),
            };
            (playable && allowed).then_some(u.id)
        }
        _ => None,
    };
    if silent && player.is_none() {
        return if user.is_some() {
            fail(
                "consent_required",
                "the player hasn't said yes to this game",
            )
        } else {
            fail("login_required", "the player isn't signed in to SLAPorSLOP")
        };
    }
    let id = Uuid::now_v7();
    let saved = sqlx::query(
        "insert into game_signin_requests
             (id, app_id, kind, redirect_uri, state, nonce, code_challenge, expires_at)
         values ($1, $2, 'browser', $3, $4, $5, $6, now() + $7)",
    )
    .bind(id)
    .bind(client.app_id)
    .bind(&redirect_uri)
    .bind(&game_state)
    .bind(&nonce)
    .bind(&challenge)
    .bind(REQUEST_LIFETIME)
    .execute(&state.db)
    .await;
    if let Err(err) = saved {
        return ApiError::from(err).into_response();
    }
    if let Some(user_id) = player.filter(|_| !ask_anyway) {
        return match approve(&state, id, user_id).await {
            Ok(Some(url)) => Redirect::to(&url).into_response(),
            Ok(None) => ApiError::NotFound.into_response(),
            Err(err) => err.into_response(),
        };
    }
    Redirect::to(&format!("{}/game-signin/{id}", agent_oauth::issuer(&state))).into_response()
}

/// Approves a waiting request for `user_id`: its code, and where the browser goes with it.
async fn approve(state: &AppState, id: Uuid, user_id: Uuid) -> ApiResult<Option<String>> {
    let code = new_token();
    let row: Option<(String, Option<String>)> = sqlx::query_as(
        "update game_signin_requests
         set user_id = $2, code_hash = $3, expires_at = now() + $4
         where id = $1 and kind = 'browser' and user_id is null and expires_at > now()
         returning redirect_uri, state",
    )
    .bind(id)
    .bind(user_id)
    .bind(hash_token(&code))
    .bind(CODE_LIFETIME)
    .fetch_optional(&state.db)
    .await?;
    Ok(row.map(|(redirect_uri, game_state)| {
        let mut pairs = vec![("code", code.as_str())];
        if let Some(s) = &game_state {
            pairs.push(("state", s.as_str()));
        }
        back_to_game(state, &redirect_uri, &pairs)
    }))
}

#[derive(Serialize)]
struct RequestInfo {
    slug: String,
    title: String,
    maker: String,
    /// Where answering sends the browser: `loopback` (a program on this computer) or `web` (the
    /// website `redirect_host`).
    redirect_kind: &'static str,
    redirect_host: Option<String>,
    /// The player's earlier answer, if any.
    answer: Option<&'static str>,
    #[serde(with = "time::serde::rfc3339")]
    expires_at: OffsetDateTime,
}

/// A request still waiting for an answer, and its game: the game's slug and return address.
async fn waiting(state: &AppState, id: Uuid) -> ApiResult<(Uuid, String, String, OffsetDateTime)> {
    let row: Option<(Uuid, String, String, OffsetDateTime)> = sqlx::query_as(
        "select r.app_id, a.slug, r.redirect_uri, r.expires_at
         from game_signin_requests r join apps a on a.id = r.app_id
         where r.id = $1 and r.kind = 'browser' and r.user_id is null and r.expires_at > now()
           and exists (select 1 from game_signin_clients c where c.app_id = r.app_id)",
    )
    .bind(id)
    .fetch_optional(&state.db)
    .await?;
    row.ok_or(ApiError::NotFound)
}

async fn request_info(
    State(state): State<AppState>,
    user: CurrentUser,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<RequestInfo>> {
    if user.agent.is_some() {
        return Err(ApiError::Forbidden);
    }
    let (app_id, slug, redirect_uri, expires_at) = waiting(&state, id).await?;
    playable(&state, &user, &headers, &slug).await?;
    let (title, maker): (String, String) = sqlx::query_as(
        "select a.title, u.display_name from apps a join users u on u.id = a.maker_id
         where a.id = $1",
    )
    .bind(app_id)
    .fetch_one(&state.db)
    .await?;
    let (redirect_kind, redirect_host) =
        match agent_oauth::check_return(&redirect_uri).map_err(|_| ApiError::NotFound)? {
            Return::Loopback => ("loopback", None),
            Return::Web(h) => ("web", Some(h)),
        };
    Ok(Json(RequestInfo {
        slug,
        title,
        maker,
        redirect_kind,
        redirect_host,
        answer: answer_word(answer_of(&state.db, app_id, user.id).await?),
        expires_at,
    }))
}

#[derive(Serialize)]
struct Onward {
    /// Where the browser goes next: back to the game.
    redirect_url: String,
}

/// The player says yes: remembered for this game, and the browser goes back with a code.
async fn allow(
    State(state): State<AppState>,
    user: CurrentUser,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<Onward>> {
    if user.agent.is_some() {
        return Err(ApiError::Forbidden);
    }
    let (app_id, slug, _, _) = waiting(&state, id).await?;
    playable(&state, &user, &headers, &slug).await?;
    record_answer(&state.db, app_id, user.id, true).await?;
    let redirect_url = approve(&state, id, user.id)
        .await?
        .ok_or(ApiError::NotFound)?;
    Ok(Json(Onward { redirect_url }))
}

/// The player says no: remembered, the request is gone, and the game hears `access_denied`.
async fn deny(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<Onward>> {
    if user.agent.is_some() {
        return Err(ApiError::Forbidden);
    }
    let row: Option<(Uuid, String, Option<String>)> = sqlx::query_as(
        "delete from game_signin_requests
         where id = $1 and kind = 'browser' and user_id is null and expires_at > now()
         returning app_id, redirect_uri, state",
    )
    .bind(id)
    .fetch_optional(&state.db)
    .await?;
    let (app_id, redirect_uri, game_state) = row.ok_or(ApiError::NotFound)?;
    record_answer(&state.db, app_id, user.id, false).await?;
    let mut pairs = vec![
        ("error", "access_denied"),
        ("error_description", "the player said no"),
    ];
    if let Some(s) = &game_state {
        pairs.push(("state", s.as_str()));
    }
    Ok(Json(Onward {
        redirect_url: back_to_game(&state, &redirect_uri, &pairs),
    }))
}

// ---------------------------------------------------------------------------------------------
// The game's server

/// The game's ID and secret: HTTP Basic (RFC 6749 §2.3.1, each form-encoded), or in the form.
fn credentials(headers: &HeaderMap, form: &HashMap<String, String>) -> Option<(String, String)> {
    if let Some(basic) = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Basic "))
    {
        let decoded = String::from_utf8(STANDARD.decode(basic.trim()).ok()?).ok()?;
        let (id, secret) = decoded.split_once(':')?;
        let unescape = |s: &str| {
            url::form_urlencoded::parse(format!("x={s}").as_bytes())
                .next()
                .map(|(_, v)| v.into_owned())
        };
        return Some((unescape(id)?, unescape(secret)?));
    }
    Some((
        form.get("client_id")?.clone(),
        form.get("client_secret")?.clone(),
    ))
}

/// The game a request's credentials name, if the secret is right.
async fn authenticate(
    state: &AppState,
    headers: &HeaderMap,
    form: &HashMap<String, String>,
) -> OAuthResult<(Uuid, String)> {
    let bad = || {
        oauth_error(
            "invalid_client",
            "the game's client_id or client_secret is wrong",
        )
    };
    let (client_id, secret) = credentials(headers, form).ok_or_else(bad)?;
    let row: Option<Uuid> = sqlx::query_scalar(
        "select app_id from game_signin_clients where client_id = $1 and secret_hash = $2",
    )
    .bind(&client_id)
    .bind(hash_token(&secret))
    .fetch_optional(&state.db)
    .await?;
    row.map(|app_id| (app_id, client_id)).ok_or_else(bad)
}

/// What a game learns about a player.
#[derive(Serialize)]
struct Player {
    /// The player's ID in this game alone.
    id: Uuid,
    name: String,
    /// Their picture, at an address that doesn't name their account; absent for the letter.
    picture: Option<String>,
}

/// The player a game may see: only while they say yes, and their account is open and not
/// suspended.
async fn player(
    db: impl sqlx::PgExecutor<'_>,
    state: &AppState,
    app_id: Uuid,
    user_id: Uuid,
) -> sqlx::Result<Option<Player>> {
    let row: Option<(Uuid, String, Option<String>)> = sqlx::query_as(
        "select p.player_id, u.display_name,
                (select a.version from user_avatars a where a.user_id = u.id)
         from game_players p join users u on u.id = p.user_id
         where p.app_id = $1 and p.user_id = $2 and p.allowed
           and u.closed_at is null and u.suspended_at is null",
    )
    .bind(app_id)
    .bind(user_id)
    .fetch_optional(db)
    .await?;
    Ok(row.map(|(id, name, version)| Player {
        id,
        name,
        picture: version.map(|v| format!("{}/pictures/{id}?v={v}", issuer(state))),
    }))
}

#[derive(Serialize)]
struct Tokens {
    access_token: String,
    token_type: &'static str,
    expires_in: i64,
    id_token: String,
    scope: &'static str,
    /// The same as the ID token says, for a server that doesn't read ID tokens: this answer
    /// came straight from SLAPorSLOP to the game's server.
    player: Player,
}

#[derive(Serialize)]
struct IdClaims<'a> {
    iss: String,
    sub: String,
    aud: &'a str,
    exp: i64,
    iat: i64,
    auth_time: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    nonce: Option<String>,
    name: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    picture: Option<&'a str>,
}

async fn token(State(state): State<AppState>, headers: HeaderMap, body: Bytes) -> Response {
    let result = async {
        let form = agent_oauth::form(&body)?;
        let (app_id, client_id) = authenticate(&state, &headers, &form).await?;
        match form.get("grant_type").map(String::as_str) {
            Some("authorization_code") => redeem(&state, app_id, &client_id, &form).await,
            Some(_) => Err(oauth_error(
                "unsupported_grant_type",
                "use authorization_code",
            )),
            None => Err(oauth_error("invalid_request", "grant_type is required")),
        }
    }
    .await;
    let mut res = match result {
        Ok(tokens) => Json(tokens).into_response(),
        Err(e) => e.into_response(),
    };
    res.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res.headers_mut()
        .insert(header::PRAGMA, HeaderValue::from_static("no-cache"));
    res
}

type CodeRow = (
    Uuid,
    Uuid,
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    Uuid,
    Option<OffsetDateTime>,
    bool,
);

/// Swaps a code for the player: works once, for the game it was made for.
async fn redeem(
    state: &AppState,
    app_id: Uuid,
    client_id: &str,
    form: &HashMap<String, String>,
) -> OAuthResult<Tokens> {
    let code = form
        .get("code")
        .ok_or_else(|| oauth_error("invalid_request", "code is required"))?;
    let bad = || oauth_error("invalid_grant", "the code is wrong, used or expired");
    let mut tx = state.db.begin().await?;
    let row: Option<CodeRow> = sqlx::query_as(
        "select id, app_id, kind, redirect_uri, nonce, code_challenge, user_id, redeemed_at,
                expires_at > now()
         from game_signin_requests
         where code_hash = $1 and user_id is not null
         for update",
    )
    .bind(hash_token(code))
    .fetch_optional(&mut *tx)
    .await?;
    let Some((id, code_app, kind, redirect_uri, nonce, challenge, user_id, redeemed_at, live)) =
        row
    else {
        return Err(bad());
    };
    if redeemed_at.is_some() {
        // A code used again was copied: what its first use gave out ends (OAuth 2.1 §4.1.3).
        if code_app == app_id {
            tracing::warn!(%app_id, "game sign-in code reused; ending its access tokens");
            sqlx::query("delete from game_signin_tokens where app_id = $1 and user_id = $2")
                .bind(app_id)
                .bind(user_id)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        return Err(bad());
    }
    // Whatever happens next, this code is spent.
    sqlx::query("update game_signin_requests set redeemed_at = now() where id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    let check = (|| {
        if !live {
            return Err(bad());
        }
        if code_app != app_id {
            return Err(oauth_error(
                "invalid_grant",
                "the code was made for another game",
            ));
        }
        if kind == "browser" {
            let given = form.get("redirect_uri");
            if given.is_some_and(|r| Some(r) != redirect_uri.as_ref())
                || (given.is_none() && challenge.is_none())
            {
                return Err(oauth_error(
                    "invalid_grant",
                    "redirect_uri doesn't match the authorization request",
                ));
            }
            if let Some(challenge) = &challenge {
                let verifier = form.get("code_verifier").ok_or_else(|| {
                    oauth_error("invalid_request", "code_verifier is required (PKCE)")
                })?;
                if !(43..=128).contains(&verifier.len())
                    || !verifier
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"-._~".contains(&b))
                    || &pkce_challenge(verifier) != challenge
                {
                    return Err(oauth_error(
                        "invalid_grant",
                        "the code_verifier doesn't match",
                    ));
                }
            }
        }
        Ok(())
    })();
    if let Err(e) = check {
        tx.commit().await?;
        return Err(e);
    }
    let Some(player) = player(&mut *tx, state, app_id, user_id).await? else {
        tx.commit().await?;
        return Err(oauth_error(
            "invalid_grant",
            "the player no longer lets this game sign them in",
        ));
    };
    let access = new_token();
    sqlx::query(
        "insert into game_signin_tokens (token_hash, app_id, user_id, expires_at)
         values ($1, $2, $3, now() + $4)",
    )
    .bind(hash_token(&access))
    .bind(app_id)
    .bind(user_id)
    .bind(ACCESS_LIFETIME)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "update game_players set last_signin_at = now() where app_id = $1 and user_id = $2",
    )
    .bind(app_id)
    .bind(user_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query("update game_signin_clients set last_used_at = now() where app_id = $1")
        .bind(app_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    let key = signing_key(state).await.map_err(|err| {
        tracing::error!(error = ?err, "game sign-in key");
        agent_oauth::server_error()
    })?;
    let now = OffsetDateTime::now_utc().unix_timestamp();
    let claims = IdClaims {
        iss: issuer(state),
        sub: player.id.to_string(),
        aud: client_id,
        exp: now + ID_TOKEN_LIFETIME.whole_seconds(),
        iat: now,
        auth_time: now,
        nonce,
        name: &player.name,
        picture: player.picture.as_deref(),
    };
    let mut header = jsonwebtoken::Header::new(jsonwebtoken::Algorithm::RS256);
    header.kid = Some(key.kid);
    let id_token = jsonwebtoken::encode(&header, &claims, &key.key).map_err(|err| {
        tracing::error!(error = ?err, "signing a game ID token");
        agent_oauth::server_error()
    })?;
    Ok(Tokens {
        access_token: access,
        token_type: "Bearer",
        expires_in: ACCESS_LIFETIME.whole_seconds(),
        id_token,
        scope: "openid profile",
        player,
    })
}

fn invalid_bearer() -> Response {
    let mut res = (
        StatusCode::UNAUTHORIZED,
        Json(json!({ "error": "invalid_token", "error_description": "the access token is wrong or expired, or the player said no" })),
    )
        .into_response();
    res.headers_mut().insert(
        header::WWW_AUTHENTICATE,
        HeaderValue::from_static("Bearer error=\"invalid_token\""),
    );
    res
}

/// Validates a game access token from `Authorization: Bearer …` and returns `(app_id, user_id)`
/// only while the player still allows this game and their account is open and not suspended.
async fn authenticate_bearer(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<(Uuid, Uuid), Box<Response>> {
    let Some(token) = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(str::trim)
    else {
        return Err(Box::new(invalid_bearer()));
    };
    let row: Result<Option<(Uuid, Uuid)>, _> = sqlx::query_as(
        "select t.app_id, t.user_id from game_signin_tokens t
         join game_signin_clients c on c.app_id = t.app_id
         join game_players p on p.app_id = t.app_id and p.user_id = t.user_id and p.allowed
         join users u on u.id = t.user_id and u.closed_at is null and u.suspended_at is null
         where t.token_hash = $1 and t.expires_at > now()",
    )
    .bind(hash_token(token))
    .fetch_optional(&state.db)
    .await;
    match row {
        Ok(Some(r)) => Ok(r),
        Ok(None) => Err(Box::new(invalid_bearer())),
        Err(err) => Err(Box::new(ApiError::from(err).into_response())),
    }
}

/// Checks an opaque lobby/room join code set by a game (no control characters or whitespace).
pub(crate) fn valid_join_code(raw: &str) -> ApiResult<String> {
    let code = raw.trim();
    if code.is_empty() || code.chars().count() > 200 {
        return Err(ApiError::invalid(
            "join_code",
            "join_code must be 1 to 200 characters",
        ));
    }
    if code.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(ApiError::invalid(
            "join_code",
            "join_code can't contain spaces or control characters",
        ));
    }
    Ok(code.to_string())
}

/// Shared helper to send a friend-to-friend game invite (used by both the in-game API and the
/// SLAPorSLOP Friends UI). Verifies friendship, blocks, and rate limits, and sends a notification.
pub(crate) async fn create_game_invite(
    state: &AppState,
    app_id: Uuid,
    from_user_id: Uuid,
    to_user_id: Uuid,
    join_code: &str,
    message: &str,
) -> ApiResult<(Uuid, OffsetDateTime)> {
    if from_user_id == to_user_id {
        return Err(ApiError::invalid("to_user_id", "you can't invite yourself"));
    }
    let join_code = valid_join_code(join_code)?;
    let message = catalog::validate_text("message", message, 140, true)?;
    if message.contains(['\n', '\r']) {
        return Err(ApiError::invalid("message", "keep it to one line"));
    }
    let mut tx = state.db.begin().await?;
    if !crate::friends::are_friends(&mut tx, from_user_id, to_user_id).await?
        || crate::friends::blocked(&mut tx, from_user_id, to_user_id).await?
    {
        return Err(ApiError::Forbidden);
    }
    let open: bool = sqlx::query_scalar(
        "select exists (select 1 from users where id = $1 and closed_at is null and suspended_at is null)",
    )
    .bind(to_user_id)
    .fetch_one(&mut *tx)
    .await?;
    if !open {
        return Err(ApiError::NotFound);
    }
    let sent_hour: i64 = sqlx::query_scalar(
        "select count(*) from game_invites where from_user_id = $1 and created_at > now() - interval '1 hour'",
    )
    .bind(from_user_id)
    .fetch_one(&mut *tx)
    .await?;
    if sent_hour >= INVITES_PER_HOUR {
        return Err(ApiError::Conflict(
            "that's a lot of game invites for one hour; try again shortly".into(),
        ));
    }
    let (from_name, app_title): (String, String) = sqlx::query_as(
        "select u.display_name, a.title from users u, apps a where u.id = $1 and a.id = $2",
    )
    .bind(from_user_id)
    .bind(app_id)
    .fetch_one(&mut *tx)
    .await?;
    let id = Uuid::now_v7();
    let expires_at: OffsetDateTime = sqlx::query_scalar(
        "insert into game_invites (id, app_id, from_user_id, to_user_id, join_code, message, expires_at)
         values ($1, $2, $3, $4, $5, $6, now() + $7)
         returning expires_at",
    )
    .bind(id)
    .bind(app_id)
    .bind(from_user_id)
    .bind(to_user_id)
    .bind(&join_code)
    .bind(&message)
    .bind(INVITE_LIFETIME)
    .fetch_one(&mut *tx)
    .await?;
    crate::notify::send(
        &mut tx,
        crate::notify::Notice {
            user_id: to_user_id,
            category: "friends",
            title: format!("{from_name} invited you to play {app_title}"),
            body: if message.is_empty() {
                "Open Friends on SLAPorSLOP to join their game.".into()
            } else {
                message
            },
            link: "/friends#invites".into(),
            collapse_key: Some(format!("game-invite:{from_user_id}:{app_id}")),
        },
    )
    .await?;
    tx.commit().await?;
    Ok((id, expires_at))
}

/// The player's name and picture now (OpenID Connect UserInfo), with an access token.
async fn userinfo(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let (app_id, user_id) = match authenticate_bearer(&state, &headers).await {
        Ok(ids) => ids,
        Err(res) => return *res,
    };
    match player(&state.db, &state, app_id, user_id).await {
        Ok(Some(p)) => {
            let mut res = Json(json!({
                "sub": p.id.to_string(),
                "name": p.name,
                "picture": p.picture,
            }))
            .into_response();
            res.headers_mut()
                .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            res
        }
        Ok(None) => invalid_bearer(),
        Err(err) => ApiError::from(err).into_response(),
    }
}

#[derive(Serialize)]
struct GameFriend {
    /// The friend's pairwise player ID in THIS game (matches their `sub`).
    id: Uuid,
    name: String,
    picture: Option<String>,
    playing_this_game: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<String>,
    joinable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    join_code: Option<String>,
}

/// The signed-in player's SLAPorSLOP friends who have also signed into THIS game, with live
/// presence & join code when they're playing this game and open to friends joining.
async fn game_friends(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let (app_id, user_id) = match authenticate_bearer(&state, &headers).await {
        Ok(ids) => ids,
        Err(res) => return *res,
    };
    type Row = (
        Uuid,
        String,
        Option<String>,
        bool,
        Option<String>,
        Option<String>,
        Option<String>,
    );
    let rows: Result<Vec<Row>, _> = sqlx::query_as(
        "select gp.player_id, u.display_name,
                (select a.version from user_avatars a where a.user_id = u.id),
                coalesce(pr.app_id = $1 and pr.expires_at > now(), false) as playing_this,
                case when pr.app_id = $1 and pr.expires_at > now() then pr.status_text end,
                case when pr.app_id = $1 and pr.expires_at > now() then pr.joinable_by end,
                case when pr.app_id = $1 and pr.expires_at > now() then pr.join_code end
         from friends f
         join users u on u.id = case when f.user_a = $2 then f.user_b else f.user_a end
         join game_players gp on gp.app_id = $1 and gp.user_id = u.id and gp.allowed
         left join game_presence pr on pr.user_id = u.id
         where $2 in (f.user_a, f.user_b)
           and u.closed_at is null and u.suspended_at is null
         order by playing_this desc, lower(u.display_name)",
    )
    .bind(app_id)
    .bind(user_id)
    .fetch_all(&state.db)
    .await;
    let rows = match rows {
        Ok(r) => r,
        Err(err) => return ApiError::from(err).into_response(),
    };
    let base = issuer(&state);
    let friends: Vec<GameFriend> = rows
        .into_iter()
        .map(
            |(id, name, ver, playing_this, status_text, joinable_by, code)| {
                let joinable =
                    playing_this && joinable_by.as_deref() == Some("friends") && code.is_some();
                GameFriend {
                    id,
                    name,
                    picture: ver.map(|v| format!("{base}/pictures/{id}?v={v}")),
                    playing_this_game: playing_this,
                    status: playing_this
                        .then_some(status_text)
                        .flatten()
                        .filter(|s| !s.is_empty()),
                    joinable,
                    join_code: joinable.then_some(code).flatten(),
                }
            },
        )
        .collect();
    let mut res = Json(json!({ "friends": friends })).into_response();
    res.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PresenceBody {
    #[serde(default)]
    status: String,
    join_code: Option<String>,
    /// "friends" (default when join_code is given), "invite_only", or "none".
    joinable_by: Option<String>,
}

/// Sets or refreshes the player's live game presence ("Playing X", optional Join game lobby code).
async fn set_presence(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(b): Json<PresenceBody>,
) -> Response {
    let (app_id, user_id) = match authenticate_bearer(&state, &headers).await {
        Ok(ids) => ids,
        Err(res) => return *res,
    };
    let result: ApiResult<OffsetDateTime> = async {
        let status = catalog::validate_text("status", &b.status, 120, true)?;
        if status.contains(['\n', '\r']) {
            return Err(ApiError::invalid("status", "keep it to one line"));
        }
        let join_code = match b.join_code.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(c) => Some(valid_join_code(c)?),
            None => None,
        };
        let joinable_by = match b.joinable_by.as_deref() {
            Some("friends") => "friends",
            Some("invite_only") => "invite_only",
            Some("none") => "none",
            None => {
                if join_code.is_some() {
                    "friends"
                } else {
                    "none"
                }
            }
            Some(_) => {
                return Err(ApiError::invalid(
                    "joinable_by",
                    "use friends, invite_only, or none",
                ));
            }
        };
        let expires_at: OffsetDateTime = sqlx::query_scalar(
            "insert into game_presence (user_id, app_id, status_text, join_code, joinable_by, updated_at, expires_at)
             values ($1, $2, $3, $4, $5, now(), now() + $6)
             on conflict (user_id) do update set
                 app_id = excluded.app_id,
                 status_text = excluded.status_text,
                 join_code = excluded.join_code,
                 joinable_by = excluded.joinable_by,
                 updated_at = now(),
                 expires_at = excluded.expires_at
             returning expires_at",
        )
        .bind(user_id)
        .bind(app_id)
        .bind(&status)
        .bind(&join_code)
        .bind(joinable_by)
        .bind(PRESENCE_LIFETIME)
        .fetch_one(&state.db)
        .await?;
        Ok(expires_at)
    }
    .await;
    match result {
        Ok(expires_at) => {
            let mut res = Json(json!({
                "expires_at": expires_at.format(&time::format_description::well_known::Rfc3339).unwrap_or_default(),
                "refresh_seconds": 120,
            }))
            .into_response();
            res.headers_mut()
                .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            res
        }
        Err(e) => e.into_response(),
    }
}

/// Clears the player's live presence for this game (call on lobby leave or game exit).
async fn clear_presence(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let (app_id, user_id) = match authenticate_bearer(&state, &headers).await {
        Ok(ids) => ids,
        Err(res) => return *res,
    };
    match sqlx::query("delete from game_presence where user_id = $1 and app_id = $2")
        .bind(user_id)
        .bind(app_id)
        .execute(&state.db)
        .await
    {
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => ApiError::from(err).into_response(),
    }
}

#[derive(Serialize)]
struct GameInviteItem {
    id: Uuid,
    from_player_id: Uuid,
    from_name: String,
    from_picture: Option<String>,
    join_code: String,
    message: String,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    expires_at: OffsetDateTime,
}

/// Pending incoming game invites for the signed-in player in THIS game.
async fn list_game_invites(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let (app_id, user_id) = match authenticate_bearer(&state, &headers).await {
        Ok(ids) => ids,
        Err(res) => return *res,
    };
    type Row = (
        Uuid,
        Uuid,
        String,
        Option<String>,
        String,
        String,
        OffsetDateTime,
        OffsetDateTime,
    );
    let rows: Result<Vec<Row>, _> = sqlx::query_as(
        "select i.id, gp.player_id, u.display_name,
                (select a.version from user_avatars a where a.user_id = u.id),
                i.join_code, i.message, i.created_at, i.expires_at
         from game_invites i
         join users u on u.id = i.from_user_id and u.closed_at is null and u.suspended_at is null
         join game_players gp on gp.app_id = i.app_id and gp.user_id = i.from_user_id and gp.allowed
         where i.app_id = $1 and i.to_user_id = $2
           and i.status = 'pending' and i.expires_at > now()
           and not exists (select 1 from user_blocks b
                           where (b.user_id = $2 and b.blocked_id = i.from_user_id)
                              or (b.user_id = i.from_user_id and b.blocked_id = $2))
         order by i.created_at desc
         limit 20",
    )
    .bind(app_id)
    .bind(user_id)
    .fetch_all(&state.db)
    .await;
    let rows = match rows {
        Ok(r) => r,
        Err(err) => return ApiError::from(err).into_response(),
    };
    let base = issuer(&state);
    let invites: Vec<GameInviteItem> = rows
        .into_iter()
        .map(
            |(id, from_player_id, from_name, ver, join_code, message, created_at, expires_at)| {
                GameInviteItem {
                    id,
                    from_player_id,
                    from_name,
                    from_picture: ver.map(|v| format!("{base}/pictures/{from_player_id}?v={v}")),
                    join_code,
                    message,
                    created_at,
                    expires_at,
                }
            },
        )
        .collect();
    let mut res = Json(json!({ "invites": invites })).into_response();
    res.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SendGameInviteBody {
    to_player_id: Uuid,
    join_code: String,
    #[serde(default)]
    message: String,
}

/// Sends a game invite from inside the game to a friend (identified by their pairwise `player_id`).
async fn send_game_invite(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(b): Json<SendGameInviteBody>,
) -> Response {
    let (app_id, user_id) = match authenticate_bearer(&state, &headers).await {
        Ok(ids) => ids,
        Err(res) => return *res,
    };
    let result: ApiResult<(Uuid, OffsetDateTime)> = async {
        let to_user_id: Option<Uuid> = sqlx::query_scalar(
            "select user_id from game_players where app_id = $1 and player_id = $2 and allowed",
        )
        .bind(app_id)
        .bind(b.to_player_id)
        .fetch_optional(&state.db)
        .await?;
        let Some(to_user_id) = to_user_id else {
            return Err(ApiError::NotFound);
        };
        create_game_invite(
            &state,
            app_id,
            user_id,
            to_user_id,
            &b.join_code,
            &b.message,
        )
        .await
    }
    .await;
    match result {
        Ok((id, expires_at)) => (
            StatusCode::CREATED,
            Json(json!({
                "id": id,
                "expires_at": expires_at.format(&time::format_description::well_known::Rfc3339).unwrap_or_default(),
            })),
        )
            .into_response(),
        Err(e) => e.into_response(),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RecentPlayersBody {
    /// Pairwise `player_id`s of people this player just played with in THIS game.
    player_ids: Vec<Uuid>,
}

/// Records recently-played-with encounters using pairwise per-game IDs so players see each other
/// under "Recently played with" on SLAPorSLOP and can send a friend request.
async fn record_recent_players(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(b): Json<RecentPlayersBody>,
) -> Response {
    let (app_id, user_id) = match authenticate_bearer(&state, &headers).await {
        Ok(ids) => ids,
        Err(res) => return *res,
    };
    let result: ApiResult<usize> = async {
        if b.player_ids.len() > MAX_RECENT_BATCH {
            return Err(ApiError::invalid(
                "player_ids",
                format!("at most {MAX_RECENT_BATCH} players per request"),
            ));
        }
        if b.player_ids.is_empty() {
            return Ok(0);
        }
        let mut tx = state.db.begin().await?;
        // Resolve pairwise player IDs for THIS game, excluding self, closed/suspended, and blocked.
        let met_users: Vec<Uuid> = sqlx::query_scalar(
            "select distinct gp.user_id
             from game_players gp
             join users u on u.id = gp.user_id and u.closed_at is null and u.suspended_at is null
             where gp.app_id = $1 and gp.player_id = any($2) and gp.allowed and gp.user_id <> $3
               and not exists (select 1 from user_blocks b
                               where (b.user_id = $3 and b.blocked_id = gp.user_id)
                                  or (b.user_id = gp.user_id and b.blocked_id = $3))",
        )
        .bind(app_id)
        .bind(&b.player_ids)
        .bind(user_id)
        .fetch_all(&mut *tx)
        .await?;
        for other in &met_users {
            for (a, c) in [(user_id, *other), (*other, user_id)] {
                sqlx::query(
                    "insert into recent_players (user_id, met_user_id, app_id, last_played_at)
                     values ($1, $2, $3, now())
                     on conflict (user_id, met_user_id, app_id) do update
                         set last_played_at = now()",
                )
                .bind(a)
                .bind(c)
                .bind(app_id)
                .execute(&mut *tx)
                .await?;
            }
        }
        tx.commit().await?;
        Ok(met_users.len())
    }
    .await;
    match result {
        Ok(recorded) => Json(json!({ "recorded": recorded })).into_response(),
        Err(e) => e.into_response(),
    }
}

#[derive(Deserialize)]
struct PictureQuery {
    v: Option<String>,
}

/// A player's picture at their game's address for them: only while they say yes to the game.
async fn picture(
    State(state): State<AppState>,
    Path(player_id): Path<Uuid>,
    Query(q): Query<PictureQuery>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let user_id: Option<Uuid> =
        sqlx::query_scalar("select user_id from game_players where player_id = $1 and allowed")
            .bind(player_id)
            .fetch_optional(&state.db)
            .await?;
    let user_id = user_id.ok_or(ApiError::NotFound)?;
    crate::avatars::respond(&state, user_id, q.v.as_deref(), &headers).await
}

// ---------------------------------------------------------------------------------------------
// Housekeeping

/// Deletes codes and access tokens past their time. A swapped code is kept until it expires, so
/// using it again can still be noticed.
pub async fn cleanup(db: &sqlx::PgPool) -> sqlx::Result<()> {
    sqlx::query("delete from game_signin_requests where expires_at < now()")
        .execute(db)
        .await?;
    sqlx::query("delete from game_signin_tokens where expires_at < now()")
        .execute(db)
        .await?;
    sqlx::query("delete from game_presence where expires_at < now()")
        .execute(db)
        .await?;
    sqlx::query("delete from game_invites where expires_at < now() - interval '1 day'")
        .execute(db)
        .await?;
    sqlx::query("delete from recent_players where last_played_at < now() - interval '30 days'")
        .execute(db)
        .await?;
    Ok(())
}

/// What closing an account removes (account.rs `close`): the player's answers and IDs, codes and
/// tokens, game social state, and sign-in for the games the account made.
pub async fn close_account(conn: &mut sqlx::PgConnection, user_id: Uuid) -> sqlx::Result<()> {
    for sql in [
        "delete from game_presence where user_id = $1",
        "delete from game_invites where from_user_id = $1 or to_user_id = $1",
        "delete from recent_players where user_id = $1 or met_user_id = $1",
        "delete from game_signin_requests where user_id = $1",
        "delete from game_signin_tokens where user_id = $1",
        "delete from game_players where user_id = $1",
        "delete from game_signin_clients where app_id in (select id from apps where maker_id = $1)",
    ] {
        sqlx::query(sql).bind(user_id).execute(&mut *conn).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_pkcs8_pem_that_signs_and_publishes() {
        let pem = new_key_pem().unwrap();
        assert!(pem.starts_with("-----BEGIN PRIVATE KEY-----\n"));
        let key = jsonwebtoken::EncodingKey::from_rsa_pem(pem.as_bytes()).unwrap();
        let jwk = jsonwebtoken::jwk::Jwk::from_encoding_key(&key, jsonwebtoken::Algorithm::RS256)
            .unwrap();
        let token = jsonwebtoken::encode(
            &jsonwebtoken::Header::new(jsonwebtoken::Algorithm::RS256),
            &json!({ "sub": "x", "exp": 4_000_000_000i64, "aud": "game" }),
            &key,
        )
        .unwrap();
        let decoding = jsonwebtoken::DecodingKey::from_jwk(&jwk).unwrap();
        let mut validation = jsonwebtoken::Validation::new(jsonwebtoken::Algorithm::RS256);
        validation.set_audience(&["game"]);
        let data = jsonwebtoken::decode::<Value>(&token, &decoding, &validation).unwrap();
        assert_eq!(data.claims["sub"], "x");
    }

    #[test]
    fn secrets_and_their_hints() {
        let (secret, hint) = new_secret_value();
        assert!(secret.starts_with(SECRET_PREFIX));
        assert_eq!(hint.chars().count(), 4);
        assert!(secret.ends_with(&hint));
    }

    #[test]
    fn credentials_from_basic_or_the_form() {
        let mut headers = HeaderMap::new();
        let basic = STANDARD.encode("slopgame_a%3Ab:slopgs_x%2By");
        headers.insert(
            header::AUTHORIZATION,
            HeaderValue::from_str(&format!("Basic {basic}")).unwrap(),
        );
        assert_eq!(
            credentials(&headers, &HashMap::new()),
            Some(("slopgame_a:b".into(), "slopgs_x+y".into()))
        );
        let form = HashMap::from([
            ("client_id".to_string(), "slopgame_a".to_string()),
            ("client_secret".to_string(), "s".to_string()),
        ]);
        assert_eq!(
            credentials(&HeaderMap::new(), &form),
            Some(("slopgame_a".into(), "s".into()))
        );
        assert_eq!(credentials(&HeaderMap::new(), &HashMap::new()), None);
    }

    #[test]
    fn only_the_client_posts_skip_the_csrf_check() {
        assert!(is_client_endpoint(&Method::POST, "/v1/game-signin/token"));
        assert!(is_client_endpoint(
            &Method::POST,
            "/v1/game-signin/userinfo"
        ));
        assert!(!is_client_endpoint(
            &Method::POST,
            "/v1/game-signin/requests/x/allow"
        ));
        assert!(!is_client_endpoint(&Method::GET, "/v1/game-signin/token"));
    }

    #[test]
    fn passthrough_values() {
        assert!(passthrough_ok("abc"));
        assert!(!passthrough_ok(&"a".repeat(501)));
        assert!(!passthrough_ok("a\nb"));
    }
}
