// SPDX-License-Identifier: AGPL-3.0-or-later
//! Which links bring people in (campaigns.rs): counting visits, the tag kept through sign-up, and
//! what staff see.

use crate::*;

async fn all(app: &TestApp, admin: &str) -> Value {
    let res = app
        .send(req(Method::GET, "/v1/admin/campaigns").cookie(admin))
        .await;
    assert_eq!(res.status(), StatusCode::OK);
    body_json(res).await["campaigns"].clone()
}

async fn campaign(app: &TestApp, admin: &str, tag: &str) -> Value {
    all(app, admin)
        .await
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["tag"] == tag)
        .unwrap_or_else(|| panic!("no {tag}"))
        .clone()
}

fn make(admin: &str, body: Value) -> Req {
    req(Method::POST, "/v1/admin/campaigns")
        .cookie(admin)
        .json(body)
}

/// Signs up with GitHub from `start`, and says which campaign the account has.
async fn sign_up(app: &TestApp, start: &str) -> Option<String> {
    let res = app.send(req(Method::GET, start)).await;
    let state = query_param(&location(&res), "state");
    let state_cookie = set_cookie(&res, "slop_oauth_state").unwrap();
    let res = app
        .send(
            req(
                Method::GET,
                format!("/v1/auth/github/callback?code=ok&state={state}"),
            )
            .cookie(&state_cookie),
        )
        .await;
    let signup = set_cookie(&res, "slop_signup").unwrap();
    let res = app
        .send(
            req(Method::POST, "/v1/auth/signup")
                .cookie(&signup)
                .json(json!({
                    "display_name": "Octo", "country_code": "US", "age_confirmed": true, "accept_terms": true
                })),
        )
        .await;
    assert_eq!(res.status(), StatusCode::CREATED);
    sqlx::query_scalar("select campaign from users where display_name = 'Octo'")
        .fetch_one(&app.db)
        .await
        .unwrap()
}

#[sqlx::test(migrator = "slop_api::MIGRATOR")]
async fn a_link_counts_its_visits_sign_ups_and_makers(db: PgPool) {
    let app = test_app(db).await;
    let (_, admin) = make_admin(&app, "Ada").await;
    let res = app
        .send(make(
            &admin,
            json!({ "tag": "reddit", "name": "Reddit post", "path": "/jams/tiny" }),
        ))
        .await;
    assert_eq!(res.status(), StatusCode::OK);
    let made = campaign(&app, &admin, "reddit").await;
    assert_eq!(made["link"], "http://localhost:8080/jams/tiny?from=reddit");
    assert_eq!(made["visits"], 0);

    for _ in 0..3 {
        let res = app
            .send(req(Method::POST, "/v1/campaigns/reddit/visit"))
            .await;
        assert_eq!(res.status(), StatusCode::NO_CONTENT);
    }
    // A tag nobody made: the same answer, and nothing kept.
    let res = app
        .send(req(Method::POST, "/v1/campaigns/made-up/visit"))
        .await;
    assert_eq!(res.status(), StatusCode::NO_CONTENT);
    let rows: i64 = sqlx::query_scalar("select count(*) from campaign_visits")
        .fetch_one(&app.db)
        .await
        .unwrap();
    assert_eq!(rows, 1);
    // An old day counts in the total only.
    sqlx::query("insert into campaign_visits values ('reddit', current_date - 60, 10)")
        .execute(&app.db)
        .await
        .unwrap();

    assert_eq!(
        sign_up(&app, "/v1/auth/github/start?from=reddit")
            .await
            .as_deref(),
        Some("reddit")
    );
    let c = campaign(&app, &admin, "reddit").await;
    assert_eq!(
        (&c["visits"], &c["visits_30d"], &c["signups"], &c["makers"]),
        (&json!(13), &json!(3), &json!(1), &json!(0))
    );
    let octo: Uuid = sqlx::query_scalar("select id from users where display_name = 'Octo'")
        .fetch_one(&app.db)
        .await
        .unwrap();
    listed_with(&app, octo, "one", "released", "new_listing_at = now()").await;
    listed_with(&app, octo, "two", "released", "new_listing_at = now()").await;
    assert_eq!(campaign(&app, &admin, "reddit").await["makers"], 1);

    // Closing the account takes it out.
    slop_api::account::close_account(&app.db, octo, "test")
        .await
        .unwrap();
    let left: Option<String> = sqlx::query_scalar("select campaign from users where id = $1")
        .bind(octo)
        .fetch_one(&app.db)
        .await
        .unwrap();
    assert_eq!(left, None);
}

#[sqlx::test(migrator = "slop_api::MIGRATOR")]
async fn a_made_up_tag_never_stops_a_sign_up(db: PgPool) {
    let app = test_app(db).await;
    assert_eq!(
        sign_up(&app, "/v1/auth/github/start?from=made-up%00%27").await,
        None
    );
}

#[sqlx::test(migrator = "slop_api::MIGRATOR")]
async fn staff_make_and_remove_links(db: PgPool) {
    let app = test_app(db).await;
    let (_, admin) = make_admin(&app, "Ada").await;
    let (_, someone) = app.user("Someone", "US").await;
    for r in [
        req(Method::GET, "/v1/admin/campaigns").cookie(&someone),
        make(&someone, json!({ "tag": "xx", "name": "X" })),
        req(Method::DELETE, "/v1/admin/campaigns/badge").cookie(&someone),
    ] {
        assert!(app.send(r).await.status().is_client_error());
    }
    for (body, field) in [
        (json!({ "tag": "Not OK", "name": "X" }), "tag"),
        (json!({ "tag": "badge", "name": "X" }), "tag"),
        (json!({ "tag": "ok", "name": " " }), "name"),
        (
            json!({ "tag": "ok", "name": "X", "path": "https://evil.example" }),
            "path",
        ),
        (
            json!({ "tag": "ok", "name": "X", "path": "//evil.example" }),
            "path",
        ),
    ] {
        let res = app.send(make(&admin, body)).await;
        assert_eq!(body_json(res).await["error"]["field"], field);
    }
    assert_eq!(all(&app, &admin).await.as_array().unwrap().len(), 1);

    assert_eq!(
        app.send(make(&admin, json!({ "tag": "video", "name": "Video" })))
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(campaign(&app, &admin, "video").await["path"], "/");
    sqlx::query("update users set campaign = 'video' where display_name = 'Someone'")
        .execute(&app.db)
        .await
        .unwrap();
    let gone = |tag: &str| req(Method::DELETE, format!("/v1/admin/campaigns/{tag}")).cookie(&admin);
    assert_eq!(app.send(gone("video")).await.status(), StatusCode::OK);
    assert_eq!(
        app.send(gone("video")).await.status(),
        StatusCode::NOT_FOUND
    );
    // SLAPorSLOP's own stays: the badges out there count under it.
    assert_eq!(
        app.send(gone("badge")).await.status(),
        StatusCode::NOT_FOUND
    );
    let logged: Vec<String> = sqlx::query_scalar(
        "select action from audit_log where action like 'campaign.%' order by id",
    )
    .fetch_all(&app.db)
    .await
    .unwrap();
    assert_eq!(logged, ["campaign.created", "campaign.removed"]);
}
