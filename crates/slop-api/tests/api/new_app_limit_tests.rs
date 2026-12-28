// SPDX-License-Identifier: AGPL-3.0-or-later
//! One new app in the store per maker every two weeks (new_app_limit.rs): what counts and what
//! doesn't, the period staff set, asking to go sooner, and staff's answers.

use crate::*;

// ---------------------------------------------------------------------------------------------
// Helpers

/// A request's status, what was allowed, who answered and their words.
type Answered = (String, Option<String>, Option<String>, Option<String>);

async fn status_of(app: &TestApp, r: Req) -> StatusCode {
    app.send(r).await.status()
}

/// A Coming soon draft `slug` titled `title`, made by the user signed in with `cookie`, through
/// the API: nothing but its maker's turn stops it going in the store.
async fn draft(app: &TestApp, cookie: &str, slug: &str, title: &str) {
    let mut body = new_app(slug);
    body["title"] = json!(title);
    body["stage"] = json!("coming_soon");
    let res = app
        .send(req(Method::POST, "/v1/apps").cookie(cookie).json(body))
        .await;
    assert_eq!(res.status(), StatusCode::CREATED, "{slug}");
}

fn list(slug: &str, cookie: &str) -> Req {
    req(Method::POST, format!("/v1/apps/{slug}/list")).cookie(cookie)
}

/// The refusal has its own code the website catches, and says what to do.
async fn assert_waits(res: Response) -> String {
    assert_eq!(res.status(), StatusCode::CONFLICT);
    let body = body_json(res).await;
    assert_eq!(body["error"]["code"], "new_app_wait", "{body}");
    body["error"]["message"].as_str().unwrap().to_string()
}

async fn mine(app: &TestApp, cookie: &str) -> Value {
    let res = app
        .send(req(Method::GET, "/v1/me/new-app-limit").cookie(cookie))
        .await;
    assert_eq!(res.status(), StatusCode::OK);
    body_json(res).await
}

/// The same view, asked about putting one app in the store.
async fn mine_for(app: &TestApp, cookie: &str, slug: &str) -> (StatusCode, Value) {
    let res = app
        .send(req(Method::GET, format!("/v1/me/new-app-limit?app={slug}")).cookie(cookie))
        .await;
    (res.status(), body_json(res).await)
}

fn ask(cookie: &str, reason: &str) -> Req {
    req(Method::POST, "/v1/me/new-app-limit/request")
        .cookie(cookie)
        .json(json!({ "reason": reason }))
}

async fn admin_view(app: &TestApp, admin: &str) -> Value {
    let res = app
        .send(req(Method::GET, "/v1/admin/new-app-limit").cookie(admin))
        .await;
    assert_eq!(res.status(), StatusCode::OK);
    body_json(res).await
}

fn set_days(admin: &str, days: i64) -> Req {
    req(Method::PUT, "/v1/admin/new-app-limit")
        .cookie(admin)
        .json(json!({ "days": days }))
}

fn answer(admin: &str, id: &Value, allow: &str, note: &str) -> Req {
    req(
        Method::POST,
        format!("/v1/admin/new-app-limit/requests/{}", id.as_str().unwrap()),
    )
    .cookie(admin)
    .json(json!({ "allow": allow, "note": note }))
}

fn set_account(admin: &str, user: Uuid, allow: &str, note: &str) -> Req {
    req(Method::PUT, format!("/v1/admin/users/{user}/new-app-limit"))
        .cookie(admin)
        .json(json!({ "allow": allow, "note": note }))
}

/// The app's first time in the store was `ago` (a Postgres interval) before now.
async fn listed_ago(app: &TestApp, slug: &str, ago: &str) {
    sqlx::query("update apps set new_listing_at = now() - $2::interval where slug = $1")
        .bind(slug)
        .bind(ago)
        .execute(&app.db)
        .await
        .unwrap();
}

async fn notices(app: &TestApp, user: Uuid) -> Vec<(String, String, String)> {
    sqlx::query_as(
        "select title, body, link from notifications where user_id = $1 order by created_at",
    )
    .bind(user)
    .fetch_all(&app.db)
    .await
    .unwrap()
}

async fn audited(app: &TestApp, action: &str) -> Vec<(String, String, Value)> {
    sqlx::query_as("select actor, subject, detail from audit_log where action = $1 order by at")
        .bind(action)
        .fetch_all(&app.db)
        .await
        .unwrap()
}

fn at(v: &Value) -> OffsetDateTime {
    OffsetDateTime::parse(v.as_str().unwrap(), &Rfc3339).unwrap()
}

// ---------------------------------------------------------------------------------------------
// The rule

/// A maker's first app goes in the store; their second waits 14 days from it, to the minute, and
/// the refusal, their view and what's left all say until when. It's per maker, and the second
/// one going in starts the wait again.
#[sqlx::test(migrator = "slop_api::MIGRATOR")]
async fn a_makers_next_new_app_waits_two_weeks(db: PgPool) {
    let app = test_app(db).await;
    let (_, maker) = app.user("Mia Maker", "US").await;
    let (_, other) = app.user("Otto Other", "US").await;
    draft(&app, &maker, "first", "First Game").await;
    draft(&app, &maker, "second", "Second Game").await;
    draft(&app, &maker, "third", "Third Game").await;
    draft(&app, &other, "theirs", "Their Game").await;
    assert_eq!(
        mine(&app, &maker).await,
        json!({ "days": 14, "lifted": false, "counts": true, "wait": null, "request": null, "can_ask_at": null })
    );

    assert_eq!(
        status_of(&app, list("first", &maker)).await,
        StatusCode::NO_CONTENT
    );
    let said = assert_waits(app.send(list("second", &maker)).await).await;
    assert!(
        said.starts_with(
            "You can put one new app in the store every 14 days. Your last was First Game, on "
        ),
        "{said}"
    );
    assert!(
        said.ends_with(
            "Updates to apps already in the store aren't limited. To go sooner, ask SLAPorSLOP staff from Your apps on the website."
        ),
        "{said}"
    );
    let status: String = sqlx::query_scalar("select status::text from apps where slug = 'second'")
        .fetch_one(&app.db)
        .await
        .unwrap();
    assert_eq!(status, "draft");

    let view = mine(&app, &maker).await;
    assert_eq!(view["wait"]["slug"], "first");
    assert_eq!(view["wait"]["title"], "First Game");
    assert_eq!(
        at(&view["wait"]["until"]) - at(&view["wait"]["since"]),
        time::Duration::days(14)
    );
    let steps = body_json(
        app.send(req(Method::GET, "/v1/me/next-steps").cookie(&maker))
            .await,
    )
    .await;
    let waiting: Vec<&Value> = steps["steps"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| {
            s["what"]
                .as_str()
                .unwrap()
                .contains("is ready for the store, but has to wait")
        })
        .collect();
    assert_eq!(waiting.len(), 2, "{steps}");
    assert!(
        waiting
            .iter()
            .all(|s| s["who"] == "you" && s["link"].as_str().unwrap().ends_with("/publish")),
        "{steps}"
    );

    // Asked about one app: a draft waits, the one that's in doesn't, and only its maker can ask.
    let (status, about) = mine_for(&app, &maker, "second").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(about["wait"]["slug"], "first");
    assert_eq!(about["counts"], true);
    let (_, about) = mine_for(&app, &maker, "first").await;
    assert_eq!(
        about,
        json!({ "days": 14, "lifted": false, "counts": false, "wait": null, "request": null, "can_ask_at": null })
    );
    assert_eq!(
        mine_for(&app, &maker, "theirs").await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        mine_for(&app, &maker, "no-such-app").await.0,
        StatusCode::NOT_FOUND
    );

    // Someone else's turn is their own.
    assert_eq!(mine(&app, &other).await["wait"], Value::Null);
    assert_eq!(
        status_of(&app, list("theirs", &other)).await,
        StatusCode::NO_CONTENT
    );

    // A minute short of 14 days it still waits; once they're up, it goes in.
    listed_ago(&app, "first", "14 days -1 minute").await;
    assert_waits(app.send(list("second", &maker)).await).await;
    listed_ago(&app, "first", "14 days 1 minute").await;
    assert_eq!(mine(&app, &maker).await["wait"], Value::Null);
    assert_eq!(
        status_of(&app, list("second", &maker)).await,
        StatusCode::NO_CONTENT
    );
    let said = assert_waits(app.send(list("third", &maker)).await).await;
    assert!(said.contains("Your last was Second Game"), "{said}");
    assert_eq!(mine(&app, &maker).await["wait"]["slug"], "second");
    let listed: Vec<(String, Value)> = sqlx::query_as(
        "select subject, detail from audit_log where action = 'app.list' order by at",
    )
    .fetch_all(&app.db)
    .await
    .unwrap();
    assert_eq!(
        listed.iter().map(|l| l.0.as_str()).collect::<Vec<_>>(),
        ["first", "theirs", "second"]
    );
}

/// Not new, so never waiting: a dedicated server (which doesn't count against the next app
/// either), an app that has been in the store before, and anything from staff's own accounts.
#[sqlx::test(migrator = "slop_api::MIGRATOR")]
async fn servers_apps_that_were_in_before_and_staff_never_wait(db: PgPool) {
    let app = test_app(db).await;
    let (maker_id, maker) = app.user("Mia Maker", "US").await;
    draft(&app, &maker, "first", "First Game").await;
    draft(&app, &maker, "first-server", "First Game Server").await;
    draft(&app, &maker, "old", "Old Game").await;
    draft(&app, &maker, "next", "Next Game").await;
    sqlx::query(
        "update apps set branch_kind = 'server', parent_app_id = (select id from apps where slug = 'first')
         where slug = 'first-server'",
    )
    .execute(&app.db)
    .await
    .unwrap();
    assert_eq!(
        status_of(&app, list("first", &maker)).await,
        StatusCode::NO_CONTENT
    );
    assert_waits(app.send(list("next", &maker)).await).await;

    // Its dedicated server goes in the same day, and doesn't take a turn.
    let (_, about) = mine_for(&app, &maker, "first-server").await;
    assert_eq!(about["wait"], Value::Null);
    assert_eq!(about["counts"], false);
    assert_eq!(
        status_of(&app, list("first-server", &maker)).await,
        StatusCode::NO_CONTENT
    );
    // An app that went in the store a year ago and is a draft again isn't new.
    listed_ago(&app, "old", "1 year").await;
    assert_eq!(
        status_of(&app, list("old", &maker)).await,
        StatusCode::NO_CONTENT
    );
    let kept: bool = sqlx::query_scalar(
        "select new_listing_at < now() - interval '11 months' from apps where slug = 'old'",
    )
    .fetch_one(&app.db)
    .await
    .unwrap();
    assert!(kept, "the first time stays");

    // With the game's own wait over, the server (in since today) isn't what the next waits for.
    listed_ago(&app, "first", "15 days").await;
    assert_eq!(mine(&app, &maker).await["wait"], Value::Null);
    assert_eq!(
        status_of(&app, list("next", &maker)).await,
        StatusCode::NO_CONTENT
    );
    let stamped: i64 = sqlx::query_scalar(
        "select count(*) from apps where maker_id = $1 and new_listing_at is not null",
    )
    .bind(maker_id)
    .fetch_one(&app.db)
    .await
    .unwrap();
    assert_eq!(stamped, 4);

    // Staff's own accounts.
    let (_, admin) = make_admin(&app, "Ada Admin").await;
    draft(&app, &admin, "staff-one", "Staff One").await;
    draft(&app, &admin, "staff-two", "Staff Two").await;
    for slug in ["staff-one", "staff-two"] {
        assert_eq!(
            status_of(&app, list(slug, &admin)).await,
            StatusCode::NO_CONTENT
        );
    }
    let view = mine(&app, &admin).await;
    assert_eq!(view["lifted"], true);
    assert_eq!(view["wait"], Value::Null);
}

/// Asking for a private app to go public is a new app too: it waits its maker's turn, and takes
/// it from the asking. Taking the request back gives the turn back.
#[sqlx::test(migrator = "slop_api::MIGRATOR")]
async fn making_a_private_app_public_takes_the_makers_turn(db: PgPool) {
    let app = test_app(db).await;
    let (_, maker) = app.user("Mia Maker", "US").await;
    let private = |slug: &'static str| {
        let mut body = new_app(slug);
        body["visibility"] = json!("private");
        req(Method::POST, "/v1/apps").cookie(&maker).json(body)
    };
    let make_public = |method: Method, slug: &str| {
        req(method, format!("/v1/apps/{slug}/make-public")).cookie(&maker)
    };
    for slug in ["tool", "other-tool"] {
        assert_eq!(status_of(&app, private(slug)).await, StatusCode::CREATED);
    }
    draft(&app, &maker, "game", "Game").await;

    assert_eq!(
        status_of(&app, make_public(Method::POST, "tool")).await,
        StatusCode::NO_CONTENT
    );
    let view = mine(&app, &maker).await;
    assert_eq!(view["wait"]["slug"], "tool");
    assert_waits(app.send(list("game", &maker)).await).await;
    assert_waits(app.send(make_public(Method::POST, "other-tool")).await).await;
    let asked: bool = sqlx::query_scalar(
        "select public_requested_at is not null from apps where slug = 'other-tool'",
    )
    .fetch_one(&app.db)
    .await
    .unwrap();
    assert!(!asked);
    // Asking twice for the same app is no second turn.
    assert_eq!(
        status_of(&app, make_public(Method::POST, "tool")).await,
        StatusCode::NO_CONTENT
    );

    assert_eq!(
        status_of(&app, make_public(Method::DELETE, "tool")).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(mine(&app, &maker).await["wait"], Value::Null);
    assert_eq!(
        status_of(&app, list("game", &maker)).await,
        StatusCode::NO_CONTENT
    );
    assert_waits(app.send(make_public(Method::POST, "tool")).await).await;

    // Taking back a request that was never made leaves an app in the store counted.
    assert_eq!(
        status_of(
            &app,
            req(Method::DELETE, "/v1/apps/game/make-public").cookie(&maker)
        )
        .await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(mine(&app, &maker).await["wait"]["slug"], "game");
}

/// Two of a maker's drafts sent to the store at the same moment: one goes in.
#[sqlx::test(migrator = "slop_api::MIGRATOR")]
async fn two_at_once_cant_both_go_in(db: PgPool) {
    let app = test_app(db).await;
    let (_, maker) = app.user("Mia Maker", "US").await;
    draft(&app, &maker, "first", "First Game").await;
    draft(&app, &maker, "second", "Second Game").await;
    let (a, b) = tokio::join!(
        app.send(list("first", &maker)),
        app.send(list("second", &maker))
    );
    let mut statuses = [a.status(), b.status()];
    statuses.sort();
    assert_eq!(statuses, [StatusCode::NO_CONTENT, StatusCode::CONFLICT]);
    let listed: i64 = sqlx::query_scalar("select count(*) from apps where status = 'listed'")
        .fetch_one(&app.db)
        .await
        .unwrap();
    assert_eq!(listed, 1);
}

/// Staff set the days: waits already running follow, and 0 switches the limit off. Only staff see
/// the setting, only reviewers and up change it or answer makers, and it's in the audit log.
#[sqlx::test(migrator = "slop_api::MIGRATOR")]
async fn staff_set_the_days_between_new_apps(db: PgPool) {
    let app = test_app(db).await;
    let (admin_id, admin) = make_admin(&app, "Ada Admin").await;
    let (support_id, support) = make_admin(&app, "Sue Support").await;
    sqlx::query("delete from staff_roles where user_id = $1")
        .bind(support_id)
        .execute(&app.db)
        .await
        .unwrap();
    sqlx::query(
        "insert into staff_roles (user_id, role, granted_by) values ($1, 'support', 'test')",
    )
    .bind(support_id)
    .execute(&app.db)
    .await
    .unwrap();
    let (maker_id, maker) = app.user("Mia Maker", "US").await;
    for (slug, title) in [
        ("first", "First Game"),
        ("second", "Second Game"),
        ("third", "Third Game"),
    ] {
        draft(&app, &maker, slug, title).await;
    }
    assert_eq!(
        status_of(&app, list("first", &maker)).await,
        StatusCode::NO_CONTENT
    );
    listed_ago(&app, "first", "8 days").await;
    assert_waits(app.send(list("second", &maker)).await).await;

    // Nobody but staff.
    let some_request = json!(Uuid::now_v7().to_string());
    for r in [
        req(Method::GET, "/v1/admin/new-app-limit").cookie(&maker),
        set_days(&maker, 0),
        answer(&maker, &some_request, "once", ""),
        set_account(&maker, maker_id, "always", ""),
        req(Method::GET, "/v1/admin/new-app-limit"),
    ] {
        let status = status_of(&app, r).await;
        assert!(
            status == StatusCode::NOT_FOUND || status == StatusCode::UNAUTHORIZED,
            "{status}"
        );
    }
    // Support staff read it; they don't decide.
    let view = admin_view(&app, &support).await;
    assert_eq!(view["days"], 14);
    assert_eq!(view["requests"], json!([]));
    assert_eq!(view["lifted"], json!([]));
    for r in [
        set_days(&support, 0),
        answer(&support, &some_request, "once", ""),
        set_account(&support, maker_id, "always", ""),
    ] {
        assert_eq!(status_of(&app, r).await, StatusCode::FORBIDDEN);
    }
    for days in [-1, 366] {
        let res = app.send(set_days(&admin, days)).await;
        assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY, "{days}");
        assert_eq!(body_json(res).await["error"]["field"], "days");
    }
    let lifted: bool =
        sqlx::query_scalar("select new_app_limit_off_at is not null from users where id = $1")
            .bind(maker_id)
            .fetch_one(&app.db)
            .await
            .unwrap();
    assert!(!lifted);

    // A week: the wait that was running is over.
    let res = app.send(set_days(&admin, 7)).await;
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(body_json(res).await["days"], 7);
    assert_eq!(
        mine(&app, &maker).await,
        json!({ "days": 7, "lifted": false, "counts": true, "wait": null, "request": null, "can_ask_at": null })
    );
    assert_eq!(
        status_of(&app, list("second", &maker)).await,
        StatusCode::NO_CONTENT
    );
    let said = assert_waits(app.send(list("third", &maker)).await).await;
    assert!(said.contains("every 7 days"), "{said}");

    // Off.
    assert_eq!(status_of(&app, set_days(&admin, 0)).await, StatusCode::OK);
    assert_eq!(mine(&app, &maker).await["days"], 0);
    assert_eq!(
        status_of(&app, list("third", &maker)).await,
        StatusCode::NO_CONTENT
    );
    let set = audited(&app, "new_app_limit.set").await;
    assert_eq!(set.len(), 2);
    assert!(set[0].0.contains("Ada Admin"), "{}", set[0].0);
    assert_eq!(set[0].2, json!({ "days": 7 }));
    assert_eq!(set[1].2, json!({ "days": 0 }));
    let by: Option<Uuid> = sqlx::query_scalar("select updated_by from new_app_limit")
        .fetch_one(&app.db)
        .await
        .unwrap();
    assert_eq!(by, Some(admin_id));
}

// ---------------------------------------------------------------------------------------------
// Asking to go sooner

/// A maker who is waiting asks staff once, saying why; the staff who can answer are told and see
/// it with what they need to decide. The maker can take it back.
#[sqlx::test(migrator = "slop_api::MIGRATOR")]
async fn a_waiting_maker_asks_to_go_sooner(db: PgPool) {
    let app = test_app(db).await;
    let (admin_id, admin) = make_admin(&app, "Ada Admin").await;
    let (maker_id, maker) = app.user("Mia Maker", "US").await;
    draft(&app, &maker, "first", "First Game").await;
    draft(&app, &maker, "second", "Second Game").await;

    // Nothing to ask for yet.
    let res = app.send(ask(&maker, "I have two ready.")).await;
    assert_eq!(res.status(), StatusCode::CONFLICT);
    assert_eq!(
        body_json(res).await["error"]["message"],
        "You can put a new app in the store now: there's nothing to ask for."
    );
    assert_eq!(
        status_of(&app, list("first", &maker)).await,
        StatusCode::NO_CONTENT
    );
    for reason in ["", "   ", &*"x".repeat(2001)] {
        let res = app.send(ask(&maker, reason)).await;
        assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(body_json(res).await["error"]["field"], "reason");
    }

    let res = app
        .send(ask(
            &maker,
            "  Second Game is the sequel: they launch together.  ",
        ))
        .await;
    assert_eq!(res.status(), StatusCode::OK);
    let view = body_json(res).await;
    assert_eq!(view["wait"]["slug"], "first");
    assert_eq!(view["request"]["status"], "open");
    assert_eq!(
        view["request"]["reason"],
        "Second Game is the sequel: they launch together."
    );
    assert_eq!(view["request"]["note"], Value::Null);
    assert_eq!(view["can_ask_at"], Value::Null);
    let res = app.send(ask(&maker, "And again.")).await;
    assert_eq!(res.status(), StatusCode::CONFLICT);
    assert_eq!(
        body_json(res).await["error"]["message"],
        "Your request is still waiting for an answer."
    );
    // Asking changes nothing by itself.
    assert_waits(app.send(list("second", &maker)).await).await;

    let told = notices(&app, admin_id).await;
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(
        told[0].0,
        "A maker asks to put a new app in the store sooner"
    );
    assert!(
        told[0]
            .1
            .starts_with("Mia Maker: their next new app waits until "),
        "{}",
        told[0].1
    );
    assert_eq!(told[0].2, "/admin?tab=queue&box=newapps");

    let staff = admin_view(&app, &admin).await;
    let asked = &staff["requests"];
    assert_eq!(asked.as_array().unwrap().len(), 1, "{staff}");
    assert_eq!(asked[0]["id"], view["request"]["id"]);
    assert_eq!(asked[0]["user_id"], json!(maker_id.to_string()));
    assert_eq!(asked[0]["maker"], "Mia Maker");
    assert_eq!(
        asked[0]["reason"],
        "Second Game is the sequel: they launch together."
    );
    assert_eq!(asked[0]["apps_in_store"], 1);
    assert_eq!(asked[0]["allowed_before"], 0);
    assert_eq!(asked[0]["declined_before"], 0);
    assert_eq!(asked[0]["last_app"]["slug"], "first");
    assert_eq!(asked[0]["last_app"]["title"], "First Game");
    assert_eq!(asked[0]["until"], view["wait"]["until"]);

    // Taken back: gone from both sides, and they can ask again.
    let res = app
        .send(req(Method::DELETE, "/v1/me/new-app-limit/request").cookie(&maker))
        .await;
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(body_json(res).await["request"], Value::Null);
    assert_eq!(admin_view(&app, &admin).await["requests"], json!([]));
    assert_eq!(
        status_of(&app, answer(&admin, &view["request"]["id"], "once", "")).await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        status_of(&app, ask(&maker, "They launch together.")).await,
        StatusCode::OK
    );
}

/// Staff say no (with a reason the maker reads; they can ask again a day later), or allow one
/// more: the maker is told, the next app goes in, and the one after waits from it.
#[sqlx::test(migrator = "slop_api::MIGRATOR")]
async fn staff_turn_a_request_down_or_allow_one_more(db: PgPool) {
    let app = test_app(db).await;
    let (_, admin) = make_admin(&app, "Ada Admin").await;
    let (maker_id, maker) = app.user("Mia Maker", "US").await;
    for (slug, title) in [
        ("first", "First Game"),
        ("second", "Second Game"),
        ("third", "Third Game"),
    ] {
        draft(&app, &maker, slug, title).await;
    }
    assert_eq!(
        status_of(&app, list("first", &maker)).await,
        StatusCode::NO_CONTENT
    );
    let view = body_json(app.send(ask(&maker, "They launch together.")).await).await;
    let first_ask = view["request"]["id"].clone();

    // No needs a reason.
    for note in ["", "  "] {
        let res = app.send(answer(&admin, &first_ask, "no", note)).await;
        assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(body_json(res).await["error"]["field"], "note");
    }
    assert_eq!(
        status_of(&app, answer(&admin, &first_ask, "maybe", "Something else.")).await,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        status_of(
            &app,
            answer(
                &admin,
                &first_ask,
                "no",
                " Three in a month is a lot: space them out. "
            )
        )
        .await,
        StatusCode::NO_CONTENT
    );
    let view = mine(&app, &maker).await;
    assert_eq!(view["wait"]["slug"], "first");
    assert_eq!(view["request"]["status"], "declined");
    assert_eq!(
        view["request"]["note"],
        "Three in a month is a lot: space them out."
    );
    assert_eq!(
        at(&view["can_ask_at"]) - at(&view["request"]["decided_at"]),
        time::Duration::days(1)
    );
    assert_waits(app.send(list("second", &maker)).await).await;
    let told = notices(&app, maker_id).await;
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(told[0].0, "Your next new app still waits");
    assert!(
        told[0].1.starts_with(
            "Three in a month is a lot: space them out.\n\nIt can go in the store from "
        ),
        "{}",
        told[0].1
    );
    assert!(
        told[0].1.ends_with("You can ask again a day from now."),
        "{}",
        told[0].1
    );
    assert_eq!(told[0].2, "/publish");
    // Answered once.
    assert_eq!(
        status_of(&app, answer(&admin, &first_ask, "once", "")).await,
        StatusCode::NOT_FOUND
    );

    // Not again the same day; the day after, yes.
    let res = app.send(ask(&maker, "Please?")).await;
    assert_eq!(res.status(), StatusCode::CONFLICT);
    assert_eq!(
        body_json(res).await["error"]["message"],
        "You can ask again a day after the last answer."
    );
    sqlx::query("update new_app_requests set decided_at = decided_at - interval '25 hours'")
        .execute(&app.db)
        .await
        .unwrap();
    assert_eq!(mine(&app, &maker).await["can_ask_at"], Value::Null);
    let view = body_json(
        app.send(ask(&maker, "The sequel is a free add-on story."))
            .await,
    )
    .await;
    assert_eq!(view["request"]["status"], "open");
    let staff = admin_view(&app, &admin).await;
    assert_eq!(staff["requests"][0]["declined_before"], 1);

    // One more.
    assert_eq!(
        status_of(&app, answer(&admin, &view["request"]["id"], "once", "")).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        mine(&app, &maker).await,
        json!({ "days": 14, "lifted": false, "counts": true, "wait": null, "request": null, "can_ask_at": null })
    );
    let told = notices(&app, maker_id).await;
    assert_eq!(told.len(), 2, "{told:?}");
    assert_eq!(told[1].0, "You can put a new app in the store now");
    assert_eq!(
        told[1].1,
        "SLAPorSLOP staff allowed one more ahead of the wait. The one after it waits 14 days from when this one goes in."
    );
    assert_eq!(admin_view(&app, &admin).await["requests"], json!([]));
    assert_eq!(
        status_of(&app, list("second", &maker)).await,
        StatusCode::NO_CONTENT
    );
    let said = assert_waits(app.send(list("third", &maker)).await).await;
    assert!(said.contains("Your last was Second Game"), "{said}");

    let rows: Vec<Answered> = sqlx::query_as(
        "select status, allowed, decided_by, note from new_app_requests order by created_at",
    )
    .fetch_all(&app.db)
    .await
    .unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(
        (rows[0].0.as_str(), rows[0].1.as_deref()),
        ("declined", None)
    );
    assert_eq!(
        (
            rows[1].0.as_str(),
            rows[1].1.as_deref(),
            rows[1].3.as_deref()
        ),
        ("allowed", Some("once"), None)
    );
    assert!(
        rows.iter()
            .all(|r| r.2.as_deref().unwrap().contains("Ada Admin")),
        "{rows:?}"
    );
    let declined = audited(&app, "new_app_limit.decline").await;
    assert_eq!(declined.len(), 1);
    assert!(declined[0].0.contains("Ada Admin"));
    assert_eq!(declined[0].1, maker_id.to_string());
    assert_eq!(
        declined[0].2,
        json!({ "request": first_ask, "note": "Three in a month is a lot: space them out." })
    );
    let allowed = audited(&app, "new_app_limit.allow_once").await;
    assert_eq!(allowed.len(), 1);
    assert_eq!(allowed[0].2["request"], view["request"]["id"]);
}

/// Staff lift the limit for an account (answering a request, or without one) and can put it
/// back; allowing an account one more answers its open request.
#[sqlx::test(migrator = "slop_api::MIGRATOR")]
async fn staff_lift_the_limit_for_an_account_and_put_it_back(db: PgPool) {
    let app = test_app(db).await;
    let (_, admin) = make_admin(&app, "Ada Admin").await;
    let (maker_id, maker) = app.user("Mia Maker", "US").await;
    let (jam_id, jam) = app.user("Jay Jamhost", "US").await;
    for slug in ["first", "second", "third", "fourth"] {
        draft(&app, &maker, slug, &format!("The {slug}")).await;
    }
    draft(&app, &jam, "jam-one", "Jam One").await;
    draft(&app, &jam, "jam-two", "Jam Two").await;
    draft(&app, &jam, "jam-three", "Jam Three").await;
    assert_eq!(
        status_of(&app, list("first", &maker)).await,
        StatusCode::NO_CONTENT
    );
    let view = body_json(app.send(ask(&maker, "I port a game a week.")).await).await;
    assert_eq!(
        status_of(
            &app,
            answer(
                &admin,
                &view["request"]["id"],
                "always",
                "Thanks for the ports."
            )
        )
        .await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        mine(&app, &maker).await,
        json!({ "days": 14, "lifted": true, "counts": true, "wait": null, "request": null, "can_ask_at": null })
    );
    for slug in ["second", "third"] {
        assert_eq!(
            status_of(&app, list(slug, &maker)).await,
            StatusCode::NO_CONTENT
        );
    }
    let told = notices(&app, maker_id).await;
    assert_eq!(told[0].0, "No wait between your new apps");
    assert_eq!(
        told[0].1,
        "Thanks for the ports.\n\nSLAPorSLOP staff lifted the limit on new apps for your account: put them in the store when they're ready."
    );

    // Without a request, by account.
    assert_eq!(
        status_of(&app, set_account(&admin, jam_id, "always", "")).await,
        StatusCode::NO_CONTENT
    );
    let staff = admin_view(&app, &admin).await;
    let lifted: Vec<&str> = staff["lifted"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["name"].as_str().unwrap())
        .collect();
    assert_eq!(lifted, ["Jay Jamhost", "Mia Maker"], "newest first");
    assert_eq!(staff["lifted"][1]["user_id"], json!(maker_id.to_string()));
    assert_eq!(audited(&app, "new_app_limit.lift").await.len(), 2);

    // Back on: the wait counts from the newest again.
    assert_eq!(
        status_of(
            &app,
            set_account(&admin, maker_id, "no", "The ports stopped being ports.")
        )
        .await,
        StatusCode::NO_CONTENT
    );
    let view = mine(&app, &maker).await;
    assert_eq!(view["lifted"], false);
    assert_eq!(view["wait"]["slug"], "third");
    assert_waits(app.send(list("fourth", &maker)).await).await;
    let told = notices(&app, maker_id).await;
    let last = told.last().unwrap();
    assert_eq!(
        last.0,
        "The wait between new apps applies to your account again"
    );
    assert_eq!(
        last.1,
        "The ports stopped being ports.\n\nYou can put one new app in the store every 14 days."
    );
    let restored = audited(&app, "new_app_limit.restore").await;
    assert_eq!(restored.len(), 1);
    assert_eq!(restored[0].1, maker_id.to_string());
    assert_eq!(
        admin_view(&app, &admin).await["lifted"]
            .as_array()
            .unwrap()
            .len(),
        1
    );

    // One more for an account that asked answers its request; putting the limit back on an
    // account leaves a request open.
    assert_eq!(
        status_of(&app, set_account(&admin, jam_id, "no", "")).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        status_of(&app, list("jam-one", &jam)).await,
        StatusCode::NO_CONTENT
    );
    let view = body_json(app.send(ask(&jam, "Jam week.")).await).await;
    assert_eq!(
        status_of(&app, set_account(&admin, jam_id, "no", "")).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(mine(&app, &jam).await["request"]["status"], "open");
    assert_eq!(
        status_of(&app, set_account(&admin, jam_id, "once", "")).await,
        StatusCode::NO_CONTENT
    );
    let (status, allowed): (String, Option<String>) =
        sqlx::query_as("select status, allowed from new_app_requests where id = $1::uuid")
            .bind(view["request"]["id"].as_str().unwrap())
            .fetch_one(&app.db)
            .await
            .unwrap();
    assert_eq!(
        (status.as_str(), allowed.as_deref()),
        ("allowed", Some("once"))
    );
    assert_eq!(
        status_of(&app, list("jam-two", &jam)).await,
        StatusCode::NO_CONTENT
    );
    assert_waits(app.send(list("jam-three", &jam)).await).await;

    // No such account, and a closed one.
    assert_eq!(
        status_of(&app, set_account(&admin, Uuid::now_v7(), "once", "")).await,
        StatusCode::NOT_FOUND
    );
    sqlx::query("update users set closed_at = now() where id = $1")
        .bind(jam_id)
        .execute(&app.db)
        .await
        .unwrap();
    assert_eq!(
        status_of(&app, set_account(&admin, jam_id, "always", "")).await,
        StatusCode::NOT_FOUND
    );
}

/// An AI agent can't ask for its maker (the route isn't one a token may call, and refuses agents
/// itself); its what's-left tells it about the wait, in words it can pass on.
#[sqlx::test(migrator = "slop_api::MIGRATOR")]
async fn agents_cant_ask_and_are_told_about_the_wait(db: PgPool) {
    let app = test_app(db).await;
    let (_, maker) = app.user("Mia Maker", "US").await;
    draft(&app, &maker, "first", "First Game").await;
    draft(&app, &maker, "second", "Second Game").await;
    assert_eq!(
        status_of(&app, list("first", &maker)).await,
        StatusCode::NO_CONTENT
    );
    let res = app
        .send(
            req(Method::POST, "/v1/me/maker-tokens")
                .cookie(&maker)
                .json(json!({ "name": "Agent", "scope": "publish" })),
        )
        .await;
    assert_eq!(res.status(), StatusCode::CREATED);
    let token = format!(
        "Bearer {}",
        body_json(res).await["secret"].as_str().unwrap()
    );
    let res = app
        .send(
            req(Method::POST, "/v1/me/new-app-limit/request")
                .header("authorization", token.clone())
                .json(json!({ "reason": "My maker is busy." })),
        )
        .await;
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
    let asked: i64 = sqlx::query_scalar("select count(*) from new_app_requests")
        .fetch_one(&app.db)
        .await
        .unwrap();
    assert_eq!(asked, 0);
    let steps = body_json(
        app.send(req(Method::GET, "/v1/me/next-steps").header("authorization", token))
            .await,
    )
    .await;
    let step = steps["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["what"].as_str().unwrap().contains("has to wait"))
        .unwrap_or_else(|| panic!("{steps}"));
    let what = step["what"].as_str().unwrap();
    assert!(
        what.contains(
            "You can put one new app in the store every 14 days. Your last was First Game, on "
        ) && what.contains("ask SLAPorSLOP staff from Your apps on the website"),
        "{what}"
    );
}

/// Five asks a day.
#[sqlx::test(migrator = "slop_api::MIGRATOR")]
async fn asking_is_limited(db: PgPool) {
    let app = test_app(db).await;
    let (_, maker) = app.user("Mia Maker", "US").await;
    for _ in 0..5 {
        assert_eq!(
            status_of(&app, ask(&maker, "Please.")).await,
            StatusCode::CONFLICT
        );
    }
    assert_eq!(
        status_of(&app, ask(&maker, "Please.")).await,
        StatusCode::TOO_MANY_REQUESTS
    );
}

/// Closing the account deletes what the maker wrote to staff; their data export has it until
/// then, without the staff member's name.
#[sqlx::test(migrator = "slop_api::MIGRATOR")]
async fn requests_are_in_the_export_and_go_with_the_account(db: PgPool) {
    let app = test_app(db).await;
    let (_, admin) = make_admin(&app, "Ada Admin").await;
    let (maker_id, maker) = app.user("Mia Maker", "US").await;
    draft(&app, &maker, "first", "First Game").await;
    assert_eq!(
        status_of(&app, list("first", &maker)).await,
        StatusCode::NO_CONTENT
    );
    let view = body_json(app.send(ask(&maker, "They launch together.")).await).await;
    assert_eq!(
        status_of(
            &app,
            answer(&admin, &view["request"]["id"], "no", "Not this time.")
        )
        .await,
        StatusCode::NO_CONTENT
    );
    let export = body_json(
        app.send(req(Method::GET, "/v1/me/export").cookie(&maker))
            .await,
    )
    .await;
    let mine = &export["new_app_requests"];
    assert_eq!(mine.as_array().unwrap().len(), 1, "{mine}");
    assert_eq!(mine[0]["reason"], "They launch together.");
    assert_eq!(mine[0]["note"], "Not this time.");
    assert!(mine[0].get("decided_by").is_none(), "{mine}");
    assert!(mine[0].get("user_id").is_none(), "{mine}");

    slop_api::account::close_account(&app.db, maker_id, "test")
        .await
        .unwrap();
    let left: i64 = sqlx::query_scalar("select count(*) from new_app_requests")
        .fetch_one(&app.db)
        .await
        .unwrap();
    assert_eq!(left, 0);
}
