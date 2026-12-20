// SPDX-License-Identifier: AGPL-3.0-or-later
//! A fix for every problem SLAPorSLOP's checks find (plan phase 10): `GET /v1/apps/{slug}/fixes`, for
//! the maker and their AI agent (maker_agents.rs).
//!
//! Each fix says what's wrong, where (file and line, from the checks), and exactly what to do, as
//! an instruction a coding agent can follow in the repository. They're built from fixed text and
//! the check results: SLAPorSLOP calls no AI model. The guide sections they point to are readable with
//! `GET /v1/maker/publishing-guide/{section}`. A browser game gets no fixes about what only the
//! SLAPorSLOP app's installs have (`SLOP_SAVE_DIR`, Slop Pulse), and its releases are play
//! addresses. The Content Policy's rule on code from outside SLAPorSLOP covers neither browser
//! games nor dedicated servers ("Browser games and dedicated servers"), so code loading is never a
//! `must` for them (`AppType`).
//!
//! A `must` item blocks Publish (owner decision 2026-11-20): while a release has one, its maker
//! can't publish it (publish.rs). `of_release` is what a release has, as Publish, the Releases
//! page and this endpoint all judge it: the stored checks, with what depends on the store page
//! judged again against the page as it is now (`source_scan::flagged_now`), so declaring on the
//! page that the app goes online is enough for that one. A `must` that's a false alarm (a
//! "possible secret" that isn't one) is for SLAPorSLOP staff: the maker asks them about the
//! release (holds.rs), and staff can allow publishing that release anyway
//! (`releases.must_fix_waived_at`). `should` items never stop it.
//!
//! `GET /v1/apps/{slug}/source-check` is the same before there's a release (2026-11-10): a dry
//! run of the source check at a commit the maker has pushed, answering with the fixes a release
//! there would get. It stores nothing and sends nothing for review. Each run downloads the
//! repository, so an account gets a number of them an hour (limits.rs), two run at a time, and
//! the answer for a commit is kept a few minutes (checks.rs).

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::get,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::PgConnection;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{
    AppState,
    auth::session::CurrentUser,
    catalog,
    error::{ApiError, ApiResult},
    limits::{self, Action},
    source_scan,
};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/apps/{slug}/fixes", get(fixes))
        .route("/apps/{slug}/source-check", get(source_check))
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Fix {
    /// A short key, e.g. `licence:no_file`, `saves`, `secret`.
    pub kind: String,
    /// `must`: the release can't be published until it's fixed (publish.rs), unless SLAPorSLOP
    /// staff allow it anyway. `should`: it can be published, but players see it or it causes
    /// trouble. `recommended`: never holds anything up, but the store page is better with it
    /// (e.g. an icon).
    pub severity: &'static str,
    pub problem: String,
    /// What to do, written for a coding agent working in the repository.
    pub instruction: String,
    /// The publishing guide section with the details, if one helps.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guide_section: Option<&'static str>,
}

/// A fix in brief, on a release (releases.rs `ReleaseInfo`): enough to say what stops Publish.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct FixBrief {
    pub kind: String,
    pub problem: String,
}

impl From<&Fix> for FixBrief {
    fn from(f: &Fix) -> Self {
        Self {
            kind: f.kind.clone(),
            problem: f.problem.clone(),
        }
    }
}

/// What one release's checks found, as Publish judges it.
#[derive(Debug)]
pub struct ReleaseFixes {
    /// Every fix, in `from_checks` order, then the advisories.
    pub fixes: Vec<Fix>,
    /// When SLAPorSLOP staff allowed publishing it anyway (holds.rs), if they did.
    pub waived_at: Option<OffsetDateTime>,
}

impl ReleaseFixes {
    pub fn with(&self, severity: &str) -> Vec<FixBrief> {
        self.fixes
            .iter()
            .filter(|f| f.severity == severity)
            .map(FixBrief::from)
            .collect()
    }

    /// What stops Publish: the `must` items, unless staff allowed it anyway.
    pub fn blocking(&self) -> Vec<FixBrief> {
        if self.waived_at.is_some() {
            Vec::new()
        } else {
            self.with("must")
        }
    }
}

/// Release `release_id`'s fixes: from its stored checks (`repo_scan`, `source_checks`) and its
/// packages' advisories, with what depends on the store page judged against the page as it is
/// now. The one list Publish, the Releases page and `GET …/fixes` use.
pub async fn of_release(conn: &mut PgConnection, release_id: Uuid) -> sqlx::Result<ReleaseFixes> {
    let (app_id, repo_scan, source_checks, waived_at): (
        Uuid,
        Option<Value>,
        Option<Value>,
        Option<OffsetDateTime>,
    ) = sqlx::query_as(
        "select app_id, repo_scan, source_checks, must_fix_waived_at from releases where id = $1",
    )
    .bind(release_id)
    .fetch_one(&mut *conn)
    .await?;
    let app_type = AppType::of(&mut *conn, app_id).await?;
    let scan = match &repo_scan {
        Some(stored) => source_scan::flagged_now(conn, app_id, stored).await?,
        None => Value::Null,
    };
    let advisories: Vec<(String, String, String, Option<String>, bool)> = sqlx::query_as(
        "select package, version, vuln_id, fixed, malicious from release_advisories
         where release_id = $1 order by malicious desc, package limit 50",
    )
    .bind(release_id)
    .fetch_all(&mut *conn)
    .await?;
    let mut fixes = from_checks(
        &scan,
        source_checks.as_ref().unwrap_or(&Value::Null),
        app_type,
    );
    fixes.extend(from_advisories(&advisories));
    Ok(ReleaseFixes { fixes, waived_at })
}

/// "1 thing" or "3 things".
pub fn things(n: usize) -> String {
    if n == 1 {
        "1 thing".to_string()
    } else {
        format!("{n} things")
    }
}

#[derive(Serialize)]
struct Fixes {
    /// The release the fixes are for (the newest), if there is one.
    release: Option<ReleaseRef>,
    fixes: Vec<Fix>,
    /// The release's `must` items stop its maker publishing it (it's being checked, on hold or
    /// ready, and SLAPorSLOP staff haven't allowed it anyway).
    publish_blocked: bool,
    /// Worth doing, but never blocking a release or the store (e.g. "no icon yet"), whether or
    /// not there's a release.
    recommendations: Vec<Fix>,
    /// What to do once they're fixed.
    next: &'static str,
}

#[derive(Serialize)]
struct ReleaseRef {
    id: Uuid,
    version: String,
    status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    status_reason: Option<String>,
    /// When SLAPorSLOP staff allowed publishing it with its `must` items, if they did.
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    must_fix_waived_at: Option<OffsetDateTime>,
}

/// Which of the Content Policy's rules an app's checks are read against ("Browser games and
/// dedicated servers").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppType {
    /// A download: every rule.
    Download,
    /// A download in the Servers category (`catalog::IS_DEDICATED_SERVER`): it may load mods,
    /// maps and plugins from other places, which the rule on code from outside SLAPorSLOP doesn't
    /// cover. It's still built from its source and checked like any other release.
    DedicatedServer,
    /// It runs on its maker's website: the rules on builds and on code from outside SLAPorSLOP
    /// don't cover it, and it never gets what only the SLAPorSLOP app's installs have
    /// (`SLOP_SAVE_DIR`, a Pulse token).
    BrowserGame,
}

impl AppType {
    pub async fn of<'e>(db: impl sqlx::PgExecutor<'e>, app_id: Uuid) -> sqlx::Result<Self> {
        let (browser, server): (bool, bool) = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "select 'browser' = any(a.platforms), {} from apps a where a.id = $1",
            catalog::IS_DEDICATED_SERVER
        )))
        .bind(app_id)
        .fetch_one(db)
        .await?;
        Ok(if browser {
            Self::BrowserGame
        } else if server {
            Self::DedicatedServer
        } else {
            Self::Download
        })
    }
}

async fn fixes(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(slug): Path<String>,
) -> ApiResult<Json<Fixes>> {
    let (app_id, _) = crate::updates::owned(&state, &slug, &user).await?;
    let app_type = AppType::of(&state.db, app_id).await?;
    let in_browser = app_type == AppType::BrowserGame;
    let mut recommendations = crate::media::recommendations(&state.db, app_id).await?;
    recommendations.extend(crate::catalog::tag_recommendations(&state.db, app_id).await?);
    recommendations.extend(crate::slop_build::slop_check_recommendation(&state.db, app_id).await?);
    let row: Option<(Uuid, String, String, Option<String>)> = sqlx::query_as(
        "select id, version, status::text, status_reason
         from releases where app_id = $1 order by created_at desc limit 1",
    )
    .bind(app_id)
    .fetch_optional(&state.db)
    .await?;
    let Some((id, version, status, status_reason)) = row else {
        return Ok(Json(Fixes {
            release: None,
            fixes: vec![],
            publish_blocked: false,
            recommendations,
            next: if in_browser {
                "Give its play address first (submit_play_address, or the Releases page)."
            } else {
                "Submit a release first (submit_release, or add Slop Build with slop_build_setup)."
            },
        }));
    };
    let found = of_release(&mut *state.db.acquire().await?, id).await?;
    let publish_blocked = matches!(status.as_str(), "fetching" | "awaiting_review" | "ready")
        && !found.blocking().is_empty();
    let mut list = found.fixes;
    if status == "failed" || status == "rejected" {
        list.insert(
            0,
            Fix {
                kind: format!("release:{status}"),
                severity: "must",
                problem: format!(
                    "Release {version} was {status}: {}",
                    status_reason.as_deref().unwrap_or("no reason given")
                ),
                instruction: if in_browser {
                    "Read the reason, fix what it names on the site or in the repository, then give the play address again with a new version (submit_play_address).".into()
                } else {
                    "Read the reason, fix what it names in the repository (or the release's files), then submit a new release with a new version.".into()
                },
                guide_section: None,
            },
        );
    }
    Ok(Json(Fixes {
        release: Some(ReleaseRef {
            id,
            version,
            status,
            status_reason,
            must_fix_waived_at: found.waived_at,
        }),
        fixes: list,
        publish_blocked,
        recommendations,
        next: match (publish_blocked, in_browser) {
            (true, _) => {
                "Your maker can't publish this release while it has `must` items. What the store page says (going online, sandbox mode) counts as soon as it's changed (update_store_page): no new release needed. The rest are fixed in the repository and released again with a new version. If one is wrong (a \"possible secret\" that isn't one), your maker can ask SLAPorSLOP staff about it (write_to_staff_about_release), who can allow publishing it anyway."
            }
            (false, true) => {
                "Fix the `must` items, then the `should` items; commit and push, and put the fixed game on your site; then give its play address again with a new version (submit_play_address). SLAPorSLOP's checks run again on it."
            }
            (false, false) => {
                "Fix the `must` items, then the `should` items; commit and push; then submit a new release (Slop Build does it on push). SLAPorSLOP's checks run again on the new release."
            }
        },
    }))
}

#[derive(Deserialize)]
struct SourceCheckQuery {
    /// The commit to check, as a release names it. Left out: the newest on the default branch,
    /// which SLAPorSLOP can only look up on GitHub.
    commit_sha: Option<String>,
}

#[derive(Serialize)]
struct SourceCheck {
    summary: String,
    /// `must_fix` (a release at this commit couldn't be published as it is), `should_fix`,
    /// `looks_good`, or `not_checked` (SLAPorSLOP couldn't read the source: `detail` says why).
    status: &'static str,
    commit_sha: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<String>,
    /// As `fixes` gives them for a release, most important first.
    fixes: Vec<Fix>,
    /// What only a release gets.
    not_checked: &'static str,
    next: &'static str,
    dry_run: &'static str,
}

const ONLY_ON_A_RELEASE: &str = "Only a release gets the rest: Slop Build's own checks (secrets, packages with known vulnerabilities) and the scan of the release's files. Once it passes, your maker publishes it.";

/// A dry run of the source check at a commit the maker has pushed.
async fn source_check(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(slug): Path<String>,
    Query(q): Query<SourceCheckQuery>,
) -> ApiResult<Json<SourceCheck>> {
    let (app_id, _) = crate::updates::owned(&state, &slug, &user).await?;
    let page = source_scan::StorePage::of(&state.db, app_id).await?;
    let commit = match q.commit_sha.as_deref().map(str::trim) {
        Some(sha) if !sha.is_empty() => {
            crate::releases::validate_commit(sha)?;
            sha.to_string()
        }
        _ => {
            let Some(repo) = slop_provenance::github_repo_path(&page.repo_url) else {
                return Err(ApiError::invalid(
                    "commit_sha",
                    "give the commit to check (git rev-parse HEAD prints it): SLAPorSLOP can only look up the newest one on GitHub",
                ));
            };
            // It costs SLAPorSLOP a GitHub request, whatever is kept for the commit.
            limits::check(&state, user.id, Action::Lookup)?;
            crate::media::head_commit(&state, &repo).await.map_err(|p| {
                ApiError::invalid(
                    "commit_sha",
                    format!(
                        "give the commit to check (git rev-parse HEAD prints it): SLAPorSLOP couldn't look up the newest one ({})",
                        p.0
                    ),
                )
            })?
        }
    };
    // What the scan itself reads from the store page is part of the key, so a change to it is
    // checked afresh; what's flagged afterwards is read each time.
    let key = format!(
        "source:{app_id}:{commit}:{}:{}:{}",
        page.public, page.declared, page.repo_url
    );
    let mut scan = match state.checks.cached(&key) {
        Some(scan) => scan,
        None => {
            limits::check(&state, user.id, Action::SourceCheck)?;
            let _turn = state.checks.scans.acquire().await;
            let (scan, _) = source_scan::scan_release(
                &state,
                app_id,
                &page.repo_url,
                &commit,
                &page.declared,
                page.public,
            )
            .await;
            // Only what was read: a commit that wasn't pushed yet is asked for again.
            if scan["status"] == "checked" {
                state.checks.keep(key, &scan);
            }
            scan
        }
    };
    source_scan::flag_for_app(&mut *state.db.acquire().await?, app_id, &page, &mut scan).await?;
    let app_type = AppType::of(&state.db, app_id).await?;
    let mut fixes = from_checks(&scan, &Value::Null, app_type);
    fixes.sort_by_key(|f| match f.severity {
        "must" => 0,
        "should" => 1,
        _ => 2,
    });
    let count = |severity: &str| fixes.iter().filter(|f| f.severity == severity).count();
    let short = &commit[..7];
    let checked = scan["status"] == "checked";
    let detail = (!checked).then(|| {
        scan["detail"]
            .as_str()
            .unwrap_or("the source couldn't be read")
            .to_string()
    });
    let (status, summary) = match (checked, count("must"), count("should")) {
        (false, ..) => (
            "not_checked",
            format!(
                "SLAPorSLOP couldn't read the source at commit {short}: {}",
                detail.as_deref().unwrap_or_default()
            ),
        ),
        (true, 0, 0) => (
            "looks_good",
            format!("SLAPorSLOP's source check finds nothing to fix at commit {short}."),
        ),
        (true, 0, should) => (
            "should_fix",
            format!(
                "Nothing at commit {short} would stop a release being published, but {} should be fixed.",
                things(should)
            ),
        ),
        (true, must, should) => (
            "must_fix",
            format!(
                "A release at commit {short} couldn't be published as it is: {} must be fixed first{}.",
                things(must),
                if should == 0 {
                    String::new()
                } else {
                    format!(", and {} should be", things(should))
                }
            ),
        ),
    };
    let in_browser = app_type == AppType::BrowserGame;
    Ok(Json(SourceCheck {
        summary,
        status,
        commit_sha: commit,
        detail,
        next: match (status, in_browser) {
            ("not_checked", _) => {
                "Check the commit is pushed and SLAPorSLOP can read the repository (check_repository), then check again."
            }
            ("looks_good", true) => {
                "Give the play address when you're ready (submit_play_address): the same check runs on the release."
            }
            ("looks_good", false) => {
                "Submit the release when you're ready (Slop Build does it on push): the same check runs on it."
            }
            _ => {
                "Fix the `must` items, then the `should` items; commit and push; then check the new commit. Submit the release once it's clean."
            }
        },
        fixes,
        not_checked: ONLY_ON_A_RELEASE,
        dry_run: crate::checks::DRY_RUN,
    }))
}

/// `path:line` examples of a check hit, for the instruction.
fn at(hit: &Value) -> String {
    let examples: Vec<&str> = hit["examples"]
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    if examples.is_empty() {
        String::new()
    } else {
        format!(" (e.g. {})", examples.join(", "))
    }
}

fn hits(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}

fn labels(v: &Value) -> String {
    hits(v)
        .map(|h| format!("{}{}", h["label"].as_str().unwrap_or("?"), at(h)))
        .collect::<Vec<_>>()
        .join("; ")
}

/// The hits whose rule is (or, with `not`, isn't) `rule`, as a check's list.
fn with_rule(v: &Value, rule: &str, not: bool) -> Value {
    Value::Array(
        hits(v)
            .filter(|h| (h["rule"] == rule) != not)
            .cloned()
            .collect(),
    )
}

/// Fixes from SLAPorSLOP's source check (source_scan.rs) and Slop Build's checks, read against
/// the rules that cover `app_type`. A browser game runs on its maker's site: it never gets
/// `SLOP_SAVE_DIR` or a Pulse token, so saves and Pulse fixes don't apply to it, and neither does
/// the rule on code from outside SLAPorSLOP, which doesn't cover dedicated servers either.
pub fn from_checks(scan: &Value, build: &Value, app_type: AppType) -> Vec<Fix> {
    let in_browser = app_type == AppType::BrowserGame;
    let mut out = Vec::new();
    let mut fix = |kind: String, severity, problem: String, instruction: String, guide| {
        out.push(Fix {
            kind,
            severity,
            problem,
            instruction,
            guide_section: guide,
        })
    };
    // Secrets first: they're already public. A `should`: never stops Publish (owner decision
    // 2026-12-20), as gitleaks can't tell a key from an ID or a test value.
    for s in hits(&build["secrets"]) {
        let file = s["file"].as_str().unwrap_or("?");
        let rule = s["rule"].as_str().unwrap_or("secret");
        let line = s["line"]
            .as_u64()
            .map(|l| format!(":{l}"))
            .unwrap_or_default();
        // gitleaks' fingerprint for it: Slop Build skips the lines a .gitleaksignore lists.
        let not_a_secret = match s["line"].as_u64() {
            Some(l) => format!(
                "If it isn't a secret (an ID, a name in code, a test value or an example from a standard), nothing needs changing; to stop it being flagged again, add the line `{file}:{rule}:{l}` to a file named .gitleaksignore at the repository's root (or end that line of {file} with a `gitleaks:allow` comment, where the file allows comments)."
            ),
            None => "If it isn't a secret, nothing needs changing.".into(),
        };
        fix(
            "secret".into(),
            "should",
            format!("A possible secret ({rule}) is in {file}{line}."),
            format!(
                "If it's a real key, password or token: revoke it with whoever issued it first (it's in the repository's history, so removing the line isn't enough), then remove it from {file} and read it from an environment variable or a file outside the repository. {not_a_secret}"
            ),
            None,
        );
    }
    for v in hits(&build["vulnerabilities"]) {
        fix(
            "vulnerable_package".into(),
            "should",
            format!(
                "{} {} ({}) has a known vulnerability: {} ({}).",
                v["package"].as_str().unwrap_or("?"),
                v["version"].as_str().unwrap_or("?"),
                v["ecosystem"].as_str().unwrap_or("?"),
                v["summary"].as_str().unwrap_or(""),
                v["id"].as_str().unwrap_or("")
            ),
            format!(
                "Update {} to a version without this vulnerability (see {} on osv.dev), update the lockfile, and check the app still builds and runs.",
                v["package"].as_str().unwrap_or("the package"),
                v["id"].as_str().unwrap_or("the advisory")
            ),
            None,
        );
    }
    if scan["status"] != "checked" {
        return out;
    }
    let licence = &scan["licence"];
    let declared = licence["declared"]
        .as_str()
        .unwrap_or("the store page's licence");
    let kinds: Vec<&str> = hits(&licence["kinds"]).filter_map(Value::as_str).collect();
    let problems: Vec<&str> = hits(&licence["problems"])
        .filter_map(Value::as_str)
        .collect();
    for (kind, problem) in kinds.iter().zip(&problems) {
        let instruction = match *kind {
            "no_file" => format!("Add the full, official text of {declared} as LICENSE at the top of the repository: copy it from https://spdx.org/licenses/{declared}.html, don't write or shorten it. Fill in the year and copyright holder where it asks."),
            "unidentified" => format!("Replace LICENSE with the unchanged official text of {declared} (https://spdx.org/licenses/{declared}.html), so it can be recognised."),
            "mismatch" => "Make the licence file and the store page agree: either change the store page's licence_spdx (update_store_page) to the licence in the file, or replace the file with the store page's licence, whichever the copyright holders chose.".into(),
            k if k.starts_with("header:") => format!("Some files say another licence in their SPDX-License-Identifier header. If that code came from another project, add its licence to the store page's licence (an SPDX expression like \"{declared} AND MIT\") and keep its notice; if the header is a mistake, change it to {declared}."),
            k if k.starts_with("notice:") => "Code from elsewhere carries its own licence. Either name that licence too in the store page's licence_spdx and keep its notice, or remove that code and use something under a compatible licence.".into(),
            k if k.starts_with("closed:") => "Remove the dependency on the closed-source library: an open-source app can't need it. For NVIDIA Cg, rewrite the shaders in GLSL or HLSL and load them with the engine's own shader support.".into(),
            _ => format!("Fix this licence problem: {problem}"),
        };
        fix(
            format!("licence:{kind}"),
            if *kind == "unidentified" {
                "should"
            } else {
                "must"
            },
            problem.to_string(),
            instruction,
            None,
        );
    }
    if hits(&scan["monetization"]).next().is_some() {
        fix(
            "purchases".into(),
            "must",
            format!("The code sells things or takes payments: {}.", labels(&scan["monetization"])),
            "Remove all purchases, payment links, loot boxes and premium currencies: apps on SLAPorSLOP are free and sell nothing. Players can support the maker with SLAPorSLOP's donate button instead, which gives nothing in return. Remove the payment libraries from the dependencies too.".into(),
            None,
        );
    }
    match app_type {
        // Loading code from its own site is how a web page works, and the rule doesn't cover it.
        AppType::BrowserGame => {}
        // Allowed for a server; players are told on its store page. An unsafe data format is
        // still worth replacing: it's what lets a message run code where the server runs.
        AppType::DedicatedServer => {
            let loading = with_rule(&scan["code_loading"], "unsafe_format", true);
            if hits(&loading).next().is_some() {
                fix(
                    "code_loading".into(),
                    "should",
                    format!("The server loads code from outside SLAPorSLOP: {}.", labels(&loading)),
                    "Nothing here is against the Content Policy: dedicated servers may load mods, maps and plugins from other places, and the store page tells players so. SLAPorSLOP checks only what's in the release, so say in the store page's description (update_store_page) what the server loads and from where.".into(),
                    Some("Dedicated servers"),
                );
            }
            let unsafe_formats = with_rule(&scan["code_loading"], "unsafe_format", false);
            if hits(&unsafe_formats).next().is_some() {
                fix(
                    "unsafe_format".into(),
                    "should",
                    format!("The server uses a data format that can rebuild any object: {}.", labels(&unsafe_formats)),
                    "For anything from players, other servers or files people send, use a format that can't rebuild objects (JSON, MessagePack, protobuf or your own plain format) instead of BinaryFormatter, pickle and the like, so a message can't run code on the computer the server runs on. Reading only the server's own bundled files that way is fine.".into(),
                    Some("Rules for the code"),
                );
            }
        }
        AppType::Download => {
            if hits(&scan["code_loading"]).next().is_some() {
                fix(
                    "code_loading".into(),
                    "must",
                    format!(
                        "The code loads or replaces code from outside SLAPorSLOP: {}.",
                        labels(&scan["code_loading"])
                    ),
                    "Remove run-time code loading from the network, self-updaters and unsafe data formats (e.g. pickle, BinaryFormatter). SLAPorSLOP delivers every update itself, after checking it. Mods are fine when they come from SLAPorSLOP: read them from SLOP_MODS or your mods folder.".into(),
                    Some("Rules for the code"),
                );
            }
        }
    }
    if scan["online_undeclared"] == true {
        if in_browser {
            // A site is on the web anyway: only other hosts are worth telling players about.
            fix(
                "online_undeclared".into(),
                "should",
                format!("The game's code connects online ({}), but the store page doesn't say so.", labels(&scan["network"])),
                "If the game connects to servers besides its own site (multiplayer, leaderboards, online services), say so on the store page (update_store_page: online, and online_hosts with each host), so players know. If it only loads its own files from its site, leave it.".into(),
                Some("Online play and mods"),
            );
        } else {
            fix(
                "online_undeclared".into(),
                "must",
                format!("The code goes online ({}), but the store page doesn't say so.", labels(&scan["network"])),
                "Either declare it on the store page (update_store_page: online, and online_hosts with every host it connects to), or remove the networking code if it isn't needed.".into(),
                Some("Online play and mods"),
            );
        }
    }
    if scan["save_folder"] == "elsewhere" && !in_browser {
        fix(
            "saves".into(),
            if scan["sandbox_mismatch"] == true { "must" } else { "should" },
            format!("The app saves outside SLAPorSLOP's save folder: {}.", labels(&scan["saves"])),
            "Save under the folder in the SLOP_SAVE_DIR environment variable when it's set, and keep the current location only as a fallback when it isn't. Write a new file and rename it over the old one, so a crash never leaves half a save. Then players' saves survive reinstalls and sandbox mode works.".into(),
            Some("Saves and sandbox mode"),
        );
    }
    if (scan["pulse_missing"] == true || scan["pulse"] == "start_only") && !in_browser {
        fix(
            "pulse".into(),
            "should",
            if scan["pulse"] == "start_only" {
                "The app starts Slop Pulse but never sends heartbeats, so it shows no players in game.".into()
            } else {
                "The original app uses Slop Pulse, but this build doesn't.".into()
            },
            "Send Slop Pulse's start, then a heartbeat every minute while the game runs, with the token from SLOP_PULSE_TOKEN, as in the guide's snippet for your engine.".into(),
            Some("Slop Pulse (player counts)"),
        );
    }
    if scan["mod_online"] == true {
        fix(
            "mod_online".into(),
            "should",
            "This mod's code connects online. It can still be approved, but players are told and offered sandbox mode.".into(),
            "Remove the networking code if the mod doesn't need it. If it does, declare the hosts on the mod's store page (online_hosts).".into(),
            Some("Publishing a mod"),
        );
    }
    out
}

fn from_advisories(rows: &[(String, String, String, Option<String>, bool)]) -> Vec<Fix> {
    rows.iter()
        .map(|(package, version, id, fixed, malicious)| Fix {
            kind: if *malicious { "malicious_package" } else { "vulnerable_package" }.into(),
            severity: if *malicious { "must" } else { "should" },
            problem: if *malicious {
                format!("{package} {version} is a known malicious package ({id}).")
            } else {
                format!("{package} {version} has a newly found vulnerability ({id}).")
            },
            instruction: match (malicious, fixed) {
                (true, _) => format!("Remove {package} from the dependencies at once and check nothing in the repository runs it; look for what it may have changed. Then release again."),
                (false, Some(f)) => format!("Update {package} to {f} or newer, update the lockfile, and release again."),
                (false, None) => format!("No fixed version of {package} exists yet: replace it, or remove the feature that needs it, if the vulnerability affects your app."),
            },
            guide_section: None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn each_problem_gets_a_fix_with_its_location() {
        let scan = json!({
            "status": "checked",
            "licence": { "declared": "MIT", "kinds": ["no_file", "closed:nvidia_cg"],
                         "problems": ["There's no licence file", "2 files build against NVIDIA's Cg"] },
            "monetization": [{ "rule": "loot_box", "label": "Loot boxes or gacha", "count": 1, "examples": ["src/shop.rs:12"] }],
            "save_folder": "elsewhere",
            "saves": [{ "rule": "appdata", "label": "AppData", "count": 1, "examples": ["src/save.rs:4"] }],
            "sandbox_mismatch": true,
            "online_undeclared": true,
            "network": [{ "rule": "http", "label": "HTTP requests", "count": 1, "examples": ["src/net.rs:9"] }],
            "pulse": "start_only",
        });
        let build = json!({ "secrets": [{ "file": ".env", "line": 3, "rule": "aws-access-token" }], "vulnerabilities": [] });
        let fixes = from_checks(&scan, &build, AppType::Download);
        let kinds: Vec<&str> = fixes.iter().map(|f| f.kind.as_str()).collect();
        assert_eq!(
            kinds,
            [
                "secret",
                "licence:no_file",
                "licence:closed:nvidia_cg",
                "purchases",
                "online_undeclared",
                "saves",
                "pulse"
            ]
        );
        let online = fixes
            .iter()
            .find(|f| f.kind == "online_undeclared")
            .unwrap();
        assert_eq!(online.severity, "must");
        assert!(fixes[0].problem.contains(".env:3"));
        assert_eq!(
            fixes[0].severity, "should",
            "a possible secret never stops Publish"
        );
        assert!(
            fixes[0]
                .instruction
                .contains("`.env:aws-access-token:3` to a file named .gitleaksignore")
        );
        assert!(fixes[1].instruction.contains("spdx.org/licenses/MIT.html"));
        assert!(fixes[3].problem.contains("src/shop.rs:12"));
        let saves = fixes.iter().find(|f| f.kind == "saves").unwrap();
        assert_eq!(saves.severity, "must", "the store page says sandbox-ready");
        assert_eq!(saves.guide_section, Some("Saves and sandbox mode"));

        // A browser game never gets SLOP_SAVE_DIR or a Pulse token: no fixes asking for them,
        // and none saying SLAPorSLOP delivers its updates. The rule on code from outside
        // SLAPorSLOP doesn't cover it, so its code loading needs no fix; and it's on the web
        // anyway, so going online unsaid is only a `should`.
        let mut scan = scan;
        scan["code_loading"] = json!([
            { "rule": "load_script", "label": "Runs code from text", "count": 1, "examples": ["src/game.js:7"] },
            { "rule": "unsafe_format", "label": "A data format that can rebuild any object", "count": 1, "examples": ["src/save.js:2"] }
        ]);
        let fixes = from_checks(&scan, &build, AppType::BrowserGame);
        let kinds: Vec<&str> = fixes.iter().map(|f| f.kind.as_str()).collect();
        assert_eq!(
            kinds,
            [
                "secret",
                "licence:no_file",
                "licence:closed:nvidia_cg",
                "purchases",
                "online_undeclared"
            ]
        );
        let online = fixes
            .iter()
            .find(|f| f.kind == "online_undeclared")
            .unwrap();
        assert_eq!(online.severity, "should");
        assert!(online.instruction.contains("online_hosts"));
        assert!(online.problem.contains("HTTP requests"));
        for f in &fixes {
            for app_only in [
                "SLOP_SAVE_DIR",
                "SLOP_PULSE_TOKEN",
                "SLOP_MODS",
                "delivers every update",
            ] {
                assert!(
                    !f.instruction.contains(app_only),
                    "{}: {}",
                    f.kind,
                    f.instruction
                );
            }
        }
    }

    /// A dedicated server may load mods, maps and plugins from other places: its code loading is
    /// a `should` (say what it loads), never a `must`, and its unsafe formats a `should` of their
    /// own. Everything else is read as for any download.
    #[test]
    fn a_dedicated_servers_code_loading_is_never_a_must() {
        let scan = json!({
            "status": "checked",
            "licence": { "declared": "MIT", "kinds": [], "problems": [] },
            "monetization": [{ "rule": "loot_box", "label": "Loot boxes or gacha", "count": 1, "examples": ["src/shop.rs:12"] }],
            "code_loading": [
                { "rule": "load_native", "label": "Loads native libraries at run time", "count": 2, "examples": ["src/plugins.rs:40"] },
                { "rule": "unsafe_format", "label": "A data format that can rebuild any object", "count": 1, "examples": ["src/net.cs:9"] }
            ],
            "online_undeclared": true,
            "network": [{ "rule": "sockets", "label": "Network sockets (TCP, UDP)", "count": 1, "examples": ["src/net.rs:3"] }],
            "save_folder": "slop",
            "pulse": "heartbeat",
        });
        let build = json!({ "secrets": [], "vulnerabilities": [] });
        let fixes = from_checks(&scan, &build, AppType::DedicatedServer);
        let got: Vec<(&str, &str)> = fixes
            .iter()
            .map(|f| (f.kind.as_str(), f.severity))
            .collect();
        assert_eq!(
            got,
            [
                ("purchases", "must"),
                ("code_loading", "should"),
                ("unsafe_format", "should"),
                ("online_undeclared", "must")
            ]
        );
        let code = &fixes[1];
        assert!(
            code.problem.contains("src/plugins.rs:40"),
            "{}",
            code.problem
        );
        assert!(!code.problem.contains("src/net.cs"), "{}", code.problem);
        assert!(code.instruction.contains("mods, maps and plugins"));
        assert!(code.instruction.contains("only what's in the release"));
        assert_eq!(code.guide_section, Some("Dedicated servers"));
        assert!(fixes[2].problem.contains("src/net.cs:9"));
        // The same scan on a download: code loading is a must, as before.
        let download = from_checks(&scan, &build, AppType::Download);
        let code = download.iter().find(|f| f.kind == "code_loading").unwrap();
        assert_eq!(code.severity, "must");
        assert!(code.problem.contains("src/net.cs:9"));
        assert!(download.iter().all(|f| f.kind != "unsafe_format"));
        // Only code loading: no unsafe-format fix, and the other way round.
        let mut only = scan.clone();
        only["code_loading"] = json!([scan["code_loading"][1]]);
        let kinds: Vec<String> = from_checks(&only, &build, AppType::DedicatedServer)
            .into_iter()
            .map(|f| f.kind)
            .collect();
        assert!(kinds.contains(&"unsafe_format".to_string()));
        assert!(!kinds.contains(&"code_loading".to_string()));
    }

    /// The guide sections fixes point to are headings in the publishing guide, which agents read
    /// by name (`GET /v1/maker/publishing-guide/{section}`).
    #[test]
    fn the_guide_sections_fixes_name_are_there() {
        let guide = include_str!("../../../web/public/publishing.md");
        for section in [
            "Rules for the code",
            "Dedicated servers",
            "Online play and mods",
            "Saves and sandbox mode",
            "Slop Pulse (player counts)",
            "Publishing a mod",
        ] {
            assert!(
                guide
                    .lines()
                    .any(|l| l == format!("## {section}") || l == format!("### {section}")),
                "{section}"
            );
        }
    }

    #[test]
    fn a_clean_check_needs_nothing() {
        let scan = json!({ "status": "checked", "licence": { "declared": "MIT", "kinds": [], "problems": [] }, "save_folder": "slop", "pulse": "heartbeat" });
        assert!(
            from_checks(
                &scan,
                &json!({ "secrets": [], "vulnerabilities": [] }),
                AppType::Download
            )
            .is_empty()
        );
        for app_type in [
            AppType::Download,
            AppType::DedicatedServer,
            AppType::BrowserGame,
        ] {
            assert!(
                from_checks(&json!({ "status": "not_checked" }), &Value::Null, app_type).is_empty()
            );
        }
    }
}
