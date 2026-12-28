// SPDX-License-Identifier: AGPL-3.0-or-later
//! Rate limits per account (SECURITY §8.1), on top of the per-IP limits in ratelimit.rs: someone
//! with many addresses still can't vote, report, message or invite faster than a person would.
//!
//! Token buckets in memory, like ratelimit.rs (each API instance limits on its own). The limits
//! are generous: a person using SLAPorSLOP normally never meets them. Hitting one answers 429 with
//! `Retry-After`, and repeated hits are a signal for abuse checks (abuse.rs).

use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use uuid::Uuid;

use crate::{AppState, error::ApiError};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    Vote,
    Review,
    BugReport,
    Report,
    ChatMessage,
    FriendRequest,
    Donation,
    Share,
    Interest,
    TeamInvite,
    NewApp,
    Release,
    Hire,
    JobMessage,
    Offer,
    Lookup,
    Bounty,
    /// Choosing a profile picture: each one is downloaded from the provider.
    Picture,
    /// A dry run of the source check (fixes.rs): each one downloads the repository.
    SourceCheck,
    /// Adding an app to the library: each real add counts in its maker's History (history.rs).
    LibraryAdd,
    /// Reading an app's History (history.rs): up to a year of days each time. Also the maker's
    /// Stats (maker_stats.rs), which reads every one of their apps' last 30 days.
    History,
    /// Switching results on GitHub or checking again: each one asks GitHub for a token.
    CommitStatus,
    /// Posting or editing an app's news (news.rs).
    News,
    /// Posting an open request on People.
    WorkRequest,
    /// Putting a name forward for an open request.
    WorkResponse,
    /// Running SLAPorSLOP's scanner again on a held release (holds.rs): each one downloads its
    /// files again.
    Rescan,
    /// Writing to SLAPorSLOP staff about a held or failed release (holds.rs).
    HoldMessage,
    /// Entering the beta's invite code (invites.rs): enough for typos, too few to guess it.
    InviteCode,
    /// Finding people by name on the Friends page: enough for typing, too few to list everyone.
    PlayerSearch,
    /// Changing your own name: enough to fix a typo or two, too few to keep passing for others.
    NameChange,
    /// Asking SLAPorSLOP staff to put a new app in the store ahead of the wait (new_app_limit.rs).
    NewAppRequest,
    /// Entering an app in a game jam (jams.rs).
    JamEntry,
}

impl Action {
    /// (how many, per how long). The bucket also allows all of them at once.
    pub fn limit(self) -> (u32, Duration) {
        const MINUTE: u64 = 60;
        const HOUR: u64 = 3600;
        const DAY: u64 = 86_400;
        let (n, secs) = match self {
            Self::Vote => (60, HOUR),
            Self::Review => (10, HOUR),
            Self::BugReport => (10, HOUR),
            Self::Report => (10, HOUR),
            Self::ChatMessage => (60, MINUTE),
            Self::FriendRequest => (40, DAY),
            Self::Donation => (10, HOUR),
            Self::Share => (60, HOUR),
            Self::Interest => (120, HOUR),
            Self::TeamInvite => (50, DAY),
            Self::NewApp => (10, DAY),
            Self::Release => (30, HOUR),
            Self::Hire => (20, DAY),
            Self::JobMessage => (60, MINUTE),
            // Each one notifies (and emails) the original's maker.
            Self::Offer => (5, DAY),
            // Lookups that cost SLAPorSLOP a GitHub request.
            Self::Lookup => (30, HOUR),
            // Opening fix bounties (pledging counts as Donation).
            Self::Bounty => (10, HOUR),
            Self::Picture => (20, HOUR),
            Self::SourceCheck => (20, HOUR),
            Self::LibraryAdd => (60, HOUR),
            Self::History => (120, HOUR),
            Self::CommitStatus => (20, HOUR),
            Self::News => (10, HOUR),
            Self::WorkRequest => (10, DAY),
            Self::WorkResponse => (30, DAY),
            Self::Rescan => (10, DAY),
            Self::HoldMessage => (20, DAY),
            Self::InviteCode => (10, HOUR),
            Self::PlayerSearch => (200, HOUR),
            Self::NameChange => (5, DAY),
            Self::NewAppRequest => (5, DAY),
            Self::JamEntry => (20, DAY),
        };
        (n, Duration::from_secs(secs))
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Vote => "votes",
            Self::Review => "reviews",
            Self::BugReport => "bug reports",
            Self::Report => "reports",
            Self::ChatMessage => "chat messages",
            Self::FriendRequest => "friend requests",
            Self::Donation => "donations",
            Self::Share => "shares",
            Self::Interest => "Interested marks",
            Self::TeamInvite => "team invitations",
            Self::NewApp => "new apps",
            Self::Release => "releases",
            Self::Hire => "hiring requests",
            Self::JobMessage => "job messages",
            Self::Offer => "offers to other makers",
            Self::Lookup => "repository lookups",
            Self::Bounty => "new bounties",
            Self::Picture => "picture changes",
            Self::SourceCheck => "source checks",
            Self::LibraryAdd => "library adds",
            Self::History => "history requests",
            Self::CommitStatus => "commit status changes",
            Self::News => "news posts",
            Self::WorkRequest => "new requests",
            Self::WorkResponse => "names put forward",
            Self::Rescan => "scan re-runs",
            Self::HoldMessage => "messages to SLAPorSLOP staff about releases",
            Self::InviteCode => "invite code tries",
            Self::PlayerSearch => "player searches",
            Self::NameChange => "name changes",
            Self::NewAppRequest => "requests to put a new app in the store sooner",
            Self::JamEntry => "jam entries",
        }
    }
}

struct Bucket {
    tokens: f64,
    updated: Instant,
}

const MAX_BUCKETS: usize = 200_000;

pub struct AccountLimiter {
    buckets: Mutex<HashMap<(Action, Uuid), Bucket>>,
    /// How often each account hit a limit recently (for abuse checks).
    hits: Mutex<HashMap<Uuid, (u32, Instant)>>,
    /// Every limit is this many times `Action::limit` (config.rs `account_limit_scale`).
    scale: u32,
}

impl Default for AccountLimiter {
    fn default() -> Self {
        Self::new(1)
    }
}

impl AccountLimiter {
    /// Limits `scale` times the usual ones: 1 everywhere but the browser tests' server, where a
    /// handful of seeded accounts do in one run what many people would.
    pub fn new(scale: u32) -> Self {
        Self {
            buckets: Mutex::default(),
            hits: Mutex::default(),
            scale: scale.max(1),
        }
    }

    fn limit(&self, action: Action) -> (u32, Duration) {
        let (n, per) = action.limit();
        (n.saturating_mul(self.scale), per)
    }

    /// Takes one. `Err` is how long until the next.
    pub fn take(&self, user: Uuid, action: Action, now: Instant) -> Result<(), Duration> {
        let (n, per) = self.limit(action);
        let capacity = f64::from(n.max(1));
        let per_second = capacity / per.as_secs_f64();
        let mut buckets = self.buckets.lock().expect("account limiter lock");
        if buckets.len() >= MAX_BUCKETS {
            buckets.retain(|(a, _), b| {
                let (n, per) = self.limit(*a);
                b.tokens
                    + now.saturating_duration_since(b.updated).as_secs_f64() * f64::from(n)
                        / per.as_secs_f64()
                    < f64::from(n)
            });
        }
        let b = buckets.entry((action, user)).or_insert(Bucket {
            tokens: capacity,
            updated: now,
        });
        b.tokens = (b.tokens + now.saturating_duration_since(b.updated).as_secs_f64() * per_second)
            .min(capacity);
        b.updated = now;
        if b.tokens >= 1.0 {
            b.tokens -= 1.0;
            return Ok(());
        }
        drop(buckets);
        let mut hits = self.hits.lock().expect("account limiter lock");
        let e = hits.entry(user).or_insert((0, now));
        if now.saturating_duration_since(e.1) > Duration::from_secs(86_400) {
            *e = (0, now);
        }
        e.0 += 1;
        Err(Duration::from_secs_f64((1.0 / per_second).ceil().max(1.0)))
    }

    /// Accounts that hit limits at least `min` times in the last day, most first.
    pub fn frequent(&self, min: u32) -> Vec<(Uuid, u32)> {
        let now = Instant::now();
        let hits = self.hits.lock().expect("account limiter lock");
        let mut out: Vec<(Uuid, u32)> = hits
            .iter()
            .filter(|(_, (n, since))| {
                *n >= min && now.saturating_duration_since(*since) <= Duration::from_secs(86_400)
            })
            .map(|(u, (n, _))| (*u, *n))
            .collect();
        out.sort_by_key(|e| std::cmp::Reverse(e.1));
        out
    }
}

/// Refuses (429) an account doing `action` faster than a person would.
pub fn check(state: &AppState, user: Uuid, action: Action) -> Result<(), ApiError> {
    state
        .account_limiter
        .take(user, action, Instant::now())
        .map_err(|wait| ApiError::TooFast {
            what: action.name(),
            retry_after: wait.as_secs(),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bucket_empties_then_refills() {
        let l = AccountLimiter::default();
        let user = Uuid::now_v7();
        let t0 = Instant::now();
        for _ in 0..10 {
            assert!(l.take(user, Action::Review, t0).is_ok());
        }
        let wait = l.take(user, Action::Review, t0).unwrap_err();
        assert!(wait >= Duration::from_secs(300), "{wait:?}");
        assert!(
            l.take(Uuid::now_v7(), Action::Review, t0).is_ok(),
            "per account"
        );
        assert!(l.take(user, Action::Vote, t0).is_ok(), "per action");
        assert!(
            l.take(user, Action::Review, t0 + Duration::from_secs(361))
                .is_ok()
        );
        assert_eq!(l.frequent(1), vec![(user, 1)]);
    }
}
