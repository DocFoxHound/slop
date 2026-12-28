// SPDX-License-Identifier: AGPL-3.0-or-later
//! A user's own account: downloading their data and closing the account (DESIGN §4;
//! LEGAL-GUIDANCE PRIV-3; METRICS §6).
//!
//! **Closing** (decided 2026-10-20) bans the sign-in and freezes what others rely on, rather
//! than erasing it:
//! - the sign-in is refused from then on (the provider account ID stays, only to refuse it);
//! - the email and personal settings are removed, and the library, playtime and live sessions
//!   deleted;
//! - votes are re-keyed to a random ID, so ratings stay honest but aren't linked to anyone;
//! - a creative's page is frozen: still readable (its reviews and credits are other people's
//!   record too) but it can't take new work, and it leaves the People directory;
//! - the maker's apps leave the store (installs keep working), since nobody can answer for them;
//!   their signing keys stop working, their repository tokens and push subscriptions go, and
//!   results on GitHub end (commit_status.rs; statuses already on GitHub stay);
//! - what its AI agents wrote to SLAPorSLOP's admins (admin_messages.rs) is deleted, and so are
//!   its open requests on People and its names put forward for other people's requests;
//! - what they wrote to SLAPorSLOP staff about their releases (holds.rs) is blanked, while the
//!   conversation, staff's answers and SLAPorSLOP's own lines stay with the release;
//! - agreements, job records, reviews and moderation records stay as they were.
//!
//! An account with an unfinished People job, a payment it owes, or a bounty pledge being charged
//! for a confirmed delivery can't be closed until that's settled: the other side relies on it.
//! Pledges not yet charged are withdrawn, and the backer's saved cards are removed at Stripe.

use axum::{
    Json, Router,
    extract::State,
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use axum_extra::extract::CookieJar;
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    AppState, admin,
    auth::session::{self, CurrentUser},
    error::{ApiError, ApiResult},
};

/// What the user types to confirm.
pub const CONFIRMATION: &str = "close my account";

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/me/export", get(export))
        .route("/me/close", post(close))
}

/// Each part of the export: a name and a query returning one JSON value for user `$1`.
const EXPORT: &[(&str, &str)] = &[
    (
        "account",
        "select to_jsonb(u) - 'is_admin' from users u where u.id = $1",
    ),
    (
        "sign_ins",
        "select coalesce(jsonb_agg(jsonb_build_object('provider', provider, 'account_id', provider_subject,
                'linked_at', created_at, 'last_sign_in_at', last_sign_in_at, 'picture_url', picture_url)), '[]')
         from identities where user_id = $1",
    ),
    (
        "profile_picture",
        "select jsonb_build_object('from', provider, 'account_id', provider_subject, 'source_url', source_url,
                'fetched_at', fetched_at, 'checked_at', checked_at, 'png_base64', translate(encode(image, 'base64'), E'\\n', ''))
         from user_avatars where user_id = $1",
    ),
    (
        "sessions",
        "select coalesce(jsonb_agg(jsonb_build_object('kind', kind, 'device', user_agent, 'signed_in_at', created_at,
                'last_seen_at', last_seen_at, 'expires_at', expires_at, 'signed_out_at', revoked_at)
                order by created_at), '[]')
         from sessions where user_id = $1",
    ),
    (
        "agreements_accepted",
        "select coalesce(jsonb_agg(jsonb_build_object('document', kind, 'version', version, 'accepted_at', accepted_at)
                order by accepted_at), '[]')
         from legal_acceptances where user_id = $1",
    ),
    (
        "library",
        "select coalesce(jsonb_agg(jsonb_build_object('app', a.slug) || (to_jsonb(l) - 'user_id' - 'app_id')), '[]')
         from library_entries l join apps a on a.id = l.app_id where l.user_id = $1",
    ),
    (
        "interested",
        "select coalesce(jsonb_agg(jsonb_build_object('app', a.slug, 'since', i.created_at, 'news', i.news)), '[]')
         from interests i join apps a on a.id = i.app_id where i.user_id = $1",
    ),
    (
        "sandbox_reports",
        "select coalesce(jsonb_agg(jsonb_build_object('app', a.slug, 'reported_at', r.created_at)), '[]')
         from sandbox_reports r join apps a on a.id = r.app_id where r.user_id = $1",
    ),
    (
        "notifications",
        "select coalesce(jsonb_agg(to_jsonb(n) - 'user_id' order by n.created_at), '[]')
         from notifications n where n.user_id = $1",
    ),
    (
        "playtime",
        "select coalesce(jsonb_agg(jsonb_build_object('app', a.slug) || (to_jsonb(p) - 'user_id' - 'app_id')), '[]')
         from user_app_usage p join apps a on a.id = p.app_id where p.user_id = $1",
    ),
    (
        "game_signins",
        "select coalesce(jsonb_agg(jsonb_build_object('app', a.slug) || (to_jsonb(p) - 'user_id' - 'app_id')), '[]')
         from game_players p join apps a on a.id = p.app_id where p.user_id = $1",
    ),
    (
        "new_app_requests",
        "select coalesce(jsonb_agg(to_jsonb(r) - 'user_id' - 'decided_by' order by r.created_at), '[]')
         from new_app_requests r where r.user_id = $1",
    ),
    (
        "jam_entries",
        "select coalesce(jsonb_agg(jsonb_build_object('jam', j.slug, 'app', a.slug, 'entered_at', e.entered_at,
                'prize', e.prize, 'taken_out_at', e.gone_at, 'taken_out_by', e.gone_by) order by e.entered_at), '[]')
         from jam_entries e join jams j on j.id = e.jam_id join apps a on a.id = e.app_id where a.maker_id = $1",
    ),
    (
        "votes",
        "select coalesce(jsonb_agg(jsonb_build_object('app', a.slug) || (to_jsonb(v) - 'user_id' - 'app_id')), '[]')
         from votes v join apps a on a.id = v.app_id where v.user_id = $1",
    ),
    (
        "vote_history",
        "select coalesce(jsonb_agg(jsonb_build_object('app', a.slug) || (to_jsonb(v) - 'user_id' - 'app_id')
                order by v.created_at), '[]')
         from vote_events v join apps a on a.id = v.app_id where v.user_id = $1",
    ),
    (
        "apps",
        "select coalesce(jsonb_agg(to_jsonb(a) - 'maker_id' - 'frozen_by' order by a.created_at), '[]')
         from apps a where a.maker_id = $1",
    ),
    (
        // Every release of the maker's apps, with SLAPorSLOP's signed manifest (a browser game's:
        // its play address and what the checks found): what a maker needs to take their app
        // elsewhere (the Publisher Agreement's "Leaving SLAPorSLOP").
        "app_releases",
        "select coalesce(jsonb_agg(jsonb_build_object('app', a.slug, 'version', r.version, 'commit', r.commit_sha,
                'status', r.status, 'submitted_at', r.created_at, 'reviewed_at', r.reviewed_at,
                'published_at', r.published_at, 'revoked_at', r.revoked_at, 'signed_manifest', r.signed_manifest,
                'play_address', r.play_address, 'address_checks', r.address_checks) order by r.created_at), '[]')
         from releases r join apps a on a.id = r.app_id where a.maker_id = $1",
    ),
    (
        // Holds on the maker's releases and their questions about failed ones (holds.rs): what
        // held each, and the conversation with SLAPorSLOP staff (staff by role, never by name).
        "release_conversations",
        "select coalesce(jsonb_agg(jsonb_build_object('app', a.slug, 'version', r.version, 'hold', h.status,
                'kinds', h.kinds, 'opened_at', h.opened_at, 'closed_at', h.closed_at,
                'messages', (select coalesce(jsonb_agg(jsonb_build_object(
                                 'from', case when m.kind = 'system' then 'slaporslop' when m.from_staff then 'staff'
                                              when m.author_id = $1 then 'you' else 'maker' end,
                                 'by_agent', m.by_agent, 'body', m.body, 'detail', m.detail, 'sent_at', m.created_at)
                                 order by m.created_at, m.id), '[]')
                             from release_hold_messages m where m.release_id = h.release_id))
                order by h.opened_at), '[]')
         from release_holds h join releases r on r.id = h.release_id join apps a on a.id = h.app_id
         where a.maker_id = $1
            or exists (select 1 from release_hold_messages m
                       where m.release_id = h.release_id and m.author_id = $1 and not m.from_staff)",
    ),
    (
        // The maker's apps with results on GitHub switched on, now or before, with what GitHub
        // last said about them (commit_status.rs).
        "app_commit_status",
        "select coalesce(jsonb_agg(jsonb_build_object('app', a.slug, 'switched_on_at', s.switched_on_at,
                'switched_off_at', s.switched_off_at, 'permission', s.permission,
                'permission_checked_at', s.permission_checked_at, 'wait_until', s.wait_until,
                'problem_code', s.problem_code, 'problem_at', s.problem_at)
                order by s.switched_on_at), '[]')
         from app_commit_status s join apps a on a.id = s.app_id where a.maker_id = $1",
    ),
    (
        // What SLAPorSLOP last posted on each commit of the maker's apps, and how its tries went
        // (commit_status.rs).
        "commit_statuses",
        "select coalesce(jsonb_agg(jsonb_build_object('app', a.slug, 'commit', p.commit_sha,
                'posted_status', p.posted_status, 'posted_at', p.posted_at, 'attempts', p.attempts,
                'next_attempt_at', p.next_attempt_at, 'last_code', p.last_code,
                'stopped_at', p.stopped_at) order by p.posted_at nulls last, p.commit_sha), '[]')
         from commit_statuses p join apps a on a.id = p.app_id where a.maker_id = $1",
    ),
    (
        "people_profile",
        "select to_jsonb(c) - 'user_id' from creatives c where c.user_id = $1",
    ),
    (
        "jobs",
        "select coalesce(jsonb_agg(to_jsonb(j)
                || jsonb_build_object(
                     'events', (select coalesce(jsonb_agg(to_jsonb(e) - 'job_id' order by e.created_at), '[]')
                                from job_events e where e.job_id = j.id),
                     'payments', (select coalesce(jsonb_agg(to_jsonb(p) - 'job_id'), '[]')
                                  from job_payments p where p.job_id = j.id),
                     'changes', (select coalesce(jsonb_agg(to_jsonb(c) - 'job_id' order by c.number), '[]')
                                 from job_changes c where c.job_id = j.id),
                     'messages', (select coalesce(jsonb_agg(to_jsonb(m) - 'job_id' order by m.created_at), '[]')
                                  from job_messages m where m.job_id = j.id),
                     'problems', (select coalesce(jsonb_agg(to_jsonb(p) - 'job_id' - 'suggested_by'
                                     || jsonb_build_object('proposals',
                                          (select coalesce(jsonb_agg(to_jsonb(x) - 'problem_id'), '[]')
                                           from job_problem_proposals x where x.problem_id = p.id))), '[]')
                                  from job_problems p where p.job_id = j.id))
                order by j.created_at), '[]')
         from jobs j where $1 in (j.client_id, j.creative_id)",
    ),
    (
        // Open requests the account posted on People, in every state (people/work_requests.rs).
        // Who put their name forward is the creatives' data, not in this export.
        "work_requests",
        "select coalesce(jsonb_agg(jsonb_build_object('project', a.slug) || (to_jsonb(w) - 'user_id' - 'app_id')
                order by w.created_at), '[]')
         from work_requests w join apps a on a.id = w.app_id where w.user_id = $1",
    ),
    (
        // The names the account put forward, taken back ones too. A request staff hid keeps
        // its title out of it.
        "work_request_responses",
        "select coalesce(jsonb_agg(jsonb_build_object(
                    'request', case when w.hidden_reason is null then w.title end, 'project', a.slug,
                    'package', r.service_id, 'since', r.created_at, 'taken_back', r.withdrawn_at)
                order by r.created_at), '[]')
         from work_request_responses r
         join work_requests w on w.id = r.request_id
         join apps a on a.id = w.app_id
         where r.creative_id = $1",
    ),
    (
        "donations",
        "select coalesce(jsonb_agg(jsonb_build_object('app', a.slug) || (to_jsonb(d) - 'donor_id' - 'app_id')
                order by d.created_at), '[]')
         from donations d join apps a on a.id = d.app_id where d.donor_id = $1",
    ),
    (
        "server_donations",
        "select coalesce(jsonb_agg(jsonb_build_object('app', a.slug) || (to_jsonb(s) - 'donor_id' - 'app_id')
                order by s.created_at), '[]')
         from server_donations s join apps a on a.id = s.app_id where s.donor_id = $1",
    ),
    (
        "donation_holds",
        "select coalesce(jsonb_agg(jsonb_build_object('app', a.slug,
                    'requests', (select coalesce(jsonb_agg(to_jsonb(r) - 'hold_id' - 'answered_by' order by r.created_at), '[]')
                                 from donation_hold_requests r where r.hold_id = h.id))
                    || (to_jsonb(h) - 'app_id' - 'placed_by' - 'lifted_by')
                order by h.placed_at), '[]')
         from donation_holds h join apps a on a.id = h.app_id where a.maker_id = $1",
    ),
    (
        "donation_account",
        "select to_jsonb(d) - 'user_id' from donation_accounts d where d.user_id = $1",
    ),
    (
        // Every Stripe account the user has received money in (statements.rs).
        "stripe_accounts",
        "select coalesce(jsonb_agg(jsonb_build_object('account', stripe_account_id, 'first_used_at', created_at)
                order by created_at), '[]')
         from stripe_account_owners where user_id = $1",
    ),
    (
        "friends",
        "select coalesce(jsonb_agg(jsonb_build_object('user', case when f.user_a = $1 then f.user_b else f.user_a end,
                'since', f.since)), '[]')
         from friends f where $1 in (f.user_a, f.user_b)",
    ),
    (
        "friend_requests",
        "select coalesce(jsonb_agg(to_jsonb(r)), '[]') from friend_requests r where $1 in (r.from_id, r.to_id)",
    ),
    (
        "blocked",
        "select coalesce(jsonb_agg(jsonb_build_object('user', blocked_id, 'since', created_at)), '[]')
         from user_blocks where user_id = $1",
    ),
    (
        "chat_devices",
        "select coalesce(jsonb_agg(jsonb_build_object('id', id, 'name', name, 'status', status, 'created_at', created_at,
                'last_seen_at', last_seen_at, 'revoked_at', revoked_at) order by created_at), '[]')
         from chat_devices where user_id = $1",
    ),
    (
        "chats",
        // Messages are end-to-end encrypted: SLAPorSLOP has only who is in each chat. Your app has the
        // messages themselves.
        "select coalesce(jsonb_agg(jsonb_build_object('chat', c.id, 'kind', c.kind, 'created_at', c.created_at,
                'members', (select jsonb_agg(m2.user_id) from chat_members m2 where m2.conversation_id = c.id))), '[]')
         from chat_conversations c join chat_members m on m.conversation_id = c.id where m.user_id = $1",
    ),
    (
        "donation_account_changes",
        "select coalesce(jsonb_agg(to_jsonb(c) - 'user_id' order by c.requested_at), '[]')
         from stripe_account_changes c where c.user_id = $1",
    ),
    (
        "teams",
        "select coalesce(jsonb_agg(jsonb_build_object('team', t.slug, 'name', t.name, 'role', m.role, 'joined_at', m.joined_at)), '[]')
         from team_members m join teams t on t.id = m.team_id where m.user_id = $1",
    ),
    (
        "app_reviews",
        "select coalesce(jsonb_agg(jsonb_build_object('app', a.slug) || (to_jsonb(r) - 'user_id' - 'app_id')
                order by r.created_at), '[]')
         from app_reviews r join apps a on a.id = r.app_id where r.user_id = $1",
    ),
    (
        "reviews_written",
        "select coalesce(jsonb_agg(to_jsonb(r) - 'client_id'), '[]') from creative_reviews r where r.client_id = $1",
    ),
    (
        "reviews_received",
        "select coalesce(jsonb_agg(to_jsonb(r) - 'creative_id'), '[]') from creative_reviews r where r.creative_id = $1",
    ),
    (
        "reports_sent",
        "select coalesce(jsonb_agg(jsonb_build_object('reference', reference, 'about', subject_label,
                'reason', reason, 'details', details, 'status', status, 'outcome', outcome,
                'sent_at', created_at, 'decided_at', decided_at) order by created_at), '[]')
         from reports where reporter_id = $1",
    ),
    (
        "moderation_decisions",
        "select coalesce(jsonb_agg(to_jsonb(d) - 'user_id' - 'decided_by' - 'appeal_decided_by'
                order by created_at), '[]')
         from moderation_decisions d where d.user_id = $1",
    ),
    (
        // What the account's AI agents wrote to SLAPorSLOP's admins, and the answers.
        "messages_to_slop_admins",
        "select coalesce(jsonb_agg(jsonb_build_object('category', t.category, 'subject', t.subject,
                'status', t.status, 'to', case when st.staff_listed_by_name then st.display_name when st.id is not null then 'a staff member' end, 'started_at', t.created_at, 'closed_at', t.closed_at,
                'messages', (select coalesce(jsonb_agg(jsonb_build_object('from_staff', m.from_staff,
                                 -- Staff as agents see them: a name only if they chose it.
                                 'author', case when not m.from_staff or u.staff_listed_by_name then u.display_name
                                                else 'SLAPorSLOP ' || coalesce((select r.role from staff_roles r where r.user_id = u.id and r.role <> 'owner'
                                                                          order by array_position(array['moderator', 'reviewer', 'support', 'security', 'finance'], r.role)
                                                                          limit 1), 'admin') end,
                                 'token', m.token_name, 'body', m.body, 'sent_at', m.created_at)
                                 order by m.created_at), '[]')
                             from admin_thread_messages m join users u on u.id = m.author_id
                             where m.thread_id = t.id))
                order by t.created_at), '[]')
         from admin_threads t left join users st on st.id = t.to_staff_id where t.sender_id = $1",
    ),
    (
        // News the account posted on its apps' store pages, with any a moderation decision hid
        // (news.rs).
        "app_news",
        "select coalesce(jsonb_agg(jsonb_build_object('app', a.slug) || (to_jsonb(n) - 'app_id')
                order by n.created_at), '[]')
         from app_news n join apps a on a.id = n.app_id where a.maker_id = $1",
    ),
];

/// Everything linked to the account, as one JSON file (GDPR Arts. 15 and 20).
async fn export(State(state): State<AppState>, user: CurrentUser) -> ApiResult<Response> {
    let mut out = serde_json::Map::new();
    out.insert(
        "about".into(),
        json!("Everything SLAPorSLOP holds that's linked to your account, downloaded from your account page. \
               Reports other people made about you aren't included, to protect them; ask us if you need them."),
    );
    out.insert(
        "exported_at".into(),
        json!(
            time::OffsetDateTime::now_utc()
                .format(&time::format_description::well_known::Rfc3339)
                .ok()
        ),
    );
    for (name, sql) in EXPORT {
        let value: Option<Value> = sqlx::query_scalar(sqlx::AssertSqlSafe(*sql))
            .bind(user.id)
            .fetch_optional(&state.db)
            .await?;
        out.insert((*name).into(), value.unwrap_or(Value::Null));
    }
    // Money received, as the yearly statements total it: by month, currency and kind, never
    // payment by payment (statements.rs).
    let vat = crate::donations::vat_treatment(&state, &user).await?;
    let received = crate::statements::monthly(
        &state.db,
        user.id,
        None,
        crate::statements::simulated(&state),
        crate::statements::vat_rate(&vat),
    )
    .await?;
    out.insert(
        "money_received".into(),
        serde_json::to_value(received).map_err(anyhow::Error::from)?,
    );
    // Encrypted fields, as the person entered them (fields.rs).
    if let Some(vat) = out
        .get_mut("account")
        .and_then(|a| a.get_mut("vat_number"))
        .filter(|v| v.is_string())
    {
        let plain = crate::fields::open(
            state.config.field_key.as_ref(),
            "users.vat_number",
            vat.as_str().unwrap_or_default(),
        )
        .map_err(ApiError::Internal)?;
        *vat = Value::String(plain);
    }
    let body = serde_json::to_string_pretty(&Value::Object(out)).map_err(anyhow::Error::from)?;
    let mut res = body.into_response();
    res.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    res.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment; filename=\"slop-data.json\""),
    );
    Ok(res)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CloseBody {
    confirm: String,
}

/// Why closing waits for a pledge whose delivery was confirmed: the builder is owed it.
const PLEDGE_DUE: &str = "a bounty you backed was delivered and your pledge is still being charged: try again once it's paid";

/// What stops an account being closed now, in words for the user.
pub async fn blockers(db: &sqlx::PgPool, user_id: Uuid) -> sqlx::Result<Vec<String>> {
    let open_jobs: i64 = sqlx::query_scalar(
        "select count(*) from jobs where $1 in (client_id, creative_id)
           and status not in ('completed', 'declined', 'cancelled', 'withdrawn')",
    )
    .bind(user_id)
    .fetch_one(db)
    .await?;
    let owed: i64 = sqlx::query_scalar(
        "select count(*) from job_payments p join jobs j on j.id = p.job_id
         where j.client_id = $1 and p.status = 'due'",
    )
    .bind(user_id)
    .fetch_one(db)
    .await?;
    let problems: i64 = sqlx::query_scalar(
        "select count(*) from job_problems p join jobs j on j.id = p.job_id
         where $1 in (j.client_id, j.creative_id) and p.status = 'open'",
    )
    .bind(user_id)
    .fetch_one(db)
    .await?;
    let giving: i64 = sqlx::query_scalar(
        "select count(*) from server_donations where donor_id = $1 and status in ('pending', 'active')",
    )
    .bind(user_id)
    .fetch_one(db)
    .await?;
    let receiving: i64 = sqlx::query_scalar(
        "select count(*) from server_donations s join apps a on a.id = s.app_id
         where a.maker_id = $1 and s.status in ('pending', 'active')",
    )
    .bind(user_id)
    .fetch_one(db)
    .await?;
    let pledges_due: i64 = sqlx::query_scalar(
        "select count(*) from bounty_pledges where user_id = $1 and status = 'due'",
    )
    .bind(user_id)
    .fetch_one(db)
    .await?;
    let mut out = Vec::new();
    if giving > 0 {
        out.push("you give a monthly server donation: cancel it first".into());
    }
    if receiving > 0 {
        out.push(format!(
            "{receiving} people give monthly to your apps' servers: mark the servers shut down first, which cancels their donations"
        ));
    }
    if open_jobs > 0 {
        out.push(format!(
            "{open_jobs} People job{} still open: finish, cancel or withdraw {} first",
            if open_jobs == 1 { " is" } else { "s are" },
            if open_jobs == 1 { "it" } else { "them" }
        ));
    }
    if owed > 0 {
        out.push("you owe a payment on a finished People job: pay it first".into());
    }
    if problems > 0 {
        out.push("a problem on a People job is still open: settle or withdraw it first".into());
    }
    if pledges_due > 0 {
        out.push(PLEDGE_DUE.into());
    }
    Ok(out)
}

async fn close(
    State(state): State<AppState>,
    user: CurrentUser,
    jar: CookieJar,
    Json(body): Json<CloseBody>,
) -> ApiResult<(StatusCode, CookieJar)> {
    // Any signed-in session may close the account, no "confirm it's you" first (the owner's
    // decision of 2026-10-25, SECURITY §4.3); typing the confirmation is the safeguard.
    if body.confirm.trim().to_lowercase() != CONFIRMATION {
        return Err(ApiError::invalid(
            "confirm",
            format!("type \"{CONFIRMATION}\" to confirm"),
        ));
    }
    let blocked = blockers(&state.db, user.id).await?;
    if !blocked.is_empty() {
        return Err(ApiError::Conflict(format!(
            "You can't close your account yet: {}.",
            blocked.join("; ")
        )));
    }
    close_account(&state.db, user.id, "the account's owner")
        .await
        .map_err(|e| match e.downcast::<ApiError>() {
            Ok(e) => e,
            Err(e) => ApiError::Internal(e),
        })?;
    crate::bounties::forget_customer(&state, user.id).await;
    let jar = jar.remove(session::removal_cookie(
        &state.config,
        session::cookie_name(&state.config),
    ));
    Ok((StatusCode::NO_CONTENT, jar))
}

/// Closes an account (see the module comment). Returns the apps taken out of the store.
pub async fn close_account(
    db: &sqlx::PgPool,
    user_id: Uuid,
    actor: &str,
) -> anyhow::Result<Vec<String>> {
    let mut tx = db.begin().await?;
    let closed = sqlx::query(
        "update users set closed_at = now(), email = null, personalize = null, share_playtime = false,
                          vat_number = null, vat_checked_at = null, campaign = null,
                is_admin = false
         where id = $1 and closed_at is null",
    )
    .bind(user_id)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    anyhow::ensure!(closed == 1, "that account is already closed");
    sqlx::query("update sessions set revoked_at = now() where user_id = $1 and revoked_at is null")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "update stripe_account_changes set cancelled_at = now()
         where user_id = $1 and cancelled_at is null and applied_at is null",
    )
    .bind(user_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query("delete from passkeys where user_id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    // The profile picture goes, and where each sign-in's picture was (the sign-ins stay only to
    // be refused).
    sqlx::query("delete from user_avatars where user_id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("update identities set picture_url = null where user_id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("delete from admin_tokens where user_id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    // Nothing signs, reads a repository or reaches a phone for a closed account any more.
    sqlx::query(
        "update maker_keys set revoked_at = now() where user_id = $1 and revoked_at is null",
    )
    .bind(user_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "delete from repo_tokens where app_id in (select id from apps where maker_id = $1)",
    )
    .bind(user_id)
    .execute(&mut *tx)
    .await?;
    // Results on GitHub end with the account (commit_status.rs). What is on GitHub stays.
    for sql in [
        "delete from commit_statuses where app_id in (select id from apps where maker_id = $1)",
        "delete from app_commit_status where app_id in (select id from apps where maker_id = $1)",
    ] {
        sqlx::query(sql).bind(user_id).execute(&mut *tx).await?;
    }
    // Games stop knowing them (game_signin.rs).
    crate::game_signin::close_account(&mut tx, user_id).await?;
    // What they wrote to staff about new apps goes (new_app_limit.rs).
    crate::new_app_limit::close_account(&mut tx, user_id).await?;
    sqlx::query("delete from push_subscriptions where user_id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    // Synced saves go; pledges not yet charged are withdrawn, so a closed account is never charged.
    sqlx::query("delete from save_blobs where user_id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "update bounty_pledges set status = 'withdrawn' where user_id = $1 and status in ('saving', 'active')",
    )
    .bind(user_id)
    .execute(&mut *tx)
    .await?;
    // A delivery confirmed since `blockers` looked made a pledge due: it's owed, so closing
    // waits. (Checked after the withdrawal above, which a confirmation can't slip past.)
    let due: bool = sqlx::query_scalar(
        "select exists (select 1 from bounty_pledges where user_id = $1 and status = 'due')",
    )
    .bind(user_id)
    .fetch_one(&mut *tx)
    .await?;
    if due {
        return Err(
            ApiError::Conflict(format!("You can't close your account yet: {PLEDGE_DUE}.")).into(),
        );
    }
    // One random ID for all of them, so each app still counts this person's vote once.
    let anonymous = Uuid::new_v4();
    for table in ["votes", "vote_events"] {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "update {table} set user_id = $2 where user_id = $1"
        )))
        .bind(user_id)
        .bind(anonymous)
        .execute(&mut *tx)
        .await?;
    }
    for table in [
        "library_entries",
        "interests",
        "app_reviews",
        "user_app_usage",
        "pulse_sessions",
        "notifications",
        "chat_backups",
        "chat_member_state",
        "admin_message_sends",
        "admin_message_blocks",
    ] {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "delete from {table} where user_id = $1"
        )))
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    }
    // Open requests go, hidden ones too, and the names this person put forward for other
    // people's (the users row stays, so nothing cascades from it).
    for sql in [
        "delete from work_request_responses where creative_id = $1",
        "delete from work_requests where user_id = $1",
    ] {
        sqlx::query(sql).bind(user_id).execute(&mut *tx).await?;
    }
    // Their agents' messages to the admins go; ones addressed to them (as staff) reach every
    // admin instead.
    for sql in [
        "delete from admin_threads where sender_id = $1",
        "delete from admin_thread_reads where staff_id = $1",
        "update admin_threads set to_staff_id = null where to_staff_id = $1",
    ] {
        sqlx::query(sql).bind(user_id).execute(&mut *tx).await?;
    }
    // What they wrote to SLAPorSLOP staff about their releases goes; the conversation keeps its
    // place (holds.rs), so staff's answers and SLAPorSLOP's lines still read.
    sqlx::query(
        "update release_hold_messages set author_id = null, body = $2
         where author_id = $1 and not from_staff",
    )
    .bind(user_id)
    .bind(crate::holds::DELETED_MESSAGE)
    .execute(&mut *tx)
    .await?;
    // Private apps: nothing is shared with them any more, and their own stops being shared, with
    // people and with teams.
    sqlx::query(
        "delete from app_shares where user_id = $1 or app_id in (select id from apps where maker_id = $1)",
    )
    .bind(user_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "delete from app_team_shares where app_id in (select id from apps where maker_id = $1)",
    )
    .bind(user_id)
    .execute(&mut *tx)
    .await?;
    // Chat: friends and requests go, their devices are revoked (so the people they chatted with
    // remove them from every chat), and they leave their group chats.
    for sql in [
        "delete from friends where $1 in (user_a, user_b)",
        "delete from friend_requests where $1 in (from_id, to_id)",
        "delete from user_blocks where user_id = $1",
        "update chat_devices set status = 'revoked', revoked_at = now() where user_id = $1 and status <> 'revoked'",
        "delete from chat_key_packages k using chat_devices d where d.id = k.device_id and d.user_id = $1",
        "delete from chat_welcomes w using chat_devices d where d.id = w.device_id and d.user_id = $1",
        "delete from chat_members m using chat_conversations c where c.id = m.conversation_id and c.kind in ('group', 'self') and m.user_id = $1",
    ] {
        sqlx::query(sql).bind(user_id).execute(&mut *tx).await?;
    }
    // Teams: they leave; a team they owned passes to its longest-standing member, or ends.
    sqlx::query(
        "update team_members m set role = 'owner'
         from (select distinct on (team_id) team_id, user_id from team_members
               where user_id <> $1 and team_id in (select team_id from team_members where user_id = $1 and role = 'owner')
                 and team_id not in (select team_id from team_members where role = 'owner' and user_id <> $1)
               order by team_id, joined_at) heir
         where m.team_id = heir.team_id and m.user_id = heir.user_id",
    )
    .bind(user_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query("delete from team_members where user_id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("delete from team_invites where user_id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("delete from teams t where not exists (select 1 from team_members m where m.team_id = t.id)")
        .execute(&mut *tx)
        .await?;
    sqlx::query("update creatives set taking_work = false, updated_at = now() where user_id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    let delisted: Vec<String> = sqlx::query_scalar(
        "update apps set status = 'delisted', updated_at = now()
         where maker_id = $1 and status = 'listed' returning slug",
    )
    .bind(user_id)
    .fetch_all(&mut *tx)
    .await?;
    // Their news posts go, hidden ones too, and with them everyone's notices about them
    // (`notifications.news_id` cascades). After the delist: a post sent at the same moment waits
    // for the app's row (news.rs) and is then refused, or it was in first and goes here.
    sqlx::query("delete from app_news where app_id in (select id from apps where maker_id = $1)")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    admin::audit(
        &mut tx,
        actor,
        "account.close",
        &user_id.to_string(),
        json!({ "apps_delisted": delisted }),
    )
    .await?;
    tx.commit().await?;
    Ok(delisted)
}
