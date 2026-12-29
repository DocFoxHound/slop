// SPDX-License-Identifier: AGPL-3.0-or-later
//! Runtime configuration, read from environment variables (see `.env.example`).

use std::{env, fmt, net::SocketAddr};

use anyhow::{Context, bail};
use url::Url;

#[derive(Clone, Debug)]
pub struct Config {
    pub bind: SocketAddr,
    pub database_url: String,
    /// The tables' owner, for migrations only (SLOP_MIGRATE_DATABASE_URL). When set, the API
    /// itself connects with DATABASE_URL as its own role, which can only add to the ledgers.
    pub migrate_database_url: Option<String>,
    /// Public lists of malware and phishing addresses (bad_links.rs), one address per line.
    pub bad_link_feeds: Vec<Url>,
    /// Public origin of the site (web UI and API share it), e.g. `https://slop.example`.
    pub public_url: Url,
    /// The site's earlier addresses (SLOP_FORMER_URLS, comma-separated origins), still served for
    /// what can't move with it: GitHub build tokens from makers' workflows name the address they
    /// were set up with, so those are accepted for these too (slop_build.rs).
    pub former_urls: Vec<Url>,
    /// GitHub sign-in. `None` turns sign-in off.
    pub github: Option<GithubConfig>,
    /// More sign-in providers (auth/oauth.rs), each off unless its client ID is set.
    pub google: Option<OAuthConfig>,
    pub gitlab: Option<OAuthConfig>,
    pub bitbucket: Option<OAuthConfig>,
    pub microsoft: Option<OAuthConfig>,
    pub discord: Option<OAuthConfig>,
    /// Extra origins allowed to make state-changing requests (e.g. a dev server on another port).
    pub trusted_origins: Vec<String>,
    /// Header set by the CDN or load balancer with the viewer's ISO country code.
    pub country_header: Option<String>,
    pub catalog: CatalogRules,
    pub releases: ReleaseConfig,
    pub rate_limits: crate::ratelimit::Limits,
    /// Multiplies every per-account limit (limits.rs). 1, except on the browser tests' server.
    pub account_limit_scale: u32,
    pub desktop: DesktopConfig,
    /// Browser demos of new games (demos.rs).
    pub demos: DemoConfig,
    pub media: MediaConfig,
    pub payments: PaymentsConfig,
    /// Product emails (notify.rs). Unset: notifications stay in SLAPorSLOP, nothing is emailed.
    pub email: Option<EmailConfig>,
    /// Phone and browser notifications (push.rs). Unset: switched off.
    pub push: Option<PushConfig>,
    /// DNS-over-HTTPS (JSON) for the official-team domain check (teams.rs).
    pub doh_url: Url,
    /// The built website (`web/dist`) to serve from the same origin. Unset: API only.
    pub web_dir: Option<std::path::PathBuf>,
    /// Header holding the client's IP, set by the load balancer (e.g. `x-forwarded-for`,
    /// `fly-client-ip`). Unset: the connection's peer address. Only set it when every request
    /// passes through a proxy that overwrites the header, or clients can pick their own IP.
    pub client_ip_header: Option<String>,
    /// The simulation sandbox (sim.rs): offers "view as a simulated user". `serve` refuses it
    /// unless the database's name ends in `_sim`.
    pub simulation: bool,
    /// What the admins' alerts watch (ops.rs).
    pub ops: OpsConfig,
    /// Where to report security problems (`mailto:` or https), published in
    /// /.well-known/security.txt. Unset: no security.txt.
    pub security_contact: Option<String>,
    /// SLAPorSLOP's published email for legal notices and everything else (`SLOP_CONTACT_EMAIL`),
    /// shown on the contact page and, without `security_contact`, in security.txt.
    pub contact_email: Option<String>,
    /// Where this SLAPorSLOP's source code is published (`SLOP_SOURCE_URL`, https). The AGPL asks a
    /// network service to offer its users the source (lib.rs `source`). Unset: not public yet.
    pub source_url: Option<String>,
    /// Encrypts personal fields at rest (fields.rs): base64 of 32 random bytes in
    /// `SLOP_FIELD_KEY`. Unset: stored as they are.
    pub field_key: Option<[u8; 32]>,
    /// How many different staff must approve a sensitive action (staff.rs), counting the one
    /// who asks: 1 while SLAPorSLOP has one person, 2 once there's a second.
    pub approvals_required: u8,
}

/// Folders the admins' alerts read (ops.rs). Unset: those checks are off.
#[derive(Clone, Debug, Default)]
pub struct OpsConfig {
    /// Where slop-backup writes (its `last-success` and `last-restore-check`).
    pub backup_dir: Option<std::path::PathBuf>,
    /// The deploy folder (`builds/failed-<sha>` marks commits whose tests failed).
    pub deploy_dir: Option<std::path::PathBuf>,
}

/// Updates for the SLAPorSLOP desktop app itself (desktop_updates.rs).
/// Browser demos (demos.rs): off unless `SLOP_PLAY_URL` names the separate origin they're
/// served from.
#[derive(Clone, Debug)]
pub struct DemoConfig {
    /// The demos' own origin, e.g. https://play.slop.example (never SLAPorSLOP's own).
    pub play_url: Option<Url>,
    /// Where unpacked demos are kept.
    pub dir: std::path::PathBuf,
    /// Days after release a demo is hosted.
    pub days: i64,
    /// Demos hosted at once.
    pub max_live: i64,
    /// Bytes served per day across all demos; past it, "install instead".
    pub daily_bytes: u64,
    /// Largest web build (zip) and its unpacked size.
    pub max_zip_bytes: u64,
    pub max_unpacked_bytes: u64,
}

impl Default for DemoConfig {
    fn default() -> Self {
        Self {
            play_url: None,
            dir: std::env::temp_dir().join("slop-demos"),
            days: 14,
            max_live: 10,
            daily_bytes: 20 * 1024 * 1024 * 1024,
            max_zip_bytes: 100 * 1024 * 1024,
            max_unpacked_bytes: 250 * 1024 * 1024,
        }
    }
}

#[derive(Clone)]
pub struct DesktopConfig {
    /// Where uploaded builds are kept.
    pub dir: Option<std::path::PathBuf>,
    /// Signs builds for the app's updater (`slop-api keys generate-updater`).
    pub updater_key: Option<minisign::SecretKey>,
    /// SLAPorSLOP's own repository (`owner/repo`); only its `workflow` on `git_ref` may upload.
    pub repo: Option<String>,
    /// The git ref whose workflow runs may upload (`SLOP_DESKTOP_REF`, main by default).
    pub git_ref: String,
    /// The workflow file in `.github/workflows` that builds the app (`SLOP_DESKTOP_WORKFLOW`).
    pub workflow: String,
    /// The GitHub environment the uploading job must run in (`SLOP_DESKTOP_ENVIRONMENT`): in
    /// production `desktop-updates`, which only the pipeline's publish-windows job uses, after the
    /// owner approved `production`, so only an approved run can update production's players. Unset, the server takes no uploads from GitHub at all: the
    /// test server builds its own apps (deploy/README.md, "The desktop app").
    pub environment: Option<String>,
}

/// Production's channel: approved pipeline runs on main.
pub const DEFAULT_DESKTOP_REF: &str = "refs/heads/main";
/// The workflow that builds production's Windows app (.github/workflows/pipeline.yml).
pub const DEFAULT_DESKTOP_WORKFLOW: &str = "pipeline.yml";

impl Default for DesktopConfig {
    fn default() -> Self {
        Self {
            dir: None,
            updater_key: None,
            repo: None,
            git_ref: DEFAULT_DESKTOP_REF.to_string(),
            workflow: DEFAULT_DESKTOP_WORKFLOW.to_string(),
            environment: None,
        }
    }
}

impl fmt::Debug for DesktopConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DesktopConfig")
            .field("dir", &self.dir)
            .field(
                "updater_key",
                &self.updater_key.as_ref().map(|_| "<redacted>"),
            )
            .field("repo", &self.repo)
            .field("git_ref", &self.git_ref)
            .field("workflow", &self.workflow)
            .field("environment", &self.environment)
            .finish()
    }
}

/// Phone and browser notifications (push.rs).
#[derive(Clone)]
pub struct PushConfig {
    /// SLAPorSLOP's VAPID key (`SLOP_VAPID_PRIVATE_KEY`).
    pub key: p256::ecdsa::SigningKey,
    /// Who push services contact about SLAPorSLOP's pushes (`SLOP_VAPID_SUBJECT`, mailto: or https:).
    pub subject: String,
    /// Push hosts besides the known ones. Tests only.
    pub extra_hosts: Vec<String>,
    /// Plain-http endpoints. Tests only.
    pub allow_http: bool,
}

impl fmt::Debug for PushConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PushConfig")
            .field("key", &"<redacted>")
            .field("subject", &self.subject)
            .finish()
    }
}

/// Sending product emails over SMTP (notify.rs).
#[derive(Clone)]
pub struct EmailConfig {
    /// `smtps://user:password@host:465` or `smtp://user:password@host:587` (STARTTLS).
    pub smtp_url: String,
    /// The From address, e.g. `SLAPorSLOP <notifications@slop.example>`.
    pub from: String,
}

impl std::fmt::Debug for EmailConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EmailConfig")
            .field("from", &self.from)
            .finish_non_exhaustive()
    }
}

/// People payments (people/stripe.rs).
#[derive(Clone, Debug, Default)]
pub struct PaymentsConfig {
    /// Stripe Connect. Unset: payments are simulated (sandbox, development) or off.
    pub stripe: Option<StripeConfig>,
    /// Without Stripe, record payments as simulated instead of refusing them. Only the simulation
    /// sandbox and development servers turn this on; `serve` refuses it on other databases.
    pub simulated: bool,
    /// SLAPorSLOP's VAT registration numbers, shown on fee statements (`SLOP_VAT_ID`).
    pub vat_id: Option<String>,
    /// The EU's VIES service for checking VAT numbers (`SLOP_VIES_URL`; "off" to skip).
    pub vies_url: Option<Url>,
}

#[derive(Clone)]
pub struct StripeConfig {
    /// The platform's secret key (`sk_live_…` / `sk_test_…`).
    pub secret_key: String,
    /// The webhook endpoints' signing secrets (`whsec_…`), comma-separated: Stripe gives each
    /// endpoint its own, and there are two (connected accounts, and the platform's own events).
    pub webhook_secret: String,
    /// Stripe's API. Changed only by tests.
    pub api_base: Url,
}

impl fmt::Debug for StripeConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StripeConfig")
            .field("secret_key", &"<redacted>")
            .field("webhook_secret", &"<redacted>")
            .field("api_base", &self.api_base)
            .finish()
    }
}

/// Store-page pictures and videos (media.rs), and profile pictures (avatars.rs).
#[derive(Clone, Debug)]
pub struct MediaConfig {
    /// Where GitHub serves repository files: `<base><owner>/<repo>/<commit>/<path>`. Not the
    /// API, so it doesn't use SLAPorSLOP's request allowance. Changed only by tests.
    pub github_raw_base: Url,
    /// Where GitHub serves account pictures: `<base>u/<account ID>`. Changed only by tests.
    pub github_avatar_base: Url,
    /// Hosts (with any port, over http too) profile pictures may also come from, besides each
    /// sign-in provider's own. Only for tests, whose fake providers run on this machine.
    pub avatar_test_hosts: Vec<String>,
}

impl Default for MediaConfig {
    fn default() -> Self {
        Self {
            github_raw_base: "https://raw.githubusercontent.com/"
                .parse()
                .expect("valid URL"),
            github_avatar_base: "https://avatars.githubusercontent.com/"
                .parse()
                .expect("valid URL"),
            avatar_test_hosts: Vec::new(),
        }
    }
}

/// Release fetching and signing.
#[derive(Clone)]
pub struct ReleaseConfig {
    /// SLAPorSLOP's manifest signing key (base64 Ed25519 secret). Without it, nothing can be approved.
    /// Production keeps this in a KMS (SECURITY §8.3); see `slop-api keys generate`.
    pub signing_key: Option<slop_manifest::ed25519_dalek::SigningKey>,
    /// Largest release file SLAPorSLOP will fetch and hash. GitHub's own limit is 2 GiB per file.
    pub max_file_bytes: u64,
    /// GitHub REST API, for checking that a release's commit exists in the linked repo.
    pub github_api_base: Url,
    /// Lets release files use plain http. Only for local development and tests.
    pub allow_http_downloads: bool,
    /// Refuse to approve builds without a verified maker signature (SECURITY §5.3). Only turn this
    /// off for local development.
    pub require_maker_signature: bool,
    /// The scan step (scan.rs).
    pub scanner: crate::scan::Scanner,
    /// Days between re-scans of every live release (rescan.rs). 0: only when someone reports an
    /// app or newer signatures match one of its programs (the default since 2026-11-17).
    pub rescan_every_days: u32,
    /// How long a release waits for its files' scans from the maker's GitHub runner (Slop
    /// Check) before SLAPorSLOP scans them itself (releases.rs `resume_next`).
    pub ci_scan_wait: time::Duration,
    /// Slop Build's recipe, as `owner/repo/.github/workflows/build.yml`. Unset: Slop Build is off.
    pub slop_build_workflow: Option<String>,
    /// The recipe tag makers pin, e.g. `v1`.
    pub slop_build_version: String,
    /// Issuer of GitHub Actions OIDC tokens (its keys are at `<issuer>/.well-known/jwks`).
    pub github_oidc_issuer: String,
    /// Optional GitHub token, for higher API rate limits when checking commits and attestations.
    pub github_token: Option<String>,
    /// Optional GitHub token for the release watcher alone (`GITHUB_WATCH_TOKEN`, updates.rs): its
    /// polls then count against this token's allowance, not `github_token`'s. Where it can't see a
    /// repository (a private one), the watcher asks again with `github_token`.
    pub github_watch_token: Option<String>,
    /// SLAPorSLOP's GitHub App, when configured (github_app.rs).
    pub github_app: Option<GithubAppConfig>,
    /// Posts each release's state as a commit status on its GitHub commit, for apps whose maker
    /// switched it on (commit_status.rs). Needs the GitHub App with "Commit statuses: Read and
    /// write". Off unless SLOP_GITHUB_STATUSES is 1 or true.
    pub github_statuses: bool,
    /// Only a repository's GitHub owner may link it (repo_owner.rs). Off only in tests and the
    /// simulation sandbox, whose players have no GitHub accounts (`SLOP_REQUIRE_REPO_OWNER`).
    pub require_repo_owner: bool,
    /// Encrypts makers' read-only tokens for private repositories outside GitHub
    /// (repo_tokens.rs): base64 of 32 random bytes in `SLOP_REPO_TOKEN_KEY`. Unset: no tokens.
    pub repo_token_key: Option<[u8; 32]>,
    /// OSV's API, for the dependency watch (dep_watch.rs).
    pub osv_api_base: Url,
    /// Hosts outside GitHub whose source the source check reads (source_scan.rs), and which API
    /// each speaks: `SLOP_SOURCE_HOSTS`, as `host=gitlab,host=gitea`.
    pub source_hosts: Vec<(String, crate::repo_tokens::Kind)>,
}

/// SLAPorSLOP's GitHub App: makers install it on a repository so GitHub sends release webhooks and
/// requests about that repository use the installation's own API allowance.
#[derive(Clone)]
pub struct GithubAppConfig {
    pub app_id: String,
    /// The App's public name, for its install link: github.com/apps/<slug>.
    pub slug: String,
    /// Signs the short-lived JWTs that ask GitHub for installation tokens.
    pub private_key: jsonwebtoken::EncodingKey,
    /// Proves webhooks come from GitHub (X-Hub-Signature-256).
    pub webhook_secret: String,
}

impl GithubAppConfig {
    /// From GITHUB_APP_ID, GITHUB_APP_SLUG, GITHUB_APP_PRIVATE_KEY_FILE and
    /// GITHUB_APP_WEBHOOK_SECRET; None unless all four are set.
    fn from_env() -> anyhow::Result<Option<Self>> {
        let get = |k: &str| env::var(k).ok().filter(|s| !s.trim().is_empty());
        let (Some(app_id), Some(slug), Some(key_file), Some(webhook_secret)) = (
            get("GITHUB_APP_ID"),
            get("GITHUB_APP_SLUG"),
            get("GITHUB_APP_PRIVATE_KEY_FILE"),
            get("GITHUB_APP_WEBHOOK_SECRET"),
        ) else {
            return Ok(None);
        };
        let pem = std::fs::read(&key_file).with_context(|| format!("reading {key_file}"))?;
        let private_key = jsonwebtoken::EncodingKey::from_rsa_pem(&pem)
            .context("GITHUB_APP_PRIVATE_KEY_FILE must be the App's .pem private key")?;
        Ok(Some(Self {
            app_id: app_id.trim().to_string(),
            slug: slug.trim().to_string(),
            private_key,
            webhook_secret,
        }))
    }
}

impl fmt::Debug for ReleaseConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ReleaseConfig")
            .field(
                "signing_key",
                &self.signing_key.as_ref().map(|_| "<redacted>"),
            )
            .field("max_file_bytes", &self.max_file_bytes)
            .field("github_api_base", &self.github_api_base.as_str())
            .field("allow_http_downloads", &self.allow_http_downloads)
            .field("require_maker_signature", &self.require_maker_signature)
            .field("scanner", &self.scanner)
            .field("rescan_every_days", &self.rescan_every_days)
            .field("ci_scan_wait", &self.ci_scan_wait)
            .field("slop_build_workflow", &self.slop_build_workflow)
            .field("slop_build_version", &self.slop_build_version)
            .field("github_oidc_issuer", &self.github_oidc_issuer)
            .field(
                "github_token",
                &self.github_token.as_ref().map(|_| "<redacted>"),
            )
            .field(
                "github_watch_token",
                &self.github_watch_token.as_ref().map(|_| "<redacted>"),
            )
            .field(
                "github_app",
                &self.github_app.as_ref().map(|a| (&a.app_id, &a.slug)),
            )
            .field("github_statuses", &self.github_statuses)
            .finish()
    }
}

#[derive(Clone)]
pub struct GithubConfig {
    pub client_id: String,
    pub client_secret: String,
    pub oauth_base: Url,
    pub api_base: Url,
}

impl fmt::Debug for GithubConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GithubConfig")
            .field("client_id", &self.client_id)
            .field("client_secret", &"<redacted>")
            .field("oauth_base", &self.oauth_base.as_str())
            .field("api_base", &self.api_base.as_str())
            .finish()
    }
}

/// An OAuth provider's app and addresses (auth/oauth.rs).
#[derive(Clone)]
pub struct OAuthConfig {
    pub client_id: String,
    pub client_secret: String,
    pub authorize_url: Url,
    pub token_url: Url,
    /// Where the account's profile is read (and, for Git hosts, who owns a repository).
    pub api_base: Url,
}

impl fmt::Debug for OAuthConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OAuthConfig")
            .field("client_id", &self.client_id)
            .field("client_secret", &"<redacted>")
            .field("authorize_url", &self.authorize_url.as_str())
            .finish()
    }
}

impl OAuthConfig {
    /// From `{PREFIX}_CLIENT_ID` and `{PREFIX}_CLIENT_SECRET`, with the provider's usual
    /// addresses (overridable with `{PREFIX}_AUTHORIZE_URL`, `_TOKEN_URL`, `_API_BASE`).
    fn from_env(
        prefix: &str,
        authorize: &str,
        token: &str,
        api: &str,
    ) -> anyhow::Result<Option<Self>> {
        let (Ok(client_id), Ok(client_secret)) = (
            env::var(format!("{prefix}_CLIENT_ID")),
            env::var(format!("{prefix}_CLIENT_SECRET")),
        ) else {
            return Ok(None);
        };
        if client_id.is_empty() {
            return Ok(None);
        }
        let url = |name: &str, default: &str| -> anyhow::Result<Url> {
            var_or(&format!("{prefix}_{name}"), default)
                .parse()
                .with_context(|| format!("{prefix}_{name}"))
        };
        Ok(Some(Self {
            client_id,
            client_secret,
            authorize_url: url("AUTHORIZE_URL", authorize)?,
            token_url: url("TOKEN_URL", token)?,
            api_base: url("API_BASE", api)?,
        }))
    }
}

/// Stage time limits, the dead-project rule (DESIGN §8), and when a category is worth showing.
#[derive(Clone, Copy, Debug)]
pub struct CatalogRules {
    pub dead_after_days: i32,
    pub coming_soon_days: i32,
    pub beta_days: i32,
    /// A category is in the store's menus and on its front page once this many apps are in it, so
    /// a young store doesn't lead people to empty shelves. Its own page works either way.
    pub category_min_apps: i32,
}

impl Default for CatalogRules {
    fn default() -> Self {
        Self {
            dead_after_days: 90,
            coming_soon_days: 365,
            beta_days: 365,
            category_min_apps: 5,
        }
    }
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let bind = var_or("SLOP_BIND", "127.0.0.1:8080")
            .parse()
            .context("SLOP_BIND")?;
        let database_url = env::var("DATABASE_URL").context("DATABASE_URL is required")?;
        let migrate_database_url = env::var("SLOP_MIGRATE_DATABASE_URL")
            .ok()
            .filter(|s| !s.is_empty());
        // phishunt.io (CC0) and PhishDestroy's destroylist (MIT) by default, both free for
        // commercial use; "off" for none. (URLhaus was the default until 2026-11-19: abuse.ch's
        // lists need a key now and aren't for commercial use, SECURITY §5.)
        let bad_link_feeds = match env::var("SLOP_BAD_LINK_FEEDS") {
            Ok(v) if v.trim() == "off" => vec![],
            Ok(v) if !v.trim().is_empty() => v
                .split(',')
                .map(|s| s.trim().parse())
                .collect::<Result<_, _>>()
                .context("SLOP_BAD_LINK_FEEDS: addresses separated by commas")?,
            _ => vec![
                "https://phishunt.io/feed.txt".parse()?,
                "https://huggingface.co/datasets/phishdestroy/destroylist/resolve/main/urls.txt"
                    .parse()?,
            ],
        };
        let public_url: Url = var_or("SLOP_PUBLIC_URL", "http://localhost:8080")
            .parse()
            .context("SLOP_PUBLIC_URL")?;
        if public_url.path() != "/" {
            bail!("SLOP_PUBLIC_URL must be an origin with no path");
        }
        let former_urls: Vec<Url> = env::var("SLOP_FORMER_URLS")
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.parse::<Url>())
            .collect::<Result<_, _>>()
            .context("SLOP_FORMER_URLS: origins separated by commas")?;
        if former_urls.iter().any(|u| u.path() != "/") {
            bail!("SLOP_FORMER_URLS must be origins with no path");
        }

        let github = match (
            env::var("GITHUB_CLIENT_ID"),
            env::var("GITHUB_CLIENT_SECRET"),
        ) {
            (Ok(client_id), Ok(client_secret)) if !client_id.is_empty() => Some(GithubConfig {
                client_id,
                client_secret,
                oauth_base: var_or("GITHUB_OAUTH_BASE", "https://github.com/")
                    .parse()
                    .context("GITHUB_OAUTH_BASE")?,
                api_base: var_or("GITHUB_API_BASE", "https://api.github.com/")
                    .parse()
                    .context("GITHUB_API_BASE")?,
            }),
            _ => None,
        };
        let google = OAuthConfig::from_env(
            "GOOGLE",
            "https://accounts.google.com/o/oauth2/v2/auth",
            "https://oauth2.googleapis.com/token",
            "https://openidconnect.googleapis.com/v1/",
        )?;
        let gitlab = OAuthConfig::from_env(
            "GITLAB",
            "https://gitlab.com/oauth/authorize",
            "https://gitlab.com/oauth/token",
            "https://gitlab.com/api/v4/",
        )?;
        let bitbucket = OAuthConfig::from_env(
            "BITBUCKET",
            "https://bitbucket.org/site/oauth2/authorize",
            "https://bitbucket.org/site/oauth2/access_token",
            "https://api.bitbucket.org/2.0/",
        )?;
        let microsoft = OAuthConfig::from_env(
            "MICROSOFT",
            "https://login.microsoftonline.com/common/oauth2/v2.0/authorize",
            "https://login.microsoftonline.com/common/oauth2/v2.0/token",
            "https://graph.microsoft.com/",
        )?;
        let discord = OAuthConfig::from_env(
            "DISCORD",
            "https://discord.com/oauth2/authorize",
            "https://discord.com/api/oauth2/token",
            "https://discord.com/api/",
        )?;

        let trusted_origins = list_var("SLOP_TRUSTED_ORIGINS");

        let country_header = env::var("SLOP_COUNTRY_HEADER")
            .ok()
            .filter(|s| !s.is_empty());

        let defaults = CatalogRules::default();
        let catalog = CatalogRules {
            dead_after_days: int_var("SLOP_DEAD_AFTER_DAYS", defaults.dead_after_days)?,
            coming_soon_days: int_var("SLOP_COMING_SOON_DAYS", defaults.coming_soon_days)?,
            beta_days: int_var("SLOP_BETA_DAYS", defaults.beta_days)?,
            category_min_apps: int_var("SLOP_CATEGORY_MIN_APPS", defaults.category_min_apps)?,
        };

        let signing_key = match env::var("SLOP_SIGNING_KEY") {
            Ok(v) if !v.is_empty() => Some(
                slop_manifest::signing_key_from_base64(&v)
                    .context("SLOP_SIGNING_KEY must be a base64 32-byte Ed25519 key")?,
            ),
            _ => None,
        };
        let releases = ReleaseConfig {
            signing_key,
            max_file_bytes: var_or("SLOP_MAX_FILE_BYTES", "2147483648")
                .parse()
                .context("SLOP_MAX_FILE_BYTES")?,
            github_api_base: var_or("GITHUB_API_BASE", "https://api.github.com/")
                .parse()
                .context("GITHUB_API_BASE")?,
            allow_http_downloads: var_or("SLOP_ALLOW_HTTP_DOWNLOADS", "false") == "true",
            require_maker_signature: var_or("SLOP_REQUIRE_MAKER_SIGNATURE", "true") != "false",
            scanner: match var_or("SLOP_SCANNER", "off").trim() {
                // SLAPorSLOP's scanning server (deploy/README.md, "Scanning server").
                "remote" => crate::scan::Scanner::remote(
                    &var_or("SLOP_SCAN_URL", ""),
                    &var_or("SLOP_SCAN_TOKEN", ""),
                )?,
                other => crate::scan::Scanner::from_setting(
                    other,
                    &var_or("SLOP_SCAN_COMMAND", "slop-scan"),
                )?,
            },
            rescan_every_days: var_or("SLOP_RESCAN_EVERY_DAYS", "0")
                .parse()
                .context("SLOP_RESCAN_EVERY_DAYS")?,
            ci_scan_wait: time::Duration::minutes(
                var_or("SLOP_CI_SCAN_WAIT_MINUTES", "30")
                    .parse()
                    .context("SLOP_CI_SCAN_WAIT_MINUTES")?,
            ),
            slop_build_workflow: env::var("SLOP_BUILD_WORKFLOW")
                .ok()
                .map(|s| {
                    s.trim()
                        .trim_start_matches("https://github.com/")
                        .trim_end_matches('@')
                        .to_string()
                })
                .filter(|s| !s.is_empty()),
            slop_build_version: var_or("SLOP_BUILD_VERSION", "v1"),
            github_oidc_issuer: var_or(
                "GITHUB_OIDC_ISSUER",
                "https://token.actions.githubusercontent.com",
            ),
            github_token: env::var("GITHUB_TOKEN").ok().filter(|s| !s.is_empty()),
            github_watch_token: env::var("GITHUB_WATCH_TOKEN")
                .ok()
                .filter(|s| !s.is_empty()),
            github_app: GithubAppConfig::from_env()?,
            github_statuses: switched_on(&var_or("SLOP_GITHUB_STATUSES", "false")),
            require_repo_owner: var_or("SLOP_REQUIRE_REPO_OWNER", "true") != "false",
            repo_token_key: match env::var("SLOP_REPO_TOKEN_KEY") {
                Ok(v) if !v.is_empty() => {
                    use base64::Engine;
                    let bytes = base64::engine::general_purpose::STANDARD
                        .decode(v.trim())
                        .context("SLOP_REPO_TOKEN_KEY must be base64")?;
                    Some(
                        <[u8; 32]>::try_from(bytes.as_slice())
                            .map_err(|_| anyhow::anyhow!("SLOP_REPO_TOKEN_KEY must be 32 bytes"))?,
                    )
                }
                _ => None,
            },
            osv_api_base: var_or("OSV_API_BASE", "https://api.osv.dev/")
                .parse()
                .context("OSV_API_BASE")?,
            source_hosts: parse_source_hosts(&var_or(
                "SLOP_SOURCE_HOSTS",
                "gitlab.com=gitlab,codeberg.org=gitea,bitbucket.org=bitbucket",
            ))?,
        };

        Ok(Self {
            bind,
            database_url,
            migrate_database_url,
            bad_link_feeds,
            public_url,
            former_urls,
            github,
            google,
            gitlab,
            bitbucket,
            microsoft,
            discord,
            trusted_origins,
            country_header,
            catalog,
            releases,
            rate_limits: crate::ratelimit::Limits {
                auth_per_minute: int_var("SLOP_RATE_AUTH_PER_MIN", 20)?.max(1) as u32,
                write_per_minute: int_var("SLOP_RATE_WRITE_PER_MIN", 60)?.max(1) as u32,
                read_per_minute: int_var("SLOP_RATE_READ_PER_MIN", 600)?.max(1) as u32,
                check_per_hour: int_var("SLOP_RATE_CHECK_PER_HOUR", 20)?.max(1) as u32,
                check_github_per_hour: int_var("SLOP_CHECK_GITHUB_PER_HOUR", 40)?.max(0) as u32,
            },
            account_limit_scale: 1,
            demos: DemoConfig {
                play_url: env::var("SLOP_PLAY_URL")
                    .ok()
                    .filter(|v| !v.trim().is_empty())
                    .map(|v| v.trim().parse())
                    .transpose()
                    .context("SLOP_PLAY_URL")?,
                dir: env::var("SLOP_DEMO_DIR")
                    .ok()
                    .filter(|s| !s.is_empty())
                    .map(std::path::PathBuf::from)
                    .unwrap_or_else(|| DemoConfig::default().dir),
                days: i64::from(int_var("SLOP_DEMO_DAYS", 14)?.clamp(1, 30)),
                max_live: i64::from(int_var("SLOP_DEMO_MAX", 10)?.max(0)),
                daily_bytes: (int_var("SLOP_DEMO_DAILY_GB", 20)?.max(0) as u64)
                    * 1024
                    * 1024
                    * 1024,
                ..DemoConfig::default()
            },
            desktop: DesktopConfig {
                dir: env::var("SLOP_DESKTOP_DIR")
                    .ok()
                    .filter(|s| !s.is_empty())
                    .map(std::path::PathBuf::from),
                updater_key: match env::var("SLOP_UPDATER_KEY") {
                    Ok(v) if !v.is_empty() => Some(
                        crate::desktop_updates::updater_key_from_base64(&v)
                            .context("SLOP_UPDATER_KEY isn't a valid updater key")?,
                    ),
                    _ => None,
                },
                repo: env::var("SLOP_DESKTOP_REPO").ok().filter(|s| !s.is_empty()),
                git_ref: desktop_ref(&env::var("SLOP_DESKTOP_REF").unwrap_or_default())?,
                workflow: desktop_workflow(&env::var("SLOP_DESKTOP_WORKFLOW").unwrap_or_default())?,
                environment: desktop_environment(
                    &env::var("SLOP_DESKTOP_ENVIRONMENT").unwrap_or_default(),
                )?,
            },
            media: MediaConfig {
                github_raw_base: var_or("GITHUB_RAW_BASE", "https://raw.githubusercontent.com/")
                    .parse()
                    .context("GITHUB_RAW_BASE")?,
                ..MediaConfig::default()
            },
            payments: PaymentsConfig {
                stripe: match (
                    env::var("STRIPE_SECRET_KEY"),
                    env::var("STRIPE_WEBHOOK_SECRET"),
                ) {
                    (Ok(secret_key), Ok(webhook_secret))
                        if !secret_key.is_empty() && !webhook_secret.is_empty() =>
                    {
                        Some(StripeConfig {
                            secret_key,
                            webhook_secret,
                            api_base: var_or("STRIPE_API_BASE", "https://api.stripe.com/")
                                .parse()
                                .context("STRIPE_API_BASE")?,
                        })
                    }
                    _ => None,
                },
                simulated: var_or("SLOP_PAYMENTS", "off") == "simulated"
                    || var_or("SLOP_SIMULATION", "false") == "true",
                vat_id: env::var("SLOP_VAT_ID")
                    .ok()
                    .filter(|v| !v.trim().is_empty()),
                vies_url: match var_or(
                    "SLOP_VIES_URL",
                    "https://ec.europa.eu/taxation_customs/vies/rest-api/check-vat-number",
                )
                .as_str()
                {
                    "off" | "" => None,
                    url => Some(url.parse().context("SLOP_VIES_URL")?),
                },
            },
            doh_url: var_or("SLOP_DOH_URL", "https://cloudflare-dns.com/dns-query")
                .parse()
                .context("SLOP_DOH_URL")?,
            push: match env::var("SLOP_VAPID_PRIVATE_KEY") {
                Ok(key) if !key.trim().is_empty() => Some(PushConfig {
                    key: crate::push::parse_key(&key).context("SLOP_VAPID_PRIVATE_KEY")?,
                    subject: var_or("SLOP_VAPID_SUBJECT", "mailto:support@slop.example"),
                    extra_hosts: vec![],
                    allow_http: false,
                }),
                _ => None,
            },
            email: match (env::var("SLOP_SMTP_URL"), env::var("SLOP_EMAIL_FROM")) {
                (Ok(smtp_url), Ok(from)) if !smtp_url.is_empty() && !from.is_empty() => {
                    Some(EmailConfig { smtp_url, from })
                }
                _ => None,
            },
            web_dir: env::var("SLOP_WEB_DIR")
                .ok()
                .filter(|s| !s.is_empty())
                .map(std::path::PathBuf::from),
            client_ip_header: env::var("SLOP_CLIENT_IP_HEADER")
                .ok()
                .filter(|s| !s.is_empty())
                .map(|s| s.to_ascii_lowercase()),
            simulation: var_or("SLOP_SIMULATION", "false") == "true",
            security_contact: env::var("SLOP_SECURITY_CONTACT")
                .ok()
                .map(|v| v.trim().to_string())
                .filter(|v| v.starts_with("mailto:") || v.starts_with("https://")),
            contact_email: env::var("SLOP_CONTACT_EMAIL")
                .ok()
                .and_then(|v| email_address(&v)),
            source_url: env::var("SLOP_SOURCE_URL")
                .ok()
                .map(|v| v.trim().trim_end_matches('/').to_string())
                .filter(|v| v.starts_with("https://")),
            field_key: match env::var("SLOP_FIELD_KEY") {
                Ok(v) if !v.is_empty() => {
                    use base64::Engine;
                    let bytes = base64::engine::general_purpose::STANDARD
                        .decode(v.trim())
                        .context("SLOP_FIELD_KEY must be base64")?;
                    Some(
                        <[u8; 32]>::try_from(bytes.as_slice())
                            .map_err(|_| anyhow::anyhow!("SLOP_FIELD_KEY must be 32 bytes"))?,
                    )
                }
                _ => None,
            },
            approvals_required: var_or("SLOP_APPROVALS_REQUIRED", "1")
                .parse()
                .context("SLOP_APPROVALS_REQUIRED")?,
            ops: OpsConfig {
                backup_dir: env::var("SLOP_OPS_BACKUP_DIR")
                    .ok()
                    .filter(|v| !v.is_empty())
                    .map(Into::into),
                deploy_dir: env::var("SLOP_OPS_DEPLOY_DIR")
                    .ok()
                    .filter(|v| !v.is_empty())
                    .map(Into::into),
            },
        })
    }

    /// The site's address for a request that came in on `host`: the former address it names, if
    /// it's one (SLOP_FORMER_URLS), otherwise the public one. Desktop apps built for a former
    /// address only open pages on it (it redirects to the new one).
    pub fn origin_for_host(&self, host: Option<&str>) -> &Url {
        let authority = |u: &Url| match (u.host_str(), u.port()) {
            (Some(h), Some(p)) => format!("{h}:{p}"),
            (Some(h), None) => h.to_string(),
            _ => String::new(),
        };
        host.and_then(|h| {
            self.former_urls
                .iter()
                .find(|u| authority(u).eq_ignore_ascii_case(h))
        })
        .unwrap_or(&self.public_url)
    }

    /// Cookies are `Secure` (and use the `__Host-` prefix) whenever the site is served over HTTPS.
    pub fn secure_cookies(&self) -> bool {
        self.public_url.scheme() == "https"
    }
}

fn var_or(name: &str, default: &str) -> String {
    env::var(name)
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| default.to_string())
}

/// A switch that is on for `1` or `true` (SLOP_GITHUB_STATUSES).
fn switched_on(value: &str) -> bool {
    matches!(value.trim(), "1" | "true")
}

fn list_var(name: &str) -> Vec<String> {
    env::var(name)
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect()
}

fn int_var(name: &str, default: i32) -> anyhow::Result<i32> {
    match env::var(name) {
        Ok(v) if !v.is_empty() => v
            .parse()
            .with_context(|| format!("{name} must be a number")),
        _ => Ok(default),
    }
}

/// `host=gitlab,host=gitea` (source_scan.rs). Bitbucket isn't read yet.
fn parse_source_hosts(s: &str) -> anyhow::Result<Vec<(String, crate::repo_tokens::Kind)>> {
    use crate::repo_tokens::Kind;
    s.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|entry| {
            let (host, kind) = entry
                .split_once('=')
                .with_context(|| format!("SLOP_SOURCE_HOSTS: {entry:?} isn't host=kind"))?;
            match Kind::parse(kind.trim()) {
                Some(k) => Ok((host.trim().to_ascii_lowercase(), k)),
                None => {
                    anyhow::bail!("SLOP_SOURCE_HOSTS: {kind:?} must be gitlab, gitea or bitbucket")
                }
            }
        })
        .collect()
}

/// A plain email address from a setting (a leading `mailto:` is dropped), or `None` when it
/// isn't one.
fn email_address(raw: &str) -> Option<String> {
    let v = raw.trim();
    let v = v.strip_prefix("mailto:").unwrap_or(v);
    let (local, domain) = v.split_once('@')?;
    let ok = !local.is_empty()
        && domain.contains('.')
        && !domain.contains('@')
        && v.len() <= 254
        && !v
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || "<>\"(),;:[]".contains(c));
    ok.then(|| v.to_string())
}

/// `SLOP_DESKTOP_REF`: a full ref name such as `refs/heads/main` (the default when unset). A bare
/// name like `main` would never match a run's workflow ref and silently refuse every upload, so
/// it stops the server instead.
fn desktop_ref(value: &str) -> anyhow::Result<String> {
    let v = value.trim();
    if v.is_empty() {
        return Ok(DEFAULT_DESKTOP_REF.to_string());
    }
    anyhow::ensure!(
        v.starts_with("refs/") && !v.chars().any(|c| c.is_whitespace() || c == '@'),
        "SLOP_DESKTOP_REF must be a full git ref, like refs/heads/main or refs/tags/production"
    );
    Ok(v.to_string())
}

/// `SLOP_DESKTOP_WORKFLOW`: a workflow's file name, like `pipeline.yml` (the default when unset).
/// A path or a ref in it would never match a run's workflow ref, so it stops the server instead.
fn desktop_workflow(value: &str) -> anyhow::Result<String> {
    let v = value.trim();
    if v.is_empty() {
        return Ok(DEFAULT_DESKTOP_WORKFLOW.to_string());
    }
    anyhow::ensure!(
        (v.ends_with(".yml") || v.ends_with(".yaml"))
            && v.len() > 4
            && v.chars()
                .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)),
        "SLOP_DESKTOP_WORKFLOW must be a workflow file name, like pipeline.yml"
    );
    Ok(v.to_string())
}

/// `SLOP_DESKTOP_ENVIRONMENT`: a GitHub environment's name, or none (no uploads from GitHub).
fn desktop_environment(value: &str) -> anyhow::Result<Option<String>> {
    let v = value.trim();
    if v.is_empty() {
        return Ok(None);
    }
    anyhow::ensure!(
        v.len() <= 255 && !v.chars().any(|c| c.is_control() || "'\"`,;".contains(c)),
        "SLOP_DESKTOP_ENVIRONMENT must be a GitHub environment's name, like production"
    );
    Ok(Some(v.to_string()))
}

#[cfg(test)]
mod tests {
    use super::{desktop_environment, desktop_ref, desktop_workflow, email_address, switched_on};

    #[test]
    fn github_statuses_is_on_for_1_or_true() {
        for on in ["1", "true", " true "] {
            assert!(switched_on(on), "{on}");
        }
        for off in ["", "0", "false", "yes", "TRUE", "on", "2"] {
            assert!(!switched_on(off), "{off}");
        }
    }

    #[test]
    fn desktop_workflows_are_file_names_and_environments_optional() {
        assert_eq!(desktop_workflow("").unwrap(), "pipeline.yml");
        assert_eq!(desktop_workflow(" release.yaml ").unwrap(), "release.yaml");
        for bad in [
            ".github/workflows/pipeline.yml",
            "pipeline.yml@refs/heads/main",
            "pipeline",
            ".yml",
            "pipe line.yml",
        ] {
            assert!(desktop_workflow(bad).is_err(), "{bad}");
        }
        assert_eq!(desktop_environment("  ").unwrap(), None);
        assert_eq!(
            desktop_environment(" production ").unwrap().as_deref(),
            Some("production")
        );
        assert!(desktop_environment("prod\nuction").is_err());
    }

    #[test]
    fn desktop_refs_are_full_ref_names() {
        assert_eq!(desktop_ref("").unwrap(), "refs/heads/main");
        assert_eq!(desktop_ref("  ").unwrap(), "refs/heads/main");
        assert_eq!(
            desktop_ref(" refs/tags/production ").unwrap(),
            "refs/tags/production"
        );
        for bad in [
            "production",
            "main",
            "heads/main",
            "refs/tags/a b",
            "refs/x@y",
        ] {
            assert!(desktop_ref(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn contact_emails_are_plain_addresses() {
        assert_eq!(
            email_address(" mailto:slop@example.com ").as_deref(),
            Some("slop@example.com")
        );
        assert_eq!(
            email_address("slop@example.com").as_deref(),
            Some("slop@example.com")
        );
        for bad in [
            "",
            "slop",
            "@example.com",
            "slop@localhost",
            "a@b@c.com",
            "a b@c.com",
            "<a@b.com>",
        ] {
            assert_eq!(email_address(bad), None, "{bad}");
        }
    }
}
