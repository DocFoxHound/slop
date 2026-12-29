// SPDX-License-Identifier: AGPL-3.0-or-later
//! The SLAPorSLOP API: one modular application (docs/ARCHITECTURE.md §4).

pub mod abuse;
pub mod account;
pub mod admin;
pub mod admin_console;
pub mod admin_messages;
pub mod admin_tools;
pub mod admin_web;
pub mod agent;
pub mod agent_oauth;
pub mod auth;
pub mod avatars;
pub mod awards;
pub mod bad_links;
pub mod bounties;
pub mod branches;
pub mod bug_reports;
pub mod campaigns;
pub mod catalog;
pub mod challenge;
pub mod chat;
pub mod checks;
pub mod cleanup;
pub mod commit_status;
pub mod config;
pub mod demos;
pub mod dep_watch;
pub mod desktop_updates;
pub mod discover;
pub mod donation_holds;
pub mod donations;
pub mod error;
pub mod featured;
pub mod fields;
pub mod fixes;
pub mod foryou;
pub mod friends;
pub mod frozen;
pub mod game_signin;
pub mod github_app;
pub mod history;
pub mod holds;
pub mod hot;
pub mod interested;
pub mod invites;
pub mod jams;
pub mod label;
pub mod legal;
pub mod legal_requests;
pub mod library;
pub mod limits;
pub mod maker_agents;
pub mod maker_keys;
pub mod maker_stats;
pub mod manage;
pub mod media;
pub mod moderation;
pub mod new_app_limit;
pub mod news;
pub mod next_steps;
pub mod notify;
pub mod offers;
pub mod ops;
pub mod passkeys;
pub mod people;
pub mod policy;
pub mod private;
pub mod publish;
pub mod pulse;
pub mod push;
pub mod ratelimit;
pub mod release_progress;
pub mod releases;
pub mod repo_identity;
pub mod repo_owner;
pub mod repo_tokens;
pub mod rescan;
pub mod retention;
pub mod review;
pub mod reviews;
pub mod save_sync;
pub mod scan;
pub mod scan_server;
pub mod share;
pub mod shelves;
pub mod sim;
pub mod sim_donations;
pub mod sim_moderation;
pub mod sim_people;
pub mod slop_build;
pub mod source_scan;
pub mod staff;
pub mod statements;
pub mod teams;
pub mod tokens;
pub mod updates;
pub mod votes;
pub mod web;

use std::{sync::Arc, time::Duration};

use axum::{
    Json, Router,
    http::{HeaderName, HeaderValue, StatusCode, header},
    routing::get,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower_http::{
    csrf::CsrfLayer, limit::RequestBodyLimitLayer, set_header::SetResponseHeaderLayer,
    timeout::TimeoutLayer, trace::TraceLayer,
};

use crate::config::Config;

pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!();

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub config: Arc<Config>,
    /// For calls to sign-in providers: short timeout, no redirects.
    pub http: reqwest::Client,
    /// For fetching release files from makers' release pages: long timeout, a few redirects
    /// (GitHub release downloads redirect to its file storage).
    pub fetch_http: reqwest::Client,
    /// For profile pictures (avatars.rs): short timeout, public addresses only, and no redirects
    /// of its own (avatars.rs follows them itself, checking each host).
    pub avatar_http: reqwest::Client,
    /// For browser games' play pages (releases.rs `check_play_address`): the same, with a little
    /// longer to load, and the check follows redirects itself, checking and counting each one.
    pub page_http: reqwest::Client,
    /// Wakes the release fetcher when a release is submitted.
    pub fetch_wakeup: Arc<tokio::sync::Notify>,
    /// Whether the fetcher's last claim was a play address, so the next one is a file release if
    /// any is waiting (releases.rs `fetch_next`).
    pub fetched_address_last: Arc<std::sync::atomic::AtomicBool>,
    /// How long one play address's check may take in all, every redirect and name lookup
    /// included (releases.rs `check_play_address`). Tests shorten it.
    pub page_check_deadline: Duration,
    /// Wakes the bounty charger when a delivery is confirmed (bounties.rs).
    pub bounty_wakeup: Arc<tokio::sync::Notify>,
    /// Wakes the GitHub release watcher when a maker changes its settings.
    pub watch_wakeup: Arc<tokio::sync::Notify>,
    /// Checks makers' GitHub artifact attestations.
    pub provenance: Arc<slop_provenance::ProvenanceVerifier>,
    pub rate_limiter: Arc<ratelimit::RateLimiter>,
    /// GitHub's OIDC signing keys, for Slop Build submissions.
    pub oidc_keys: Arc<tokio::sync::RwLock<slop_build::OidcKeys>>,
    /// Licences GitHub detected, by repository, for a day (catalog.rs `detect_license`).
    pub license_cache: Arc<
        std::sync::Mutex<
            std::collections::HashMap<String, (std::time::Instant, serde_json::Value)>,
        >,
    >,
    /// SLAPorSLOP's GitHub App installation tokens.
    pub github_app_tokens: Arc<github_app::TokenCache>,
    /// Wakes chat long-polls (chat.rs).
    pub chat_hub: chat::Hub,
    /// Rate limits per account (limits.rs).
    pub account_limiter: Arc<limits::AccountLimiter>,
    /// The checks anyone can run: their share of GitHub and the reports kept (checks.rs).
    pub checks: Arc<checks::Shared>,
    /// AI tools registering themselves, per address (agent_oauth.rs).
    pub oauth_registrations: Arc<agent_oauth::Registrations>,
}

/// Resolves names to public addresses only (see `AppState::new`).
struct PublicOnly;

impl reqwest::dns::Resolve for PublicOnly {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        let host = name.as_str().to_string();
        Box::pin(async move {
            let found: Vec<std::net::SocketAddr> = tokio::net::lookup_host((host.as_str(), 0))
                .await?
                .filter(|a| !repo_owner::private_ip(a.ip()))
                .collect();
            if found.is_empty() {
                return Err(format!("{host} has no public address").into());
            }
            Ok(Box::new(found.into_iter()) as reqwest::dns::Addrs)
        })
    }
}

impl AppState {
    pub fn new(db: PgPool, config: Config) -> anyhow::Result<Self> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .redirect(reqwest::redirect::Policy::none())
            .build()?;
        let mut fetch_http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30 * 60))
            .redirect(reqwest::redirect::Policy::limited(5))
            .https_only(!config.releases.allow_http_downloads);
        // Makers choose these addresses: every connection, redirects included, goes only to
        // public addresses, checked when they're resolved, so a name that later points inside
        // (DNS rebinding) or a redirect to one can't reach SLAPorSLOP's own network (security review,
        // 2026-10-22). Tests serve files from this machine, so not there.
        if !config.releases.allow_http_downloads {
            fetch_http = fetch_http.dns_resolver(Arc::new(PublicOnly)).redirect(
                reqwest::redirect::Policy::custom(|attempt| {
                    let private_literal = match attempt.url().host() {
                        Some(url::Host::Ipv4(ip)) => repo_owner::private_ip(ip.into()),
                        Some(url::Host::Ipv6(ip)) => repo_owner::private_ip(ip.into()),
                        _ => false,
                    };
                    if private_literal {
                        attempt.error("a redirect to a private address")
                    } else if attempt.previous().len() >= 5 {
                        attempt.error("too many redirects")
                    } else {
                        attempt.follow()
                    }
                }),
            );
        }
        let fetch_http = fetch_http.build()?;
        let mut avatar_http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(15))
            .redirect(reqwest::redirect::Policy::none())
            .https_only(!config.releases.allow_http_downloads);
        if !config.releases.allow_http_downloads {
            avatar_http = avatar_http.dns_resolver(Arc::new(PublicOnly));
        }
        let avatar_http = avatar_http.build()?;
        let mut page_http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(20))
            .redirect(reqwest::redirect::Policy::none())
            .https_only(!config.releases.allow_http_downloads);
        if !config.releases.allow_http_downloads {
            page_http = page_http.dns_resolver(Arc::new(PublicOnly));
        }
        let page_http = page_http.build()?;
        let rate_limiter = Arc::new(ratelimit::RateLimiter::new(config.rate_limits));
        let account_limiter = Arc::new(limits::AccountLimiter::new(config.account_limit_scale));
        let checks = Arc::new(checks::Shared::new(
            config.rate_limits.check_github_per_hour,
        ));
        Ok(Self {
            db,
            config: Arc::new(config),
            http,
            fetch_http,
            avatar_http,
            page_http,
            fetch_wakeup: Arc::new(tokio::sync::Notify::new()),
            fetched_address_last: Arc::default(),
            page_check_deadline: Duration::from_secs(45),
            bounty_wakeup: Arc::new(tokio::sync::Notify::new()),
            watch_wakeup: Arc::new(tokio::sync::Notify::new()),
            provenance: Arc::new(slop_provenance::ProvenanceVerifier::public_good()?),
            rate_limiter,
            oidc_keys: Arc::default(),
            license_cache: Arc::default(),
            github_app_tokens: Arc::default(),
            chat_hub: chat::Hub::default(),
            account_limiter,
            checks,
            oauth_registrations: Arc::default(),
        })
    }
}

pub fn router(state: AppState) -> anyhow::Result<Router> {
    // Cross-site state-changing requests are refused using Sec-Fetch-Site / Origin. With
    // SameSite=Lax cookies this replaces per-request CSRF tokens (docs/SECURITY.md §4.2).
    // AI tools' token, registration and revocation requests carry no cookies, and browser-based
    // tools send them from their own origin (agent_oauth.rs).
    let mut csrf = CsrfLayer::new().with_insecure_bypass(|m, uri| {
        agent_oauth::is_client_endpoint(m, uri.path())
            || game_signin::is_client_endpoint(m, uri.path())
    });
    for origin in &state.config.trusted_origins {
        csrf = csrf.add_trusted_origin(origin)?;
    }

    let v1 = Router::new()
        .route("/source", get(source))
        .route("/contact", get(contact))
        .merge(abuse::routes())
        .merge(auth::routes())
        .merge(avatars::routes())
        .merge(catalog::routes())
        .merge(checks::routes())
        .merge(releases::routes())
        .merge(publish::routes())
        .merge(holds::routes())
        .merge(library::routes())
        .merge(slop_build::routes())
        .merge(staff::routes())
        .merge(updates::routes())
        .merge(maker_keys::routes())
        .merge(manage::routes())
        .merge(next_steps::routes())
        .merge(media::routes())
        .merge(desktop_updates::routes())
        .merge(admin_web::routes())
        .merge(admin_console::routes())
        .merge(admin_tools::routes())
        .merge(admin_messages::routes())
        .merge(agent::routes())
        .merge(maker_agents::routes())
        .merge(agent_oauth::routes())
        .merge(agent_oauth::client_routes().layer(agent_oauth::cors()))
        .merge(fixes::routes())
        .merge(offers::routes())
        .merge(label::routes())
        .merge(hot::routes())
        .merge(bounties::routes())
        .merge(bug_reports::routes())
        .merge(demos::routes())
        .merge(review::routes())
        .merge(pulse::routes())
        .merge(history::routes())
        .merge(legal_requests::routes())
        .merge(votes::routes())
        .merge(featured::routes())
        .merge(invites::routes())
        .merge(new_app_limit::routes())
        .merge(campaigns::routes())
        .merge(jams::routes())
        .merge(awards::routes())
        .merge(shelves::routes())
        .merge(foryou::routes())
        .merge(discover::routes())
        .merge(sim::routes())
        .merge(people::routes())
        .merge(legal::routes())
        .merge(moderation::routes())
        .merge(account::routes())
        .merge(notify::routes())
        .merge(passkeys::routes())
        .merge(ops::routes())
        .merge(donations::routes())
        .merge(statements::routes())
        .merge(maker_stats::routes())
        .merge(donation_holds::routes())
        .merge(reviews::routes())
        .merge(branches::routes())
        .merge(private::routes())
        .merge(teams::routes())
        .merge(frozen::routes())
        .merge(friends::routes())
        .merge(game_signin::routes())
        .merge(game_signin::client_routes().layer(agent_oauth::cors()))
        .merge(push::routes())
        .merge(repo_owner::routes())
        .merge(repo_tokens::routes())
        .merge(chat::routes())
        .merge(interested::routes())
        // Results on GitHub: where the server doesn't offer them, the address doesn't exist.
        .merge(if commit_status::available(&state.config) {
            commit_status::routes()
        } else {
            Router::new()
        })
        .merge(news::routes())
        // Everything except the routes merged below (uploads, webhooks, legal documents, SLAPorSLOP
        // Build submissions): small bodies, quick answers.
        .layer(RequestBodyLimitLayer::new(64 * 1024))
        .layer(TimeoutLayer::with_status_code(
            StatusCode::SERVICE_UNAVAILABLE,
            Duration::from_secs(20),
        ))
        .merge(
            github_app::webhook_routes()
                .layer(axum::extract::DefaultBodyLimit::max(
                    github_app::MAX_WEBHOOK_BYTES,
                ))
                .layer(RequestBodyLimitLayer::new(github_app::MAX_WEBHOOK_BYTES))
                .layer(TimeoutLayer::with_status_code(
                    StatusCode::SERVICE_UNAVAILABLE,
                    Duration::from_secs(20),
                )),
        )
        .merge(
            chat::message_routes()
                .layer(axum::extract::DefaultBodyLimit::max(
                    chat::MAX_COMMIT_BODY * 2,
                ))
                .layer(RequestBodyLimitLayer::new(chat::MAX_COMMIT_BODY * 2))
                .layer(TimeoutLayer::with_status_code(
                    StatusCode::SERVICE_UNAVAILABLE,
                    Duration::from_secs(20),
                )),
        )
        .merge(
            chat::upload_routes()
                .layer(axum::extract::DefaultBodyLimit::max(
                    chat::MAX_ATTACHMENT_BYTES,
                ))
                .layer(RequestBodyLimitLayer::new(chat::MAX_ATTACHMENT_BYTES))
                .layer(TimeoutLayer::with_status_code(
                    StatusCode::SERVICE_UNAVAILABLE,
                    Duration::from_secs(120),
                )),
        )
        .merge(chat::sync_routes().layer(TimeoutLayer::with_status_code(
            StatusCode::SERVICE_UNAVAILABLE,
            Duration::from_secs(40),
        )))
        .merge(
            legal::publish_routes()
                .layer(axum::extract::DefaultBodyLimit::max(
                    legal::MAX_PUBLISH_BYTES,
                ))
                .layer(RequestBodyLimitLayer::new(legal::MAX_PUBLISH_BYTES))
                .layer(TimeoutLayer::with_status_code(
                    StatusCode::SERVICE_UNAVAILABLE,
                    Duration::from_secs(20),
                )),
        )
        .merge(
            agent::mcp_routes()
                .layer(axum::extract::DefaultBodyLimit::max(agent::MAX_MCP_BYTES))
                .layer(RequestBodyLimitLayer::new(agent::MAX_MCP_BYTES))
                .layer(TimeoutLayer::with_status_code(
                    StatusCode::SERVICE_UNAVAILABLE,
                    Duration::from_secs(20),
                )),
        )
        .merge(
            slop_build::submit_routes()
                .layer(axum::extract::DefaultBodyLimit::max(
                    slop_build::MAX_SUBMISSION_BYTES,
                ))
                .layer(RequestBodyLimitLayer::new(slop_build::MAX_SUBMISSION_BYTES))
                .layer(TimeoutLayer::with_status_code(
                    StatusCode::SERVICE_UNAVAILABLE,
                    Duration::from_secs(20),
                )),
        )
        .merge(
            people::jobs::evidence_routes()
                .layer(axum::extract::DefaultBodyLimit::max(2 * 1024 * 1024))
                .layer(RequestBodyLimitLayer::new(2 * 1024 * 1024))
                .layer(TimeoutLayer::with_status_code(
                    StatusCode::SERVICE_UNAVAILABLE,
                    Duration::from_secs(20),
                )),
        )
        .merge(
            save_sync::routes()
                .layer(axum::extract::DefaultBodyLimit::max(
                    save_sync::MAX_SAVE_BYTES,
                ))
                .layer(RequestBodyLimitLayer::new(save_sync::MAX_SAVE_BYTES))
                .layer(TimeoutLayer::with_status_code(
                    StatusCode::SERVICE_UNAVAILABLE,
                    Duration::from_secs(120),
                )),
        )
        .merge(
            desktop_updates::upload_routes()
                .layer(axum::extract::DefaultBodyLimit::disable())
                .layer(RequestBodyLimitLayer::new(desktop_updates::MAX_BUILD_BYTES))
                .layer(TimeoutLayer::with_status_code(
                    StatusCode::SERVICE_UNAVAILABLE,
                    Duration::from_secs(600),
                )),
        );

    let not_found = || async {
        (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": { "code": "not_found", "message": "not found" } })),
        )
    };
    let mut router = Router::new()
        .route("/healthz", get(health))
        .route("/.well-known/security.txt", get(security_txt))
        // How AI tools find out how to connect, and the short MCP address (agent_oauth.rs).
        .merge(agent_oauth::site_routes().layer(agent_oauth::cors()))
        .merge(
            maker_agents::short_mcp_routes()
                .layer(RequestBodyLimitLayer::new(64 * 1024))
                .layer(TimeoutLayer::with_status_code(
                    StatusCode::SERVICE_UNAVAILABLE,
                    Duration::from_secs(20),
                )),
        )
        .merge(demos::play_routes())
        .merge(share::routes())
        // Answers for programs, not pages for a search engine's results.
        .nest(
            "/v1",
            v1.fallback(not_found).layer(header_layer(
                HeaderName::from_static("x-robots-tag"),
                "noindex",
            )),
        );
    // Optionally serve the built website (web/dist) from the same origin, so one process runs the
    // whole site. Otherwise everything outside /v1 is a JSON 404.
    router = match &state.config.web_dir {
        Some(dir) => {
            router.fallback_service(web::service(dir, state.config.public_url.as_str()).layer(
                axum::middleware::from_fn_with_state(state.clone(), share::previews),
            ))
        }
        None => router.fallback(not_found),
    };
    // The play origin serves demos and nothing else; demos are only on it.
    let play_only = axum::middleware::from_fn_with_state(
        state.clone(),
        |axum::extract::State(state): axum::extract::State<AppState>,
         req: axum::extract::Request,
         next: axum::middleware::Next| async move {
            let on_play = demos::is_play_host(&state, req.headers());
            let is_demo = req.uri().path().starts_with("/play/");
            if on_play != is_demo {
                return axum::response::IntoResponse::into_response(StatusCode::NOT_FOUND);
            }
            next.run(req).await
        },
    );
    let mut router = router
        .layer(play_only)
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            share::noindex_elsewhere,
        ))
        .layer(csrf)
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            ratelimit::middleware,
        ))
        .layer(header_layer(header::X_CONTENT_TYPE_OPTIONS, "nosniff"))
        .layer(header_layer(
            header::REFERRER_POLICY,
            "strict-origin-when-cross-origin",
        ))
        .layer(header_layer(
            header::CONTENT_SECURITY_POLICY,
            "default-src 'none'; frame-ancestors 'none'",
        ))
        .layer(header_layer(header::CACHE_CONTROL, "no-store"))
        // Nothing on SLAPorSLOP needs the camera, microphone, location, USB or payment APIs.
        .layer(header_layer(
            HeaderName::from_static("permissions-policy"),
            "camera=(), microphone=(), geolocation=(), payment=(), usb=(), serial=(), bluetooth=(), interest-cohort=()",
        ))
        .layer(header_layer(
            HeaderName::from_static("cross-origin-opener-policy"),
            "same-origin",
        ))
        .layer(TraceLayer::new_for_http());
    if state.config.secure_cookies() {
        router = router.layer(header_layer(
            header::STRICT_TRANSPORT_SECURITY,
            "max-age=63072000; includeSubDomains; preload",
        ));
    }
    Ok(router.with_state(state))
}

fn header_layer(name: HeaderName, value: &'static str) -> SetResponseHeaderLayer<HeaderValue> {
    SetResponseHeaderLayer::if_not_present(name, HeaderValue::from_static(value))
}

/// The commit this server was built from (`SLOP_COMMIT` at build time, deploy/update.sh).
const COMMIT: Option<&str> = option_env!("SLOP_COMMIT");

/// Where to get this SLAPorSLOP's source code, at the version that's running (the AGPL's section 13).
async fn source(axum::extract::State(state): axum::extract::State<AppState>) -> Json<Value> {
    let url = state.config.source_url.as_deref();
    let commit = COMMIT.filter(|c| c.len() == 40 && c.bytes().all(|b| b.is_ascii_hexdigit()));
    // GitHub, GitLab, Codeberg and Forgejo all show a commit's files at /tree/<commit>.
    let version_url = url.zip(commit).map(|(u, c)| format!("{u}/tree/{c}"));
    Json(json!({
        "licence": "AGPL-3.0-or-later",
        "url": url,
        "commit": commit,
        "version_url": version_url,
    }))
}

/// SLAPorSLOP's published contact address (`SLOP_CONTACT_EMAIL`) for the contact page; null when unset.
async fn contact(axum::extract::State(state): axum::extract::State<AppState>) -> Json<Value> {
    Json(json!({ "email": state.config.contact_email }))
}

/// How to report a security problem (RFC 9116), once `SLOP_SECURITY_CONTACT` or, failing that,
/// `SLOP_CONTACT_EMAIL` names a contact.
async fn security_txt(
    axum::extract::State(state): axum::extract::State<AppState>,
) -> axum::response::Response {
    use axum::response::IntoResponse;
    let contact = match (&state.config.security_contact, &state.config.contact_email) {
        (Some(c), _) => c.clone(),
        (None, Some(email)) => format!("mailto:{email}"),
        (None, None) => return StatusCode::NOT_FOUND.into_response(),
    };
    let expires = (time::OffsetDateTime::now_utc() + time::Duration::days(180))
        .replace_nanosecond(0)
        .unwrap_or_else(|_| time::OffsetDateTime::now_utc())
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_default();
    let site = state.config.public_url.as_str().trim_end_matches('/');
    (
        [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
        format!(
            "Contact: {contact}\nExpires: {expires}\nPreferred-Languages: en\nCanonical: {site}/.well-known/security.txt\n"
        ),
    )
        .into_response()
}

async fn health(axum::extract::State(state): axum::extract::State<AppState>) -> StatusCode {
    match sqlx::query("select 1").execute(&state.db).await {
        Ok(_) => StatusCode::NO_CONTENT,
        Err(_) => StatusCode::SERVICE_UNAVAILABLE,
    }
}
