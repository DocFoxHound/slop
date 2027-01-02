// SPDX-License-Identifier: AGPL-3.0-or-later
//! Sign in with SLAPorSLOP for games (game_signin.rs): the maker's settings, the player's answer,
//! a launch's code, the browser's flow, the game's server swapping a code, and what a game may
//! and may not learn.

use crate::*;

const SITE: &str = "http://localhost:8080";
const ISSUER: &str = "http://localhost:8080/v1/game-signin";
const RETURN: &str = "https://game.example/signed-in";

// ---------------------------------------------------------------------------------------------
// Helpers for this area

/// A game in the store with sign-in on. Returns (maker cookie, client_id, secret).
async fn game_with_signin(app: &TestApp, slug: &str) -> (String, String, String) {
    let (maker_id, maker) = app.user("Maker", "US").await;
    listed_with(app, maker_id, slug, "released", "").await;
    let (client_id, secret) = turn_on(app, &maker, slug).await;
    (maker, client_id, secret)
}

async fn turn_on(app: &TestApp, maker: &str, slug: &str) -> (String, String) {
    let res = app
        .send(req(Method::POST, format!("/v1/apps/{slug}/game-signin")).cookie(maker))
        .await;
    let status = res.status();
    let body = body_json(res).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    (
        body["client_id"].as_str().unwrap().to_string(),
        body["secret"].as_str().unwrap().to_string(),
    )
}

async fn set_returns(app: &TestApp, maker: &str, slug: &str, returns: &[&str]) -> Response {
    app.send(
        req(Method::PUT, format!("/v1/apps/{slug}/game-signin/returns"))
            .cookie(maker)
            .json(json!({ "return_addresses": returns })),
    )
    .await
}

async fn say(app: &TestApp, player: &str, slug: &str, allowed: bool) -> Response {
    app.send(
        req(Method::PUT, format!("/v1/apps/{slug}/signin-choice"))
            .cookie(player)
            .json(json!({ "allowed": allowed })),
    )
    .await
}

async fn launch(app: &TestApp, player: &str, slug: &str) -> Value {
    let res = app
        .send(
            req(
                Method::POST,
                format!("/v1/apps/{slug}/launch?platform=windows"),
            )
            .cookie(player),
        )
        .await;
    assert_eq!(res.status(), StatusCode::OK);
    body_json(res).await
}

/// A form POST from the game's server, with HTTP Basic when `basic` is given.
async fn post_form(
    app: &TestApp,
    path: &str,
    basic: Option<(&str, &str)>,
    pairs: &[(&str, &str)],
) -> Response {
    let body = url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(pairs)
        .finish();
    let mut builder = Request::builder()
        .method(Method::POST)
        .uri(path)
        .header(header::HOST, "localhost:8080")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded");
    if let Some((id, secret)) = basic {
        use base64::Engine;
        let b = base64::engine::general_purpose::STANDARD.encode(format!("{id}:{secret}"));
        builder = builder.header(header::AUTHORIZATION, format!("Basic {b}"));
    }
    app.router
        .clone()
        .oneshot(builder.body(Body::from(body)).unwrap())
        .await
        .unwrap()
}

/// Swaps a code as a game's server does; returns (status, body).
async fn swap(
    app: &TestApp,
    client_id: &str,
    secret: &str,
    code: &str,
    extra: &[(&str, &str)],
) -> (StatusCode, Value) {
    let mut pairs = vec![("grant_type", "authorization_code"), ("code", code)];
    pairs.extend_from_slice(extra);
    let res = post_form(
        app,
        "/v1/game-signin/token",
        Some((client_id, secret)),
        &pairs,
    )
    .await;
    let status = res.status();
    (status, body_json(res).await)
}

async fn userinfo(app: &TestApp, access: &str) -> Response {
    app.send(
        req(Method::GET, "/v1/game-signin/userinfo")
            .header("authorization", format!("Bearer {access}")),
    )
    .await
}

/// Checks an ID token against the published keys, as a sign-in library does.
async fn verify_id_token(app: &TestApp, id_token: &str, client_id: &str) -> Value {
    let jwks = body_json(app.send(req(Method::GET, "/v1/game-signin/jwks")).await).await;
    let set: jsonwebtoken::jwk::JwkSet = serde_json::from_value(jwks).unwrap();
    let header = jsonwebtoken::decode_header(id_token).unwrap();
    assert_eq!(header.alg, jsonwebtoken::Algorithm::RS256);
    let jwk = set
        .find(header.kid.as_deref().unwrap())
        .expect("the key is published");
    let key = jsonwebtoken::DecodingKey::from_jwk(jwk).unwrap();
    let mut validation = jsonwebtoken::Validation::new(jsonwebtoken::Algorithm::RS256);
    validation.set_audience(&[client_id]);
    validation.set_issuer(&[ISSUER]);
    jsonwebtoken::decode::<Value>(id_token, &key, &validation)
        .unwrap()
        .claims
}

fn verifier() -> String {
    format!("verifier-{}", slop_api::tokens::new_token())
}

/// The browser's authorization request, with `changes` replacing (or, with an empty value,
/// leaving out) parameters.
fn authorize_url(client_id: &str, verifier: &str, changes: &[(&str, &str)]) -> String {
    let mut params: Vec<(&str, String)> = vec![
        ("response_type", "code".into()),
        ("client_id", client_id.into()),
        ("redirect_uri", RETURN.into()),
        ("code_challenge", pkce_challenge(verifier)),
        ("code_challenge_method", "S256".into()),
        ("state", "game-state-1".into()),
        ("scope", "openid profile".into()),
    ];
    for (k, v) in changes {
        params.retain(|(p, _)| p != k);
        if !v.is_empty() {
            params.push((k, v.to_string()));
        }
    }
    let q = url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(params.iter().map(|(k, v)| (*k, v.as_str())))
        .finish();
    format!("/v1/game-signin/authorize?{q}")
}

/// Where the authorization request sends the browser.
async fn authorize(app: &TestApp, cookie: Option<&str>, url: &str) -> String {
    let mut r = req(Method::GET, url);
    if let Some(c) = cookie {
        r = r.cookie(c);
    }
    let res = app.send(r).await;
    assert_eq!(res.status(), StatusCode::SEE_OTHER, "{url}");
    location(&res)
}

/// The code from where the browser is sent back, checking `state` and `iss` came too.
fn code_of(url: &str) -> String {
    assert!(url.starts_with(RETURN), "{url}");
    assert_eq!(query_param(url, "state"), "game-state-1");
    assert_eq!(query_param(url, "iss"), ISSUER);
    query_param(url, "code")
}

fn waiting_id(url: &str) -> String {
    url.strip_prefix(&format!("{SITE}/game-signin/"))
        .unwrap_or_else(|| panic!("{url}"))
        .to_string()
}

// ---------------------------------------------------------------------------------------------
// The maker's settings

#[sqlx::test(migrator = "slop_api::MIGRATOR")]
async fn makers_turn_it_on_get_a_secret_once_and_can_replace_it(db: PgPool) {
    let app = test_app(db).await;
    let (maker_id, maker) = app.user("Maker", "US").await;
    listed_with(&app, maker_id, "quest", "released", "").await;

    let off = body_json(
        app.send(req(Method::GET, "/v1/apps/quest/game-signin").cookie(&maker))
            .await,
    )
    .await;
    assert_eq!(off["on"], false);
    assert_eq!(off["issuer"], ISSUER);

    let (client_id, secret) = turn_on(&app, &maker, "quest").await;
    assert!(client_id.starts_with("slopgame_"), "{client_id}");
    assert!(secret.starts_with("slopgs_"), "{secret}");
    let on = body_json(
        app.send(req(Method::GET, "/v1/apps/quest/game-signin").cookie(&maker))
            .await,
    )
    .await;
    assert_eq!(on["on"], true);
    assert_eq!(on["client_id"], client_id.as_str());
    assert!(on.get("secret").is_none(), "the secret is shown once: {on}");
    assert_eq!(
        on["secret_hint"].as_str().unwrap(),
        &secret[secret.len() - 4..]
    );
    assert_eq!(
        app.send(req(Method::POST, "/v1/apps/quest/game-signin").cookie(&maker))
            .await
            .status(),
        StatusCode::CONFLICT,
        "already on"
    );

    // Only its maker sees or changes it.
    let (_, other) = app.user("Other", "US").await;
    for r in [
        req(Method::GET, "/v1/apps/quest/game-signin"),
        req(Method::POST, "/v1/apps/quest/game-signin/secret"),
        req(Method::DELETE, "/v1/apps/quest/game-signin"),
    ] {
        assert_eq!(
            app.send(r.cookie(&other)).await.status(),
            StatusCode::NOT_FOUND
        );
    }

    // A new secret: the old one stops working at once.
    let (player_id, player) = app.user("Player", "US").await;
    let _ = player_id;
    assert_eq!(
        say(&app, &player, "quest", true).await.status(),
        StatusCode::OK
    );
    let res = app
        .send(req(Method::POST, "/v1/apps/quest/game-signin/secret").cookie(&maker))
        .await;
    assert_eq!(res.status(), StatusCode::OK);
    let new_secret = body_json(res).await["secret"].as_str().unwrap().to_string();
    assert_ne!(new_secret, secret);
    let code = launch(&app, &player, "quest").await["signin_code"]
        .as_str()
        .unwrap()
        .to_string();
    let (status, body) = swap(&app, &client_id, &secret, &code, &[]).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
    assert_eq!(body["error"], "invalid_client");
    let (status, _) = swap(&app, &client_id, &new_secret, &code, &[]).await;
    assert_eq!(
        status,
        StatusCode::OK,
        "a refused secret doesn't spend the code"
    );

    // A dedicated server signs nobody in: its game does.
    listed_with(&app, maker_id, "quest-server", "released", "parent_app_id = (select id from apps where slug = 'quest'), branch_kind = 'server', platforms = '{windows}'").await;
    assert_eq!(
        app.send(req(Method::POST, "/v1/apps/quest-server/game-signin").cookie(&maker))
            .await
            .status(),
        StatusCode::CONFLICT
    );
}

#[sqlx::test(migrator = "slop_api::MIGRATOR")]
async fn return_addresses_are_https_or_this_computer(db: PgPool) {
    let app = test_app(db).await;
    let (maker, _, _) = game_with_signin(&app, "quest").await;
    let res = set_returns(
        &app,
        &maker,
        "quest",
        &[RETURN, "http://127.0.0.1/cb", RETURN, " "],
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(
        body_json(res).await["return_addresses"],
        json!([RETURN, "http://127.0.0.1/cb"]),
        "blanks and repeats are dropped"
    );
    for bad in [
        "http://game.example/cb",
        "https://game.example/cb#x",
        "game://cb",
        "not an address",
    ] {
        assert_eq!(
            set_returns(&app, &maker, "quest", &[bad]).await.status(),
            StatusCode::UNPROCESSABLE_ENTITY,
            "{bad}"
        );
    }
    let many: Vec<String> = (0..11)
        .map(|i| format!("https://game.example/{i}"))
        .collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    assert_eq!(
        set_returns(&app, &maker, "quest", &many).await.status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );
}

// ---------------------------------------------------------------------------------------------
// Launches from the SLAPorSLOP app

#[sqlx::test(migrator = "slop_api::MIGRATOR")]
async fn a_launch_signs_in_a_player_who_said_yes(db: PgPool) {
    let app = test_app(db).await;
    let (_, client_id, secret) = game_with_signin(&app, "quest").await;
    let (_, player) = app.user("Pat", "US").await;

    // Not asked yet: the Play button asks first, and the launch carries no code.
    let choice = body_json(
        app.send(req(Method::GET, "/v1/apps/quest/signin-choice").cookie(&player))
            .await,
    )
    .await;
    assert_eq!(choice, json!({ "offered": true, "answer": null }));
    assert!(launch(&app, &player, "quest").await["signin_code"].is_null());

    assert_eq!(
        say(&app, &player, "quest", true).await.status(),
        StatusCode::OK
    );
    let code = launch(&app, &player, "quest").await["signin_code"]
        .as_str()
        .unwrap()
        .to_string();
    let (status, body) = swap(&app, &client_id, &secret, &code, &[]).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["token_type"], "Bearer");
    assert_eq!(body["player"]["name"], "Pat");
    assert!(
        body["player"]["picture"].is_null(),
        "no picture: the letter"
    );
    let player_id = body["player"]["id"].as_str().unwrap().to_string();
    let claims = verify_id_token(&app, body["id_token"].as_str().unwrap(), &client_id).await;
    assert_eq!(claims["sub"], player_id.as_str());
    assert_eq!(claims["name"], "Pat");
    assert!(claims.get("nonce").is_none());

    // What a game never learns: the account's ID, email, country.
    let (account,): (Uuid,) = sqlx::query_as("select id from users where display_name = 'Pat'")
        .fetch_one(&app.db)
        .await
        .unwrap();
    let all = format!("{body}{claims}");
    assert!(!all.contains(&account.to_string()), "{all}");
    assert!(!all.contains("US"), "{all}");

    // The access token reads the name now.
    let access = body["access_token"].as_str().unwrap().to_string();
    sqlx::query("update users set display_name = 'Pat the Great' where id = $1")
        .bind(account)
        .execute(&app.db)
        .await
        .unwrap();
    let info = userinfo(&app, &access).await;
    assert_eq!(info.status(), StatusCode::OK);
    assert_eq!(
        body_json(info).await,
        json!({ "sub": player_id, "name": "Pat the Great", "picture": null })
    );

    // A code works once; using it again ends what it gave.
    let (status, again) = swap(&app, &client_id, &secret, &code, &[]).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(again["error"], "invalid_grant");
    assert_eq!(
        userinfo(&app, &access).await.status(),
        StatusCode::UNAUTHORIZED
    );

    // The same player gets the same ID in this game every time.
    let code = launch(&app, &player, "quest").await["signin_code"]
        .as_str()
        .unwrap()
        .to_string();
    let (_, body) = swap(&app, &client_id, &secret, &code, &[]).await;
    assert_eq!(body["player"]["id"], player_id.as_str());

    // Saying no: the next launch has no code, and a code not yet swapped stops working.
    let code = launch(&app, &player, "quest").await["signin_code"]
        .as_str()
        .unwrap()
        .to_string();
    let access = body["access_token"].as_str().unwrap().to_string();
    assert_eq!(
        say(&app, &player, "quest", false).await.status(),
        StatusCode::OK
    );
    assert!(launch(&app, &player, "quest").await["signin_code"].is_null());
    let (status, _) = swap(&app, &client_id, &secret, &code, &[]).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(
        userinfo(&app, &access).await.status(),
        StatusCode::UNAUTHORIZED
    );
    let mine = body_json(
        app.send(req(Method::GET, "/v1/me/game-signins").cookie(&player))
            .await,
    )
    .await;
    assert_eq!(mine[0]["slug"], "quest");
    assert_eq!(mine[0]["allowed"], false);
    assert_eq!(mine[0]["offered"], true);

    // Yes again: the same ID as before.
    assert_eq!(
        say(&app, &player, "quest", true).await.status(),
        StatusCode::OK
    );
    let code = launch(&app, &player, "quest").await["signin_code"]
        .as_str()
        .unwrap()
        .to_string();
    let (_, body) = swap(&app, &client_id, &secret, &code, &[]).await;
    assert_eq!(body["player"]["id"], player_id.as_str());
}

#[sqlx::test(migrator = "slop_api::MIGRATOR")]
async fn each_game_gets_its_own_player_id_and_only_its_own_codes(db: PgPool) {
    let app = test_app(db).await;
    let (_, quest_id, quest_secret) = game_with_signin(&app, "quest").await;
    let (_, saga_id, saga_secret) = game_with_signin(&app, "saga").await;
    let (_, player) = app.user("Pat", "US").await;
    for slug in ["quest", "saga"] {
        assert_eq!(
            say(&app, &player, slug, true).await.status(),
            StatusCode::OK
        );
    }
    let quest_code = launch(&app, &player, "quest").await["signin_code"]
        .as_str()
        .unwrap()
        .to_string();
    let saga_code = launch(&app, &player, "saga").await["signin_code"]
        .as_str()
        .unwrap()
        .to_string();

    // One game can't swap another's code, even with its own secret.
    let (status, body) = swap(&app, &saga_id, &saga_secret, &quest_code, &[]).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["error"], "invalid_grant");

    let (_, saga) = swap(&app, &saga_id, &saga_secret, &saga_code, &[]).await;
    let quest_code = launch(&app, &player, "quest").await["signin_code"]
        .as_str()
        .unwrap()
        .to_string();
    let (_, quest) = swap(&app, &quest_id, &quest_secret, &quest_code, &[]).await;
    assert_ne!(
        quest["player"]["id"], saga["player"]["id"],
        "makers can't match players across games"
    );
    assert_eq!(quest["player"]["name"], saga["player"]["name"]);

    // Secrets in the form work too; a wrong one doesn't.
    let code = launch(&app, &player, "quest").await["signin_code"]
        .as_str()
        .unwrap()
        .to_string();
    let res = post_form(
        &app,
        "/v1/game-signin/token",
        None,
        &[
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("client_id", &quest_id),
            ("client_secret", &saga_secret),
        ],
    )
    .await;
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
    let res = post_form(
        &app,
        "/v1/game-signin/token",
        None,
        &[
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("client_id", &quest_id),
            ("client_secret", &quest_secret),
        ],
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(res.headers()[header::CACHE_CONTROL], "no-store");
    let (status, body) = swap(&app, &quest_id, &quest_secret, "nope", &[]).await;
    assert_eq!(
        (status, body["error"].as_str()),
        (StatusCode::BAD_REQUEST, Some("invalid_grant"))
    );
    let res = post_form(
        &app,
        "/v1/game-signin/token",
        Some((&quest_id, &quest_secret)),
        &[("grant_type", "refresh_token")],
    )
    .await;
    assert_eq!(body_json(res).await["error"], "unsupported_grant_type");
}

#[sqlx::test(migrator = "slop_api::MIGRATOR")]
async fn browser_games_and_games_without_it_get_no_launch_code(db: PgPool) {
    let app = test_app(db).await;
    let (maker_id, maker) = app.user("Maker", "US").await;
    listed_with(&app, maker_id, "plain", "released", "").await;
    listed_with(
        &app,
        maker_id,
        "webgame",
        "released",
        "platforms = '{browser}'",
    )
    .await;
    let (_, player) = app.user("Pat", "US").await;

    let choice = body_json(
        app.send(req(Method::GET, "/v1/apps/plain/signin-choice").cookie(&player))
            .await,
    )
    .await;
    assert_eq!(choice["offered"], false);
    assert_eq!(
        say(&app, &player, "plain", true).await.status(),
        StatusCode::CONFLICT
    );
    assert!(launch(&app, &player, "plain").await["signin_code"].is_null());

    // A browser game's code would be in an address: it uses the browser's flow instead.
    turn_on(&app, &maker, "webgame").await;
    assert_eq!(
        say(&app, &player, "webgame", true).await.status(),
        StatusCode::OK
    );
    let res = app
        .send(req(Method::POST, "/v1/apps/webgame/launch").cookie(&player))
        .await;
    let body = body_json(res).await;
    assert!(body["signin_code"].is_null(), "{body}");
}

#[sqlx::test(migrator = "slop_api::MIGRATOR")]
async fn only_players_who_can_see_the_game_can_say_yes(db: PgPool) {
    let app = test_app(db).await;
    let (maker_id, maker) = app.user("Maker", "US").await;
    listed_with(&app, maker_id, "grown-ups", "released", "min_age = 18").await;
    turn_on(&app, &maker, "grown-ups").await;
    // A UK account without an age check is in the under-18 view.
    let (_, young) = app.user("Young", "GB").await;
    assert_eq!(
        say(&app, &young, "grown-ups", true).await.status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        app.send(req(Method::GET, "/v1/apps/grown-ups/signin-choice").cookie(&young))
            .await
            .status(),
        StatusCode::NOT_FOUND
    );
    // Saying no always works.
    assert_eq!(
        say(&app, &young, "grown-ups", false).await.status(),
        StatusCode::OK
    );
    assert_eq!(
        app.send(req(Method::GET, "/v1/apps/grown-ups/signin-choice"))
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
}

// ---------------------------------------------------------------------------------------------
// The browser's flow

#[sqlx::test(migrator = "slop_api::MIGRATOR")]
async fn the_browser_asks_once_then_comes_straight_back(db: PgPool) {
    let app = test_app(db).await;
    let (maker, client_id, secret) = game_with_signin(&app, "quest").await;
    assert_eq!(
        set_returns(&app, &maker, "quest", &[RETURN]).await.status(),
        StatusCode::OK
    );
    let (_, player) = app.user("Pat", "US").await;

    // Signed out: to the website's page, which signs in first.
    let v = verifier();
    let to = authorize(&app, None, &authorize_url(&client_id, &v, &[])).await;
    let id = waiting_id(&to);
    assert_eq!(
        app.send(req(Method::GET, format!("/v1/game-signin/requests/{id}")))
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
    let info = body_json(
        app.send(req(Method::GET, format!("/v1/game-signin/requests/{id}")).cookie(&player))
            .await,
    )
    .await;
    assert_eq!(info["title"], "quest");
    assert_eq!(info["maker"], "Maker");
    assert_eq!(info["redirect_kind"], "web");
    assert_eq!(info["redirect_host"], "game.example");
    assert!(info["answer"].is_null());

    let res = app
        .send(req(Method::POST, format!("/v1/game-signin/requests/{id}/allow")).cookie(&player))
        .await;
    assert_eq!(res.status(), StatusCode::OK);
    let code = code_of(body_json(res).await["redirect_url"].as_str().unwrap());
    // The verifier is needed, and must match.
    let (status, body) = swap(
        &app,
        &client_id,
        &secret,
        &code,
        &[("redirect_uri", RETURN), ("code_verifier", &verifier())],
    )
    .await;
    assert_eq!(
        (status, body["error"].as_str()),
        (StatusCode::BAD_REQUEST, Some("invalid_grant"))
    );
    let v = verifier();
    let code = code_of(&authorize(&app, Some(&player), &authorize_url(&client_id, &v, &[])).await);
    let (status, body) = swap(
        &app,
        &client_id,
        &secret,
        &code,
        &[("redirect_uri", RETURN)],
    )
    .await;
    assert_eq!(
        (status, body["error"].as_str()),
        (StatusCode::BAD_REQUEST, Some("invalid_request")),
        "{body}"
    );

    // Said yes before and signed in: straight back with a code, nothing to press.
    let v = verifier();
    let to = authorize(&app, Some(&player), &authorize_url(&client_id, &v, &[])).await;
    let code = code_of(&to);
    let (status, body) = swap(
        &app,
        &client_id,
        &secret,
        &code,
        &[("redirect_uri", RETURN), ("code_verifier", &v)],
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["player"]["name"], "Pat");

    // prompt=consent asks again; prompt=none never shows a page.
    let to = authorize(
        &app,
        Some(&player),
        &authorize_url(&client_id, &v, &[("prompt", "consent")]),
    )
    .await;
    waiting_id(&to);
    let to = authorize(
        &app,
        None,
        &authorize_url(&client_id, &v, &[("prompt", "none")]),
    )
    .await;
    assert_eq!(query_param(&to, "error"), "login_required");
    let (_, stranger) = app.user("Sam", "US").await;
    let to = authorize(
        &app,
        Some(&stranger),
        &authorize_url(&client_id, &v, &[("prompt", "none")]),
    )
    .await;
    assert_eq!(query_param(&to, "error"), "consent_required");
    assert_eq!(query_param(&to, "state"), "game-state-1");

    // Saying no tells the game, and is remembered.
    let to = authorize(&app, Some(&stranger), &authorize_url(&client_id, &v, &[])).await;
    let id = waiting_id(&to);
    let res = app
        .send(req(Method::POST, format!("/v1/game-signin/requests/{id}/deny")).cookie(&stranger))
        .await;
    let back = body_json(res).await["redirect_url"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(query_param(&back, "error"), "access_denied");
    assert_eq!(query_param(&back, "state"), "game-state-1");
    let choice = body_json(
        app.send(req(Method::GET, "/v1/apps/quest/signin-choice").cookie(&stranger))
            .await,
    )
    .await;
    assert_eq!(choice["answer"], "declined");
    assert_eq!(
        app.send(
            req(Method::POST, format!("/v1/game-signin/requests/{id}/allow")).cookie(&stranger)
        )
        .await
        .status(),
        StatusCode::NOT_FOUND,
        "an answered request is gone"
    );
}

#[sqlx::test(migrator = "slop_api::MIGRATOR")]
async fn openid_nonce_instead_of_pkce(db: PgPool) {
    let app = test_app(db).await;
    let (maker, client_id, secret) = game_with_signin(&app, "quest").await;
    set_returns(&app, &maker, "quest", &[RETURN]).await;
    let (_, player) = app.user("Pat", "US").await;
    say(&app, &player, "quest", true).await;

    let without = [("code_challenge", ""), ("code_challenge_method", "")];
    let to = authorize(
        &app,
        Some(&player),
        &authorize_url(&client_id, "", &without),
    )
    .await;
    assert_eq!(
        query_param(&to, "error"),
        "invalid_request",
        "PKCE or a nonce is required"
    );

    let mut with_nonce = without.to_vec();
    with_nonce.push(("nonce", "n-0S6_WzA2Mj"));
    let code = code_of(
        &authorize(
            &app,
            Some(&player),
            &authorize_url(&client_id, "", &with_nonce),
        )
        .await,
    );
    let (status, _) = swap(&app, &client_id, &secret, &code, &[]).await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "without PKCE, the return address must be given"
    );
    let code = code_of(
        &authorize(
            &app,
            Some(&player),
            &authorize_url(&client_id, "", &with_nonce),
        )
        .await,
    );
    let (status, body) = swap(
        &app,
        &client_id,
        &secret,
        &code,
        &[("redirect_uri", RETURN)],
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let claims = verify_id_token(&app, body["id_token"].as_str().unwrap(), &client_id).await;
    assert_eq!(claims["nonce"], "n-0S6_WzA2Mj");
}

#[sqlx::test(migrator = "slop_api::MIGRATOR")]
async fn nothing_goes_back_to_an_unknown_game_or_address(db: PgPool) {
    let app = test_app(db).await;
    let (maker, client_id, _) = game_with_signin(&app, "quest").await;
    set_returns(&app, &maker, "quest", &[RETURN, "http://127.0.0.1/cb"]).await;
    let v = verifier();
    let to = authorize(&app, None, &authorize_url("slopgame_nope", &v, &[])).await;
    assert_eq!(to, format!("{SITE}/game-signin?problem=client"));
    let to = authorize(
        &app,
        None,
        &authorize_url(
            &client_id,
            &v,
            &[("redirect_uri", "https://evil.example/cb")],
        ),
    )
    .await;
    assert_eq!(to, format!("{SITE}/game-signin?problem=redirect"));
    let to = authorize(
        &app,
        None,
        &authorize_url(&client_id, &v, &[("redirect_uri", "")]),
    )
    .await;
    assert_eq!(
        to,
        format!("{SITE}/game-signin?problem=redirect"),
        "two addresses: it must say which"
    );
    // Any port on this computer (RFC 8252).
    let to = authorize(
        &app,
        None,
        &authorize_url(
            &client_id,
            &v,
            &[("redirect_uri", "http://127.0.0.1:51234/cb")],
        ),
    )
    .await;
    waiting_id(&to);
    // Errors go back to a known address.
    let to = authorize(
        &app,
        None,
        &authorize_url(&client_id, &v, &[("response_type", "token")]),
    )
    .await;
    assert!(to.starts_with(RETURN));
    assert_eq!(query_param(&to, "error"), "unsupported_response_type");
    let to = authorize(
        &app,
        None,
        &authorize_url(&client_id, &v, &[("code_challenge_method", "plain")]),
    )
    .await;
    assert_eq!(query_param(&to, "error"), "invalid_request");
}

// ---------------------------------------------------------------------------------------------
// Turning it off, pictures, discovery, and closing an account

#[sqlx::test(migrator = "slop_api::MIGRATOR")]
async fn turning_it_off_ends_codes_and_tokens_but_keeps_player_ids(db: PgPool) {
    let app = test_app(db).await;
    let (maker, client_id, secret) = game_with_signin(&app, "quest").await;
    let (_, player) = app.user("Pat", "US").await;
    say(&app, &player, "quest", true).await;
    let code = launch(&app, &player, "quest").await["signin_code"]
        .as_str()
        .unwrap()
        .to_string();
    let (_, body) = swap(&app, &client_id, &secret, &code, &[]).await;
    let player_id = body["player"]["id"].as_str().unwrap().to_string();
    let access = body["access_token"].as_str().unwrap().to_string();
    let code = launch(&app, &player, "quest").await["signin_code"]
        .as_str()
        .unwrap()
        .to_string();

    let res = app
        .send(req(Method::DELETE, "/v1/apps/quest/game-signin").cookie(&maker))
        .await;
    assert_eq!(body_json(res).await["on"], false);
    let (status, _) = swap(&app, &client_id, &secret, &code, &[]).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        userinfo(&app, &access).await.status(),
        StatusCode::UNAUTHORIZED
    );
    assert!(launch(&app, &player, "quest").await["signin_code"].is_null());
    let choice = body_json(
        app.send(req(Method::GET, "/v1/apps/quest/signin-choice").cookie(&player))
            .await,
    )
    .await;
    assert_eq!(choice, json!({ "offered": false, "answer": "allowed" }));

    let (client_id, secret) = turn_on(&app, &maker, "quest").await;
    let code = launch(&app, &player, "quest").await["signin_code"]
        .as_str()
        .unwrap()
        .to_string();
    let (_, body) = swap(&app, &client_id, &secret, &code, &[]).await;
    assert_eq!(body["player"]["id"], player_id.as_str());
    let settings = body_json(
        app.send(req(Method::GET, "/v1/apps/quest/game-signin").cookie(&maker))
            .await,
    )
    .await;
    assert_eq!(settings["players"], 1);
    assert!(settings["last_used_at"].is_string());
}

#[sqlx::test(migrator = "slop_api::MIGRATOR")]
async fn pictures_are_served_without_naming_the_account(db: PgPool) {
    let app = test_app(db).await;
    let (_, client_id, secret) = game_with_signin(&app, "quest").await;
    let (account, player) = app.user("Pat", "US").await;
    sqlx::query(
        "insert into identities (provider, provider_subject, user_id) values ('github', '1', $1)",
    )
    .bind(account)
    .execute(&app.db)
    .await
    .unwrap();
    sqlx::query(
        "insert into user_avatars (user_id, provider, provider_subject, source_url, image, version)
         values ($1, 'github', '1', 'https://avatars.githubusercontent.com/u/1', '\\x89504e47', 'abc123')",
    )
    .bind(account)
    .execute(&app.db)
    .await
    .unwrap();
    say(&app, &player, "quest", true).await;
    let code = launch(&app, &player, "quest").await["signin_code"]
        .as_str()
        .unwrap()
        .to_string();
    let (_, body) = swap(&app, &client_id, &secret, &code, &[]).await;
    let picture = body["player"]["picture"].as_str().unwrap().to_string();
    let id = body["player"]["id"].as_str().unwrap();
    assert_eq!(picture, format!("{ISSUER}/pictures/{id}?v=abc123"));
    assert!(!picture.contains(&account.to_string()));
    let path = picture.strip_prefix(SITE).unwrap();
    let res = app.send(req(Method::GET, path)).await;
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(res.headers()[header::CONTENT_TYPE], "image/png");

    say(&app, &player, "quest", false).await;
    assert_eq!(
        app.send(req(Method::GET, path)).await.status(),
        StatusCode::NOT_FOUND
    );
}

#[sqlx::test(migrator = "slop_api::MIGRATOR")]
async fn sign_in_libraries_find_the_endpoints_and_keys(db: PgPool) {
    let app = test_app(db).await;
    let doc = body_json(
        app.send(req(
            Method::GET,
            "/v1/game-signin/.well-known/openid-configuration",
        ))
        .await,
    )
    .await;
    assert_eq!(doc["issuer"], ISSUER);
    assert_eq!(doc["token_endpoint"], format!("{ISSUER}/token"));
    assert_eq!(doc["jwks_uri"], format!("{ISSUER}/jwks"));
    assert_eq!(
        doc["id_token_signing_alg_values_supported"],
        json!(["RS256"])
    );
    assert_eq!(doc["subject_types_supported"], json!(["pairwise"]));
    let jwks = body_json(app.send(req(Method::GET, "/v1/game-signin/jwks")).await).await;
    let keys = jwks["keys"].as_array().unwrap();
    assert_eq!(keys.len(), 1);
    assert_eq!(keys[0]["kty"], "RSA");
    assert_eq!(keys[0]["use"], "sig");
    assert!(keys[0].get("d").is_none(), "only the public half");
    // The same key the next time: it's kept.
    let again = body_json(app.send(req(Method::GET, "/v1/game-signin/jwks")).await).await;
    assert_eq!(again, jwks);
    // The AI tools' discovery at the site's root is unchanged.
    assert_eq!(
        app.send(req(Method::GET, "/.well-known/openid-configuration"))
            .await
            .status(),
        StatusCode::NOT_FOUND
    );
}

#[sqlx::test(migrator = "slop_api::MIGRATOR")]
async fn closing_an_account_ends_what_games_know(db: PgPool) {
    let app = test_app(db).await;
    let (_, client_id, secret) = game_with_signin(&app, "quest").await;
    let (account, player) = app.user("Pat", "US").await;
    say(&app, &player, "quest", true).await;
    let code = launch(&app, &player, "quest").await["signin_code"]
        .as_str()
        .unwrap()
        .to_string();

    let export = body_json(
        app.send(req(Method::GET, "/v1/me/export").cookie(&player))
            .await,
    )
    .await;
    assert_eq!(export["game_signins"][0]["app"], "quest");
    assert_eq!(export["game_signins"][0]["allowed"], true);

    let res = app
        .send(
            req(Method::POST, "/v1/me/close")
                .cookie(&player)
                .json(json!({ "confirm": "close my account" })),
        )
        .await;
    assert_eq!(res.status(), StatusCode::NO_CONTENT);
    let left: i64 = sqlx::query_scalar("select count(*) from game_players where user_id = $1")
        .bind(account)
        .fetch_one(&app.db)
        .await
        .unwrap();
    assert_eq!(left, 0);
    let (status, _) = swap(&app, &client_id, &secret, &code, &[]).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[sqlx::test(migrator = "slop_api::MIGRATOR")]
async fn game_social_friends_presence_join_invites_and_recent_players(db: PgPool) {
    let app = test_app(db).await;
    let (_, client_id, secret) = game_with_signin(&app, "quest").await;
    let (pat_id, pat) = app.user("Pat", "US").await;
    let (sam_id, sam) = app.user("Sam", "US").await;
    let (lee_id, lee) = app.user("Lee", "US").await;
    let (kim_id, kim) = app.user("Kim", "US").await;

    // Pat & Sam are friends; Pat & Kim are friends (but Kim hasn't played quest); Lee is a stranger.
    for (a_cookie, b_id, b_cookie) in [(&pat, sam_id, &sam), (&pat, kim_id, &kim)] {
        assert_eq!(
            app.send(
                req(Method::POST, "/v1/me/friends")
                    .cookie(a_cookie)
                    .json(json!({ "user": b_id.to_string() }))
            )
            .await
            .status(),
            StatusCode::OK
        );
        assert_eq!(
            app.send(req(Method::POST, format!("/v1/me/friends/{pat_id}/accept")).cookie(b_cookie))
                .await
                .status(),
            StatusCode::NO_CONTENT
        );
    }

    // Pat, Sam, and Lee sign in to `quest`; Kim does NOT.
    let mut tokens = Vec::new();
    for cookie in [&pat, &sam, &lee] {
        assert_eq!(
            say(&app, cookie, "quest", true).await.status(),
            StatusCode::OK
        );
        let code = launch(&app, cookie, "quest").await["signin_code"]
            .as_str()
            .unwrap()
            .to_string();
        let (st, body) = swap(&app, &client_id, &secret, &code, &[]).await;
        assert_eq!(st, StatusCode::OK);
        tokens.push((
            body["access_token"].as_str().unwrap().to_string(),
            body["player"]["id"].as_str().unwrap().to_string(),
        ));
    }
    let (pat_tok, _pat_pid) = &tokens[0];
    let (sam_tok, sam_pid) = &tokens[1];
    let (_lee_tok, lee_pid) = &tokens[2];

    // 1. Game friends list: Pat only sees Sam (friend who also plays `quest`), never Kim (didn't opt in) or Lee (not a friend).
    let res = app
        .send(
            req(Method::GET, "/v1/game-signin/friends")
                .header("authorization", format!("Bearer {pat_tok}")),
        )
        .await;
    assert_eq!(res.status(), StatusCode::OK);
    let gf = body_json(res).await;
    assert_eq!(gf["friends"].as_array().unwrap().len(), 1);
    assert_eq!(gf["friends"][0]["id"], sam_pid.as_str());
    assert_eq!(gf["friends"][0]["name"], "Sam");
    assert_eq!(gf["friends"][0]["playing_this_game"], false);

    // 2. Live presence + Join game: Sam publishes a joinable lobby.
    let res = app
        .send(
            req(Method::PUT, "/v1/game-signin/presence")
                .header("authorization", format!("Bearer {sam_tok}"))
                .json(json!({ "status": "In lobby (1/4)", "join_code": "ROOM-7492", "joinable_by": "friends" })),
        )
        .await;
    assert_eq!(res.status(), StatusCode::OK);

    // Pat sees Sam's joinable lobby both inside the game AND on SLAPorSLOP's Friends list.
    let gf = body_json(
        app.send(
            req(Method::GET, "/v1/game-signin/friends")
                .header("authorization", format!("Bearer {pat_tok}")),
        )
        .await,
    )
    .await;
    assert_eq!(gf["friends"][0]["playing_this_game"], true);
    assert_eq!(gf["friends"][0]["status"], "In lobby (1/4)");
    assert_eq!(gf["friends"][0]["joinable"], true);
    assert_eq!(gf["friends"][0]["join_code"], "ROOM-7492");

    let pat_friends = body_json(
        app.send(req(Method::GET, "/v1/me/friends").cookie(&pat))
            .await,
    )
    .await;
    let sam_row = pat_friends["friends"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["name"] == "Sam")
        .unwrap();
    assert_eq!(sam_row["playing"]["slug"], "quest");
    assert_eq!(sam_row["playing"]["can_join"], true);
    assert_eq!(sam_row["playing"]["join_code"], "ROOM-7492");

    // Pat clicks "Join game" on Sam; Lee (not a friend) is forbidden.
    let join_res = app
        .send(req(Method::POST, format!("/v1/me/friends/{sam_id}/join")).cookie(&pat))
        .await;
    assert_eq!(join_res.status(), StatusCode::OK);
    let target = body_json(join_res).await;
    assert_eq!(target["app_slug"], "quest");
    assert_eq!(target["join_code"], "ROOM-7492");
    assert_eq!(
        app.send(req(Method::POST, format!("/v1/me/friends/{sam_id}/join")).cookie(&lee))
            .await
            .status(),
        StatusCode::FORBIDDEN
    );

    // 3. Invite to game: Pat sends an invite from inside the game to Sam (works) and to Lee (403 Forbidden).
    let inv_res = app
        .send(
            req(Method::POST, "/v1/game-signin/invites")
                .header("authorization", format!("Bearer {pat_tok}"))
                .json(json!({ "to_player_id": sam_pid, "join_code": "SQUAD-99", "message": "Hop in!" })),
        )
        .await;
    assert_eq!(inv_res.status(), StatusCode::CREATED);
    let inv_id = body_json(inv_res).await["id"].as_str().unwrap().to_string();

    assert_eq!(
        app.send(
            req(Method::POST, "/v1/game-signin/invites")
                .header("authorization", format!("Bearer {pat_tok}"))
                .json(json!({ "to_player_id": lee_pid, "join_code": "SQUAD-99" })),
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );

    // Sam sees the invite both in-game and on `/v1/me/friends`, then accepts it.
    let in_game_inv = body_json(
        app.send(
            req(Method::GET, "/v1/game-signin/invites")
                .header("authorization", format!("Bearer {sam_tok}")),
        )
        .await,
    )
    .await;
    assert_eq!(in_game_inv["invites"].as_array().unwrap().len(), 1);
    assert_eq!(in_game_inv["invites"][0]["join_code"], "SQUAD-99");

    let sam_friends = body_json(
        app.send(req(Method::GET, "/v1/me/friends").cookie(&sam))
            .await,
    )
    .await;
    assert_eq!(sam_friends["game_invites"].as_array().unwrap().len(), 1);
    assert_eq!(sam_friends["game_invites"][0]["from_name"], "Pat");
    assert_eq!(sam_friends["my_playing"]["join_code"], "ROOM-7492");

    // Sam can't invite Kim (not Sam's friend), while Pat CAN invite Kim (Pat's friend who hasn't
    // even launched `quest` yet) from the SLAPorSLOP UI!
    assert_eq!(
        app.send(
            req(Method::POST, "/v1/me/game-invites")
                .cookie(&sam)
                .json(json!({ "to_user_id": kim_id, "message": "Try this game!" }))
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        app.send(
            req(Method::PUT, "/v1/game-signin/presence")
                .header("authorization", format!("Bearer {pat_tok}"))
                .json(json!({ "status": "Hosting", "join_code": "PAT-HOST", "joinable_by": "invite_only" })),
        )
        .await
        .status(),
        StatusCode::OK
    );
    assert_eq!(
        app.send(
            req(Method::POST, "/v1/me/game-invites")
                .cookie(&pat)
                .json(json!({ "to_user_id": kim_id, "message": "Try this game!" }))
        )
        .await
        .status(),
        StatusCode::CREATED
    );

    let accepted = app
        .send(req(Method::POST, format!("/v1/me/game-invites/{inv_id}/accept")).cookie(&sam))
        .await;
    assert_eq!(accepted.status(), StatusCode::OK);
    assert_eq!(body_json(accepted).await["join_code"], "SQUAD-99");

    // 4. Recently played with: Pat's game reports playing with Lee (via Lee's pairwise player_id).
    let rp_res = app
        .send(
            req(Method::POST, "/v1/game-signin/recent-players")
                .header("authorization", format!("Bearer {pat_tok}"))
                .json(json!({ "player_ids": [lee_pid] })),
        )
        .await;
    assert_eq!(rp_res.status(), StatusCode::OK);
    assert_eq!(body_json(rp_res).await["recorded"], 1);

    // Both Pat and Lee see each other under `recent_players` with `friend: "none"`, ready to add!
    let pat_friends = body_json(
        app.send(req(Method::GET, "/v1/me/friends").cookie(&pat))
            .await,
    )
    .await;
    assert_eq!(pat_friends["recent_players"].as_array().unwrap().len(), 1);
    assert_eq!(pat_friends["recent_players"][0]["name"], "Lee");
    assert_eq!(pat_friends["recent_players"][0]["app_slug"], "quest");
    assert_eq!(pat_friends["recent_players"][0]["friend"], "none");

    let lee_friends = body_json(
        app.send(req(Method::GET, "/v1/me/friends").cookie(&lee))
            .await,
    )
    .await;
    assert_eq!(lee_friends["recent_players"][0]["name"], "Pat");

    // Dismissing Lee removes Lee from Pat's recent players list.
    assert_eq!(
        app.send(req(Method::DELETE, format!("/v1/me/recent-players/{lee_id}")).cookie(&pat))
            .await
            .status(),
        StatusCode::NO_CONTENT
    );
    let pat_friends = body_json(
        app.send(req(Method::GET, "/v1/me/friends").cookie(&pat))
            .await,
    )
    .await;
    assert_eq!(pat_friends["recent_players"].as_array().unwrap().len(), 0);

    // Clearing presence removes Sam's live playing status.
    assert_eq!(
        app.send(
            req(Method::DELETE, "/v1/game-signin/presence")
                .header("authorization", format!("Bearer {sam_tok}")),
        )
        .await
        .status(),
        StatusCode::NO_CONTENT
    );
    let pat_friends = body_json(
        app.send(req(Method::GET, "/v1/me/friends").cookie(&pat))
            .await,
    )
    .await;
    let sam_row = pat_friends["friends"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["name"] == "Sam")
        .unwrap();
    assert!(sam_row.get("playing").is_none());
}
