// SPDX-License-Identifier: AGPL-3.0-or-later
//! Game jams (jams.rs): what everyone sees, who can enter what and when, ranking, prizes, and
//! entries that skip the wait between new apps.

use crate::*;

/// A jam `slug` from `starts` to `ends` (hours from now).
async fn jam(app: &TestApp, admin: &str, slug: &str, starts: i64, ends: i64, extra: Value) {
    let at = |hours: i64| {
        (time::OffsetDateTime::now_utc() + time::Duration::hours(hours))
            .format(&time::format_description::well_known::Rfc3339)
            .unwrap()
    };
    let mut body = json!({
        "slug": slug, "title": "Tiny Jam", "theme": "Tiny worlds", "about": "Make it small.",
        "rules": "New work only.", "prizes": ["$100", "$50"], "published": true,
        "starts_at": at(starts), "ends_at": at(ends),
    });
    for (k, v) in extra.as_object().unwrap() {
        body[k] = v.clone();
    }
    let res = app
        .send(req(Method::POST, "/v1/admin/jams").cookie(admin).json(body))
        .await;
    let status = res.status();
    assert_eq!(status, StatusCode::OK, "{}", body_json(res).await);
}

async fn page(app: &TestApp, slug: &str, cookie: Option<&str>) -> Value {
    let mut r = req(Method::GET, format!("/v1/jams/{slug}"));
    if let Some(cookie) = cookie {
        r = r.cookie(cookie);
    }
    let res = app.send(r).await;
    assert_eq!(res.status(), StatusCode::OK);
    body_json(res).await
}

fn enter(cookie: &str, jam: &str, slug: &str) -> Req {
    req(Method::POST, format!("/v1/jams/{jam}/entry"))
        .cookie(cookie)
        .json(json!({ "app": slug }))
}

fn leave_app(cookie: &str, jam: &str, app: &str) -> Req {
    req(Method::DELETE, format!("/v1/jams/{jam}/entry?app={app}")).cookie(cookie)
}

fn leave(cookie: &str, jam: &str) -> Req {
    req(Method::DELETE, format!("/v1/jams/{jam}/entry")).cookie(cookie)
}

async fn draft(app: &TestApp, cookie: &str, slug: &str) {
    let mut body = new_app(slug);
    body["stage"] = json!("coming_soon");
    let res = app
        .send(req(Method::POST, "/v1/apps").cookie(cookie).json(body))
        .await;
    assert_eq!(res.status(), StatusCode::CREATED, "{slug}");
}

async fn list(app: &TestApp, cookie: &str, slug: &str) -> StatusCode {
    app.send(req(Method::POST, format!("/v1/apps/{slug}/list")).cookie(cookie))
        .await
        .status()
}

fn slugs(list: &Value) -> Vec<&str> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|a| a["slug"].as_str().unwrap())
        .collect()
}

#[sqlx::test(migrator = "slop_api::MIGRATOR")]
async fn the_theme_is_a_surprise_and_drafts_are_staffs(db: PgPool) {
    let app = test_app(db).await;
    let (_, admin) = make_admin(&app, "Ada").await;
    jam(&app, &admin, "soon", 24, 48, json!({})).await;
    jam(&app, &admin, "now", -1, 48, json!({})).await;
    jam(&app, &admin, "old", -48, -1, json!({})).await;
    jam(
        &app,
        &admin,
        "unready",
        -1,
        48,
        json!({ "published": false }),
    )
    .await;

    let list = body_json(app.send(req(Method::GET, "/v1/jams")).await).await["jams"].clone();
    assert_eq!(slugs(&list), ["now", "soon", "old"]);
    assert_eq!(list[0]["phase"], "running");
    assert_eq!(list[0]["theme"], "Tiny worlds");
    assert_eq!(list[1]["phase"], "upcoming");
    assert_eq!(list[1]["theme"], Value::Null);
    assert_eq!(list[2]["phase"], "ended");
    let soon = page(&app, "soon", None).await;
    assert!(!soon.to_string().contains("Tiny worlds"), "{soon}");
    assert_eq!(soon["prizes"], json!(["$100", "$50"]));
    assert_eq!(soon["mine"], Value::Null);
    let res = app.send(req(Method::GET, "/v1/jams/unready")).await;
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
    let (_, someone) = app.user("Someone", "US").await;
    let res = app
        .send(req(Method::GET, "/v1/admin/jams").cookie(&someone))
        .await;
    assert!(res.status().is_client_error());
}

#[sqlx::test(migrator = "slop_api::MIGRATOR")]
async fn every_submitted_app_is_auto_entered_and_makers_can_have_multiple_entries(db: PgPool) {
    let app = test_app(db).await;
    let (_, admin) = make_admin(&app, "Ada").await;
    let (mia, mia_cookie) = app.user("Mia", "US").await;
    let (_, max) = app.user("Max", "US").await;
    // Draft created before the Build-Off starts: eligible, not yet entered until listed or entered.
    draft(&app, &mia_cookie, "early").await;
    jam(&app, &admin, "now", -1, 48, json!({})).await;
    jam(&app, &admin, "soon", 24, 48, json!({})).await;
    jam(&app, &admin, "old", -48, -1, json!({})).await;
    listed_with(
        &app,
        mia,
        "veteran",
        "released",
        "new_listing_at = now() - interval '20 days'",
    )
    .await;
    listed_with(
        &app,
        mia,
        "a-server",
        "released",
        "status = 'draft', branch_kind = 'server', platforms = '{linux}', parent_app_id = (select id from apps where slug = 'veteran')",
    )
    .await;
    // Drafts created while the Build-Off runs are entered automatically!
    draft(&app, &mia_cookie, "first").await;
    draft(&app, &mia_cookie, "second").await;

    let mine = page(&app, "now", Some(&mia_cookie)).await["mine"].clone();
    assert_eq!(slugs(&mine["entries"]), ["first", "second"]);
    assert_eq!(mine["entry"]["slug"], "first");
    assert_eq!(slugs(&mine["can_enter"]), ["early"]);
    // Not one that was already in the store, a server, someone else's, or none at all.
    for (cookie, slug) in [
        (&mia_cookie, "veteran"),
        (&mia_cookie, "a-server"),
        (&max, "first"),
        (&max, "nothing-here"),
    ] {
        let res = app.send(enter(cookie, "now", slug)).await;
        assert_eq!(body_json(res).await["error"]["field"], "app", "{slug}");
    }
    // Only while it runs.
    for jam in ["soon", "old"] {
        let res = app.send(enter(&mia_cookie, jam, "first")).await;
        assert_eq!(res.status(), StatusCode::CONFLICT, "{jam}");
    }

    // Re-entering is idempotent; entering another eligible app adds it alongside existing entries.
    assert_eq!(
        app.send(enter(&mia_cookie, "now", "first")).await.status(),
        StatusCode::OK
    );
    let entered = body_json(app.send(enter(&mia_cookie, "now", "early")).await).await;
    assert_eq!(
        slugs(&entered["mine"]["entries"]),
        ["first", "second", "early"]
    );
    // Drafts don't show publicly until they're in the store.
    assert_eq!(slugs(&entered["apps"]), Vec::<&str>::new());
    assert_eq!(entered["entries"], 0);

    // Taking one app out leaves the others entered.
    let after = body_json(app.send(leave_app(&mia_cookie, "now", "first")).await).await;
    assert_eq!(slugs(&after["mine"]["entries"]), ["second", "early"]);
    assert_eq!(slugs(&after["mine"]["can_enter"]), ["first"]);

    // Listing a previously-drafted app that was never entered auto-enters it; an opted-out app stays out.
    draft(&app, &mia_cookie, "stay-out").await;
    assert_eq!(
        app.send(leave_app(&mia_cookie, "now", "stay-out"))
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        list(&app, &mia_cookie, "stay-out").await,
        StatusCode::NO_CONTENT
    );
    let after_list = page(&app, "now", Some(&mia_cookie)).await;
    assert!(!slugs(&after_list["mine"]["entries"]).contains(&"stay-out"));
}

#[sqlx::test(migrator = "slop_api::MIGRATOR")]
async fn maker_can_only_win_one_prize_across_all_applications(db: PgPool) {
    let app = test_app(db).await;
    let (_, admin) = make_admin(&app, "Ada").await;
    let (mia, mia_cookie) = app.user("Mia", "US").await;
    jam(&app, &admin, "now", -1, 48, json!({})).await;
    for slug in ["first", "second"] {
        listed_with(&app, mia, slug, "released", "new_listing_at = now()").await;
        assert_eq!(
            app.send(enter(&mia_cookie, "now", slug)).await.status(),
            StatusCode::OK
        );
    }
    let prize = |slug: &str, p: Value| {
        req(Method::PUT, format!("/v1/admin/jams/now/entries/{slug}"))
            .cookie(&admin)
            .json(json!({ "prize": p }))
    };
    assert_eq!(
        app.send(prize("first", json!("1st Place"))).await.status(),
        StatusCode::OK
    );
    // Awarding a second prize to another app by the same maker is refused.
    let second_res = app.send(prize("second", json!("Best in Category"))).await;
    assert_eq!(second_res.status(), StatusCode::CONFLICT);
    let err = body_json(second_res).await;
    assert!(
        err["error"]["message"]
            .as_str()
            .unwrap_or("")
            .contains("one prize across all of their applications"),
        "{err}"
    );
    // Clearing the first prize lets staff award the second app instead.
    assert_eq!(
        app.send(prize("first", Value::Null)).await.status(),
        StatusCode::OK
    );
    assert_eq!(
        app.send(prize("second", json!("Best in Category")))
            .await
            .status(),
        StatusCode::OK
    );
}

#[sqlx::test(migrator = "slop_api::MIGRATOR")]
async fn players_votes_rank_the_entries_and_staff_give_prizes(db: PgPool) {
    let app = test_app(db).await;
    let (_, admin) = make_admin(&app, "Ada").await;
    jam(&app, &admin, "now", -1, 48, json!({})).await;
    let mut makers = Vec::new();
    for (slug, set) in [
        ("liked", ""),
        ("loved", ""),
        ("fresh", ""),
        ("grown-ups", "min_age = 18"),
    ] {
        let (id, cookie) = app.user(slug, "US").await;
        listed_with(&app, id, slug, "released", set).await;
        sqlx::query("update apps set new_listing_at = now() where slug = $1")
            .bind(slug)
            .execute(&app.db)
            .await
            .unwrap();
        assert_eq!(
            app.send(enter(&cookie, "now", slug)).await.status(),
            StatusCode::OK
        );
        makers.push((id, cookie));
    }
    for n in 0..6 {
        let (voter, _) = app.user(&format!("Voter {n}"), "US").await;
        for (slug, vote) in [("loved", 1i16), ("liked", if n < 2 { -1 } else { 1 })] {
            sqlx::query("insert into votes (user_id, app_id, vote, weight) select $1, id, $3, 1 from apps where slug = $2")
                .bind(voter)
                .bind(slug)
                .bind(vote)
                .execute(&app.db)
                .await
                .unwrap();
        }
    }
    // 18+ entries only for those who see 18+ apps.
    let public = page(&app, "now", None).await;
    assert_eq!(slugs(&public["apps"]), ["loved", "liked", "fresh"]);
    assert_eq!(public["entries"], 3);
    assert_eq!(page(&app, "now", Some(&makers[0].1)).await["entries"], 4);

    let prize = |slug: &str, prize: Value| {
        req(Method::PUT, format!("/v1/admin/jams/now/entries/{slug}"))
            .cookie(&admin)
            .json(json!({ "prize": prize }))
    };
    assert_eq!(
        app.send(prize("fresh", json!("Best newcomer")))
            .await
            .status(),
        StatusCode::OK
    );
    // Said twice, told once.
    assert_eq!(
        app.send(prize("fresh", json!("Best newcomer")))
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        app.send(prize("nothing", json!("x"))).await.status(),
        StatusCode::NOT_FOUND
    );
    let public = page(&app, "now", None).await;
    assert_eq!(slugs(&public["apps"]), ["fresh", "loved", "liked"]);
    assert_eq!(public["apps"][0]["prize"], "Best newcomer");
    let told: Vec<String> =
        sqlx::query_scalar("select title from notifications where user_id = $1")
            .bind(makers[2].0)
            .fetch_all(&app.db)
            .await
            .unwrap();
    assert_eq!(told, ["fresh won in Tiny Jam: Best newcomer"]);
    assert_eq!(
        app.send(prize("fresh", Value::Null)).await.status(),
        StatusCode::OK
    );
    assert_eq!(
        slugs(&page(&app, "now", None).await["apps"]),
        ["loved", "liked", "fresh"]
    );

    // Staff take one out, saying why; it can't come back, and its store page stays.
    let out = |reason: &str| {
        req(Method::POST, "/v1/admin/jams/now/entries/liked/remove")
            .cookie(&admin)
            .json(json!({ "reason": reason }))
    };
    assert_eq!(
        body_json(app.send(out(" ")).await).await["error"]["field"],
        "reason"
    );
    assert_eq!(
        app.send(out("It was made last year.")).await.status(),
        StatusCode::OK
    );
    assert_eq!(
        slugs(&page(&app, "now", None).await["apps"]),
        ["loved", "fresh"]
    );
    let body: String = sqlx::query_scalar("select body from notifications where user_id = $1")
        .bind(makers[0].0)
        .fetch_one(&app.db)
        .await
        .unwrap();
    assert!(body.contains("It was made last year."));
    let res = app.send(enter(&makers[0].1, "now", "liked")).await;
    assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let res = app.send(req(Method::GET, "/v1/apps/liked")).await;
    assert_eq!(res.status(), StatusCode::OK);
}

#[sqlx::test(migrator = "slop_api::MIGRATOR")]
async fn an_entry_skips_the_wait_once_where_staff_say_so(db: PgPool) {
    let app = test_app(db).await;
    let (_, admin) = make_admin(&app, "Ada").await;
    let (mia, cookie) = app.user("Mia", "US").await;
    // Drafts created before the jams start aren't auto-entered yet.
    for slug in ["first", "second"] {
        draft(&app, &cookie, slug).await;
    }
    jam(&app, &admin, "strict", -1, 48, json!({})).await;
    jam(&app, &admin, "easy", -1, 48, json!({ "skip_wait": true })).await;
    // Mia put an app in yesterday, before the jams: she waits.
    listed_with(
        &app,
        mia,
        "before",
        "released",
        "new_listing_at = now() - interval '1 day'",
    )
    .await;
    assert_eq!(list(&app, &cookie, "first").await, StatusCode::CONFLICT);
    // Entering a jam without skip_wait doesn't skip the wait.
    app.send(enter(&cookie, "strict", "first")).await;
    assert_eq!(list(&app, &cookie, "first").await, StatusCode::CONFLICT);
    assert_eq!(
        app.send(enter(&cookie, "easy", "first")).await.status(),
        StatusCode::OK
    );
    assert_eq!(
        list(&app, &cookie, "second").await,
        StatusCode::CONFLICT,
        "not entered"
    );
    assert_eq!(list(&app, &cookie, "first").await, StatusCode::NO_CONTENT);
    assert_eq!(slugs(&page(&app, "easy", None).await["apps"]), ["first"]);

    // Taking it out for another doesn't skip the wait again.
    assert_eq!(
        app.send(leave(&cookie, "easy")).await.status(),
        StatusCode::OK
    );
    assert_eq!(
        app.send(enter(&cookie, "easy", "second")).await.status(),
        StatusCode::OK
    );
    assert_eq!(list(&app, &cookie, "second").await, StatusCode::CONFLICT);

    // Another maker's draft entered in time still goes in just after the jam, not long after.
    let (max, max_cookie) = app.user("Max", "US").await;
    listed_with(
        &app,
        max,
        "max-before",
        "released",
        "new_listing_at = now() - interval '1 day'",
    )
    .await;
    draft(&app, &max_cookie, "max-entry").await;
    // Auto-entered into `easy` on draft creation!
    let ended = |ago: &'static str| {
        let db = app.db.clone();
        async move {
            sqlx::query(sqlx::AssertSqlSafe(format!(
                "update jams set starts_at = now() - interval '20 days', ends_at = now() - interval '{ago}' where slug = 'easy'"
            )))
            .execute(&db)
            .await
            .unwrap();
        }
    };
    ended("8 days").await;
    assert_eq!(
        list(&app, &max_cookie, "max-entry").await,
        StatusCode::CONFLICT
    );
    ended("2 days").await;
    assert_eq!(
        list(&app, &max_cookie, "max-entry").await,
        StatusCode::NO_CONTENT
    );
}

#[sqlx::test(migrator = "slop_api::MIGRATOR")]
async fn staff_run_the_jams(db: PgPool) {
    let app = test_app(db).await;
    let (_, admin) = make_admin(&app, "Ada").await;
    let (mia, cookie) = app.user("Mia", "US").await;
    jam(&app, &admin, "now", -1, 48, json!({})).await;
    let good = json!({
        "title": "New name", "theme": "T", "starts_at": "2027-01-01T00:00:00Z", "ends_at": "2027-01-08T00:00:00Z",
    });
    let put = |body: Value| {
        req(Method::PUT, "/v1/admin/jams/now")
            .cookie(&admin)
            .json(body)
    };
    for (field, value) in [
        ("title", json!("")),
        ("theme", json!("two\nlines")),
        ("prizes", json!([""])),
        ("ends_at", json!("2026-01-01T00:00:00Z")),
        ("slug", json!("other")),
    ] {
        let mut body = good.clone();
        body[field] = value;
        assert_eq!(
            body_json(app.send(put(body)).await).await["error"]["field"],
            field
        );
    }
    let mut twice = good.clone();
    twice["slug"] = json!("now");
    let res = app
        .send(
            req(Method::POST, "/v1/admin/jams")
                .cookie(&admin)
                .json(twice),
        )
        .await;
    assert_eq!(body_json(res).await["error"]["field"], "slug");

    listed_with(&app, mia, "entry", "released", "new_listing_at = now()").await;
    app.send(enter(&cookie, "now", "entry")).await;
    let res = body_json(app.send(put(good)).await).await;
    assert_eq!(res["jams"][0]["title"], "New name");
    assert_eq!(res["jams"][0]["published"], false);
    assert_eq!(res["jams"][0]["entries"][0]["maker"], "Mia");

    let res = app
        .send(req(Method::DELETE, "/v1/admin/jams/now").cookie(&admin))
        .await;
    assert_eq!(body_json(res).await["jams"], json!([]));
    let res = app.send(req(Method::GET, "/v1/apps/entry")).await;
    assert_eq!(res.status(), StatusCode::OK);
    let logged: Vec<String> =
        sqlx::query_scalar("select action from audit_log where action like 'jam.%' order by id")
            .fetch_all(&app.db)
            .await
            .unwrap();
    assert_eq!(logged, ["jam.created", "jam.changed", "jam.removed"]);
}

#[sqlx::test(migrator = "slop_api::MIGRATOR")]
async fn staff_shortlist_contestants_and_winner_badges_show_on_games(db: PgPool) {
    let app = test_app(db).await;
    let (_, admin) = make_admin(&app, "Ada").await;
    let (mia, mia_cookie) = app.user("Mia", "US").await;
    let (_, someone) = app.user("Someone", "US").await;
    jam(
        &app,
        &admin,
        "spring",
        -2,
        48,
        json!({ "title": "Spring AI Jam" }),
    )
    .await;
    listed_with(&app, mia, "pond", "released", "new_listing_at = now()").await;
    assert_eq!(
        app.send(enter(&mia_cookie, "spring", "pond"))
            .await
            .status(),
        StatusCode::OK
    );

    // Non-staff can't shortlist.
    let res = app
        .send(
            req(Method::PUT, "/v1/admin/jams/spring/entries/pond/shortlist")
                .cookie(&someone)
                .json(json!({ "shortlisted": true })),
        )
        .await;
    assert!(res.status().is_client_error());

    // Staff shortlist, then unshortlist; private to staff (never on public jam page, no notification).
    let shortlist = |on: bool| {
        req(Method::PUT, "/v1/admin/jams/spring/entries/pond/shortlist")
            .cookie(&admin)
            .json(json!({ "shortlisted": on }))
    };
    let res = body_json(app.send(shortlist(true)).await).await;
    assert_eq!(res["jams"][0]["entries"][0]["shortlisted"], true);
    assert!(res["jams"][0]["entries"][0]["shortlisted_at"].is_string());
    let public = page(&app, "spring", None).await;
    assert!(public["apps"][0].get("shortlisted").is_none());
    let notices: i64 = sqlx::query_scalar("select count(*) from notifications where user_id = $1")
        .bind(mia)
        .fetch_one(&app.db)
        .await
        .unwrap();
    assert_eq!(notices, 0);

    let res = body_json(app.send(shortlist(false)).await).await;
    assert_eq!(res["jams"][0]["entries"][0]["shortlisted"], false);
    assert_eq!(res["jams"][0]["entries"][0]["shortlisted_at"], Value::Null);

    // Awarding a prize puts the winner badge on the app's store page, catalog tiles, and jam list.
    assert_eq!(
        app.send(
            req(Method::PUT, "/v1/admin/jams/spring/entries/pond")
                .cookie(&admin)
                .json(json!({ "prize": "1st Place" })),
        )
        .await
        .status(),
        StatusCode::OK
    );
    let detail = body_json(app.send(req(Method::GET, "/v1/apps/pond")).await).await;
    assert_eq!(
        detail["jam_prizes"],
        json!([{ "jam_slug": "spring", "jam_title": "Spring AI Jam", "prize": "1st Place" }])
    );
    assert_eq!(detail["jam_prize"], "1st Place");
    let catalog = body_json(app.send(req(Method::GET, "/v1/apps")).await).await;
    assert_eq!(catalog["apps"][0]["jam_prize"], "1st Place");
    let jams_list = body_json(app.send(req(Method::GET, "/v1/jams")).await).await;
    assert_eq!(
        jams_list["jams"][0]["winners"],
        json!([{ "slug": "pond", "title": "pond", "prize": "1st Place" }])
    );

    // Taking the prize back clears the winner badges everywhere.
    assert_eq!(
        app.send(
            req(Method::PUT, "/v1/admin/jams/spring/entries/pond")
                .cookie(&admin)
                .json(json!({ "prize": null })),
        )
        .await
        .status(),
        StatusCode::OK
    );
    let detail = body_json(app.send(req(Method::GET, "/v1/apps/pond")).await).await;
    assert_eq!(detail["jam_prizes"], json!([]));
    assert!(detail.get("jam_prize").is_none());
    let jams_list = body_json(app.send(req(Method::GET, "/v1/jams")).await).await;
    assert_eq!(jams_list["jams"][0]["winners"], json!([]));

    let logged: Vec<String> = sqlx::query_scalar(
        "select action from audit_log where action in ('jam.shortlist', 'jam.unshortlist') order by id",
    )
    .fetch_all(&app.db)
    .await
    .unwrap();
    assert_eq!(logged, ["jam.shortlist", "jam.unshortlist"]);
}
