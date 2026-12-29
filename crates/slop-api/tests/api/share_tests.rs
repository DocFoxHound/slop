// SPDX-License-Identifier: AGPL-3.0-or-later
//! Link previews, search engines and the rating badge (share.rs).

use crate::*;

/// The app serving a small website, at `site`.
async fn website(db: PgPool, site: &str) -> TestApp {
    let dir = std::env::temp_dir().join(format!("slop-share-test-{}", Uuid::now_v7()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("index.html"),
        "<!doctype html><head><title>SLAPorSLOP</title></head><div id=\"root\"></div>",
    )
    .unwrap();
    std::fs::write(dir.join("logo.svg"), "<svg/>").unwrap();
    test_app_with(db, |config| {
        config.public_url = site.parse().unwrap();
        config.web_dir = Some(dir);
        config.payments.simulated = true;
    })
    .await
}

const LIVE: &str = "https://slaporslop.games";

async fn text(res: Response) -> String {
    String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap()
}

async fn get(app: &TestApp, path: &str) -> String {
    let res = app.send(req(Method::GET, path)).await;
    assert_eq!(res.status(), StatusCode::OK, "{path}");
    text(res).await
}

async fn votes(app: &TestApp, slug: &str, up: i32, down: i32) {
    for n in 0..up + down {
        let (voter, _) = app.user(&format!("Voter {n}"), "US").await;
        sqlx::query("insert into votes (user_id, app_id, vote, weight) select $1, id, $3, 1 from apps where slug = $2")
            .bind(voter)
            .bind(slug)
            .bind(if n < up { 1i16 } else { -1 })
            .execute(&app.db)
            .await
            .unwrap();
    }
}

#[sqlx::test(migrator = "slop_api::MIGRATOR")]
async fn a_shared_link_shows_the_app(db: PgPool) {
    let app = website(db, LIVE).await;
    let (maker, _) = app.user("Mia", "US").await;
    listed_with(
        &app,
        maker,
        "castle-rock",
        "released",
        "title = 'Castle <Rock>', summary = 'Build \"castles\" & throw rocks'",
    )
    .await;

    let page = get(&app, "/app/castle-rock").await;
    assert!(
        page.contains("<title>Castle &lt;Rock&gt; · SLAPorSLOP</title>"),
        "{page}"
    );
    assert!(page.contains(
        "<meta property=\"og:description\" content=\"Build &quot;castles&quot; &amp; throw rocks\" />"
    ));
    assert!(page.contains("content=\"https://slaporslop.games/share.png\""));
    assert!(
        page.contains(
            "<link rel=\"canonical\" href=\"https://slaporslop.games/app/castle-rock\" />"
        )
    );
    assert!(!page.contains("noindex"));
    // The rest of the page is as it was built, and it's still the website's page.
    assert!(page.contains("<div id=\"root\"></div>"));

    // Its rating, once it has one.
    votes(&app, "castle-rock", 3, 1).await;
    assert!(!get(&app, "/app/castle-rock").await.contains("% Slaps"));
    votes(&app, "castle-rock", 1, 0).await;
    assert!(
        get(&app, "/app/castle-rock")
            .await
            .contains("content=\"80% Slaps. Build ")
    );

    // Where the link was found isn't part of the page's address.
    let page = get(&app, "/app/castle-rock?from=badge").await;
    assert!(page.contains("href=\"https://slaporslop.games/app/castle-rock\""));
    assert!(!page.contains("from=badge"));
}

#[sqlx::test(migrator = "slop_api::MIGRATOR")]
async fn a_link_never_says_that_a_hidden_app_exists(db: PgPool) {
    let app = website(db, LIVE).await;
    let (maker, maker_cookie) = app.user("Mia", "US").await;
    listed_with(&app, maker, "grown-ups", "released", "min_age = 18").await;
    listed_with(&app, maker, "drafted", "released", "status = 'draft'").await;
    listed_with(&app, maker, "gone", "released", "status = 'delisted'").await;
    listed_with(&app, maker, "secret", "released", "visibility = 'private'").await;

    let nothing = get(&app, "/app/nothing-here").await;
    assert!(nothing.contains("<title>SLAPorSLOP</title>"));
    assert!(nothing.contains("noindex"));
    for slug in ["grown-ups", "drafted", "gone", "secret"] {
        // Even for its maker: a page's head is the same for everyone.
        let res = app
            .send(req(Method::GET, format!("/app/{slug}")).cookie(&maker_cookie))
            .await;
        assert_eq!(
            text(res).await,
            nothing.replace("nothing-here", slug),
            "{slug}"
        );
    }
    // A private page isn't for search engines.
    let account = get(&app, "/account").await;
    assert!(account.contains("noindex") && account.contains("<title>SLAPorSLOP</title>"));
}

#[sqlx::test(migrator = "slop_api::MIGRATOR")]
async fn other_pages_have_their_own_words(db: PgPool) {
    let app = website(db, LIVE).await;
    let (_, _) = live_creative(&app, "mei", "US", false).await;
    let (hidden, _) = live_creative(&app, "hidden", "US", false).await;
    sqlx::query("update creatives set hidden_reason = 'x' where user_id = $1")
        .bind(hidden)
        .execute(&app.db)
        .await
        .unwrap();
    sqlx::query("insert into store_shelves (id, slug, title, blurb, position) values (gen_random_uuid(), 'rainy', 'Rainy days', 'For staying in', 1)")
        .execute(&app.db)
        .await
        .unwrap();
    sqlx::query(
        "insert into jams (id, slug, title, theme, starts_at, ends_at, published) values
         (gen_random_uuid(), 'soon', 'Soon Jam', 'A secret theme', now() + interval '1 day', now() + interval '9 days', true),
         (gen_random_uuid(), 'now', 'Now Jam', 'Tiny worlds', now() - interval '1 day', now() + interval '9 days', true),
         (gen_random_uuid(), 'unready', 'Unready Jam', 'Not yet', now(), now() + interval '9 days', false)",
    )
    .execute(&app.db)
    .await
    .unwrap();

    assert!(
        get(&app, "/shelf/rainy")
            .await
            .contains("<title>Rainy days · SLAPorSLOP</title>")
    );
    assert!(
        get(&app, "/browse/games")
            .await
            .contains("· SLAPorSLOP</title>")
    );
    assert!(
        get(&app, "/discover/")
            .await
            .contains("<title>Discover · SLAPorSLOP</title>")
    );
    assert!(
        !get(&app, "/people/mei")
            .await
            .contains("<title>SLAPorSLOP</title>")
    );
    assert!(
        get(&app, "/people/hidden")
            .await
            .contains("<title>SLAPorSLOP</title>")
    );
    // The theme stays a surprise until the jam starts.
    let soon = get(&app, "/jams/soon").await;
    assert!(soon.contains("<title>Soon Jam · SLAPorSLOP</title>"));
    assert!(!soon.contains("secret theme"), "{soon}");
    assert!(
        get(&app, "/jams/now")
            .await
            .contains("The theme: Tiny worlds.")
    );
    assert!(!get(&app, "/jams/unready").await.contains("Unready"));
}

#[sqlx::test(migrator = "slop_api::MIGRATOR")]
async fn the_page_is_always_whole(db: PgPool) {
    let app = website(db, LIVE).await;
    let page = get(&app, "/ratings").await;
    // Whatever a browser kept from before the head was filled in is out of date.
    let res = app
        .send(
            req(Method::GET, "/ratings")
                .header("if-modified-since", "Fri, 01 Jan 2100 00:00:00 GMT")
                .header("range", "bytes=0-10"),
        )
        .await;
    assert_eq!(res.status(), StatusCode::OK);
    assert!(res.headers().get("last-modified").is_none());
    assert_eq!(res.headers()["cache-control"], "no-cache");
    assert!(
        res.headers()["content-security-policy"]
            .to_str()
            .unwrap()
            .contains("script-src 'self'")
    );
    assert_eq!(text(res).await, page);
    // Asking only for the headers says how long it is.
    let res = app.send(req(Method::HEAD, "/ratings")).await;
    assert_eq!(
        res.headers()["content-length"],
        page.len().to_string().as_str()
    );
    assert_eq!(text(res).await, "");
    // Files go as they are.
    assert_eq!(get(&app, "/logo.svg").await, "<svg/>");
}

#[sqlx::test(migrator = "slop_api::MIGRATOR")]
async fn search_engines_find_the_live_site_only(db: PgPool) {
    let app = website(db.clone(), LIVE).await;
    let (maker, _) = app.user("Mia", "US").await;
    listed_with(&app, maker, "castle-rock", "released", "").await;
    listed_with(&app, maker, "grown-ups", "released", "min_age = 18").await;
    listed_with(&app, maker, "drafted", "released", "status = 'draft'").await;

    let robots = get(&app, "/robots.txt").await;
    assert!(robots.contains("Sitemap: https://slaporslop.games/sitemap.xml"));
    assert!(robots.contains("Disallow: /account/\n"));
    assert!(!robots.contains("Disallow: /\n"), "{robots}");
    let res = app.send(req(Method::GET, "/sitemap.xml")).await;
    assert_eq!(
        res.headers()["content-type"],
        "application/xml; charset=utf-8"
    );
    let map = text(res).await;
    for there in [
        "https://slaporslop.games/",
        "/app/castle-rock",
        "/browse/games",
        "/ratings",
    ] {
        assert!(map.contains(&format!("{there}</loc>")), "{there}: {map}");
    }
    for hidden in ["grown-ups", "drafted", "/account"] {
        assert!(!map.contains(hidden), "{hidden}");
    }
    // The API's answers aren't pages.
    let res = app.send(req(Method::GET, "/v1/categories")).await;
    assert_eq!(res.headers()["x-robots-tag"], "noindex");

    let test_server = website(db, "https://dev.slaporslop.games").await;
    // A test server lets them in, to be told on every answer not to list it: one that's kept out
    // never reads that, and keeps what it listed before.
    assert_eq!(
        get(&test_server, "/robots.txt").await,
        "User-agent: *\nDisallow:\n"
    );
    for path in [
        "/app/castle-rock",
        "/",
        "/logo.svg",
        "/v1/categories",
        "/robots.txt",
    ] {
        let res = test_server.send(req(Method::GET, path)).await;
        assert_eq!(res.headers()["x-robots-tag"], "noindex", "{path}");
        let live = app.send(req(Method::GET, path)).await;
        assert_eq!(
            live.headers().contains_key("x-robots-tag"),
            path.starts_with("/v1"),
            "{path}"
        );
    }
    assert!(
        get(&test_server, "/app/castle-rock")
            .await
            .contains("noindex")
    );
}

#[sqlx::test(migrator = "slop_api::MIGRATOR")]
async fn the_badge_shows_the_rating_as_it_is_now(db: PgPool) {
    let app = test_app(db).await;
    let (maker, _) = app.user("Mia", "US").await;
    listed_with(&app, maker, "castle-rock", "released", "").await;
    listed_with(&app, maker, "later", "coming_soon", "").await;
    listed_with(&app, maker, "grown-ups", "released", "min_age = 18").await;
    listed_with(&app, maker, "secret", "released", "visibility = 'private'").await;

    let res = app.send(req(Method::GET, "/badge/castle-rock.svg")).await;
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(
        res.headers()["content-type"],
        "image/svg+xml; charset=utf-8"
    );
    assert_eq!(
        res.headers()["cross-origin-resource-policy"],
        "cross-origin"
    );
    assert_eq!(res.headers()["cache-control"], "public, max-age=3600");
    assert!(text(res).await.contains("Not rated yet"));
    votes(&app, "castle-rock", 4, 1).await;
    assert!(
        get(&app, "/badge/castle-rock.svg")
            .await
            .contains("Rate me on SLAPorSLOP: 80% Slaps")
    );
    assert!(get(&app, "/badge/later.svg").await.contains("Coming soon"));
    // Its maker shows it: an 18+ app has one too.
    assert!(
        get(&app, "/badge/grown-ups.svg")
            .await
            .contains("Not rated yet")
    );
    // A private app and no app at all look the same.
    let nothing = get(&app, "/badge/nothing-here.svg").await;
    assert!(nothing.contains("Not in the store"));
    assert_eq!(get(&app, "/badge/secret.svg").await, nothing);
    let res = app.send(req(Method::GET, "/badge/castle-rock.png")).await;
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
}
