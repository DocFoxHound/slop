// SPDX-License-Identifier: AGPL-3.0-or-later
//! What other places show of SLAPorSLOP (decided 2026-12-28):
//!
//! - **Link previews** (`previews`): a link to a page, shared in a chat or a post, shows its
//!   title, a line about it and a picture. The website draws its pages with JavaScript, which
//!   those tools don't run, so the page's `<head>` is filled in here as it's served.
//! - **Search engines:** `/robots.txt` and `/sitemap.xml`. Only the live site is for them: any
//!   other server (the test server, a developer's machine) tells them not to list it.
//! - **The rating badge** (`/badge/{slug}.svg`): a small picture for a maker's GitHub page or
//!   website, with the app's rating as it is now.
//!
//! None of them says more than a signed-out visitor sees: a draft, a private app and an app
//! that's 18+ get the page's plain title, exactly as an address with nothing at it.

use axum::{
    Router,
    body::Body,
    extract::{Path, Request, State},
    http::{HeaderName, HeaderValue, Method, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
    routing::get,
};
use sqlx::QueryBuilder;
use time::{OffsetDateTime, UtcOffset, macros::format_description};
use uuid::Uuid;

use crate::{
    AppState, catalog,
    catalog::AppStage,
    error::{ApiError, ApiResult},
    policy::ViewerPolicy,
    votes, web,
};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/robots.txt", get(robots))
        .route("/sitemap.xml", get(sitemap))
        .route("/badge/{file}", get(badge))
}

const SITE_NAME: &str = "SLAPorSLOP";
const ABOUT: &str = "The store for apps and games made with AI. Install them, play them, and vote: does it slap, or is it slop?";
/// The picture for pages that have none of their own (web/public/share.png).
const PICTURE: &str = "/share.png";

/// This server's address, without the slash at the end.
fn site(state: &AppState) -> &str {
    state.config.public_url.as_str().trim_end_matches('/')
}

/// The live site is the one search engines should list.
fn for_search_engines(state: &AppState) -> bool {
    site(state) == web::LIVE_SITE
}

// ---------------------------------------------------------------------------------------------
// Link previews

/// What a page's link shows.
#[derive(Debug, PartialEq)]
struct Card {
    /// None: the site's own name, as a page that isn't there has.
    title: Option<String>,
    about: String,
    picture: Option<String>,
    /// Search engines may list the page.
    listed: bool,
}

impl Card {
    fn page(title: &str, about: &str) -> Self {
        Self {
            title: Some(title.into()),
            about: about.into(),
            picture: None,
            listed: true,
        }
    }

    /// A page that isn't there, or that this visitor isn't told about: the two look the same.
    fn nothing() -> Self {
        Self {
            title: None,
            about: ABOUT.into(),
            picture: None,
            listed: false,
        }
    }
}

/// Pages that are the same for everyone: address, title (as the page itself sets it) and what the
/// link says. These are also in the sitemap.
const PAGES: &[(&str, &str, &str)] = &[
    (
        "/discover",
        "Discover",
        "Apps and games made with AI, picked for you: how close to your taste, how well rated and how new is up to you.",
    ),
    (
        "/upcoming",
        "Coming soon & beta",
        "Apps and games made with AI that are on their way, and the ones you can try in beta.",
    ),
    (
        "/browse",
        "Browse",
        "Every category of apps and games made with AI.",
    ),
    (
        "/community",
        "Community builds",
        "Mods, community builds and spin-offs of the apps and games in the store.",
    ),
    (
        "/jams",
        "Build-Offs",
        "Build something with AI, put it in the store, and compete for prizes while players decide what slaps.",
    ),
    (
        "/awards",
        "App of the Month",
        "The apps and games made with AI that players picked, month by month.",
    ),
    (
        "/ratings",
        "How ratings work",
        "Slaps or Slop: who can vote, what counts, and why a rating can't be bought.",
    ),
    (
        "/people",
        "People",
        "Artists, musicians and writers you can hire for your app or game.",
    ),
    (
        "/made-with-people",
        "Made with people",
        "Apps and games made with AI and with paid work by real artists.",
    ),
    (
        "/bounties",
        "Fix bounties",
        "Get paid to fix bugs in apps and games made with AI, or put money on the fix you want.",
    ),
    (
        "/teams",
        "Teams",
        "Player groups and studios on SLAPorSLOP.",
    ),
    (
        "/publish/guide",
        "How to publish",
        "Put your app or game in the store: what you need, step by step, for you or your AI agent.",
    ),
    (
        "/download",
        "Download SLAPorSLOP",
        "The app that installs, checks and updates what you get from the store.",
    ),
    (
        "/verify",
        "Check a file",
        "See whether a file you downloaded is the one its maker published.",
    ),
    (
        "/transparency",
        "Transparency report",
        "What was reported on SLAPorSLOP, what we took down, and why.",
    ),
    (
        "/legal",
        "Terms and policies",
        "SLAPorSLOP's terms and policies.",
    ),
    (
        "/build-off",
        "Spring 2027 Build-Off",
        "Release an original open-source AI-made game or app out of Beta by March 31, 2027 for cash prizes ($1,000 1st, $500 2nd, $250 3rd, $100 Best in Category, $50 Honorable Mentions) delivered via SLAPorSLOP donations.",
    ),
    ("/source", "Source code", "SLAPorSLOP is open source."),
    ("/contact", "Contact", "How to reach SLAPorSLOP."),
];

/// Pages that are someone's own, or only a step in doing something: not for search engines.
const PRIVATE: &[&str] = &[
    "/account",
    "/admin",
    "/chat",
    "/connect-ai",
    "/desktop-signin",
    "/friends",
    "/game-signin",
    "/jobs",
    "/library",
    "/notifications",
    "/people/jobs",
    "/people/me",
    "/publish/new",
    "/publish/stats",
    "/search",
    "/signin",
    "/signup",
    "/sim",
];

fn is_private(path: &str) -> bool {
    PRIVATE.iter().any(|p| {
        path.strip_prefix(p)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    })
}

/// "28 December 2026".
fn day(at: OffsetDateTime) -> String {
    at.to_offset(UtcOffset::UTC)
        .format(format_description!(
            "[day padding:none] [month repr:long] [year]"
        ))
        .unwrap_or_default()
}

/// What the link to `path` shows.
async fn card(state: &AppState, path: &str) -> sqlx::Result<Card> {
    let path = if path.len() > 1 {
        path.trim_end_matches('/')
    } else {
        path
    };
    if path == "/" {
        return Ok(Card {
            title: Some("Apps and games made with AI".into()),
            about: ABOUT.into(),
            picture: None,
            listed: true,
        });
    }
    if let Some((_, title, about)) = PAGES.iter().find(|(p, _, _)| *p == path) {
        return Ok(Card::page(title, about));
    }
    if is_private(path) {
        return Ok(Card::nothing());
    }
    let mut parts = path[1..].split('/');
    let (Some(kind), Some(name), None) = (parts.next(), parts.next(), parts.next()) else {
        return Ok(Card::nothing());
    };
    Ok(match kind {
        "app" => app_card(state, name).await?,
        "jams" => jam_card(state, name).await?,
        "people" => person_card(state, name).await?,
        "browse" => sqlx::query_as::<_, (String, String)>(
            "select name, description from categories where slug = $1",
        )
        .bind(name)
        .fetch_optional(&state.db)
        .await?
        .map(|(name, about)| Card::page(&name, &about)),
        "shelf" => sqlx::query_as::<_, (String, String)>(
            "select title, blurb from store_shelves where slug = $1",
        )
        .bind(name)
        .fetch_optional(&state.db)
        .await?
        .map(|(title, blurb)| Card::page(&title, if blurb.is_empty() { ABOUT } else { &blurb })),
        _ => None,
    }
    .unwrap_or_else(Card::nothing))
}

/// An app in the store for a signed-out visitor from anywhere.
async fn app_card(state: &AppState, slug: &str) -> sqlx::Result<Option<Card>> {
    let mut qb = QueryBuilder::new(
        "select a.id, a.title, a.summary, a.stage,
                (select ms.thumbnail->>'url' from media_sets ms where ms.id = a.media_set_id)
         from apps a where a.slug = ",
    );
    qb.push_bind(slug).push(" and ");
    catalog::push_store_visible(&mut qb, state.config.catalog, ViewerPolicy::UNDER_18_VIEW);
    let row: Option<(Uuid, String, String, AppStage, Option<String>)> =
        qb.build_query_as().fetch_optional(&state.db).await?;
    let Some((id, title, summary, stage, picture)) = row else {
        return Ok(None);
    };
    let rated = votes::tally(&state.db, id).await?.percent_weighted;
    let state_of_it = match (stage, rated) {
        (AppStage::ComingSoon, _) => Some("Coming soon.".to_string()),
        (_, Some(percent)) => Some(format!("{percent}% Slaps.")),
        (AppStage::Beta, None) => Some("In beta.".to_string()),
        (AppStage::Released, None) => None,
    };
    Ok(Some(Card {
        title: Some(title),
        about: [state_of_it, Some(summary)]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" "),
        picture,
        listed: true,
    }))
}

async fn jam_card(state: &AppState, slug: &str) -> sqlx::Result<Option<Card>> {
    let row: Option<(String, String, OffsetDateTime, OffsetDateTime)> = sqlx::query_as(
        "select title, theme, starts_at, ends_at from jams where slug = $1 and published",
    )
    .bind(slug)
    .fetch_optional(&state.db)
    .await?;
    Ok(row.map(|(title, theme, starts, ends)| {
        let now = OffsetDateTime::now_utc();
        // The theme is a surprise until the jam starts (jams.rs).
        let about = if now < starts {
            format!(
                "A Build-Off for apps and games made with AI. Starts {}; the theme is announced then.",
                day(starts)
            )
        } else if now < ends {
            format!(
                "The theme: {theme}. Make it with AI and enter by {}.",
                day(ends)
            )
        } else {
            format!(
                "The theme was: {theme}. Play the entries and vote: does it slap, or is it slop?"
            )
        };
        Card::page(&title, &about)
    }))
}

/// A People page anyone can see (people/mod.rs).
async fn person_card(state: &AppState, handle: &str) -> sqlx::Result<Option<Card>> {
    let row: Option<(String, String)> = sqlx::query_as(
        "select c.name, c.headline from creatives c join users u on u.id = c.user_id
         where c.handle = $1 and c.portfolio_set_id is not null and c.hidden_reason is null
           and u.suspended_at is null and u.closed_at is null",
    )
    .bind(handle)
    .fetch_optional(&state.db)
    .await?;
    Ok(row.map(|(name, headline)| {
        let about = if headline.is_empty() {
            "Hire them for your app or game on SLAPorSLOP."
        } else {
            &headline
        };
        Card::page(&name, about)
    }))
}

/// Text inside HTML, XML and their quoted attributes.
fn esc(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            // One line, and nothing XML refuses.
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

/// The card as it goes in the page's head, in place of its `<title>`.
fn head(card: &Card, site: &str, path: &str, live: bool) -> String {
    let title = card
        .title
        .as_ref()
        .map_or_else(|| SITE_NAME.to_string(), |t| format!("{t} · {SITE_NAME}"));
    let picture = match &card.picture {
        Some(url) => url.clone(),
        None => format!("{site}{PICTURE}"),
    };
    let (title, about, picture, url) = (
        esc(&title),
        esc(&card.about),
        esc(&picture),
        esc(&format!("{site}{path}")),
    );
    let mut out = format!(
        "<title>{title}</title>
    <meta name=\"description\" content=\"{about}\" />
    <meta property=\"og:site_name\" content=\"{SITE_NAME}\" />
    <meta property=\"og:type\" content=\"website\" />
    <meta property=\"og:title\" content=\"{title}\" />
    <meta property=\"og:description\" content=\"{about}\" />
    <meta property=\"og:url\" content=\"{url}\" />
    <meta property=\"og:image\" content=\"{picture}\" />
    <meta name=\"twitter:card\" content=\"summary_large_image\" />"
    );
    if card.listed && live {
        out.push_str(&format!("\n    <link rel=\"canonical\" href=\"{url}\" />"));
    } else {
        out.push_str("\n    <meta name=\"robots\" content=\"noindex\" />");
    }
    out
}

/// `html` with its `<title>` replaced by `head`. None: it has no title.
fn with_head(html: &str, head: &str) -> Option<String> {
    let start = html.find("<title>")?;
    let end = start + html[start..].find("</title>")? + "</title>".len();
    Some(format!("{}{head}{}", &html[..start], &html[end..]))
}

/// The website's pages are well under this; a bigger one is an error.
const PAGE_MAX: usize = 1024 * 1024;

/// Fills in the head of the website's pages as they're served (`web::service`). Files (anything
/// with a dot in its name) go as they are.
pub async fn previews(State(state): State<AppState>, mut req: Request, next: Next) -> Response {
    let path = req.uri().path().to_string();
    let is_head = req.method() == Method::HEAD;
    let is_file = path
        .rsplit('/')
        .next()
        .is_some_and(|name| name.contains('.'));
    if is_file || path.starts_with("/assets/") || !(is_head || req.method() == Method::GET) {
        return next.run(req).await;
    }
    // Always the whole page: the file as it is on disk isn't what's sent.
    *req.method_mut() = Method::GET;
    for name in [
        header::RANGE,
        header::IF_RANGE,
        header::IF_MODIFIED_SINCE,
        header::IF_UNMODIFIED_SINCE,
        header::IF_NONE_MATCH,
        header::IF_MATCH,
    ] {
        req.headers_mut().remove(name);
    }
    let res = next.run(req).await;
    let is_page = res.status() == StatusCode::OK
        && res
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.starts_with("text/html"));
    if !is_page {
        return res;
    }
    let (mut parts, body) = res.into_parts();
    let Ok(bytes) = axum::body::to_bytes(body, PAGE_MAX).await else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    // The page works without its card, so a failed query costs only the card.
    let card = card(&state, &path).await.unwrap_or_else(|err| {
        tracing::warn!(%path, "no link preview: {err}");
        Card::nothing()
    });
    let head = head(&card, site(&state), &path, for_search_engines(&state));
    let page = std::str::from_utf8(&bytes)
        .ok()
        .and_then(|html| with_head(html, &head))
        .map_or_else(|| bytes.to_vec(), String::into_bytes);
    parts.headers.remove(header::LAST_MODIFIED);
    parts.headers.remove(header::ETAG);
    parts.headers.remove(header::ACCEPT_RANGES);
    parts
        .headers
        .insert(header::CONTENT_LENGTH, HeaderValue::from(page.len()));
    let body = if is_head {
        Body::empty()
    } else {
        Body::from(page)
    };
    Response::from_parts(parts, body)
}

// ---------------------------------------------------------------------------------------------
// Search engines

/// A public document that's worked out now and then, not on every request.
fn cached(kind: &'static str, body: String) -> Response {
    (
        [
            (header::CONTENT_TYPE, kind),
            (header::CACHE_CONTROL, "public, max-age=3600"),
        ],
        body,
    )
        .into_response()
}

/// Every answer of a site that isn't the live one (a test server) says search engines mustn't list
/// it: pages, pictures and guides alike.
pub async fn noindex_elsewhere(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    let mut res = next.run(req).await;
    if !for_search_engines(&state) {
        res.headers_mut().insert(
            HeaderName::from_static("x-robots-tag"),
            HeaderValue::from_static("noindex"),
        );
    }
    res
}

async fn robots(State(state): State<AppState>) -> Response {
    let mut out = String::from("User-agent: *\n");
    if for_search_engines(&state) {
        for path in PRIVATE {
            // The page itself and what's under it, not another that starts the same way.
            out.push_str(&format!("Disallow: {path}$\nDisallow: {path}/\n"));
        }
        out.push_str(&format!("\nSitemap: {}/sitemap.xml\n", site(&state)));
    } else {
        // Every answer says noindex (`noindex_elsewhere`), and a search engine only drops a page
        // it already lists once it's let in to read that.
        out.push_str("Disallow:\n");
    }
    cached("text/plain; charset=utf-8", out)
}

/// A sitemap holds at most 50,000 addresses.
const SITEMAP_APPS: i64 = 45_000;

async fn sitemap(State(state): State<AppState>) -> ApiResult<Response> {
    let site = site(&state);
    let mut urls: Vec<(String, Option<OffsetDateTime>)> = vec![("/".into(), None)];
    urls.extend(PAGES.iter().map(|(path, _, _)| (path.to_string(), None)));
    let categories = catalog::categories(&state, ViewerPolicy::UNDER_18_VIEW).await?;
    urls.extend(
        categories
            .iter()
            .filter(|c| c.shown)
            .map(|c| (format!("/browse/{}", c.slug), None)),
    );
    let jams: Vec<(String, OffsetDateTime)> = sqlx::query_as(
        "select slug, updated_at from jams where published order by starts_at desc limit 1000",
    )
    .fetch_all(&state.db)
    .await?;
    urls.extend(
        jams.into_iter()
            .map(|(s, at)| (format!("/jams/{s}"), Some(at))),
    );
    // Dedicated servers belong to their game's page.
    let mut qb = QueryBuilder::new(
        "select a.slug, a.updated_at from apps a where a.branch_kind is distinct from 'server' and ",
    );
    catalog::push_store_visible(&mut qb, state.config.catalog, ViewerPolicy::UNDER_18_VIEW);
    qb.push(" order by a.updated_at desc limit ")
        .push_bind(SITEMAP_APPS);
    let apps: Vec<(String, OffsetDateTime)> = qb.build_query_as().fetch_all(&state.db).await?;
    urls.extend(
        apps.into_iter()
            .map(|(s, at)| (format!("/app/{s}"), Some(at))),
    );

    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
    );
    for (path, changed) in urls {
        out.push_str(&format!(
            "<url><loc>{}</loc>",
            esc(&format!("{site}{path}"))
        ));
        if let Some(at) = changed {
            out.push_str(&format!(
                "<lastmod>{}</lastmod>",
                at.to_offset(UtcOffset::UTC).date()
            ));
        }
        out.push_str("</url>\n");
    }
    out.push_str("</urlset>\n");
    Ok(cached("application/xml; charset=utf-8", out))
}

// ---------------------------------------------------------------------------------------------
// The rating badge

const GREY: &str = "#4b5563";
const GREEN: &str = "#3f6212";
const AMBER: &str = "#92400e";
const RED: &str = "#991b1b";

/// Roughly how wide `text` is in the badge's 11 px letters. The picture tells the viewer's
/// browser to fit the words to it (`textLength`), whatever font it has.
fn width(text: &str) -> usize {
    text.chars()
        .map(|c| match c {
            'i' | 'l' | 'j' | '.' | ' ' | 't' | 'f' | 'r' => 4,
            'm' | 'w' | '%' | 'M' | 'W' => 10,
            c if c.is_ascii_uppercase() => 8,
            _ => 7,
        })
        .sum()
}

/// The badge: "Rate me on SLAPorSLOP", then `value` on `colour`.
fn badge_svg(value: &str, colour: &str) -> String {
    let ask = format!("Rate me on {SITE_NAME}");
    let (ask_w, value_w) = (width(&ask), width(value));
    // The logo, then the words, with 6 px around each.
    let left = 6 + 14 + 5 + ask_w + 6;
    let right = 6 + value_w + 6;
    let total = left + right;
    let (ask, value) = (esc(&ask), esc(value));
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{total}\" height=\"20\" role=\"img\" aria-label=\"{ask}: {value}\">\
<title>{ask}: {value}</title>\
<clipPath id=\"r\"><rect width=\"{total}\" height=\"20\" rx=\"3\"/></clipPath>\
<g clip-path=\"url(#r)\"><rect width=\"{left}\" height=\"20\" fill=\"#0d1015\"/><rect x=\"{left}\" width=\"{right}\" height=\"20\" fill=\"{colour}\"/></g>\
<g transform=\"translate(6 3) scale(.4375)\"><path d=\"M6 3h16.6L28 8.4V21c0 1.1-.9 2-2 2C25.2 23 24.9 23.9 24.9 25v1.5a1.4 1.4 0 0 1-2.8 0V25C22.1 23.9 21.8 23 21 23H17C16.2 23 15.9 24 15.9 25.2v2.4a1.9 1.9 0 0 1-3.8 0v-2.4C12.1 24 11.8 23 11 23H9.6C8.9 23 8.6 23.6 8.6 24.3v.5a1.1 1.1 0 0 1-2.2 0v-.5C6.4 23.4 6 23 5.5 23 4.7 23 4 22.3 4 21.5V5c0-1.1.9-2 2-2z\" fill=\"#a3e635\"/><path d=\"M10 3h11.5v6.4c0 .6-.5 1.1-1.1 1.1h-9.3c-.6 0-1.1-.5-1.1-1.1z\" fill=\"#4d7c0f\"/><rect x=\"7.5\" y=\"13.5\" width=\"17\" height=\"7\" rx=\"1.2\" fill=\"#ecfccb\"/></g>\
<g fill=\"#fff\" font-family=\"Verdana,Geneva,DejaVu Sans,sans-serif\" font-size=\"11\">\
<text x=\"25\" y=\"14\" textLength=\"{ask_w}\">{ask}</text>\
<text x=\"{}\" y=\"14\" textLength=\"{value_w}\" font-weight=\"bold\">{value}</text></g></svg>\n",
        left + 6,
    )
}

/// `/badge/{slug}.svg`: the app's rating as it is now. An app that isn't in the store (a draft, a
/// private one, one taken down) and an address with nothing at it get the same picture, so the
/// badge never says that an app exists. An 18+ app has one: it's its maker who shows it, and a
/// rating is all it says.
async fn badge(State(state): State<AppState>, Path(file): Path<String>) -> ApiResult<Response> {
    let slug = file.strip_suffix(".svg").ok_or(ApiError::NotFound)?;
    let mut qb = QueryBuilder::new("select a.id, a.stage from apps a where a.slug = ");
    qb.push_bind(slug).push(" and ");
    catalog::push_store_visible(&mut qb, state.config.catalog, ViewerPolicy::FULL_VIEW);
    let row: Option<(Uuid, AppStage)> = qb.build_query_as().fetch_optional(&state.db).await?;
    let (value, colour) = match row {
        None => ("Not in the store".to_string(), GREY),
        Some((_, AppStage::ComingSoon)) => ("Coming soon".to_string(), GREY),
        Some((id, _)) => match votes::tally(&state.db, id).await?.percent_weighted {
            None => ("Not rated yet".to_string(), GREY),
            Some(percent) => (
                format!("{percent}% Slaps"),
                // The same lines as the words for a rating (votes.rs `label`).
                match percent {
                    70.. => GREEN,
                    40..=69 => AMBER,
                    _ => RED,
                },
            ),
        },
    };
    let mut res = cached("image/svg+xml; charset=utf-8", badge_svg(&value, colour));
    // For other people's pages: one that isolates itself may show it too.
    res.headers_mut().insert(
        HeaderName::from_static("cross-origin-resource-policy"),
        HeaderValue::from_static("cross-origin"),
    );
    Ok(res)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_makers_words_stay_words_in_the_page() {
        let card = Card::page("Tom & \"Jerry\" </title><script>", "line one\nline two");
        let head = head(&card, "https://slop.example", "/app/x", true);
        assert!(!head.contains("<script>"), "{head}");
        assert!(head.contains(
            "<title>Tom &amp; &quot;Jerry&quot; &lt;/title&gt;&lt;script&gt; · SLAPorSLOP</title>"
        ));
        assert!(head.contains("content=\"line one line two\""));
        assert!(head.contains("<link rel=\"canonical\" href=\"https://slop.example/app/x\" />"));
        assert!(!head.contains("noindex"));
    }

    #[test]
    fn only_the_live_site_is_for_search_engines() {
        let card = Card::page("Browse", "x");
        assert!(super::head(&card, "https://slop.example", "/browse", false).contains("noindex"));
        assert!(
            super::head(&Card::nothing(), "https://slop.example", "/x", true).contains("noindex")
        );
    }

    #[test]
    fn the_title_is_replaced_and_the_rest_kept() {
        assert_eq!(
            with_head("<p><title>Old</title><b>", "NEW").as_deref(),
            Some("<p>NEW<b>")
        );
        assert_eq!(with_head("<p>no title", "NEW"), None);
        assert_eq!(with_head("<title>never closed", "NEW"), None);
    }

    #[test]
    fn private_pages_are_told_apart() {
        for path in ["/account", "/account/keys", "/people/me", "/library/x"] {
            assert!(is_private(path), "{path}");
        }
        for path in ["/", "/accounts", "/people", "/people/mei", "/app/account"] {
            assert!(!is_private(path), "{path}");
        }
        // A page is one or the other.
        for (path, _, _) in PAGES {
            assert!(!is_private(path), "{path}");
        }
    }

    #[test]
    fn the_badge_is_as_wide_as_its_two_halves() {
        let svg = badge_svg("84% Slaps", GREEN);
        assert!(svg.contains("aria-label=\"Rate me on SLAPorSLOP: 84% Slaps\""));
        let left = 31 + width("Rate me on SLAPorSLOP");
        let total = left + 12 + width("84% Slaps");
        assert!(svg.contains(&format!("width=\"{total}\" height=\"20\" role=\"img\"")));
        assert!(svg.contains(&format!("<rect x=\"{left}\"")));
    }
}
