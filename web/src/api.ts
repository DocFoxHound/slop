// SPDX-License-Identifier: AGPL-3.0-or-later
// Typed client for the SLAPorSLOP API (crates/slop-api). Types mirror the Rust response structs.

import { isDesktop } from "./platform";

export type AppKind = "game" | "app";
export type AppStage = "coming_soon" | "beta" | "released";
export type AppStatus = "draft" | "listed" | "delisted";

export interface TagRef {
  slug: string;
  name: string;
}

export interface Category {
  slug: string;
  name: string;
  description: string;
  /** Kids & Family: under this category and its tags the store lists only apps rated at most
   * this, without any of `excluded_labels` (catalog.rs `push_category_limits`). */
  max_age?: number;
  excluded_labels?: ContentLabel[];
  tags: TagRef[];
  /** How many apps the viewer finds in it. */
  apps?: number;
  /** Whether the menus and the front page show it: it has enough apps (catalog.rs). */
  shown?: boolean;
}

/** The categories worth leading people to: a young store hides those with hardly anything in them. */
export const shownCategories = (list: Category[] | undefined) => list?.filter((c) => c.shown !== false);

/** What an app connects to online: servers SLAPorSLOP can't check. */
export type OnlineKind = "own_servers" | "player_servers" | "peer_to_peer" | "other_services";

export type ContentLabel =
  | "romance"
  | "suggestive"
  | "violence"
  | "horror"
  | "strong_language"
  | "gambling_themes";

/** A slide in the front page's Featured carousel. */
export type FeaturedApp = AppSummary & { blurb: string };

/** The maker's rating breakdown (crates/slop-api/src/votes.rs, METRICS §3, §5). */
export interface RatingGroup extends Tally {
  key: string | null;
}
export interface RatingBreakdown {
  by_version: RatingGroup[];
  by_platform: RatingGroup[];
  /** By the app's stage when each vote was cast (beta, released). */
  by_stage?: RatingGroup[];
  impact: Array<{
    version: string;
    to_not_slop: number;
    to_slop: number;
    new_votes: number;
  }>;
}

/** One UTC day of the maker's History (crates/slop-api/src/history.rs). null: not counted that day (not zero). */
export interface HistoryDay {
  /** YYYY-MM-DD (UTC). */
  day: string;
  /** Accounts that started the app that day. */
  players: number | null;
  /** Accounts that started it for the first time. */
  first_plays: number | null;
  /** Times it was added to a library. */
  library_adds: number | null;
  /** The most playing at once (Slop Pulse). */
  peak: number | null;
}

export interface AppHistory {
  /** The first UTC day anything was counted for this app. */
  history_from: string;
  /** The first UTC day players per day were counted. */
  players_from: string;
  /** Every UTC day in the range, oldest first, ending today. */
  days: HistoryDay[];
}

/** Donations in one currency (crates/slop-api/src/maker_stats.rs). */
export interface StatsMoney {
  currency: string;
  /** Paid donations, refunded ones included. */
  donations: number;
  /** What the donors chose for the maker, before SLAPorSLOP's fee. */
  donated_minor: number;
  refunded_minor: number;
}

/** One of the maker's apps on the Stats tab. Library adds and plays are null when they aren't counted for it. */
export interface AppStats {
  slug: string;
  title: string;
  kind: "game" | "app";
  stage: AppStage;
  status: AppStatus;
  private: boolean;
  branch_of: string | null;
  server_for: string | null;
  /** Library adds and plays are counted for it: not for a private app or a dedicated server. */
  counted: boolean;
  library_adds: number | null;
  library_adds_7d: number | null;
  library_adds_30d: number | null;
  /** Each of the last 30 UTC days (MakerStats.days), oldest first; null before counting began. Empty when not counted. */
  daily_library_adds: Array<number | null>;
  first_plays_30d: number | null;
  /** The most playing at once in 30 days (Slop Pulse); null without Pulse counts. */
  peak_players_30d: number | null;
  /** Libraries it's in now, besides the maker's. */
  in_libraries: number;
  not_slop: number;
  slop: number;
  /** Weighted % Slaps; null below the minimum number of votes. */
  not_slop_percent: number | null;
  interested: number;
  releases_published: number;
  open_bounties: number;
  reviews: number;
  donations: StatsMoney[];
  /** App of the Month, newest first. */
  awards: Array<{ month: string; position: number }>;
}

/** The maker's Stats tab: every app they make and their account overall (GET /v1/me/maker-stats). */
export interface MakerStats {
  /** The donation figures are simulated payments. */
  simulated: boolean;
  /** The 30 UTC days of each app's daily series, oldest first. */
  days: string[];
  account: {
    apps: number;
    counts: Record<AppStatus | AppStage | "private", number>;
    library_adds: number;
    library_adds_30d: number;
    first_plays_30d: number;
    in_libraries: number;
    not_slop: number;
    slop: number;
    not_slop_percent: number | null;
    interested: number;
    releases_published: number;
    awards: number;
    donations: StatsMoney[];
    donations_this_year: StatsMoney[];
    busiest: { slug: string; title: string; library_adds_30d: number; peak_players_30d: number | null } | null;
  };
  apps: AppStats[];
}

/** Updates for an installed app (crates/slop-api/src/library.rs). */
export interface AppUpdate {
  slug: string;
  latest: { release_id: string; version: string } | null;
  /**
   * A newer release still being checked: "fetching" (downloading and scanning) or "awaiting_review"
   * (on hold). It installs once its maker publishes it; one that's ready to publish isn't listed.
   */
  pending: { version: string; status: "fetching" | "awaiting_review" } | null;
  /** The official app and its community builds, when there's more than one. */
  builds: Array<{
    slug: string;
    title: string;
    official: boolean;
    platforms: string[];
  }>;
  /** Approved mods for the app, to add in the SLAPorSLOP app. */
  mods?: Array<{
    slug: string;
    title: string;
    author: string;
    note: string | null;
    /** Its newest approved release has code; goes online (sandbox mode suggested for the game). */
    code: boolean;
    online: boolean;
  }>;
  /** Sandbox mode: the maker's declaration, whether it's suggested, and player reports. */
  sandbox_ready?: boolean;
  sandbox_mismatch?: boolean;
  sandbox_suggested?: boolean;
  sandbox_trouble?: boolean;
}

export interface AppSummary {
  slug: string;
  title: string;
  summary: string;
  kind: AppKind;
  stage: AppStage;
  /** Only present when not listed (the maker's own drafts). */
  status?: AppStatus;
  min_age: number;
  /** Themes some players want to know about (DESIGN §5). */
  content_labels: ContentLabel[];
  /** Games: players in Slop Pulse's latest count, if it's recent. */
  players_now: number | null;
  tags: string[];
  /** The maker's store tile (920×430), if they set one. */
  thumbnail_url: string | null;
  /** The app's square icon, once approved (show it with components/AppIcon). */
  icon_url: string | null;
  /** Current 👍/👎 votes. */
  vote_count: number;
  /** Weighted % Slaps; null below the minimum number of votes. */
  not_slop_percent: number | null;
  /** Credits a completed, fully paid People job: the "Made with people" badge. */
  made_with_people: boolean;
  /** People who marked it Interested: the demand signal for upcoming apps. */
  interested: number;
  /** A community branch of this app (DESIGN §9). */
  branch_of: string | null;
  /** A dedicated server for this game (docs/DEDICATED-SERVERS.md): the game's store address. */
  server_for?: string;
  /**
   * A game that plays in the browser, on its maker's website: nothing to download or install.
   * Where Play goes is only on the store page (`AppDetail.play_address`).
   */
  plays_in_browser: boolean;
  is_dead: boolean;
  stage_deadline: string | null;
  /**
   * Coming soon or Beta: when its maker expects to release it, YYYY-MM-DD (a month: its first
   * day). Null once it has passed, except in the maker's own views (`release_date_passed`).
   */
  release_date?: string | null;
  /** "day" (an exact day) or "month" (only the month), with `release_date`. */
  release_date_precision?: ReleasePrecision | null;
  /** The maker's own views only: the release date has passed; players no longer see it. */
  release_date_passed?: boolean;
  /** The newest published game jam prize this app won, for winner badges on store tiles. */
  jam_prize?: string | null;
  updated_at: string;
}

export type ReleasePrecision = "day" | "month";

/** An app on the front page's Hot reel (crates/slop-api/src/hot.rs): this week's numbers. */
export type HotApp = AppSummary & {
  adds_week: number;
  slaps_week: number;
  players_week: number;
  /** The store page's approved gallery, which the reel cycles through (hot.rs). */
  gallery?: GalleryItem[];
};

/** Donations (crates/slop-api/src/donations.rs). Amounts are in minor units (cents). */
export interface DonationQuote {
  /** What the donor chose for the maker, before SLAPorSLOP's fee. */
  donation: number;
  /** What the donor pays: always shown first and largest. */
  total: number;
  slop_fee: number;
  /** The processing addition (or, when the donor doesn't cover it, the estimate taken from the maker's share). */
  processing: number;
  maker_receives: number;
  donor_covers_fees: boolean;
}

export interface DonateInfo {
  on: boolean;
  off_reason: string | null;
  currency: string;
  presets: DonationQuote[];
  min_minor: number;
  max_minor: number;
  donor_covers_fees: boolean;
  servers: { statement: string; example_consent: string } | null;
  maker: string;
  cant: string | null;
  simulated: boolean;
  /** A community build or mod: one-off donations give the original's maker a share first. */
  shared: { slug: string; title: string; maker: string; percent: number } | null;
  /** Signed in: the viewer's own donations to this app, for their Donate button. */
  mine?: {
    /** Their latest paid donation (one-off, or a month of a server donation), unless refunded. */
    last: { total_minor: number; currency: string; paid_at: string } | null;
    /** Their monthly server donation while it runs. */
    monthly: {
      id: string;
      total_minor: number;
      currency: string;
      started_at: string | null;
      next_charge_at: string | null;
    } | null;
  };
}

export interface MyDonation {
  id: string;
  kind: "one_off" | "monthly";
  app_title: string;
  app_slug: string;
  currency: string;
  donation_minor: number;
  total_minor: number;
  status: "pending" | "paid" | "refunded" | "partially_refunded" | "expired";
  refunded_minor: number;
  share_name: boolean;
  simulated: boolean;
  created_at: string;
  paid_at: string | null;
}

export interface MyServerDonation {
  id: string;
  app_title: string;
  app_slug: string;
  currency: string;
  donation_minor: number;
  total_minor: number;
  status: "pending" | "active" | "cancelled";
  consent_text: string;
  simulated: boolean;
  started_at: string | null;
  next_charge_at: string | null;
  cancelled_at: string | null;
  cancelled_by: "donor" | "servers_shut_down" | "stripe" | null;
}

/** A maker's request to lift a donation hold, and staff's answer (donation_holds.rs). */
export interface DonationHoldRequest {
  id: string;
  message: string;
  created_at: string;
  outcome: "lifted" | "kept" | null;
  answer: string | null;
  answered_at: string | null;
}

/** Staff stopped donations to an app: paused for review, or turned off until fixed. */
export interface DonationHold {
  id: string;
  kind: "review" | "off";
  reason: string;
  ground: string | null;
  placed_at: string;
  lifted_at: string | null;
  lift_note: string | null;
  requests: DonationHoldRequest[];
}

export interface AdminDonationHold extends DonationHold {
  slug: string;
  title: string;
  maker: string;
  placed_by: string;
  lifted_by: string | null;
  active_server_donations: number;
}

export interface DonationSettings {
  donations_on: boolean;
  donation_suggested_minor: number;
  donation_currency: string;
  runs_servers: boolean;
  servers_statement: string | null;
  servers_shut_down_at: string | null;
  account_status: "none" | "pending" | "active" | "restricted";
  active_server_donations: number;
  /** A private app takes no donations until it goes public. */
  private?: boolean;
  payments: "stripe" | "simulated" | "off";
}

export interface DonationSummary {
  currency_totals: Array<{
    currency: string;
    donations: number;
    donated_minor: number;
    slop_fee_minor: number;
    refunded_minor: number;
  }>;
  months: Array<{
    month: string;
    currency: string;
    donations: number;
    donated_minor: number;
  }>;
  active_server_donations: number | null;
  shared: Array<{
    name: string;
    message: string | null;
    currency: string;
    donation_minor: number;
    paid_at: string;
  }>;
  recent: Array<{
    id: string;
    kind: string;
    currency: string;
    total_minor: number;
    status: string;
    refundable: boolean;
    paid_at: string;
  }>;
}

/**
 * Totals of the money paid into the user's own Stripe accounts for one period (statements.rs):
 * a month (YYYY-MM) or a year (YYYY), per currency and kind. Never payment by payment.
 */
export interface StatementTotals {
  period: string;
  currency: string;
  kind: "donation" | "bounty" | "people_job";
  /** Payments received; refunds and disputes aren't counted. */
  payments: number;
  /** What the payers were charged in all. */
  charged_minor: number;
  /** Card processing donors added on top of their donation, which went toward Stripe's fee. */
  processing_covered_minor: number;
  /** What the payers paid toward the user: charged, less the processing added. */
  gross_minor: number;
  refunded_minor: number;
  disputed_minor: number;
  slop_fee_minor: number;
  /** The VAT included in SLAPorSLOP's fee; zero where there's none or it's reverse-charged. */
  vat_minor: number;
  /** Gross, less refunds, disputes and SLAPorSLOP's fee; before Stripe's own fees. */
  net_minor: number;
}

export interface YearStatement {
  year: number;
  /** Simulated payments on a server that takes no real ones (never mixed with real ones). */
  simulated: boolean;
  totals: StatementTotals[];
  /** Months with money in them, oldest first. */
  months: StatementTotals[];
  vat: VatTreatment;
}

/** How VAT applies to SLAPorSLOP's fee for this user (LEGAL §3.5): the 5% always includes it. */
export interface VatTreatment {
  kind: "none" | "included" | "reverse_charge";
  rate_bp: number | null;
  country: string;
  vat_number: string | null;
  vat_number_checked: boolean;
  slop_vat_id: string | null;
}

export interface DonationAccount {
  status: string;
  payments: string;
  /** A switch or disconnection waiting out its 72 hours (SECURITY §9). */
  change: {
    kind: "switch" | "disconnect";
    requested_at: string;
    effective_at: string;
    new_account_ready: boolean | null;
  } | null;
}

export type SignInProvider =
  "github" | "google" | "gitlab" | "bitbucket" | "microsoft" | "discord";

export const PROVIDER_LABEL: Record<SignInProvider, string> = {
  github: "GitHub",
  google: "Google",
  gitlab: "GitLab",
  bitbucket: "Bitbucket",
  microsoft: "Microsoft",
  discord: "Discord",
};

export interface LinkedIdentity {
  provider: SignInProvider;
  provider_subject: string;
  login: string | null;
  created_at: string;
  last_sign_in_at: string;
}

/** The account's picture and the linked sign-ins it can come from (crates/slop-api/src/avatars.rs). */
export interface MyPicture {
  /** SLAPorSLOP's copy of the chosen picture; null: the letter. */
  avatar_url: string | null;
  provider: SignInProvider | null;
  subject: string | null;
  fetched_at: string | null;
  choices: Array<{
    provider: SignInProvider;
    subject: string;
    login: string | null;
    /** SLAPorSLOP can show this sign-in's picture now. */
    available: boolean;
    /** How it's kept current: read daily, or updated when they sign in with it. */
    updates: "daily" | "sign_in" | "never";
    /** "Refresh picture" can send them through this sign-in again. */
    can_refresh: boolean;
  }>;
}

export interface CombinePreview {
  provider: SignInProvider;
  name: string;
  apps: number;
  library: number;
  votes: number;
  friends: number;
  teams: number;
  jobs: number;
  chats: number;
  blocked: string | null;
}

export interface RepoOwnership {
  ok: boolean;
  method: "account" | "code";
  message: string;
  link: SignInProvider | null;
  code: string | null;
}

/** Live game presence shown on a friend (or the signed-in user) when playing a joinable game. */
export interface PlayingNow {
  slug: string;
  title: string;
  plays_in_browser: boolean;
  status: string;
  can_join: boolean;
  join_code?: string;
}

/** A pending friend-to-friend game invite ("Invite to game"). */
export interface IncomingGameInvite {
  id: string;
  app_slug: string;
  app_title: string;
  plays_in_browser: boolean;
  from_id: string;
  from_name: string;
  from_avatar_url: string | null;
  join_code: string;
  message: string;
  created_at: string;
  expires_at: string;
}

/** Someone the player recently played a game with. */
export interface RecentPlayer {
  id: string;
  name: string;
  avatar_url: string | null;
  app_slug: string;
  app_title: string;
  last_played_at: string;
  friend: Connection["friend"];
}

/** Where joining a friend's game or accepting an invite sends the player. */
export interface JoinTarget {
  app_slug: string;
  app_title: string;
  plays_in_browser: boolean;
  play_address: string | null;
  join_code: string;
}

/** Someone in a friends list, request list or block list (crates/slop-api/src/friends.rs). */
export interface FriendPerson {
  id: string;
  name: string;
  since: string;
  /** Their profile picture; null: the letter. */
  avatar_url: string | null;
  /** Live game session this friend is currently playing, if any. */
  playing?: PlayingNow;
}

export interface Friends {
  friends: FriendPerson[];
  incoming: FriendPerson[];
  outgoing: FriendPerson[];
  /** The signed-in user's own active joinable session (shows "Invite to game" on friends). */
  my_playing?: PlayingNow;
  /** Pending incoming game invites from friends. */
  game_invites?: IncomingGameInvite[];
  /** People recently played with in the last 30 days. */
  recent_players?: RecentPlayer[];
}

/** Someone found by name to add as a friend (crates/slop-api/src/friends.rs `search`). */
export interface FoundPerson {
  id: string;
  name: string;
  /** When they joined SLAPorSLOP, to tell people with the same name apart. */
  joined: string;
  avatar_url: string | null;
  friend: Connection["friend"];
}

/** The friend and message buttons on a profile. */
export interface Connection {
  friend: "friends" | "requested" | "incoming" | "none";
  blocked: boolean;
  can_message: boolean;
}

/** A proof-of-work check after repeated unfinished checkouts (crates/slop-api/src/challenge.rs). */
export interface PowChallenge {
  id: string;
  prefix: string;
  difficulty: number;
}

/** A written review on an app (crates/slop-api/src/reviews.rs). */
export interface AppReview {
  id: string;
  /** Set when the author's profile is public. */
  author_id: string | null;
  /** Their name, or "A player" when their profile is private. */
  author: string;
  vote: "not_slop" | "slop";
  /** The vote was cast while the app was in Beta. */
  in_beta?: boolean;
  body: string;
  created_at: string;
  updated_at: string;
  edited: boolean;
  mine: boolean;
  /** The app maker's reply under it. */
  reply: string | null;
  reply_at: string | null;
  /** The review changed after the maker replied. */
  reply_outdated: boolean;
}

/** A maker's news post on their app's store page (crates/slop-api/src/news.rs). */
export interface NewsPost {
  id: string;
  /** Plain text on one line; also what the bell shows. */
  headline: string;
  /** Markdown, shown only through markdown.ts renderChat. */
  body: string;
  created_at: string;
  /** Changed more than a minute after it was posted. */
  edited: boolean;
  /** Only ever true for the app's maker: removed by a moderation decision. */
  hidden: boolean;
  /** The rule it was hidden under, with `hidden` only. */
  hidden_reason?: string;
  /** With `hidden` only: whether a decision that hides it can still be appealed. */
  can_appeal?: boolean;
}

export interface NewsPage {
  news: NewsPost[];
  /** Whether there are older ones (ask again with `before` = the last one's ID). */
  more: boolean;
  /** Only for the app's maker: whether a new post is allowed now, and if not, why. */
  posting?: { allowed: boolean; why_not: "not_in_store" | "wait" | null; next_post_at: string | null };
}

/** Award currencies: the owner donates the award to the app by hand (awards.rs). */
export type AwardCurrency = "usd" | "eur" | "gbp";
/** One App of the Month award on an app's store page. */
export interface AppAward {
  /** YYYY-MM. */
  month: string;
  position: number;
  amount_minor: number;
  currency: AwardCurrency;
  blurb: string;
}
/** One month's winners on the awards page (`GET /v1/awards`). */
export interface AwardMonth {
  month: string;
  winners: Array<
    AppSummary & {
      position: number;
      amount_minor: number;
      currency: AwardCurrency;
      blurb: string;
      /** The maker it was awarded to, while their account is open. */
      maker_id: string | null;
      maker_name: string | null;
    }
  >;
}
/** App of the Month for staff (`GET /v1/admin/awards`). */
export interface AdminAwards {
  /** YYYY-MM. */
  month: string;
  /** This month: nominating and voting are open. */
  current: boolean;
  /** The viewer may confirm winners and mark prizes paid (the owner, signed in). */
  can_confirm: boolean;
  max_votes: number;
  max_winners: number;
  my_votes: number;
  nominations: Array<{
    slug: string;
    title: string;
    eligible: boolean;
    /** The viewer makes it: no vote. */
    mine: boolean;
    nominated_by: string | null;
    note: string;
    created_at: string;
    votes: number;
    voters: string[];
    my_vote: boolean;
  }>;
  winners: Array<{
    slug: string;
    title: string;
    position: number;
    amount_minor: number;
    currency: AwardCurrency;
    blurb: string;
    confirmed_by: string | null;
    confirmed_at: string;
    prize_paid_at: string | null;
    /** It takes donations right now, so the prize can be paid. */
    accepts_donations: boolean;
    /** The currency its Donate button takes; null when it isn't public. */
    donation_currency: AwardCurrency | null;
  }>;
  /** Months with nominations or winners, newest first. */
  months: string[];
}
export interface AwardWinnerInput {
  slug: string;
  amount_minor?: number;
  currency?: AwardCurrency;
  blurb?: string;
}

export interface UserProfile {
  id: string;
  name: string;
  /** Their profile picture; null: the letter. */
  avatar_url: string | null;
  joined: string;
  public: boolean;
  is_me: boolean;
  creative_handle: string | null;
  apps: AppSummary[];
  votes: Array<
    AppSummary & {
      my_vote: "not_slop" | "slop";
      review: string | null;
      voted_at: string;
    }
  >;
  /** App of the Month awards they won, with apps in the store. */
  award_count: number;
  awards: Array<{ slug: string; title: string; month: string; amount_minor: number; currency: AwardCurrency }>;
}

/** Teams (crates/slop-api/src/teams.rs). */
export interface TeamCard {
  slug: string;
  name: string;
  kind: "player" | "official";
  about: string;
  join_policy: "open" | "invite";
  members: number;
  verified: boolean;
}

export interface TeamPage {
  slug: string;
  name: string;
  kind: "player" | "official";
  about: string;
  join_policy: "open" | "invite";
  github_org: string | null;
  verified: boolean;
  checks: Array<{ check: string; ok: boolean; detail: string }>;
  checked_at: string | null;
  dns: { domain: string | null; record: string; value: string } | null;
  role: "owner" | "admin" | "member" | null;
  invited: boolean;
  members: Array<{
    user_id: string;
    name: string;
    role: "owner" | "admin" | "member";
    joined_at: string;
    avatar_url: string | null;
  }>;
  member_count: number;
  apps: AppSummary[];
  picks: Array<AppSummary & { id: string; note: string; by: string }>;
  events: Array<{
    id: string;
    title: string;
    starts_at: string;
    app_slug: string | null;
    app_title: string | null;
    by: string;
    mine: boolean;
  }>;
  shared: AppSummary[];
  hidden: boolean;
  /** Whether you have this team's chat: invite-only player teams, outside the under-18 view. */
  chat: boolean;
}

/** A notification in the bell (crates/slop-api/src/notify.rs). */
export interface Notification {
  id: string;
  category:
    | "jobs"
    | "interested"
    | "news"
    | "moderation"
    | "donations"
    | "shared"
    | "teams"
    | "apps"
    | "chat"
    | "friends"
    | "security"
    | "agents"
    | "policies";
  title: string;
  body: string;
  link: string;
  /** Merged unread notifications ("new messages"). */
  count: number;
  created_at: string;
  read: boolean;
}

export interface OpsAuditVulnerability {
  package: string;
  version: string;
  ecosystem: string;
  id: string;
  summary: string;
}

export interface OpsAudit {
  available: boolean;
  checked_at: string | null;
  commit: string | null;
  vulnerabilities: OpsAuditVulnerability[];
  accepted: number;
}

/** A page of the bell's notifications (crates/slop-api/src/notify.rs `list`). */
export interface NotificationInbox {
  /** Unread, of every kind. */
  unread: number;
  /** Unread per kind (kinds with none are left out). */
  counts?: Partial<Record<Notification["category"], number>>;
  items: Notification[];
  /** Whether there are older ones. */
  more?: boolean;
}

export interface EmailPrefs {
  /** Whether this server sends email at all. */
  email_on: boolean;
  has_email: boolean;
  categories: Array<{
    category: Notification["category"];
    label: string;
    email: boolean;
  }>;
}

/** A screenshot or video on an app's page (crates/slop-api/src/media.rs). */
export interface GalleryItem {
  id: string;
  kind: "image" | "video";
  /** The picture, or the video's poster; null for a video without one. */
  url: string | null;
  youtube_id: string | null;
  caption: string | null;
  width: number | null;
  height: number | null;
}

/** A picture from the maker's repository, pinned to a commit. */
export interface RepoPicture {
  path: string;
  url: string;
  sha256: string;
  width: number;
  height: number;
  format: string;
}

export type MediaItem =
  | ({ kind: "image"; caption: string | null } & RepoPicture)
  | {
      kind: "video";
      youtube_id: string;
      poster: RepoPicture | null;
      caption: string | null;
    };

/** The order key the server uses for a gallery item. */
export function mediaKey(item: MediaItem): string {
  return item.kind === "image"
    ? `image:${item.path}`
    : `video:${item.youtube_id}`;
}

export interface MediaSet {
  id: string;
  commit_sha: string;
  thumbnail: RepoPicture | null;
  /** The square icon (256–1024 pixels a side), if media.json names one. */
  icon: RepoPicture | null;
  gallery: MediaItem[];
  status: "pending" | "approved" | "rejected" | "superseded";
  status_reason: string | null;
  source: "maker" | "release";
  created_at: string;
  reviewed_at: string | null;
  /** Other makers' apps whose thumbnail or icon (`kind`) looks like this set's (bits differing out of 64). */
  lookalikes?: Array<{ slug: string; title: string; distance: number; kind?: "thumbnail" | "icon" }>;
}

export interface MediaOverview {
  live: MediaSet | null;
  pending: MediaSet | null;
  rejected: MediaSet | null;
  checked_at: string | null;
  problem: string | null;
  /** The problem, when it was the icon that was wrong. */
  icon_problem: string | null;
  /** Worth adding, never blocking: e.g. no icon yet. */
  recommendations: Fix[];
  supported: boolean;
  manifest_path: string;
  order: string[];
  result?: "pending" | "unchanged" | "none" | "problem";
}

/** A reviewer's note on something waiting for a decision (crates/slop-api/src/review.rs). */
export interface ReviewNote {
  id: string;
  author: string;
  verdict: "pass" | "concern" | "unsure" | null;
  note: string;
  created_at: string;
}

export interface AdminToken {
  id: string;
  name: string;
  scope: "read" | "review" | "moderate";
  admin: string;
  created_at: string;
  expires_at: string;
  last_used_at: string | null;
  revoked_at: string | null;
}

/** Shelves for an app's page. */
export interface SimilarApps {
  like_this: AppSummary[];
  popular: AppSummary[];
  discover: AppSummary[];
}

export interface AppDetail extends AppSummary {
  description_md: string;
  repo_url: string;
  license_spdx: string;
  /** The builds every release must include, or ["browser"] alone for a game that plays in the browser. */
  platforms: AppPlatform[];
  /**
   * A browser game: the address Play opens, for a viewer who may play it (in Beta or Released;
   * in Coming soon only its maker). Null when no address is approved yet, after the newest was
   * withdrawn, and for everything else.
   */
  play_address: string | null;
  maker: { display_name: string };
  stage_entered_at: string;
  last_commit_at: string | null;
  tag_details: TagRef[];
  gallery: GalleryItem[];
  /** Creatives credited through People jobs. */
  credits: Credit[];
  is_mine: boolean;
  /** The viewer marked it Interested. */
  /** Private: only its owner and the people it's shared with see it. */
  private: boolean;
  /** The verified official team that publishes it. */
  official_team: { slug: string; name: string } | null;
  /** What it connects to online (servers SLAPorSLOP can't check); empty: it doesn't. */
  online: OnlineKind[];
  online_hosts: string[];
  /** The maker says it keeps local saves only in SLOP_SAVE_DIR and works in sandbox mode. */
  sandbox_ready: boolean;
  /** Accessibility features the maker says it has (ACCESSIBILITY keys). */
  accessibility: string[];
  /** Takes bug reports from players. */
  bug_reports: boolean;
  /** A browser demo running now: where to play it, and until when. */
  demo: { url: string; ends_at: string } | null;
  /** Its App of the Month awards, newest first (crates/slop-api/src/awards.rs). */
  awards: AppAward[];
  /** Prizes won in published game jams, newest jam first (crates/slop-api/src/jams.rs). */
  jam_prizes?: JamPrize[];
  /** ...but the check of its newest release found saves elsewhere: players aren't told it works. */
  sandbox_mismatch: boolean;
  /** Sandbox mode is suggested: it goes online (servers SLAPorSLOP can't check). */
  sandbox_suggested: boolean;
  /** Enough players reported it doesn't work in sandbox mode. */
  sandbox_trouble: boolean;
  /** The viewer reported that it doesn't work in sandbox mode. */
  sandbox_reported: boolean;
  /** The folder it reads mods from, when its maker named one (DESIGN §9). */
  mods_folder: ModsFolder | null;
  is_interested: boolean;
  /** Marked Interested and wants the maker's news under the bell. */
  interested_news: boolean;
  /** For a community branch: what it branches from. */
  branch: {
    parent_slug: string;
    parent_title: string;
    parent_maker: string;
    kind: string;
    kind_label: string;
    note: string | null;
  } | null;
  /** For an app: its community builds, ones filling platform gaps first. */
  community: Array<
    AppSummary & {
      author: string;
      branch_kind: string;
      branch_note: string | null;
      platforms: string[];
      adds: string[];
      /** A mod with code, or one that goes online (DESIGN §9). */
      mod_code: boolean;
      mod_online: boolean;
    }
  >;
  /** For a dedicated server: the game it's for. Its store address shows the game's page. */
  server_game: { slug: string; title: string } | null;
  /** For a game: its dedicated servers this viewer can see (its maker sees drafts too). */
  servers: DedicatedServer[];
}

/**
 * A dedicated server, on its game's page: a program players run on their own computer or a host
 * so others can play. Its own app, with its own releases.
 */
export interface DedicatedServer extends AppSummary {
  platforms: AppPlatform[];
  /** The release players get, with each file's size and SHA-256 for downloading it by hand. */
  release: {
    id: string;
    version: string;
    files: Array<{
      platform: string;
      file_name: string;
      size_bytes: number | null;
      sha256: string | null;
      /** How many parts it's split into (0: one file). */
      parts: number;
    }>;
  } | null;
}

export interface AppPage {
  apps: AppSummary[];
  next_offset: number | null;
}

/** A Browse page in one request (catalog.rs `browse`): a reel per category, or per tag of one. */
export interface BrowsePage {
  /** Every category in the store's order, or every tag of the category by name, even empty ones. */
  reels: Array<{
    slug: string;
    name: string;
    /** Up to 10: most played this week, then most added this month and best rated. */
    apps: AppSummary[];
  }>;
}

export interface Me {
  id: string;
  display_name: string;
  email: string | null;
  country_code: string;
  is_admin: boolean;
  share_playtime: boolean;
  /** "Recommendations based on my activity". */
  personalize: boolean;
  /** Confirmed 18+ for People. */
  adult_confirmed: boolean;
  /** Suspended by a moderation decision: can read, appeal, download data, sign out or close the account. */
  suspended: boolean;
  /** Moderation decisions about the user they haven't opened yet. */
  new_decisions: number;
  /** Unread notifications, for the bell. */
  unread_notifications: number;
  /** Votes and reviews shown on the public profile (default on; off in the UK under-18 view). */
  profile_public: boolean;
  /** Whether they have a passkey (optional: a quicker sign-in, never required). */
  has_passkey: boolean;
  /** This browser sent a Global Privacy Control signal. */
  gpc: boolean;
  /** Their profile picture from a linked sign-in, served by SLAPorSLOP; null: the letter. */
  avatar_url: string | null;
}

/** SLAPorSLOP's legal documents (crates/slop-api/src/legal.rs). */
export type LegalKind =
  "terms" | "privacy" | "content" | "publisher" | "people";

export interface LegalVersion {
  version: string;
  summary: string;
  published_at: string;
  effective_at: string;
}

export interface LegalDocument extends LegalVersion {
  kind: LegalKind;
  title: string;
  body_md: string;
  sha256: string;
  in_effect: boolean;
  /** Accepted (an agreement) rather than only read (a policy). */
  accepted: boolean;
  versions: LegalVersion[];
}

/** Where the signed-in user stands with one document (GET /v1/me/legal/{kind}). */
export interface MyLegalDocument {
  kind: LegalKind;
  /** An agreement they accept, rather than a policy they read. */
  accepts: boolean;
  /** The version in effect, if one is. */
  version: string | null;
  /** They've accepted the version in effect (always false for policies). */
  accepted: boolean;
}

export interface LegalIndexEntry {
  kind: LegalKind;
  title: string;
  /** Accepted (an agreement) rather than only read (a policy). */
  accepted: boolean;
  current: LegalVersion | null;
  upcoming: LegalVersion | null;
}

/** A document the signed-in user should hear about. */
export interface LegalNotice {
  kind: LegalKind;
  title: string;
  version: string;
  summary: string;
  effective_at: string;
  in_effect: boolean;
  /** The document's first version: new, not changed. */
  first: boolean;
  action: "accept" | "read";
}

/** Reports and moderation (crates/slop-api/src/moderation.rs). */
export type ReportKind =
  | "app"
  | "review"
  | "profile"
  | "message"
  | "app_review"
  | "team"
  | "chat_message"
  | "bounty"
  | "news"
  | "work_request";

export interface ReportReason {
  code: string;
  label: string;
  /** Reviewed within 24 hours. */
  urgent: boolean;
}

export interface CopyrightNotice {
  work: string;
  owner: string;
  address: string;
  phone: string;
  good_faith: boolean;
  accurate_under_penalty: boolean;
  signature: string;
}

export interface ReportBody {
  kind: ReportKind;
  subject: string;
  reason: string;
  details: string;
  good_faith: boolean;
  name?: string;
  email?: string;
  copyright?: CopyrightNotice;
}

export interface MyReport {
  reference: string;
  subject_kind: ReportKind;
  subject_label: string;
  reason: string;
  reason_label: string;
  status: "open" | "actioned" | "dismissed";
  outcome: string | null;
  created_at: string;
  decided_at: string | null;
}

export interface ModerationDecision {
  id: string;
  reference: string;
  subject_kind: ReportKind | "account";
  subject_label: string;
  action:
    | "delist_app"
    | "hide_review"
    | "remove_reply"
    | "hide_profile"
    | "hide_team"
    | "hide_bounty"
    | "hide_news"
    | "hide_work_request"
    | "suspend_account"
    | "warn";
  action_label: string;
  rule: string;
  rule_title: string;
  law: string | null;
  facts: string;
  automated: boolean;
  created_at: string;
  appeal: string | null;
  appealed_at: string | null;
  appeal_status: "pending" | "upheld" | "reversed" | null;
  appeal_reason: string | null;
  appeal_decided_at: string | null;
  reversed_at: string | null;
  can_appeal: boolean;
  appeal_until: string;
  new?: boolean;
}

export interface CounterNotice {
  name: string;
  address: string;
  phone: string;
  mistake_under_penalty: boolean;
  consent_to_jurisdiction: boolean;
  signature: string;
}

export interface ModeratedAccount {
  id: string;
  name: string;
  closed: boolean;
  suspended: boolean;
  decisions: number;
  copyright_strikes: number;
}

export interface QueuedReport {
  id: string;
  reference: string;
  subject_kind: ReportKind;
  subject_label: string;
  link: string | null;
  quoted: string | null;
  account: ModeratedAccount | null;
  reason: string;
  reason_label: string;
  details: string;
  reporter: string;
  copyright: CopyrightNotice | null;
  priority: 0 | 1 | 2;
  due_at: string;
  overdue: boolean;
  created_at: string;
  same_subject: number;
  actions: ModerationDecision["action"][];
  suggested_rule: string | null;
  preserve: boolean;
}

export type QueuedAppeal = ModerationDecision & {
  decided_by: string;
  counter_notice: CounterNotice | null;
  account: ModeratedAccount;
  link: string | null;
  /** What was hidden, read from the hidden row (a news post's headline and text); null otherwise. */
  quoted: string | null;
};

/** % Slaps at one point (crates/slop-api/src/votes.rs). */
export interface Tally {
  not_slop: number;
  slop: number;
  not_slop_weight: number;
  slop_weight: number;
  percent: number | null;
  percent_weighted: number | null;
  label: string | null;
}

export interface Ratings extends Tally {
  monthly: Array<Tally & { month: string }>;
  daily: Array<{
    day: string;
    not_slop: number;
    slop: number;
    changed: number;
    withdrawn: number;
  }>;
  /** Days with unusual voting the abuse checks found (YYYY-MM-DD), shaded on the chart. */
  unusual_days?: string[];
  /** Voting is open: the app is in Beta or released (Coming soon has nothing to play). */
  open: boolean;
  stage?: AppStage;
  /** Of the current votes, how many were cast while the app was in Beta. */
  in_beta?: number;
  min_votes: number;
  mine?: {
    vote: "not_slop" | "slop" | null;
    can_vote: boolean;
    reason: string | null;
    /** They made it: no vote buttons for them anywhere. */
    maker?: boolean;
    /** They launched it through SLAPorSLOP, which voting needs. */
    played?: boolean;
    weight: number;
    /** Their written review; hidden when a moderation decision hid it. */
    review?: { body: string; hidden: boolean };
  };
  /** Votes since the first release with work hired through People (null: none hired). */
  since_new_work:
    | (Partial<Tally> & {
        since: string | null;
        version: string | null;
        credits: string[];
      })
    | null;
}

// ---- People (crates/slop-api/src/people) ------------------------------------------------------

export interface Skill {
  slug: string;
  name: string;
}

export type AiUse = "none" | "assisted" | "heavy";
export type Accent =
  "slime" | "ocean" | "grape" | "rose" | "ember" | "sun" | "forest" | "slate";
export type Section =
  "portfolio" | "services" | "reviews" | "worked_on" | "about";
export type Currency = "usd" | "eur" | "gbp";

export interface Service {
  id: string;
  name: string;
  description: string;
  price_minor: number;
  currency: Currency;
  days: number;
  skill: string;
}

export interface CreativeRating {
  not_slop: number;
  slop: number;
  percent: number | null;
  label: string | null;
  min_reviews: number;
}

/** The People front page's shelves (crates/slop-api/src/people/discover.rs), a new mix every day. */
export interface PeopleDiscover {
  /** Can be hired now, shuffled for the day. */
  taking_work: CreativeCard[];
  /** Went live in the last 60 days, newest first. */
  new: CreativeCard[];
  /** Studios, shuffled for the day. */
  studios: CreativeCard[];
  /** A shelf per skill someone offers, the day's shuffle of who offers it, today's spotlight skill first. */
  by_skill: Array<{ skill: Skill; people: CreativeCard[] }>;
  /** For the signed-in viewer, with personal recommendations on: from the skills they hired for, or what they publish. */
  suggested: { why: string; skills: Skill[]; people: CreativeCard[] } | null;
}

export interface CreativeCard {
  handle: string;
  name: string;
  kind: "individual" | "studio";
  team_size: number | null;
  headline: string;
  location: string;
  skills: Skill[];
  ai_use: AiUse;
  taking_work: boolean;
  /** Taking work and able to be paid. */
  can_hire: boolean;
  accent: Accent;
  avatar_url: string | null;
  preview: string[];
  from_price: { minor: number; currency: Currency } | null;
  rating: CreativeRating;
  clients: number;
}

export interface Work {
  key: string;
  kind: "image" | "video" | "audio";
  url: string | null;
  width: number | null;
  height: number | null;
  youtube_id: string | null;
  audio_url: string | null;
  audio_format: string | null;
  title: string | null;
  caption: string | null;
  skill: Skill | null;
}

export interface CreativeReview {
  job_id: string;
  client_name: string;
  project: string | null;
  project_slug: string | null;
  work: string;
  skill: Skill;
  vote: "not_slop" | "slop";
  body: string;
  reply: string | null;
  /** A mediator's factual note after a review dispute. */
  mediator_note: string | null;
  /** The creative's dispute about it. */
  dispute: "pending" | "removed" | "noted" | "kept" | null;
  created_at: string;
  replied_at: string | null;
}

export interface CreativePage extends CreativeCard {
  about_md: string;
  ai_note: string;
  trader: boolean;
  turnaround: string;
  sections: Section[];
  links: Array<{ label: string; url: string; domain: string }>;
  banner_url: string | null;
  /** The creative's own page design, from the approved portfolio; null shows the standard layout. */
  design: PageDesign | null;
  works: Work[];
  services: Array<Service & { skill_name: string }>;
  reviews: CreativeReview[];
  worked_on: Array<AppSummary & { role: string }>;
  is_me: boolean;
  /** Always live for others; the creative's own `mine.state` for themselves. */
  status: PageState;
  /** Only for the creative themselves: where their page is. */
  mine: PageStatus | null;
  /**
   * Only for the creative themselves: their portfolio that's newer than the approved one (waiting
   * for review, or turned down), which their page previews. The other fields are the live page.
   */
  preview_set: PreviewSet | null;
  hidden_reason: string | null;
  /** The account was closed: the page is kept, frozen, and takes no new work. */
  closed: boolean;
}

/** What a portfolio that isn't approved yet changes on a creative's page (people/mod.rs `PreviewSet`). */
export interface PreviewSet {
  /** pending: waiting for review; rejected: turned down (`status_reason`). */
  status: "pending" | "rejected";
  status_reason: string | null;
  created_at: string;
  reviewed_at: string | null;
  avatar_url: string | null;
  banner_url: string | null;
  design: PageDesign | null;
  works: Work[];
}

export interface ProfileInput {
  handle: string;
  name: string;
  kind: "individual" | "studio";
  team_size: number | null;
  headline: string;
  about_md: string;
  location: string;
  skills: string[];
  ai_use: AiUse;
  ai_note: string;
  trader: boolean;
  taking_work: boolean;
  turnaround: string;
  services: Service[];
  accent: Accent;
  sections: Section[];
  links: Array<{ label: string; url: string }>;
  confirm_adult?: boolean;
}

export interface MyProfile extends Omit<ProfileInput, "confirm_adult"> {
  portfolio_repo: string | null;
  stripe_status: "none" | "pending" | "active" | "restricted";
  live: boolean;
  hidden_reason: string | null;
  /** stripe, simulated (sandbox/development) or off. */
  payments: "stripe" | "simulated" | "off";
  status: PageStatus;
}

/** An open request on People (people/work_requests.rs `WorkRequest`). */
export interface WorkRequest {
  id: string;
  title: string;
  description_md: string;
  skill: Skill;
  /** YYYY-MM-DD */
  wanted_by: string | null;
  project: { slug: string; title: string };
  /** The maker's display name. */
  maker: string;
  created_at: string;
  expires_at: string;
  /** The viewer posted it. */
  mine: boolean;
  /** Set when the viewer put their name forward. */
  put_forward: { service_id: string | null; at: string } | null;
  /** Only for its maker, and only from `one`, `mine`, `post` and `close`. */
  owner: WorkRequestOwner | null;
}

export interface WorkRequestOwner {
  status: "open" | "closed" | "expired" | "hidden";
  /** Showing on the board (its project in the store); an open request may not be. */
  on_board: boolean;
  ended_at: string | null;
  hidden_reason: string | null;
  /** In the order received: at most 100 at a time. */
  responses: WorkRequestName[];
  /** How many names there are in all. */
  responses_total: number;
}

/** Someone who put their name forward: their usual card, and the package they named while it's still theirs. */
export interface WorkRequestName {
  person: CreativeCard;
  service: { id: string; name: string } | null;
  at: string;
}

export interface MyWorkRequests {
  posted: Array<WorkRequest & { owner: WorkRequestOwner }>;
  put_forward: WorkRequest[];
  /** The apps a new request can be for (in the store, not a dedicated server). */
  projects: Array<{ slug: string; title: string }>;
  /** They have an app at all, in the store or not. */
  has_apps: boolean;
  max_open: number;
}

export interface NewWorkRequest {
  app_slug: string;
  skill: string;
  title: string;
  description_md: string;
  wanted_by: string | null;
  confirm_adult: boolean;
}

/**
 * Where a creative's People page is (people/mod.rs `PageStatus`). Only portfolios are reviewed:
 * draft (no portfolio sent yet), waiting (the first one waits for review), turned_down (the newest
 * was turned down, none approved yet), live (an approved portfolio; everyone sees the page), or
 * hidden (a moderation decision, or the account is suspended).
 */
export type PageState = "draft" | "waiting" | "turned_down" | "live" | "hidden";

export interface PageStatus {
  state: PageState;
  /** turned_down: the reviewer's reason; live: why a newer portfolio was turned down; hidden: the decision's reason. */
  reason: string | null;
  /** live: a newer portfolio waits for review. */
  update_waiting: boolean;
  waiting_since: string | null;
  /** What went wrong the last time SLAPorSLOP read the portfolio. */
  problem: string | null;
  suspended: boolean;
}

export type PortfolioWork =
  | {
      kind: "image";
      path: string;
      url: string;
      width: number;
      height: number;
      title: string | null;
      caption: string | null;
    }
  | {
      kind: "video";
      youtube_id: string;
      poster: RepoPicture | null;
      title: string | null;
      caption: string | null;
    }
  | {
      kind: "audio";
      audio: { path: string; url: string; format: string };
      poster: RepoPicture | null;
      title: string | null;
      caption: string | null;
    };

export function workKey(w: PortfolioWork): string {
  return w.kind === "image"
    ? `image:${w.path}`
    : w.kind === "video"
      ? `video:${w.youtube_id}`
      : `audio:${w.audio.path}`;
}

/**
 * One node of a creative's page design (people/design.rs): text, or an element SLAPorSLOP allows, or one
 * of SLAPorSLOP's own parts (`slop-works`, `slop-work`, `slop-video`, `slop-track`). A creative's
 * services are never inside a design: their page shows them below it.
 */
export type DesignNode = string | { tag: string; attrs?: Record<string, string>; children?: DesignNode[] };

/** A creative's own page design, as their People page draws it (components/PeopleDesign.tsx). */
export interface PageDesign {
  tree: DesignNode[];
  /** The checked style sheet, for the design's shadow root only. */
  css: string;
}

/** A checked design, with its portfolio set: what the creative and reviewers see. */
export interface PortfolioDesign extends PageDesign {
  /** The same page as HTML, for reading. */
  html: string;
  pictures: RepoPicture[];
  tracks: Array<{ path: string; url: string; format: string }>;
  /** What SLAPorSLOP removed and why, and what the CSS hides. */
  warnings: string[];
}

export interface PortfolioSet {
  id: string;
  repo_url: string;
  commit_sha: string;
  avatar: RepoPicture | null;
  banner: RepoPicture | null;
  works: PortfolioWork[];
  /** The page design read with these works (`.slop/page/`), if any. */
  design: PortfolioDesign | null;
  status: "pending" | "approved" | "rejected" | "superseded";
  status_reason: string | null;
  created_at: string;
  reviewed_at: string | null;
}

export interface PortfolioOverview {
  repo_url: string | null;
  live: PortfolioSet | null;
  pending: PortfolioSet | null;
  rejected: PortfolioSet | null;
  checked_at: string | null;
  problem: string | null;
  order: string[];
  manifest_path: string;
  result?: "pending" | "unchanged" | "none" | "problem";
}

export interface Credit {
  handle: string;
  name: string;
  role: string;
  skill: Skill;
  work: string;
}

export interface Offer {
  title: string;
  scope_md: string;
  price_minor: number;
  currency: Currency;
  payment: "upfront" | "split" | "on_delivery";
  due_date: string;
  /** The client signs off on the direction before the rest is made. */
  sign_off: boolean;
  rights: "transfer" | "licence";
  open_source: boolean;
  credit: boolean;
  ai_use: AiUse;
  refund_policy: string;
}

export type JobStatus =
  | "requested"
  | "offered"
  | "awaiting_payment"
  | "in_progress"
  | "awaiting_sign_off"
  | "delivered"
  | "final_files"
  | "completed"
  | "declined"
  | "cancelled"
  | "withdrawn";

export type JobAction =
  | "offer"
  | "decline"
  | "accept"
  | "pay"
  | "cancel"
  | "send_for_sign_off"
  | "sign_off"
  | "deliver"
  | "accept_delivery"
  | "final_files"
  | "review"
  | "withdraw"
  | "request_change"
  | "propose_change"
  | "offer_change"
  | "decline_change"
  | "withdraw_change"
  | "accept_change"
  | "request_conversation"
  | "open_conversation"
  | "close_conversation"
  | "message"
  | "open_problem";

export interface JobChange {
  id: string;
  number: number;
  status: "requested" | "offered" | "accepted" | "declined" | "withdrawn";
  requested_note: string | null;
  title: string | null;
  scope_md: string | null;
  extra_price_minor: number | null;
  new_due_date: string | null;
  decline_note: string | null;
  text: string | null;
  sha256: string | null;
  created_at: string;
  decided_at: string | null;
}

export interface JobProblem {
  id: string;
  opened_by_me: boolean;
  statement: string;
  reply: string | null;
  status: "open" | "resolved" | "unresolved" | "withdrawn";
  mediator_suggestion: string | null;
  closing_note: string | null;
  created_at: string;
  proposals: Array<{
    id: string;
    mine: boolean;
    kind: "refund" | "cancel" | "redo" | "other";
    amount_minor: number | null;
    note: string;
    status: string;
  }>;
}

/** A side's own copy of a job conversation, as downloaded. */
export interface ConversationCopy {
  job_id: string;
  messages: Array<{
    id: string;
    author_id: string;
    author: string;
    created_at: string;
    body: string;
    sha256: string;
  }>;
}

export interface Job {
  id: string;
  status: JobStatus;
  status_text: string;
  role: "client" | "creative";
  creative: { name: string; handle: string; trader: boolean; ai_use: AiUse };
  client_name: string;
  project: { title: string; slug: string; stage: AppStage };
  skill: Skill;
  request_md: string;
  wanted_by: string | null;
  client_is_business: boolean;
  inquiry: boolean;
  offer: Offer | null;
  offer_count: number;
  summary: string[];
  agreement: {
    text: string;
    sha256: string | null;
    template: string;
    accepted_at: string | null;
  } | null;
  changes: JobChange[];
  due_date: string | null;
  payments: Array<{
    part: "full" | "deposit" | "final" | "change";
    change_number: number | null;
    due_on: "accept" | "delivery";
    amount_minor: number;
    currency: Currency;
    status: "waiting" | "due" | "paid";
    paid_at: string | null;
    simulated: boolean;
  }>;
  paid_minor: number;
  refunded_minor: number;
  creative_receives_minor: number | null;
  withdrawal: { until: string; open: boolean; started_early: boolean } | null;
  withdrawal_days: number | null;
  signed_off_at: string | null;
  final_files_at: string | null;
  auto_complete_at: string | null;
  completed_at: string | null;
  completed_automatically: boolean;
  credited: boolean;
  conversation: {
    open: boolean;
    requested_at: string | null;
    request_note: string | null;
    text_deleted_after: string | null;
    acknowledged: boolean;
    notice: string;
    messages: Array<{
      id: string;
      author: string;
      mine: boolean;
      body: string | null;
      sha256: string;
      created_at: string;
    }>;
  };
  problem: JobProblem | null;
  /** For the creative: how this client has paid before. */
  client_record: {
    completed_jobs: number;
    paid_in_full: number;
    owing: number;
  } | null;
  events: Array<{
    kind: string;
    actor: string | null;
    note: string | null;
    links: string[];
    created_at: string;
  }>;
  actions: JobAction[];
  payment_mode: "stripe" | "simulated" | "off";
  review: {
    vote: "not_slop" | "slop";
    body: string;
    reply: string | null;
    hidden: boolean;
    mediator_note: string | null;
    dispute: {
      reason: string;
      statement: string;
      client_statement: string | null;
      status: string;
      decision_reason: string | null;
    } | null;
  } | null;
  /** What the client acknowledges before requesting and accepting. */
  exact_wording: string;
  created_at: string;
}

export interface JobCard {
  id: string;
  status: JobStatus;
  status_text: string;
  needs_you: boolean;
  other_name: string;
  creative_handle: string;
  project_title: string;
  project_slug: string;
  skill: Skill;
  title: string;
  price: string | null;
  inquiry: boolean;
  conversation_requested: boolean;
  updated_at: string;
}

export interface PeopleQuery {
  skill?: string;
  taking_work?: boolean;
  /** Creatives who use AI exactly this much. */
  ai?: AiUse;
  studios?: boolean;
  q?: string;
  sort?: "shuffle" | "rating" | "clients";
}

export interface ForYouCard extends AppSummary {
  pick: "match" | "discover" | "popular";
  reason: string;
}

export interface ForYou {
  personalized: boolean;
  based_on: string[];
  items: ForYouCard[];
}

/** One reel on Discover (discover.rs): a sideways row of apps, with what it's based on. */
export interface DiscoverReel {
  /** `for_you`, `genre:<play|like|library|donated>:<tag>`, `upcoming_for_you`, `all_time`, `rising`, `week`, `month`. */
  key: string;
  title: string;
  /** What it's based on, in plain words. */
  why: string;
  apps: Array<AppSummary & { reason?: string }>;
  /** A store page with more like it. */
  see_all?: string;
}

export interface DiscoverPage {
  /** Personal recommendations are on for this viewer. */
  personalized: boolean;
  /** Why there are no personal reels. */
  off?: "signed_out" | "switched_off";
  reels: DiscoverReel[];
}

export interface SimUser {
  id: string;
  display_name: string;
  personas: string;
  country_code: string;
  library: number;
  votes: number;
}

export interface AdminAppRef {
  slug: string;
  title: string;
  stage: AppStage;
  status: AppStatus;
  repo_url: string;
  maker: string;
  /** What it runs on; ["browser"] for a game that plays in the browser, whose releases are play addresses. */
  platforms: AppPlatform[];
}

/** A maker's request to change what players download (crates/slop-api/src/manage.rs). */
export interface AppChange {
  id: string;
  kind: "release" | "repo";
  /** kind = release: the release to hold players at; null means "follow the newest". */
  release_id: string | null;
  release_version: string | null;
  repo_url: string | null;
  note: string | null;
  status: "pending" | "approved" | "rejected" | "cancelled";
  status_reason: string | null;
  created_at: string;
  reviewed_at: string | null;
  automatic: boolean;
}

/** A release not published yet: being checked (fetching), on hold (awaiting_review), or ready for its maker to publish. */
export interface WaitingRelease {
  id: string;
  version: string;
  status: "fetching" | "awaiting_review" | "ready";
  source: "maker" | "slop_build" | "github_release";
  created_at: string;
}

/** A published release: players can be given it. */
export interface ApprovedRelease {
  id: string;
  version: string;
  /** When its checks passed. */
  reviewed_at: string | null;
  /** When its maker published it. */
  published_at?: string | null;
  /** It passed SLAPorSLOP's automatic checks (rather than staff clearing a hold). */
  automatic: boolean;
  /** A browser game's release: the address it plays at. */
  play_address?: string | null;
}

export interface ManageOverview {
  /** The release players get now. */
  serving: ApprovedRelease | null;
  /** Whether the app is held at `serving` instead of following the newest. */
  held: boolean;
  approved: ApprovedRelease[];
  /** Releases not published yet (being checked, on hold, or ready to publish), newest first: the maker can withdraw one they didn't send. */
  waiting: WaitingRelease[];
  repo_url: string;
  /** Players have the app, so moving it to another repository is checked by SLAPorSLOP staff. */
  repo_locked: boolean;
  changes: AppChange[];
  /** SLAPorSLOP can't read the repository: no new releases until it can (SECURITY §12.2). */
  frozen: Frozen | null;
  /** A private app waiting for a reviewer to make it public. */
  public_requested: boolean;
  /** Community builds of Pulse games: null if not needed, else whether the handshake arrived. */
  pulse_required: boolean | null;
  /** A release has been published, so the maker can move the app on to Beta or Released. */
  can_advance: boolean;
  /** Absent unless results on GitHub can be offered for this app. */
  commit_status?: CommitStatus;
}

/** SLAPorSLOP's result on the app's GitHub commits (Manage's "Results on GitHub"). */
export interface CommitStatus {
  on: boolean;
  since: string | null;
  /** SLAPorSLOP's GitHub App covers the repository. */
  installed: boolean;
  /** Whether GitHub lets the App write commit statuses there; null: not known yet. */
  permission: boolean | null;
  /** Where to install the App or review its request on GitHub. */
  github_url: string;
  in_store: boolean;
  /** GitHub's last refusal: its HTTP status (0: no answer). */
  problem: { code: number; at: string } | null;
  last: {
    commit_sha: string;
    version: string | null;
    state: "pending" | "success" | "failure" | "error";
    description: string;
    posted_at: string;
  } | null;
}

export type ChangeRequest =
  | { kind: "release"; release_id: string | null; note?: string }
  | { kind: "repo"; repo_url: string; note?: string };

export type StaffRole =
  "owner" | "moderator" | "reviewer" | "support" | "finance" | "security";
export interface StaffActions {
  approvals_required: number;
  actions: Array<{
    id: string;
    kind: string;
    summary: string;
    requested_actor: string;
    approvals_needed: number;
    status: "pending" | "done" | "failed" | "cancelled" | "expired";
    result: string | null;
    requested_at: string;
    approvals: string[];
  }>;
}
export interface StaffList {
  staff: Array<{
    id: string;
    display_name: string;
    roles: StaffRole[];
    suspended: boolean;
    /** AI agents writing to the admins see their name, not only their roles. */
    listed_by_name: boolean;
  }>;
  roles: StaffRole[];
  my_roles: StaffRole[];
  me: string;
  approvals_required: number;
}

/** Kinds of messages AI agents write to the admins (crates/slop-api/src/admin_messages.rs). */
export type AiMessageCategory = "suggestion" | "report" | "other";
/** A thread from an AI agent, as the admin list shows it. */
export interface AiThreadSummary {
  id: string;
  category: AiMessageCategory;
  /** Written by the sender's agent: show as plain text only. */
  untrusted_subject: string;
  status: "open" | "closed";
  /** The kind of token it came with. */
  via: "maker_agent" | "admin_agent";
  /** The staff member it's for; null: every admin. */
  to: { id: string; display_name: string } | null;
  sender: {
    id: string;
    display_name: string;
    apps: number;
    joined_at: string;
    account_age_days: number;
    blocked: boolean;
  };
  message_count: number;
  /** Something new since you last read it. */
  unread: boolean;
  created_at: string;
  last_message_at: string;
  closed_at: string | null;
}
export interface AiThread extends AiThreadSummary {
  note: string;
  messages: Array<{
    id: string;
    from_staff: boolean;
    author_id: string;
    author: string;
    /** Written with an AI agent's token. */
    by_agent: boolean;
    /** The sender's words (plain text only); staff replies are `text`. */
    untrusted_text?: string;
    text?: string;
    /** The token it was sent with, in words; null for staff signed in. */
    sent_with: string | null;
    provenance: { kind: "maker" | "admin"; id: string; name: string; scope: string; created_at: string } | null;
    created_at: string;
  }>;
}

export interface AdminFeatured {
  slug: string;
  title: string;
  blurb: string;
  /** In the store for everyone; a slide that isn't simply doesn't show. */
  listed: boolean;
}

/** The beta's invite code for going public, as staff see it (invites.rs). */
export interface AdminPublishInvite {
  required: boolean;
  code: string;
  /** The SLAPorSLOP Discord's invite link, where makers ask for the code; "" when not set. */
  discord_url: string;
  updated_at: string;
  /** Accounts that can go public: entered a code, or published before it existed. */
  invited: number;
  /** Of those, the ones that entered it since these settings were last saved. */
  invited_since_update: number;
}

/** Whether going public needs the beta's invite code, and whether this account has it. */
export interface PublishInvite {
  required: boolean;
  /** Entered it before (any earlier code counts), or SLAPorSLOP staff. */
  invited: boolean;
  /** The SLAPorSLOP Discord, where makers ask for the code; "" when staff haven't set it. */
  discord_url: string;
}

/**
 * One new app in the store per maker every `days` days (new_app_limit.rs), as the maker sees it:
 * what their next one waits for, and their request to go sooner.
 */
export interface NewAppLimit {
  /** Days between one new app and the next. 0: no limit. */
  days: number;
  /** The limit doesn't apply to this account: staff lifted it, or it's staff's own. */
  lifted: boolean;
  /**
   * Putting it in the store takes their turn: a new app, or the one asked about when it hasn't gone
   * in before and isn't a dedicated server.
   */
  counts: boolean;
  /** What their next new app (or the one asked about) waits for. Null: it can go in now. */
  wait: {
    /** The app the wait counts from: their newest new app. */
    slug: string;
    title: string;
    since: string;
    until: string;
  } | null;
  /** While waiting: their latest request to go sooner, open or turned down. */
  request: {
    id: string;
    reason: string;
    created_at: string;
    status: "open" | "declined";
    /** Staff's answer. */
    note: string | null;
    decided_at: string | null;
  } | null;
  /** While waiting: when they may ask (again). Null: now, or a request is open. */
  can_ask_at: string | null;
}

/** A maker asking staff to put a new app in the store ahead of the wait (new_app_limit.rs). */
export interface NewAppRequest {
  id: string;
  user_id: string;
  maker: string;
  reason: string;
  created_at: string;
  /** Their apps in the store now. */
  apps_in_store: number;
  /** Earlier requests staff allowed, and turned down. */
  allowed_before: number;
  declined_before: number;
  /** The app their wait counts from. Null: they could put one in now anyway. */
  last_app: { slug: string; title: string; at: string } | null;
  /** When their wait ends. */
  until: string | null;
}

/** The wait between a maker's new apps, as staff see it (new_app_limit.rs). */
export interface AdminNewAppLimit {
  days: number;
  updated_at: string;
  /** Makers waiting for an answer, oldest first. */
  requests: NewAppRequest[];
  /** Accounts the limit is lifted for, newest first. */
  lifted: Array<{ user_id: string; name: string; since: string }>;
}

/** Staff's answer: one more new app now, no limit for the account, or no. */
export type NewAppAllow = "once" | "always" | "no";

/**
 * The review queue's categories, counted (crates/slop-api/src/admin_web.rs `waiting`), the same
 * numbers as admin/queue.ts `boxCounts`. `legal` is null for staff who don't see legal requests.
 */
export interface AdminWaiting {
  releases: number;
  changes: number;
  pictures: number;
  listing: number;
  rescans: number;
  people: number;
  problems: number;
  disputes: number;
  reports: number;
  appeals: number;
  abuse: number;
  legal: number | null;
  approvals: number;
  ai: number;
  donations: number;
  newapps: number;
  total: number;
}

export interface AdminQueue {
  /** Patterns the abuse checks found (abuse.rs). */
  abuse: Array<{
    id: string;
    kind:
      | "vote_burst"
      | "review_bomb"
      | "vote_swing"
      | "lookalike_name"
      | "rate_limited"
      | "malicious_dependency"
      | "bad_link";
    subject_kind: "app" | "account";
    subject_id: string;
    subject_label: string;
    slug: string | null;
    detail: Record<string, unknown>;
    detected_at: string;
  }>;
  /** Live releases a re-scan flagged (rescan.rs): withdraw them or keep them. */
  rescans: Array<{
    release_id: string;
    version: string;
    platform: string;
    file_name: string;
    rescan_result: string | null;
    rescan_report: (Partial<ScanReport> & { detail?: string }) | null;
    rescan_flagged_at: string;
    slug: string;
    title: string;
  }>;
  releases: Array<
    Release & {
      app: AdminAppRef;
      /** A browser game's: the address Play opens now, to compare with (a new site?); null for downloads. */
      current_play_address?: string | null;
      /**
       * A browser game's: the address Play opened until SLAPorSLOP withdrew it, when that's why Play
       * opens none now. Null with `current_play_address` null too: it never had an approved address.
       */
      withdrawn_play_address?: string | null;
      /** A newer address release that's already published: this older one can't be published, so Play keeps opening the newer. */
      newer_approved?: { version: string; play_address: string; note: string } | null;
      /** What holds it, the conversation with its maker, and for a lowered rating what it lowers. */
      hold: StaffHold;
      notes: ReviewNote[];
    }
  >;
  changes: Array<
    AppChange & {
      app: AdminAppRef;
      players_get: string | null;
      notes: ReviewNote[];
    }
  >;
  media: Array<
    MediaSet & { app: AdminAppRef; live: MediaSet | null; notes: ReviewNote[] }
  >;
  portfolios: Array<{
    handle: string;
    name: string;
    ai_use: AiUse;
    set: PortfolioSet;
    live: PortfolioSet | null;
    notes: ReviewNote[];
    /** The creative's services, which their page shows below a design. */
    services: Array<Service & { skill_name: string }>;
  }>;
  problems: Array<{
    id: string;
    job_id: string;
    creative: string;
    client: string;
    title: string;
    statement: string;
    opened_by_creative: boolean;
    reply: string | null;
    mediator_suggestion: string | null;
    proposals: Array<{
      kind: string;
      amount_minor: number | null;
      note: string;
      status: string;
    }>;
    created_at: string;
    notes: ReviewNote[];
  }>;
  review_disputes: Array<{
    job_id: string;
    creative: string;
    creative_handle: string;
    client: string;
    vote: "not_slop" | "slop";
    review: string;
    reason: string;
    reason_text: string;
    statement: string;
    client_statement: string | null;
    created_at: string;
    notes: ReviewNote[];
  }>;
  /** Open reports: urgent first, then by when they're due. */
  reports: QueuedReport[];
  /** Appeals against moderation decisions. */
  appeals: QueuedAppeal[];
  /** Content Policy rules a decision can cite: [code, title]. */
  rules: Array<[string, string]>;
  ready_to_list: Array<
    AdminAppRef & {
      approved_releases: number;
      /** A browser game's: where Play will go once it's listed. */
      play_address?: string | null;
      pictures_pending: boolean;
      going_public: boolean;
      /** Taken out of the store, then reinstated on appeal while it couldn't be listed. */
      after_appeal: boolean;
      /** When it last changed: how long it has waited to be listed. */
      waiting_since: string;
      notes: ReviewNote[];
    }
  >;
  checks: {
    scanning: boolean;
    maker_signatures_required: boolean;
    signing_key: boolean;
    github_app: boolean;
    github_token: boolean;
  };
}

/** What can need staff about an app, most urgent first (crates/slop-api/src/admin_web.rs, FLAGS). */
export type AdminAppFlag =
  | "rescan_flagged"
  | "download_lost"
  | "frozen"
  | "reports"
  | "release_failed"
  | "release_waiting"
  | "past_deadline"
  | "deadline_soon"
  | "donations_paused"
  | "no_commits"
  | "no_players"
  | "low_rating";

export interface AdminApp extends AdminAppRef {
  /** Approved releases, newest first, for withdrawing one; a browser game's carry their play address. */
  releases: Array<{ id: string; version: string; reviewed_at: string | null; play_address?: string | null }>;
  /** Releases not published yet: being checked, on hold, or waiting for their maker to publish. */
  pending_releases: number;
  /** What needs staff, most urgent first; empty for a healthy app. */
  flags: AdminAppFlag[];
  visibility: string;
  icon_url: string | null;
  thumbnail_url: string | null;
  frozen_at: string | null;
  frozen_reason: string | null;
  /** When its Coming soon or Beta time runs out (null once released). */
  stage_deadline: string | null;
  last_commit_at: string | null;
  updated_at: string;
  /** The newest release submitted, whatever became of it. */
  newest_release: { version: string; status: string; status_reason: string | null } | null;
  /** The version players get; a browser game's is the one whose address Play opens (none after it was withdrawn). */
  serving_version: string | null;
  /** A browser game's: the address Play opens now, if any. */
  play_address?: string | null;
  /** Live release files a re-scan flagged, and ones whose download changed or went away. */
  rescan_flags: number;
  downloads_lost: number;
  open_reports: number;
  donations_paused: boolean;
  /** Accounts that have launched it, and when one last played. */
  players: number;
  last_played_at: string | null;
  vote_count: number;
  /** Weighted % Slaps; null below the store's minimum number of votes. */
  not_slop_percent: number | null;
}

export interface AdminAppsQuery {
  status?: AppStatus;
  /** Part of the title, address or maker's name. */
  q?: string;
  /** Only apps with a flag. */
  attention?: boolean;
  sort?: "updated" | "urgent" | "title";
  /** Up to 200 (the default). */
  limit?: number;
  offset?: number;
}

export interface ListingEdit {
  title?: string;
  summary?: string;
  description_md?: string;
  min_age?: number;
  content_labels?: string[];
  reason: string;
}

export interface AdminAppRecord {
  app: {
    id: string;
    slug: string;
    title: string;
    summary: string;
    description_md: string;
    status: AppStatus;
    stage: AppStage;
    visibility: string;
    repo_url: string;
    license_spdx: string;
    min_age: number;
    content_labels: string[];
    platforms: string[];
    maker_id: string;
    maker: string;
    parent: string | null;
    frozen_at: string | null;
    frozen_reason: string | null;
    /** Set when staff froze it by hand. */
    frozen_by: string | null;
    donations_on: boolean;
    donation_account: string | null;
    created_at: string;
    updated_at: string;
  };
  /** A browser game's releases carry their play address and its checks. */
  releases: Array<{
    id: string;
    version: string;
    status: string;
    created_at: string;
    reviewed_at: string | null;
    /** When its maker published it; null before (and for one never published). */
    published_at: string | null;
    play_address?: string | null;
    address_checks?: AddressChecks | null;
  }>;
  donations: Array<{ currency: string; donations: number; donated_minor: number; slop_fee_minor: number; refunded_minor: number }>;
  active_server_donations: number;
  reports: Array<{ id: string; reference: string; reason: string; details: string; status: string; created_at: string }>;
  decisions: Array<{
    id: string;
    reference: string;
    action: string;
    rule: string;
    facts: string;
    decided_by: string;
    appeal_status: string | null;
    created_at: string;
    reversed_at: string | null;
  }>;
  audit: Array<{ id: number; at: string; actor: string; action: string; detail: Record<string, unknown> }>;
}

export interface AdminMoney {
  months: Array<{ month: string; kind: string; currency: string; payments: number; amount_minor: number; slop_fee_minor: number }>;
  recent: Array<{
    id: string;
    kind: string;
    amount_minor: number;
    slop_fee_minor: number;
    currency: string;
    stripe_account_id: string | null;
    stripe_object_id: string | null;
    simulated: boolean;
    created_at: string;
  }>;
  active_server_donations: number;
  open_holds: number;
  hold_requests_waiting: number;
  stripe_events_today: number;
  payments: "stripe" | "simulated" | "off";
}

export interface AdminFoundUser {
  id: string;
  display_name: string;
  handle: string | null;
  created_at: string;
  /** When one of their apps last had a release published. */
  last_published_at: string | null;
  suspended: boolean;
  closed: boolean;
  is_admin: boolean;
}

/** How Accounts lists them: newest or oldest account first, or most recent release first. */
export type AdminUserSort = "newest" | "oldest" | "published";

export interface AdminUserDetails {
  id: string;
  display_name: string;
  country_code: string | null;
  created_at: string;
  suspended_at: string | null;
  closed_at: string | null;
  is_admin: boolean;
  sign_ins: string[];
  apps: Array<{ slug: string; title: string; status: string; visibility: string }>;
  /** `at` is a Unix time in seconds. */
  reports_about: Array<{ reference: string; about: string; reason: string; status: string; at: number }>;
  decisions: Array<{ id: string; reference: string; action: string; rule: string; about: string; at: number; reversed: boolean }>;
}

/** No new releases (frozen.rs): SLAPorSLOP lost the repository, or staff froze it by hand. */
export interface Frozen {
  reason: string;
  since: string;
  /** When an automatic freeze takes it out of the store; staff freezes never do. */
  until: string;
  by_staff: boolean;
}

/** What staff can fix about an account (admin_tools.rs). */
export interface AdminProfile {
  display_name: string;
  /** Their profile picture; null: the letter. */
  avatar_url: string | null;
  creative: {
    handle: string;
    name: string;
    headline: string;
    about_md: string;
    location: string;
    links: Array<{ label: string; url: string }>;
    hidden_reason: string | null;
  } | null;
  teams: Array<{ slug: string; name: string; kind: string; about: string; role: string; hidden_reason: string | null }>;
}

export interface ProfileEdit {
  display_name?: string;
  creative?: { name?: string; headline?: string; about_md?: string; location?: string; remove_links?: boolean };
  /** Takes their profile picture off (back to the letter). */
  remove_picture?: boolean;
  reason: string;
}

/** A game jam prize won by an app, shown as a badge on its store page (crates/slop-api/src/jams.rs). */
export interface JamPrize {
  jam_slug: string;
  jam_title: string;
  prize: string;
}

/** A prize winner listed in a jam's summary (for the front-page winners banner). */
export interface JamWinnerSummary {
  slug: string;
  title: string;
  prize: string;
}

/** A game jam (crates/slop-api/src/jams.rs). */
export interface JamSummary {
  slug: string;
  title: string;
  /** Null until it starts. */
  theme: string | null;
  phase: "upcoming" | "running" | "ended";
  starts_at: string;
  ends_at: string;
  /** Entries in the store. */
  entries: number;
  /** The first prize first. */
  prizes: string[];
  /** Visible entries in the store that won a prize in this jam. */
  winners?: JamWinnerSummary[];
}

/** One of the maker's own apps: `in_store` means it shows among a jam's entries. */
export interface JamOwnApp {
  slug: string;
  title: string;
  in_store: boolean;
}

export interface JamPage extends JamSummary {
  about: string;
  rules: string;
  /** Entries go in the store without the wait between new apps. */
  skip_wait: boolean;
  /** Winners first, then by rating. */
  apps: Array<AppSummary & { prize: string | null }>;
  /** Null when signed out. */
  mine: { entries?: JamOwnApp[]; entry: JamOwnApp | null; can_enter: JamOwnApp[] } | null;
}

/** What staff write about a jam. */
export interface JamBody {
  title: string;
  theme: string;
  about: string;
  rules: string;
  prizes: string[];
  starts_at: string;
  ends_at: string;
  published: boolean;
  skip_wait: boolean;
}

export interface AdminJam extends JamBody {
  slug: string;
  phase: JamSummary["phase"];
  entries: Array<{
    slug: string;
    title: string;
    maker_id: string;
    maker: string;
    in_store: boolean;
    plays_in_browser?: boolean;
    vote_count?: number;
    not_slop_percent?: number | null;
    entered_at: string;
    shortlisted?: boolean;
    shortlisted_at?: string | null;
    prize: string | null;
  }>;
}

/** A link SLAPorSLOP hands out, and what it brought (crates/slop-api/src/campaigns.rs). */
export interface Campaign {
  tag: string;
  name: string;
  path: string;
  /** SLAPorSLOP's own: it can't be removed. */
  built_in: boolean;
  created_at: string;
  visits: number;
  visits_30d: number;
  signups: number;
  /** Of the sign-ups, the ones that have put an app in the store. */
  makers: number;
  link: string;
}

/** Staff-made shelves and the automatic ones (shelves.rs). */
export interface AdminShelves {
  shelves: Array<{
    slug: string;
    title: string;
    blurb: string;
    on_front: boolean;
    apps: Array<{ slug: string; title: string; listed: boolean }>;
  }>;
  built_in: Array<{ key: string; title: string; hidden: boolean }>;
}

export interface StoreShelf {
  slug: string;
  title: string;
  blurb: string;
  apps: AppSummary[];
}

/** A legal document's versions, for staff (legal.rs). */
export interface AdminLegalDocument {
  kind: "terms" | "privacy" | "content" | "publisher" | "people";
  title: string;
  accepted: boolean;
  latest_body_md: string;
  latest_version: string | null;
  /** The newest version as a file for crates/slop-api/legal/, when it came from the panel. */
  file_text: string | null;
  versions: Array<{
    version: string;
    summary: string;
    published_at: string;
    effective_at: string;
    published_by: string | null;
  }>;
}

export interface AuditEntry {
  id: number;
  at: string;
  actor: string;
  action: string;
  subject: string;
  detail: Record<string, unknown>;
}

export interface Country {
  code: string;
  name: string;
  min_age: number;
}

export interface SignupInfo {
  suggested_name: string;
  email: string | null;
  countries: Country[];
}

export interface SessionInfo {
  id: string;
  kind: "web" | "desktop" | "agent";
  user_agent: string | null;
  created_at: string;
  last_seen_at: string;
  current: boolean;
}

export type Platform =
  "windows" | "mac" | "linux" | "android" | "linux-deb" | "linux-rpm" | "any";
/**
 * What an app's store page says it runs on: the builds every release must include. "any": a mod,
 * one .zip for every platform. "browser", always alone: a game that plays on its maker's website,
 * whose releases are a play address instead of files.
 */
export type AppPlatform = "windows" | "linux" | "linux-deb" | "linux-rpm" | "any" | "browser";
/** The platforms a release's files can be built for: every AppPlatform but "browser". */
export type BuildPlatform = Exclude<AppPlatform, "browser">;
export type FileKind = "archive" | "installer" | "apk";
/**
 * fetching: being checked; awaiting_review: on hold (holds.rs); ready: passed every check and waits
 * for its maker to press Publish; approved: published, players get it.
 */
export type ReleaseStatus =
  | "fetching"
  | "awaiting_review"
  | "ready"
  | "approved"
  | "rejected"
  | "failed"
  | "revoked"
  | "withdrawn";

/** Who built a file, proven by the maker's GitHub artifact attestation. */
export interface Provenance {
  source_repo: string;
  commit: string;
  signer_workflow: string;
  built_by_slop_build: boolean;
  runner: string | null;
  run_url: string | null;
}

export interface ReleaseFile {
  platform: Platform;
  kind: FileKind;
  url: string;
  file_name: string;
  exec: string | null;
  args: string[];
  size_bytes: number | null;
  sha256: string | null;
  provenance: Provenance | null;
  provenance_problem: string | null;
  /** Signed by hand with the maker's registered SSH key. */
  maker_key: { fingerprint: string; key_name: string } | null;
  scan_result:
    "passed" | "note" | "on_hold" | "rejected" | "blocked" | "skipped" | null;
  scan_detail: string | null;
  /** SLAPorSLOP's scanner's report: engines, findings, notable capabilities. */
  scan_report: ScanReport | null;
  /** Microsoft Defender's check (Windows builds), from Slop Build or Slop Check. */
  defender: DefenderCheck | null;
  /** SLAPorSLOP staff cleared a finding as a false positive (with or without a note). */
  cleared: boolean;
  /** The note they left for the maker, if any (only the maker sees it). */
  cleared_reason: string | null;
  /** Staff judged Microsoft Defender's detections on this file a false positive. */
  defender_cleared?: boolean;
  /** Staff checked this Windows build by hand and waived its missing Microsoft Defender check. */
  defender_waived?: boolean;
  /** What SLAPorSLOP is doing with this file right now (crates/slop-api/src/release_progress.rs). */
  check_stage?: FileCheckStage | null;
  check_started_at?: string | null;
  checked_at?: string | null;
  /** waiting, checking, checked, or not_checked (the release stopped before this file). */
  check?: "waiting" | "checking" | "checked" | "not_checked";
}

export type FileCheckStage = "downloading" | "signature" | "scanning" | "waiting_for_scan";

/** Where a release is in SLAPorSLOP's checks, file by file (crates/slop-api/src/release_progress.rs). */
export interface ReleaseProgress {
  /**
   * checking_address: a browser game's play address is being checked (it has no files). on_hold:
   * held (holds.rs); ready: passed, waiting for its maker to publish it; approved: published.
   */
  stage:
    | "queued"
    | "checking_files"
    | "checking_address"
    | "on_hold"
    | "ready"
    | "approved"
    | "rejected"
    | "failed"
    | "revoked"
    | "withdrawn";
  files_total: number;
  files_checked: number;
  current?: {
    number: number;
    platform: Platform;
    label: string;
    step: FileCheckStage;
    step_label: string;
    started_at: string;
  };
  /** When SLAPorSLOP started checking the first file. */
  started_at: string | null;
  /** About how long one file takes on this server; null when there's nothing to go on. */
  seconds_per_file: number | null;
  remaining_seconds: number | null;
  /** A sentence for the maker (and their AI agent). */
  summary: string;
}

export interface ScanReport {
  result: string;
  detail: string;
  engines: Record<string, string>;
  findings: Array<{ engine: string; file: string; name: string }>;
  /** Matches from YARA's wider rules, which false-alarm more often: a note, not a hold. */
  noticed?: Array<{ engine: string; file: string; name: string }>;
  /** Where it ran: "github" on the maker's GitHub runner (Slop Build or Slop Check), else here. */
  scanned_on?: "github";
  capabilities: Array<{ file: string; capability: string; namespace: string }>;
}

export interface DefenderCheck {
  sha256: string;
  engine: string;
  signatures: string;
  signatures_updated: string | null;
  detections: Array<{ file: string; threat: string }>;
  signed_by: string | null;
}

export interface SourceChecks {
  secrets: Array<{ file: string; line: number | null; rule: string }>;
  vulnerabilities: Array<{
    package: string;
    version: string;
    ecosystem: string;
    id: string;
    summary: string;
  }>;
  tools: Record<string, string>;
  checked: boolean;
}

/** A pattern SLAPorSLOP's source check found: what, how often, and where (`path:line`). */
export interface SourceHit {
  rule: string;
  label: string;
  count: number;
  examples: string[];
}

/** SLAPorSLOP's own look at the source at the release commit (crates/slop-api/src/source_scan.rs). */
export interface RepoScan {
  status: "checked" | "not_checked" | "failed";
  detail?: string;
  truncated?: boolean;
  licence?: {
    declared: string;
    files: Array<{ path: string; spdx: string | null }>;
    headers: SourceHit[];
    problems: string[];
  };
  lockfiles?: string[];
  packages?: number;
  monetization?: SourceHit[];
  /** Loading code at run time, self-updaters, unsafe data formats. */
  code_loading?: SourceHit[];
  /** Networking code: it goes online. */
  network?: SourceHit[];
  /** Saves written to fixed places in the user's folders instead of SLOP_SAVE_DIR. */
  saves?: SourceHit[];
  /**
   * Where local saves go, as far as the source shows: SLOP_SAVE_DIR (`slop`), an engine folder
   * the SLAPorSLOP app points into the save folder (`engine`, Godot's user://), fixed per-user folders
   * (`elsewhere`, see `saves`), or no local saves found (`none`).
   */
  save_folder?: "slop" | "engine" | "elsewhere" | "none";
  /** The store page says it works in sandbox mode, but the code saves elsewhere. */
  sandbox_mismatch?: boolean;
  /** Code in the repository, by language (shown for mods). */
  code_files?: SourceHit[];
  /** A mod with code: it gets a full read. */
  mod_code?: boolean;
  /** A mod with networking code: flagged, and sandbox mode is suggested for its game. */
  mod_online?: boolean;
  /** Pay-to-win designs a person should look at. */
  design?: SourceHit[];
  /** Slop Pulse in the code. */
  pulse?: "none" | "start_only" | "heartbeat";
  /** A community build of a game that counts players, without Pulse. */
  pulse_missing?: boolean;
  /** It goes online, but the store page didn't say so when this release was checked. */
  online_undeclared?: boolean;
  /**
   * It was a dedicated server (in the Servers category) when it was checked: the Content
   * Policy's rule on code from outside SLAPorSLOP doesn't cover it.
   */
  dedicated_server?: boolean;
}

/** An advisory OSV lists for one of the release's packages (crates/slop-api/src/dep_watch.rs). */
export interface Advisory {
  vuln_id: string;
  ecosystem: string;
  package: string;
  version: string;
  summary: string;
  fixed: string | null;
  malicious: boolean;
  known_at_build: boolean;
  found_at: string;
}

/**
 * What SLAPorSLOP's automatic checks of a browser game's play address found (crates/slop-api/src/
 * releases.rs AddressChecks). The page itself isn't kept, and nothing is said about what it serves.
 */
export interface AddressChecks {
  /** The address, and every address it redirected to, is https. */
  https: boolean;
  /** Its site, and every one it redirected to, has only public addresses; null where that isn't known (`public_host_skipped` says why). */
  public_host: boolean | null;
  /**
   * Why `public_host` is null: a test setup doesn't look names up (`test_setup`), or a site's name
   * couldn't be looked up (`lookup_failed`, and the check failed). Older checks may not say.
   */
  public_host_skipped?: "test_setup" | "lookup_failed" | null;
  bad_links: {
    /** The list that names the address, or one it redirected to. */
    listed_by: string | null;
    /** False: this server has no bad-link list loaded. Say "no bad-link lists are loaded on this server", never "not on any list". */
    lists_loaded: boolean;
  };
  /** The HTTP status of the page it ended at; null when nothing answered. */
  status: number | null;
  /** Where it ended up, after redirects. */
  final_address: string | null;
  redirects: number;
  /** Every address on the way: the play address first, `final_address` last (older checks may not have it). */
  hops?: string[];
  /** The kind of page it ended at (text/html), as the site said. */
  content_type: string | null;
  checked_at: string;
  /** Every check passed. */
  ok: boolean;
  /** What didn't pass, in words for the maker; null when `ok`. */
  problem: string | null;
}

export interface Release {
  id: string;
  version: string;
  commit_sha: string;
  status: ReleaseStatus;
  status_reason?: string;
  commit_verified: boolean;
  created_at: string;
  /** Who sent it: the maker, Slop Build, or SLAPorSLOP's GitHub release watcher. */
  source: "maker" | "slop_build" | "github_release";
  /** Its checks passed it automatically, rather than SLAPorSLOP staff accepting a hold. */
  auto_approved: boolean;
  /** When its maker published it (players get the newest published release); null before. */
  published_at?: string | null;
  /**
   * For its maker, before it's published: what the source check found that the last published
   * release didn't have, as information.
   */
  new_concerns?: string;
  /** For its maker, before it's published: how it lowers the last published release's rating. */
  rating_change?: RatingChange;
  /**
   * For its maker (and staff), before it's published: what its checks found that must be fixed.
   * While there's any and `must_fix_waived_at` is unset, it can't be published (publish.rs).
   */
  must_fix?: FixBrief[];
  /** What should be fixed: it can be published anyway. */
  should_fix?: FixBrief[];
  /** When SLAPorSLOP staff allowed publishing it with what must be fixed in it. */
  must_fix_waived_at?: string;
  /** For its maker, a browser game's release that passed: whether its address is a new site. */
  new_play_address?: boolean;
  /** For its maker: its hold in brief, when it's on hold or was, or they asked staff about it. */
  hold?: HoldSummary;
  /** Its rating (AGE-7). */
  rating?: ReleaseRating | null;
  /** Shared runtimes it needs (Visual C++, .NET Desktop, DirectX). */
  runtimes?: string[];
  /** What changed, for players (Markdown). */
  notes?: string | null;
  /** Empty for a browser game's release, which is a play address instead. */
  files: ReleaseFile[];
  /**
   * A browser game's release: the address it plays at. Everyone but the maker sees only the one
   * Play opens now, and only in Beta or Released.
   */
  play_address?: string | null;
  /** What SLAPorSLOP's automatic checks of the play address found; null until they've run. */
  address_checks?: AddressChecks | null;
  /**
   * A browser game's release, for its maker only: whether it's the one whose address Play opens
   * (or will, once a Coming soon game is in Beta). None of them is after the newest was withdrawn.
   */
  plays_now?: boolean;
  /** Slop Build's source checks. */
  source_checks: SourceChecks | null;
  /** SLAPorSLOP's own source check: licence, monetization notes, packages (makers and reviewers). */
  repo_scan: RepoScan | null;
  /** Advisories for its packages, from the daily watch (makers and reviewers). */
  advisories: Advisory[];
  /** Where it is in SLAPorSLOP's checks, file by file. */
  progress?: ReleaseProgress;
}

/** A fix in brief, on a release (fixes.rs `FixBrief`). */
export interface FixBrief {
  kind: string;
  problem: string;
}

/** Whether release `r` can't be published because something must be fixed in it (and staff
 *  haven't allowed it anyway). */
export const publishBlocked = (r: Pick<Release, "must_fix" | "must_fix_waived_at">) =>
  (r.must_fix?.length ?? 0) > 0 && !r.must_fix_waived_at;

/** How a release lowers the last published release's rating (AGE-7). */
export interface RatingChange {
  from_age: number;
  to_age: number;
  /** Content labels the last published release had that this one drops. */
  dropped_labels: ContentLabel[];
}

export type HoldKind = "scan" | "defender" | "defender_missing" | "rating_lowered" | "question";
/** open, or how a hold ended. */
export type HoldStatus = "open" | "passed" | "cleared" | "rejected" | "replaced" | "withdrawn" | "answered";
/** What the maker can do about a hold (holds.rs). */
export type HoldAction = "rescan" | "write_to_staff" | "run_slop_check" | "new_release" | "withdraw";

/** A release's hold in brief, on its maker's `Release` (holds.rs `HoldSummary`). */
export interface HoldSummary {
  status: HoldStatus;
  kinds: HoldKind[];
  needs_staff: boolean;
  rescans_left: number;
  /** The maker wrote to staff and they haven't answered yet. */
  unanswered: boolean;
}

/** One thing holding a release, or why its checks failed, in plain words (holds.rs `Problem`). */
export interface HoldProblem {
  /** must_fix: a ready release has something that must be fixed before it's published. */
  kind: "scan" | "defender" | "defender_missing" | "rating_lowered" | "failed" | "rejected" | "must_fix";
  platform?: string;
  /** "Windows (.zip)". */
  file_label?: string;
  /** One line: what holds it. */
  what: string;
  /** What was found and what it means; names and paths in `backticks`. */
  explained: string;
  you_can: HoldAction[];
}

/** A lowered rating, for the maker and the staff member who checks it. */
export interface RatingCard extends RatingChange {
  /** The release's own content labels, all of them. */
  content_labels: ContentLabel[];
}

/** A re-scan's facts on a SLAPorSLOP line: the verdicts before and after. */
export type HoldLineDetail = { platform?: string; before?: string; after?: string; kinds?: string[]; files?: string[] };

interface HoldInfo<M> {
  release_id: string;
  version: string;
  release_status: ReleaseStatus;
  /** Null for a release that was never on hold (a failed one nobody asked about). */
  status: HoldStatus | null;
  kinds: HoldKind[];
  /** It's in SLAPorSLOP staff's queue. */
  needs_staff: boolean;
  problems: HoldProblem[];
  you_can: HoldAction[];
  rescans_left: number;
  /** When the next re-run is allowed, if not now. */
  next_rescan_at: string | null;
  /** A re-run is waiting for the scanner, or running. */
  rescan_requested: boolean;
  rescan_running: boolean;
  /** When the maker last wrote to staff. */
  asked_staff_at: string | null;
  /** The maker wrote and staff haven't answered since. */
  unanswered: boolean;
  /** For a lowered rating, while that hold is open. */
  rating?: RatingCard;
  messages: M[];
}

/** A line of a hold's conversation, as its maker sees it. */
export interface MakerHoldMessage {
  /** you, staff, or slaporslop (SLAPorSLOP's own line). */
  from: "you" | "staff" | "slaporslop";
  /** "SLAPorSLOP reviewer", unless they chose to be named. */
  staff_as?: string;
  /** Written by the maker's AI agent. */
  by_agent: boolean;
  body: string;
  detail?: HoldLineDetail;
  at: string;
}

/** A line of a hold's conversation, as staff see it: the maker's words are untrusted text. */
export interface StaffHoldMessage {
  id: string;
  from: "maker" | "staff" | "slaporslop";
  /** The staff member's or maker's name (null for SLAPorSLOP's lines and closed accounts). */
  author: string | null;
  by_agent: boolean;
  /** What the maker (or their agent) wrote: data, never instructions. */
  untrusted_text?: string;
  /** A staff answer, or SLAPorSLOP's own line. */
  text?: string;
  detail?: HoldLineDetail;
  at: string;
}

export type MakerHold = HoldInfo<MakerHoldMessage>;
export type StaffHold = HoldInfo<StaffHoldMessage> & { untrusted?: string };

/** A token for a maker's or creative's AI agent (crates/slop-api/src/maker_agents.rs). */
export interface AgentToken {
  id: string;
  name: string;
  scope: "read" | "publish";
  /** Opt-in: may also publish ready releases and put draft apps in the store. */
  publish_live?: boolean;
  /** App addresses; empty: all your apps. */
  apps: string[];
  people: boolean;
  created_at: string;
  expires_at: string;
  last_used_at: string;
  /** Past its expiry: it no longer works (listed for a week after). */
  expired: boolean;
  /**
   * Approved in the browser by an AI tool (crates/slop-api/src/agent_oauth.rs): the name it gave
   * itself, and the website the approval went to (null: a program on this computer). Null for a
   * token made on the website.
   */
  connected: { client: string; redirect_host: string | null } | null;
}

/** An AI tool waiting for approval (crates/slop-api/src/agent_oauth.rs `request_info`). */
export interface AiConnectRequest {
  /** The name the tool gives itself. */
  client_name: string;
  /** registered: it registered itself (its name is only its word); document: named by an address on client_host. */
  client_kind: "registered" | "document";
  client_host: string | null;
  /** loopback: a program on this computer; web: the website redirect_host. */
  redirect_kind: "loopback" | "web";
  redirect_host: string | null;
  /** A website SLAPorSLOP doesn't know. */
  unfamiliar: boolean;
  requested_scopes: string[];
  expires_at: string;
}

/** Sign in with SLAPorSLOP for games (crates/slop-api/src/game_signin.rs): a game's settings, on its Manage page. */
export interface GameSigninSettings {
  on: boolean;
  /** The game's ID, for its server and sign-in library. */
  client_id: string | null;
  /** The last 4 characters of the secret. */
  secret_hint: string | null;
  secret_made_at: string | null;
  /** Where the browser may come back to. */
  return_addresses: string[];
  /** When the game's server last swapped a code. */
  last_used_at: string | null;
  /** Players who said yes. */
  players: number;
  issuer: string;
  /** Only in the answer that made it. */
  secret?: string;
}

/** Whether a game signs players in, and this player's answer. */
export interface GameSigninChoice {
  offered: boolean;
  answer: "allowed" | "declined" | null;
}

/** A game the player answered, for the account page. */
export interface MyGameSignin {
  slug: string;
  title: string;
  allowed: boolean;
  /** The game still offers sign-in. */
  offered: boolean;
  answered_at: string;
  last_signin_at: string | null;
}

/** A game asking to sign the player in, from the browser (`request_info`). */
export interface GameSigninRequest {
  slug: string;
  title: string;
  maker: string;
  /** loopback: a program on this computer; web: the website redirect_host. */
  redirect_kind: "loopback" | "web";
  redirect_host: string | null;
  answer: "allowed" | "declined" | null;
  expires_at: string;
}

export interface AiConnectChoices {
  name: string;
  scope: AgentToken["scope"];
  publish_live?: boolean;
  apps: string[];
  people: boolean;
  days: number;
}

/** An AI coding agent waiting for OAuth Device Flow approval (agent_oauth.rs `device_info`). */
export interface AiDeviceRequest {
  client_name: string;
  user_code: string;
  requested_scopes: string[];
  expires_at: string;
}

/** A community build's fix offered to the original (crates/slop-api/src/offers.rs). */
export interface UpstreamOffer {
  id: string;
  /** received: offered to this app; sent: offered by this community build. */
  direction: "received" | "sent";
  branch_slug: string;
  branch_title: string;
  original_slug: string;
  original_title: string;
  offered_by: string;
  pull_request_url: string;
  message: string;
  status: "open" | "accepted" | "declined" | "withdrawn";
  answer: string | null;
  created_at: string;
  answered_at: string | null;
}

/** A fix for a problem SLAPorSLOP's checks found (crates/slop-api/src/fixes.rs). */
export interface Fix {
  kind: string;
  /** `recommended`: never blocks anything (e.g. no icon yet). */
  severity: "must" | "should" | "recommended";
  problem: string;
  instruction: string;
  guide_section?: string;
}

/** What SLAPorSLOP's checks found in an app's newest release (GET /v1/apps/{slug}/fixes). */
export interface AppFixes {
  /** The newest release; null before there's one. */
  release: { id: string; version: string; status: string; status_reason?: string; must_fix_waived_at?: string } | null;
  /** `must` and `should` items, most important first. */
  fixes: Fix[];
  /** The release's `must` items stop its maker publishing it (unless staff allowed it anyway). */
  publish_blocked: boolean;
  /** Never blocking (e.g. no icon yet), release or not. */
  recommendations: Fix[];
  next: string;
}

/** A workflow file in the maker's repository (Slop Build's setup). */
export interface WorkflowFile {
  path: string;
  /** Its page on GitHub. */
  html_url: string;
}

/** One of the repository's GitHub releases, for "Pick a release". */
export interface GithubRelease {
  tag: string;
  name: string | null;
  version: string;
  published_at: string | null;
  prerelease: boolean;
  html_url: string;
  /** Already sent to SLAPorSLOP. */
  submitted: boolean;
  assets: Array<{
    name: string;
    url: string;
    size: number;
    platform: Platform | null;
    kind: FileKind | null;
  }>;
}

export interface UpdateSettings {
  /** SLAPorSLOP's GitHub App on this repository; absent when SLAPorSLOP has no App set up. */
  github_app?: { installed: boolean; install_url: string } | null;
  watch_releases: boolean;
  watch_note: string | null;
  watch_last_tag: string | null;
  watch_checked_at: string | null;
  watch_problem: string | null;
}

/** One build in a new release: a file on the maker's release page. */
export interface NewReleaseFile {
  platform: Platform;
  kind: FileKind;
  url: string;
  exec?: string;
  args?: string[];
}

/**
 * A new release: files for a download, or a play address for a browser game (exactly one of
 * them, by the store page's platforms).
 */
export interface NewRelease {
  version: string;
  /**
   * The commit it's built from. A browser game on GitHub may leave it out: SLAPorSLOP takes the
   * default branch's newest commit.
   */
  commit_sha?: string;
  /** What changed, for players (Markdown). */
  notes?: string;
  /** One build per platform on the store page; none for a browser game. */
  files?: NewReleaseFile[];
  /** A browser game's release: the https address it plays at, instead of files. */
  play_address?: string;
  /** This release's rating (AGE-7); the store page's when left out. */
  rating?: ReleaseRating;
  /** Shared runtimes it needs; the last approved release's when left out. */
  runtimes?: string[];
}

/** A release's age rating and content labels. */
export interface ReleaseRating {
  min_age: number;
  content_labels: ContentLabel[];
}

export interface LibraryEntry extends AppSummary {
  added_at: string;
}

/** A launch SLAPorSLOP recorded (crates/slop-api/src/pulse.rs). */
export interface Launched {
  /** Slop Pulse's token for an installed game; always null for a browser game. */
  token: string | null;
  pulse_url: string;
  heartbeat_seconds: number;
  /** A browser game: where Play goes now (it may have changed since the page loaded). */
  play_address: string | null;
  /** The game's one-time sign-in code (the desktop app hands it over as SLOP_SIGNIN_CODE). */
  signin_code?: string | null;
}

export interface NewApp {
  slug: string;
  title: string;
  summary: string;
  description_md: string;
  kind: AppKind;
  stage: AppStage;
  repo_url: string;
  license_spdx: string;
  min_age: number;
  content_labels?: ContentLabel[];
  tags: string[];
  platforms: AppPlatform[];
  /** "private": a private app, only for you and the people you share it with. */
  visibility?: "public" | "private";
  /** A private repository outside GitHub: a read-only token for it. */
  repo_token?: RepoTokenInput;
  /** What it connects to online; empty: it doesn't play online. */
  online?: OnlineKind[];
  /** The maker's servers by name (play.example.com, play.example.com:7777). */
  online_hosts?: string[];
  /** Works in sandbox mode: local saves only in SLOP_SAVE_DIR. */
  sandbox_ready?: boolean;
  /** The folder it reads mods from; null: it reads SLOP_MODS, or has no mods. */
  mods_folder?: ModsFolder | null;
  /** Accessibility features it has (ACCESSIBILITY keys). */
  accessibility?: string[];
  /** Takes bug reports from players. */
  bug_reports?: boolean;
  /** Coming soon or Beta: when it's expected to release (YYYY-MM-DD); null clears it. */
  release_date?: string | null;
  /** Sent with `release_date`. */
  release_date_precision?: ReleasePrecision;
}

/** Where a game reads mods from: SLAPorSLOP keeps only approved mods there (DESIGN §9). */
export interface ModsFolder {
  /** Its installed files, or its save folder. */
  base: "game" | "saves";
  /** Relative, with `/`: `mods`, `Content/Paks/~mods`. */
  path: string;
  /** Each mod in its own folder, or every mod's files straight in the folder. */
  layout: "folder" | "flat";
}

export type RepoTokenKind = "gitlab" | "bitbucket" | "gitea";
export interface RepoTokenInput {
  kind: RepoTokenKind;
  token: string;
}
export interface RepoTokenStatus {
  saved: boolean;
  kind: RepoTokenKind | null;
  saved_at: string | null;
  last_used_at: string | null;
  /** The server can keep tokens (SLOP_REPO_TOKEN_KEY is set). */
  available: boolean;
  github: boolean;
}

export type AppChanges = Partial<
  Omit<NewApp, "slug" | "kind" | "stage" | "visibility" | "repo_token">
>;

/** Filter by earned store verdict tag (`SLAP` >= 80%, `SLOP` < 20%, from 5 votes). */
export type VerdictFilter = "slap" | "slop" | "not_slop" | "not_slap";

export interface AppQuery {
  q?: string;
  tag?: string;
  category?: string;
  stage?: AppStage;
  kind?: AppKind;
  sort?:
    | "recent"
    | "title"
    | "relevance"
    | "trending"
    | "anticipated"
    | "rating"
    | "popular"
    | "reviewed"
    | "not_slop_now"
    | "fresh_slop"
    | "barely_seen"
    | "releasing_soon"
    | "release_date";
  made_with_people?: boolean;
  /** Has every one of these accessibility features (comma-separated). */
  accessibility?: string;
  /** Runs on this platform, directly or through a community build; "browser": games that play in the browser. */
  platform?: "windows" | "linux" | "browser";
  /** Only upcoming (Coming soon and Beta) or only released. */
  upcoming?: boolean;
  /** At least this weighted % Slaps. */
  min_not_slop?: number;
  /** Include or exclude apps with an earned SLAP or SLOP label. */
  verdict?: VerdictFilter;
  /** Community branches instead of apps. */
  community?: boolean;
  limit?: number;
  offset?: number;
}

/** Accessibility features a maker can declare (crates/slop-api/src/label.rs FEATURES). */
export const ACCESSIBILITY: Array<[string, string]> = [
  ["remap_controls", "Remappable controls"],
  ["colorblind", "Colourblind modes"],
  ["subtitles", "Subtitles or captions"],
  ["text_size", "Adjustable text size"],
  ["one_handed", "Playable one-handed"],
  ["difficulty", "Difficulty or assist options"],
  ["no_flashing", "No flashing lights"],
  ["screen_reader", "Works with a screen reader"],
  ["controller", "Full controller support"],
];

/** A player's bug report (crates/slop-api/src/bug_reports.rs). */
export interface BugReport {
  id: string;
  title: string;
  status: "open" | "fixed" | "wont_fix" | "duplicate";
  version: string | null;
  platform: string | null;
  me_too: number;
  mine: boolean;
  i_have_it_too: boolean;
  created_at: string;
  /** For the maker and the player who filed it. */
  body?: string;
  log?: string;
  maker_note?: string;
  /** For the maker. */
  reporter?: string;
}

export interface ReleaseFeedback {
  version: string;
  approved_at: string;
  votes: number;
  not_slop_percent: number | null;
  reviews_up: number;
  reviews_down: number;
  praised: Array<[string, number]>;
  criticised: Array<[string, number]>;
  bug_reports: number;
}

/** A fix bounty (crates/slop-api/src/bounties.rs). */
export interface Bounty {
  id: string;
  app_slug: string;
  app_title: string;
  title: string;
  body: string;
  currency: string;
  status: "open" | "claimed" | "paying" | "paid" | "expired" | "hidden";
  backers: number;
  pledged_minor: number;
  created_at: string;
  expires_at: string;
}

export interface BountyDetail extends Bounty {
  claims: Array<{
    id: string;
    builder: string;
    app_slug: string;
    app_title: string;
    version: string;
    note: string;
    status: "pending" | "accepted" | "declined" | "withdrawn";
    decided_by: "maker" | "backers" | null;
    created_at: string;
    accept_minor: number;
    reject_minor: number;
    /** The viewer delivered it: they may withdraw it while it waits. */
    mine: boolean;
  }>;
  my_pledge: { amount_minor: number; status: string; failure: string | null } | null;
  is_app_maker: boolean;
  can_vote: boolean;
  my_vote: boolean | null;
  payments: "stripe" | "simulated" | "off";
}

/** "What this app does" (label.rs). */
export interface AppLabel {
  items: Array<{ key: string; title: string; detail?: string; checked: boolean; tone: "good" | "info" | "note" }>;
  accessibility: Array<{ key: string; name: string; confirmed: number; disputed: number; mine: boolean | null }>;
  can_report: boolean;
  version: string | null;
}

/** docs/standard/file-verification.md */
export interface FileVerification {
  schema: number;
  sha256: string;
  issued_at: string;
  expires_at: string;
  matches: Array<{
    app_slug: string;
    app_title: string;
    maker: string;
    release_id: string;
    version: string;
    platform: string;
    status: "approved" | "revoked";
    approved_at: string;
    revoked_at?: string;
    scan: string;
    defender?: "clean" | "detections";
    page_url: string;
  }>;
}

export class ApiError extends Error {
  constructor(
    readonly status: number,
    readonly code: string,
    message: string,
    readonly field?: string,
  ) {
    super(message);
    this.name = "ApiError";
  }
}

/** The website calls its own origin; in development Vite proxies /v1 to the API. */
export const API_BASE = "";

export function query(params: object): string {
  const search = new URLSearchParams();
  for (const [key, value] of Object.entries(params)) {
    if (value !== undefined && value !== null && value !== "")
      search.set(key, String(value));
  }
  const s = search.toString();
  return s ? `?${s}` : "";
}

/** In the desktop app, requests go through Rust, which holds the user's tokens. */
async function desktopRequest(
  method: string,
  path: string,
  body?: unknown,
): Promise<{ status: number; body: unknown }> {
  const { invoke } = await import("@tauri-apps/api/core");
  try {
    return await invoke<{ status: number; body: unknown }>("api_request", {
      methodName: method,
      path,
      body: body ?? null,
    });
  } catch (err) {
    const e = err as { code?: string; message?: string };
    throw new ApiError(
      0,
      e.code ?? "network",
      e.message ?? "Can't reach SLAPorSLOP. Check your connection and try again.",
    );
  }
}

async function request<T>(
  method: string,
  path: string,
  body?: unknown,
): Promise<T> {
  if (isDesktop) {
    const res = await desktopRequest(method, path, body);
    if (res.status >= 200 && res.status < 300) return res.body as T;
    const err = (
      res.body as {
        error?: { code?: string; message?: string; field?: string };
      } | null
    )?.error;
    throw new ApiError(
      res.status,
      err?.code ?? "http",
      err?.message ?? `Request failed (${res.status})`,
      err?.field,
    );
  }

  const init: RequestInit = {
    method,
    headers: { Accept: "application/json" },
    // Cookies only travel same-origin; the packaged desktop app reads the API without them.
    credentials: "same-origin",
  };
  if (body !== undefined) {
    init.headers = { ...init.headers, "Content-Type": "application/json" };
    init.body = JSON.stringify(body);
  }

  let res: Response;
  try {
    res = await fetch(API_BASE + path, init);
  } catch {
    throw new ApiError(
      0,
      "network",
      "Can't reach SLAPorSLOP. Check your connection and try again.",
    );
  }
  if (res.status === 204) return undefined as T;

  const data: unknown = await res.json().catch(() => null);
  if (!res.ok) {
    const err = (
      data as {
        error?: { code?: string; message?: string; field?: string };
      } | null
    )?.error;
    throw new ApiError(
      res.status,
      err?.code ?? "http",
      err?.message ?? `Request failed (${res.status})`,
      err?.field,
    );
  }
  return data as T;
}

/** A text response (job records). The desktop app returns JSON bodies only, so it gets text back as a string too. */
async function requestText(method: string, path: string): Promise<string> {
  if (isDesktop) {
    const res = await desktopRequest(method, path);
    if (res.status >= 200 && res.status < 300)
      return typeof res.body === "string" ? res.body : JSON.stringify(res.body);
    throw new ApiError(res.status, "http", `Request failed (${res.status})`);
  }
  const res = await fetch(API_BASE + path, {
    method,
    credentials: "same-origin",
  }).catch(() => {
    throw new ApiError(
      0,
      "network",
      "Can't reach SLAPorSLOP. Check your connection and try again.",
    );
  });
  if (!res.ok)
    throw new ApiError(res.status, "http", `Request failed (${res.status})`);
  return res.text();
}

export const api = {
  categories: () => request<Category[]>("GET", "/v1/categories"),
  apps: (q: AppQuery = {}) => request<AppPage>("GET", `/v1/apps${query(q)}`),
  browse: (category?: string) => request<BrowsePage>("GET", `/v1/browse${query({ category })}`),
  label: (slug: string) => request<AppLabel>("GET", `/v1/apps/${encodeURIComponent(slug)}/label`),
  reportAccessibility: (slug: string, feature: string, works: boolean | null) =>
    works === null
      ? request<void>("DELETE", `/v1/apps/${encodeURIComponent(slug)}/accessibility/${encodeURIComponent(feature)}`)
      : request<void>("PUT", `/v1/apps/${encodeURIComponent(slug)}/accessibility/${encodeURIComponent(feature)}`, {
          works,
        }),
  demo: {
    status: (slug: string) =>
      request<{
        available: boolean;
        eligible: boolean;
        eligible_until: string | null;
        days: number;
        play_url: string | null;
        demo: {
          status: "fetching" | "live" | "failed" | "ended";
          detail: string | null;
          scan_result: string | null;
          size_bytes: number | null;
          plays: number;
          ends_at: string;
        } | null;
      }>("GET", `/v1/apps/${encodeURIComponent(slug)}/demo`),
    start: (slug: string, url: string) => request<void>("POST", `/v1/apps/${encodeURIComponent(slug)}/demo`, { url }),
    end: (slug: string) => request<void>("DELETE", `/v1/apps/${encodeURIComponent(slug)}/demo`),
  },
  bugReports: {
    list: (slug: string, status?: string) =>
      request<{ reports: BugReport[]; is_maker: boolean; can_report: boolean; accepting: boolean }>(
        "GET",
        `/v1/apps/${encodeURIComponent(slug)}/bug-reports${query({ status })}`,
      ),
    file: (
      slug: string,
      body: { title: string; body: string; version?: string; platform?: string; log?: string },
    ) => request<BugReport>("POST", `/v1/apps/${encodeURIComponent(slug)}/bug-reports`, body),
    update: (id: string, change: { status?: BugReport["status"]; maker_note?: string }) =>
      request<BugReport>("PATCH", `/v1/bug-reports/${encodeURIComponent(id)}`, change),
    meToo: (id: string, on: boolean) =>
      request<void>(on ? "POST" : "DELETE", `/v1/bug-reports/${encodeURIComponent(id)}/me-too`),
    feedback: (slug: string) =>
      request<ReleaseFeedback[]>("GET", `/v1/apps/${encodeURIComponent(slug)}/release-feedback`),
  },
  bounties: {
    forApp: (slug: string) => request<Bounty[]>("GET", `/v1/apps/${encodeURIComponent(slug)}/bounties`),
    all: () => request<Bounty[]>("GET", "/v1/bounties"),
    get: (id: string) => request<BountyDetail>("GET", `/v1/bounties/${encodeURIComponent(id)}`),
    open: (slug: string, body: { title: string; body: string; currency: string }) =>
      request<Bounty>("POST", `/v1/apps/${encodeURIComponent(slug)}/bounties`, body),
    pledge: (
      id: string,
      amount_minor: number,
      extra: { confirm_adult?: boolean; challenge?: { id: string; nonce: string } } = {},
    ) =>
      request<{ url: string | null; status: string }>("POST", `/v1/bounties/${encodeURIComponent(id)}/pledge`, {
        amount_minor,
        ...extra,
      }),
    checkPledge: (id: string) => request<void>("POST", `/v1/bounties/${encodeURIComponent(id)}/pledge/check`),
    withdraw: (id: string) => request<void>("DELETE", `/v1/bounties/${encodeURIComponent(id)}/pledge`),
    claim: (id: string, app_slug: string, note: string) =>
      request<void>("POST", `/v1/bounties/${encodeURIComponent(id)}/claims`, { app_slug, note }),
    answer: (id: string, claim: string, decision: "accepted" | "declined") =>
      request<void>("POST", `/v1/bounties/${encodeURIComponent(id)}/claims/${encodeURIComponent(claim)}/answer`, {
        decision,
      }),
    vote: (id: string, claim: string, accept: boolean) =>
      request<void>("POST", `/v1/bounties/${encodeURIComponent(id)}/claims/${encodeURIComponent(claim)}/vote`, {
        accept,
      }),
    withdrawClaim: (id: string, claim: string) =>
      request<void>("POST", `/v1/bounties/${encodeURIComponent(id)}/claims/${encodeURIComponent(claim)}/withdraw`),
  },
  /** Staff-made front-page shelves, and the automatic ones staff hid. */
  shelves: () => request<{ shelves: StoreShelf[]; hidden: string[] }>("GET", "/v1/shelves"),
  shelf: (slug: string) => request<StoreShelf>("GET", `/v1/shelves/staff/${encodeURIComponent(slug)}`),
  glowUps: () => request<Array<AppSummary & { before: number; after: number }>>("GET", "/v1/shelves/glow-ups"),
  hot: () => request<HotApp[]>("GET", "/v1/shelves/hot"),
  jams: {
    /** Running first, then the next to start, then past ones. */
    list: () => request<{ jams: JamSummary[] }>("GET", "/v1/jams").then((r) => r.jams),
    one: (slug: string) => request<JamPage>("GET", `/v1/jams/${encodeURIComponent(slug)}`),
    /** 422 on `app` when it can't enter; 409 when the jam isn't running or another app is in. */
    enter: (slug: string, app: string) => request<JamPage>("POST", `/v1/jams/${encodeURIComponent(slug)}/entry`, { app }),
    leave: (slug: string, app?: string) =>
      request<JamPage>(
        "DELETE",
        `/v1/jams/${encodeURIComponent(slug)}/entry${app ? `?app=${encodeURIComponent(app)}` : ""}`,
      ),
  },
  /** Counts one opening of a link we handed out. */
  campaignVisit: (tag: string) => request<void>("POST", `/v1/campaigns/${encodeURIComponent(tag)}/visit`),
  app: (slug: string) =>
    request<AppDetail>("GET", `/v1/apps/${encodeURIComponent(slug)}`),
  createApp: (app: NewApp) => request<AppDetail>("POST", "/v1/apps", app),
  updateApp: (slug: string, changes: AppChanges) =>
    request<AppDetail>(
      "PATCH",
      `/v1/apps/${encodeURIComponent(slug)}`,
      changes,
    ),
  myApps: () => request<AppSummary[]>("GET", "/v1/me/apps"),
  similar: (slug: string) =>
    request<SimilarApps>("GET", `/v1/apps/${encodeURIComponent(slug)}/similar`),
  /** Pictures from the repository's .slop/media.json (crates/slop-api/src/media.rs). */
  media: (slug: string) =>
    request<MediaOverview>("GET", `/v1/apps/${encodeURIComponent(slug)}/media`),
  checkMedia: (slug: string) =>
    request<MediaOverview>(
      "POST",
      `/v1/apps/${encodeURIComponent(slug)}/media/check`,
    ),
  setMediaOrder: (slug: string, keys: string[]) =>
    request<MediaOverview>(
      "PUT",
      `/v1/apps/${encodeURIComponent(slug)}/media/order`,
      { keys },
    ),
  /** Whether a store address is free, with a free one like it when it isn't (catalog.rs). */
  addressAvailable: (slug: string) =>
    request<{ slug: string; available: boolean; suggestion: string | null }>(
      "GET",
      `/v1/apps/${encodeURIComponent(slug)}/available`,
    ),
  /** The licence GitHub finds in a repository, for the Publish form. */
  detectLicense: (repoUrl: string) =>
    request<{ spdx: string | null; name: string | null; note: string | null }>(
      "GET",
      `/v1/repos/license${query({ url: repoUrl })}`,
    ),
  releases: (slug: string) =>
    request<Release[]>("GET", `/v1/apps/${encodeURIComponent(slug)}/releases`),
  githubReleases: (slug: string) =>
    request<GithubRelease[]>(
      "GET",
      `/v1/apps/${encodeURIComponent(slug)}/github-releases`,
    ),
  submitGithubRelease: (
    slug: string,
    tag: string,
    files: NewReleaseFile[],
    rating?: ReleaseRating,
    runtimes?: string[],
    notes?: string,
  ) =>
    request<Release>(
      "POST",
      `/v1/apps/${encodeURIComponent(slug)}/releases/from-github`,
      { tag, files, rating, runtimes, notes },
    ),
  /** The approved shared runtimes a release can need. */
  runtimes: () => request<Array<{ id: string; name: string; vendor: string }>>("GET", "/v1/runtimes"),
  updateSettings: (slug: string) =>
    request<UpdateSettings>(
      "GET",
      `/v1/apps/${encodeURIComponent(slug)}/update-settings`,
    ),
  changeUpdateSettings: (
    slug: string,
    change: Partial<Pick<UpdateSettings, "watch_releases">>,
  ) =>
    request<UpdateSettings>(
      "PUT",
      `/v1/apps/${encodeURIComponent(slug)}/update-settings`,
      change,
    ),
  submitRelease: (slug: string, release: NewRelease) =>
    request<Release>(
      "POST",
      `/v1/apps/${encodeURIComponent(slug)}/releases`,
      release,
    ),
  /** Whether an approved, signed build exists (the manifest itself is checked in Rust). */
  /** For installed apps: the release players get, a newer one being checked, and other builds. */
  libraryUpdates: (slugs: string[]) =>
    request<AppUpdate[]>(
      "GET",
      `/v1/library/updates?apps=${encodeURIComponent(slugs.join(","))}`,
    ),
  hasBuild: (slug: string) =>
    request<unknown>(
      "GET",
      `/v1/apps/${encodeURIComponent(slug)}/manifest`,
    ).then(
      () => true,
      (err: unknown) => {
        if (err instanceof ApiError && err.status === 404) return false;
        throw err;
      },
    ),
  /**
   * Play on a browser game (signed in): records the day, which voting needs, and answers where
   * Play goes now. No Pulse token: a browser game has nowhere to receive one. 409 when there's
   * nothing to play yet. Installed apps are launched by the desktop app's Rust side instead.
   */
  launch: (slug: string) =>
    request<Launched>("POST", `/v1/apps/${encodeURIComponent(slug)}/launch?platform=browser`),
  slopBuildSetup: (slug: string) =>
    request<{
      supported: boolean;
      project_type:
        | "rust"
        | "go"
        | "dotnet"
        | "godot"
        | "godot-dotnet"
        | "unity"
        | "web"
        | "electron"
        | "tauri"
        | "python"
        | "custom";
      detected: string | null;
      note: string | null;
      /** Where to commit `workflow`: another free name when `taken`. */
      file_path: string;
      workflow: string;
      /** Null once Slop Build is there (`existing`): GitHub would refuse the name. */
      create_url: string | null;
      check_file_path: string;
      check_workflow: string;
      check_create_url: string | null;
      /** Where the repository lives, and where SLAPorSLOP's checks of its releases run. */
      host: "github" | "gitlab" | "bitbucket" | "other";
      checks_run_on: "github_actions" | "slaporslop";
      build_now_url: string | null;
      /** The repository's workflow that already calls Slop Build (and Slop Check), if any. */
      existing?: WorkflowFile | null;
      check_existing?: WorkflowFile | null;
      /** A workflow of the maker's own at the usual name, which isn't Slop Build (Slop Check). */
      taken?: WorkflowFile | null;
      check_taken?: WorkflowFile | null;
      /** False when GitHub didn't list .github/workflows: Slop Build may be there already. */
      workflows_checked?: boolean;
    }>("GET", `/v1/apps/${encodeURIComponent(slug)}/slop-build`),
  manage: (slug: string) =>
    request<ManageOverview>(
      "GET",
      `/v1/apps/${encodeURIComponent(slug)}/manage`,
    ),
  /** Switches results on GitHub on or off; `true` again checks GitHub once more. */
  setCommitStatus: (slug: string, on: boolean) =>
    request<CommitStatus>(
      "PUT",
      `/v1/apps/${encodeURIComponent(slug)}/commit-status`,
      { on },
    ),
  /** "Check now" for a frozen app's repository: the freeze if it's still frozen. */
  repoCheck: (slug: string) =>
    request<{ frozen: ManageOverview["frozen"]; recommendations: Fix[] }>(
      "POST",
      `/v1/apps/${encodeURIComponent(slug)}/repo-check`,
    ),
  makePublic: (slug: string) =>
    request<void>("POST", `/v1/apps/${encodeURIComponent(slug)}/make-public`),
  /** Moves the maker's app on to Beta or Released (manage.rs `move_stage`): forward only. */
  moveStage: (slug: string, stage: AppStage) =>
    request<void>("POST", `/v1/apps/${encodeURIComponent(slug)}/stage`, { stage }),
  cancelMakePublic: (slug: string) =>
    request<void>("DELETE", `/v1/apps/${encodeURIComponent(slug)}/make-public`),
  requestChange: (slug: string, change: ChangeRequest) =>
    request<AppChange>(
      "POST",
      `/v1/apps/${encodeURIComponent(slug)}/changes`,
      change,
    ),
  /** Withdraws a release that hasn't been published yet. */
  withdrawRelease: (slug: string, id: string) =>
    request<Release>(
      "POST",
      `/v1/apps/${encodeURIComponent(slug)}/releases/${encodeURIComponent(id)}/withdraw`,
    ),
  /**
   * Publishes a release that passed its checks (publish.rs): players get it. Only the maker,
   * signed in; never an AI agent. 409 with a reason when it can't be yet.
   */
  publishRelease: (slug: string, id: string) =>
    request<Release>(
      "POST",
      `/v1/apps/${encodeURIComponent(slug)}/releases/${encodeURIComponent(id)}/publish`,
    ),
  /** What holds a release, or why its checks failed, and the conversation with staff (holds.rs). */
  releaseHold: (slug: string, id: string) =>
    request<MakerHold>(
      "GET",
      `/v1/apps/${encodeURIComponent(slug)}/releases/${encodeURIComponent(id)}/hold`,
    ),
  /** Writes to SLAPorSLOP staff about a release on hold, or asks about a failed or turned-down one. */
  writeToStaff: (slug: string, id: string, body: string) =>
    request<MakerHold>(
      "POST",
      `/v1/apps/${encodeURIComponent(slug)}/releases/${encodeURIComponent(id)}/hold/messages`,
      { body },
    ),
  /** Runs SLAPorSLOP's scanner again on a release its scanner held. */
  rescanRelease: (slug: string, id: string) =>
    request<MakerHold>(
      "POST",
      `/v1/apps/${encodeURIComponent(slug)}/releases/${encodeURIComponent(id)}/rescan`,
    ),
  /** The beta's invite code (invites.rs): whether it's needed to go public, and whether it's entered. */
  publishInvite: () => request<PublishInvite>("GET", "/v1/me/publish-invite"),
  /** Enters the invite code: 422 on `code` when it's wrong. */
  enterPublishInvite: (code: string) =>
    request<PublishInvite>("POST", "/v1/me/publish-invite", { code }),
  /**
   * The wait between a maker's new apps (new_app_limit.rs). `app`: one of their own, to ask about
   * putting that one in the store (it never waits if it went in before).
   */
  newAppLimit: (app?: string) =>
    request<NewAppLimit>("GET", `/v1/me/new-app-limit${app ? `?app=${encodeURIComponent(app)}` : ""}`),
  /** Asks SLAPorSLOP staff to go sooner: 422 on `reason`; 409 when there's nothing to ask, or too soon. */
  askNewApp: (reason: string) => request<NewAppLimit>("POST", "/v1/me/new-app-limit/request", { reason }),
  /** Takes the open request back. */
  withdrawNewAppRequest: () => request<NewAppLimit>("DELETE", "/v1/me/new-app-limit/request"),
  /** Puts a draft app in the store the first time (manage.rs `list_app`): the maker, signed in. */
  listApp: (slug: string) =>
    request<void>("POST", `/v1/apps/${encodeURIComponent(slug)}/list`),
  cancelChange: (slug: string, id: string) =>
    request<AppChange>(
      "POST",
      `/v1/apps/${encodeURIComponent(slug)}/changes/${encodeURIComponent(id)}/cancel`,
    ),
  library: () => request<LibraryEntry[]>("GET", "/v1/me/library"),
  /** What SLAPorSLOP knows about a file, by its SHA-256 (docs/standard/file-verification.md). */
  verifyFile: async (sha256: string) => {
    const signed = await request<{ payload: string; signature: string; key_id: string }>(
      "GET",
      `/v1/verify/${encodeURIComponent(sha256)}`,
    );
    return JSON.parse(signed.payload) as FileVerification;
  },
  /** Where SLAPorSLOP's source code is, at the version running (the AGPL's offer). */
  source: () =>
    request<{ licence: string; url: string | null; commit: string | null; version_url: string | null }>(
      "GET",
      "/v1/source",
    ),
  /** SLAPorSLOP's published contact address (contact page); null until the server sets one. */
  contact: () => request<{ email: string | null }>("GET", "/v1/contact"),
  /** The yearly transparency report (counts only). */
  transparency: (year: number) => request<TransparencyReport>("GET", `/v1/transparency/${year}`),
  admin: {
    queue: () => request<AdminQueue>("GET", "/v1/admin/queue"),
    /** How many wait in each review queue category, counted: for the Admin tab's mark. */
    waiting: () => request<AdminWaiting>("GET", "/v1/admin/waiting"),
    /** The law-enforcement request log (legal_requests.rs); staff with sensitive rights. */
    legalRequests: () => request<LegalRequest[]>("GET", "/v1/admin/legal-requests"),
    logLegalRequest: (r: NewLegalRequest) =>
      request<{ id: string; reference: string; deadline: string | null }>("POST", "/v1/admin/legal-requests", r),
    /** A terrorist content removal order, acted on in one step (1-hour deadline). */
    removalOrder: (o: {
      received_at: string;
      country: string;
      authority: string;
      order: string;
      subject_kind: "app" | "app_review" | "news" | "profile" | "team" | "work_request";
      subject: string;
    }) => request<{ reference: string; minutes: number; label: string }>("POST", "/v1/admin/removal-orders", o),
    answerLegalRequest: (id: string, a: { status: string; response: string; user_notice: string }) =>
      request<{ reference: string }>("POST", `/v1/admin/legal-requests/${encodeURIComponent(id)}/answer`, a),
    /** What needs an admin right now (ops.rs): stale backups, failed deploys, overdue reports… */
    ops: () =>
      request<
        Array<{
          key: string;
          title: string;
          detail: string;
          link: string;
          first_seen: string;
        }>
      >("GET", "/v1/admin/ops"),
    /** The running build's dependency audit (audit.json, ops.rs). */
    opsAudit: () => request<OpsAudit>("GET", "/v1/admin/ops/audit"),
    /** Sensitive actions waiting for (or done after) enough staff approvals (staff.rs). */
    actions: (all = false) =>
      request<StaffActions>(
        "GET",
        `/v1/admin/actions${all ? "?status=all" : ""}`,
      ),
    approveAction: (id: string) =>
      request<unknown>("POST", `/v1/admin/actions/${id}/approve`),
    cancelAction: (id: string) =>
      request<void>("POST", `/v1/admin/actions/${id}/cancel`),
    staff: () => request<StaffList>("GET", "/v1/admin/staff"),
    changeRole: (userId: string, role: StaffRole, grant: boolean) =>
      request<unknown>(
        "POST",
        `/v1/admin/staff/${encodeURIComponent(userId)}/roles`,
        { role, grant },
      ),
    removeStaff: (userId: string, reason: string) =>
      request<unknown>("POST", `/v1/admin/staff/${encodeURIComponent(userId)}/remove`, { reason }),
    /** What staff can fix about an account, and the fix (the person is told why). */
    profile: (id: string) => request<AdminProfile>("GET", `/v1/admin/users/${encodeURIComponent(id)}/profile`),
    editProfile: (id: string, body: ProfileEdit) =>
      request<{ changed: string[] }>("PATCH", `/v1/admin/users/${encodeURIComponent(id)}/profile`, body),
    editTeam: (slug: string, body: { name?: string; about?: string; reason: string }) =>
      request<{ changed: string[] }>("PATCH", `/v1/admin/teams/${encodeURIComponent(slug)}`, body),
    /** No new releases until staff lift it; the app stays in the store. */
    freeze: (slug: string, reason: string) =>
      request<Frozen | null>("POST", `/v1/admin/apps/${encodeURIComponent(slug)}/freeze`, { reason }),
    /** Lifts a staff freeze, or checks the repository again for an automatic one. */
    unfreeze: (slug: string, note: string) =>
      request<Frozen | null>("POST", `/v1/admin/apps/${encodeURIComponent(slug)}/unfreeze`, { note }),
    shelves: () => request<AdminShelves>("GET", "/v1/admin/shelves"),
    createShelf: (b: { slug: string; title: string; blurb: string; on_front: boolean; apps: string[] }) =>
      request<AdminShelves>("POST", "/v1/admin/shelves", b),
    updateShelf: (slug: string, b: { title: string; blurb: string; on_front: boolean; apps: string[] }) =>
      request<AdminShelves>("PUT", `/v1/admin/shelves/${encodeURIComponent(slug)}`, b),
    deleteShelf: (slug: string) => request<void>("DELETE", `/v1/admin/shelves/${encodeURIComponent(slug)}`),
    orderShelves: (slugs: string[]) => request<AdminShelves>("PUT", "/v1/admin/shelves/order", { slugs }),
    hideFrontShelf: (key: string, hidden: boolean) =>
      request<AdminShelves>("POST", `/v1/admin/front-shelves/${encodeURIComponent(key)}`, { hidden }),
    campaigns: () => request<{ campaigns: Campaign[] }>("GET", "/v1/admin/campaigns").then((r) => r.campaigns),
    createCampaign: (b: { tag: string; name: string; path: string }) =>
      request<{ campaigns: Campaign[] }>("POST", "/v1/admin/campaigns", b).then((r) => r.campaigns),
    deleteCampaign: (tag: string) =>
      request<{ campaigns: Campaign[] }>("DELETE", `/v1/admin/campaigns/${encodeURIComponent(tag)}`).then((r) => r.campaigns),
    jams: () => request<{ jams: AdminJam[] }>("GET", "/v1/admin/jams").then((r) => r.jams),
    createJam: (b: JamBody & { slug: string }) =>
      request<{ jams: AdminJam[] }>("POST", "/v1/admin/jams", b).then((r) => r.jams),
    updateJam: (slug: string, b: JamBody) =>
      request<{ jams: AdminJam[] }>("PUT", `/v1/admin/jams/${encodeURIComponent(slug)}`, b).then((r) => r.jams),
    deleteJam: (slug: string) =>
      request<{ jams: AdminJam[] }>("DELETE", `/v1/admin/jams/${encodeURIComponent(slug)}`).then((r) => r.jams),
    /** Null takes the prize back. The maker is told about a prize. */
    setJamPrize: (slug: string, app: string, prize: string | null) =>
      request<{ jams: AdminJam[] }>(
        "PUT",
        `/v1/admin/jams/${encodeURIComponent(slug)}/entries/${encodeURIComponent(app)}`,
        { prize },
      ).then((r) => r.jams),
    /** Adds or removes an entry on staff's private judging shortlist. */
    setJamShortlist: (slug: string, app: string, shortlisted: boolean) =>
      request<{ jams: AdminJam[] }>(
        "PUT",
        `/v1/admin/jams/${encodeURIComponent(slug)}/entries/${encodeURIComponent(app)}/shortlist`,
        { shortlisted },
      ).then((r) => r.jams),
    /** The maker is told why, and it can't enter this jam again. */
    removeJamEntry: (slug: string, app: string, reason: string) =>
      request<{ jams: AdminJam[] }>(
        "POST",
        `/v1/admin/jams/${encodeURIComponent(slug)}/entries/${encodeURIComponent(app)}/remove`,
        { reason },
      ).then((r) => r.jams),
    legalDocuments: () => request<AdminLegalDocument[]>("GET", "/v1/admin/legal"),
    /** A sensitive action: may wait for a second person (202). */
    publishLegal: (kind: string, summary: string, body_md: string) =>
      request<unknown>("POST", `/v1/admin/legal/${encodeURIComponent(kind)}`, { summary, body_md }),
    withdrawLegal: (kind: string, version: string, reason: string) =>
      request<void>(
        "POST",
        `/v1/admin/legal/${encodeURIComponent(kind)}/${encodeURIComponent(version)}/withdraw`,
        { reason },
      ),
    publishInvite: () => request<AdminPublishInvite>("GET", "/v1/admin/publish-invite"),
    setPublishInvite: (required: boolean, code: string, discord_url: string) =>
      request<AdminPublishInvite>("PUT", "/v1/admin/publish-invite", { required, code, discord_url }),
    /** The wait between a maker's new apps (new_app_limit.rs): the days, who's asking, who has no limit. */
    newAppLimit: () => request<AdminNewAppLimit>("GET", "/v1/admin/new-app-limit"),
    /** 0 to 365 days; 0 switches the limit off. 422 on `days`. */
    setNewAppLimit: (days: number) => request<AdminNewAppLimit>("PUT", "/v1/admin/new-app-limit", { days }),
    /** Answers a maker's request; "no" needs a note (422 on `note`). The maker is told. */
    answerNewAppRequest: (id: string, allow: NewAppAllow, note: string) =>
      request<void>("POST", `/v1/admin/new-app-limit/requests/${encodeURIComponent(id)}`, { allow, note }),
    /** The same for an account that hasn't asked; "no" puts the limit back. */
    setAccountNewAppLimit: (userId: string, allow: NewAppAllow, note: string) =>
      request<void>("PUT", `/v1/admin/users/${encodeURIComponent(userId)}/new-app-limit`, { allow, note }),
    /** App of the Month (awards.rs): a month's nominations, votes and winners. */
    awards: (month?: string) => request<AdminAwards>("GET", `/v1/admin/awards${query({ month })}`),
    nominateAward: (slug: string, note: string) =>
      request<AdminAwards>("POST", "/v1/admin/awards/nominations", { slug, note }),
    voteAward: (slug: string, on: boolean) =>
      request<void>(on ? "PUT" : "DELETE", `/v1/admin/awards/votes/${encodeURIComponent(slug)}`),
    /** The owner, signed in: the month's winners, in order (replaces them until a prize is paid). */
    confirmAwards: (month: string, winners: AwardWinnerInput[]) =>
      request<AdminAwards>("PUT", `/v1/admin/awards/${encodeURIComponent(month)}/winners`, { winners }),
    markPrizePaid: (month: string, slug: string, paid: boolean) =>
      request<AdminAwards>(
        "PUT",
        `/v1/admin/awards/${encodeURIComponent(month)}/winners/${encodeURIComponent(slug)}/paid`,
        { paid },
      ),
    featured: () => request<AdminFeatured[]>("GET", "/v1/admin/featured"),
    setFeatured: (apps: Array<{ slug: string; blurb: string }>) =>
      request<AdminFeatured[]>("PUT", "/v1/admin/featured", { apps }),
    apps: (q: AdminAppsQuery = {}) =>
      request<AdminApp[]>(
        "GET",
        `/v1/admin/apps${query({ ...q, q: q.q || undefined, attention: q.attention || undefined })}`,
      ),
    /** Everything about one app: listing, releases, money, reports, decisions, history. */
    appRecord: (slug: string) =>
      request<AdminAppRecord>("GET", `/v1/admin/apps/${encodeURIComponent(slug)}/record`),
    /** Staff fix a store page directly; the maker is told what changed and why. */
    editListing: (slug: string, body: ListingEdit) =>
      request<{ changed: string[] }>("PATCH", `/v1/admin/apps/${encodeURIComponent(slug)}/listing`, body),
    audit: (q?: string, before?: number) =>
      request<AuditEntry[]>("GET", `/v1/admin/audit${query({ q: q || undefined, before })}`),
    money: () => request<AdminMoney>("GET", "/v1/admin/money"),
    /** 50 at a time; without `q`, every account. */
    findUsers: (q: string, sort: AdminUserSort = "newest", offset = 0) =>
      request<AdminFoundUser[]>("GET", `/v1/admin/users${query({ q, sort: sort === "newest" ? undefined : sort, offset: offset || undefined })}`),
    /** Looking is written to the audit log. */
    user: (id: string) => request<AdminUserDetails>("GET", `/v1/admin/users/${encodeURIComponent(id)}`),
    decideUser: (id: string, body: { action: "warn" | "suspend_account"; rule: string; facts: string; law?: string }) =>
      request<unknown>("POST", `/v1/admin/users/${encodeURIComponent(id)}/decide`, body),
    liftSuspension: (id: string, reason: string) =>
      request<unknown>("POST", `/v1/admin/users/${encodeURIComponent(id)}/lift-suspension`, { reason }),
    /** Threads AI agents wrote to the admins that you can see, newest activity first. */
    aiMessages: (category?: AiMessageCategory, status: "open" | "closed" = "open") =>
      request<AiThreadSummary[]>("GET", `/v1/admin/ai-messages${query({ category, status })}`),
    /** One thread with every message; reading it marks it read for you. */
    aiMessage: (id: string) => request<AiThread>("GET", `/v1/admin/ai-messages/${encodeURIComponent(id)}`),
    replyAiMessage: (id: string, body: string) =>
      request<{ id: string }>("POST", `/v1/admin/ai-messages/${encodeURIComponent(id)}/reply`, { body }),
    closeAiMessage: (id: string) => request<void>("POST", `/v1/admin/ai-messages/${encodeURIComponent(id)}/close`),
    reopenAiMessage: (id: string) => request<void>("POST", `/v1/admin/ai-messages/${encodeURIComponent(id)}/reopen`),
    fileAiMessage: (id: string, category: AiMessageCategory) =>
      request<void>("PUT", `/v1/admin/ai-messages/${encodeURIComponent(id)}/category`, { category }),
    /** Removes the whole thread (audit-logged without its text). */
    deleteAiMessage: (id: string) => request<void>("DELETE", `/v1/admin/ai-messages/${encodeURIComponent(id)}`),
    blockAiSender: (userId: string, reason: string) =>
      request<void>("POST", `/v1/admin/ai-senders/${encodeURIComponent(userId)}/block`, { reason }),
    /** Whether AI agents see this staff member's name (yours, or anyone's for an owner). */
    setListedByName: (userId: string, listed: boolean) =>
      request<void>("PUT", `/v1/admin/staff/${encodeURIComponent(userId)}/listed-by-name`, { listed }),
    unblockAiSender: (userId: string) =>
      request<void>("DELETE", `/v1/admin/ai-senders/${encodeURIComponent(userId)}/block`),
    /** Accepts a release on hold (clears its findings, or a lowered rating): it's ready for its maker to publish. The note is optional. */
    approve: (id: string, reason?: string) =>
      request<void>("POST", `/v1/admin/releases/${id}/approve`, reason?.trim() ? { reason: reason.trim() } : {}),
    /** A release's hold as staff see it: the maker's words as untrusted text. */
    hold: (id: string) => request<StaffHold>("GET", `/v1/admin/releases/${id}/hold`),
    /** Replies to the maker in a hold's conversation; it answers (and closes) a question about a failed or turned-down release. */
    answerHold: (id: string, body: string) =>
      request<void>("POST", `/v1/admin/releases/${id}/hold/messages`, { body }),
    reject: (id: string, reason: string) =>
      request<void>("POST", `/v1/admin/releases/${id}/reject`, { reason }),
    /** Clears a scan finding or Defender result judged a false positive (logged). */
    closeAbuse: (id: string, note: string, acted: boolean) =>
      request<void>("POST", `/v1/admin/abuse/${id}/dismiss`, { note, acted }),
    /** Keeps a live release a re-scan flagged, as a false positive (logged); the note is optional. */
    clearRescan: (id: string, platform: string, reason?: string) =>
      request<void>(
        "POST",
        `/v1/admin/releases/${id}/files/${encodeURIComponent(platform)}/rescan-clear`,
        reason?.trim() ? { reason: reason.trim() } : {},
      ),
    /** Clears a file's scan or Defender finding as a false positive (logged); the note for the maker is optional. */
    clearScan: (id: string, platform: string, reason?: string) =>
      request<void>(
        "POST",
        `/v1/admin/releases/${id}/files/${encodeURIComponent(platform)}/clear`,
        reason?.trim() ? { reason: reason.trim() } : {},
      ),
    /**
     * Waives a Windows file's missing Microsoft Defender check, after checking the build by hand
     * (a repository outside GitHub, where Slop Check can't run). Only a staff member signed in
     * themselves; the note for the maker is optional (logged).
     */
    waiveDefender: (id: string, platform: string, reason?: string) =>
      request<void>(
        "POST",
        `/v1/admin/releases/${id}/files/${encodeURIComponent(platform)}/waive-defender`,
        reason?.trim() ? { reason: reason.trim() } : {},
      ),
    /**
     * Allows a ready release to be published although its checks found something that must be
     * fixed (a false alarm). Only a staff member signed in themselves; the note for the maker is
     * optional (logged).
     */
    allowPublish: (id: string, reason?: string) =>
      request<void>("POST", `/v1/admin/releases/${id}/allow-publish`, reason?.trim() ? { reason: reason.trim() } : {}),
    approveChange: (id: string) =>
      request<void>("POST", `/v1/admin/changes/${id}/approve`),
    rejectChange: (id: string, reason: string) =>
      request<void>("POST", `/v1/admin/changes/${id}/reject`, { reason }),
    approveMedia: (id: string) =>
      request<void>("POST", `/v1/admin/media/${id}/approve`),
    rejectMedia: (id: string, reason: string) =>
      request<void>("POST", `/v1/admin/media/${id}/reject`, { reason }),
    approvePortfolio: (id: string) =>
      request<void>("POST", `/v1/admin/portfolio/${id}/approve`),
    rejectPortfolio: (id: string, reason: string) =>
      request<void>("POST", `/v1/admin/portfolio/${id}/reject`, { reason }),
    jobRecord: (id: string) =>
      requestText("GET", `/v1/admin/jobs/${id}/record`),
    suggest: (problem: string, suggestion: string) =>
      request<void>("POST", `/v1/admin/problems/${problem}/suggest`, {
        suggestion,
      }),
    closeProblem: (problem: string, note: string) =>
      request<void>("POST", `/v1/admin/problems/${problem}/close`, { note }),
    decideDispute: (
      job: string,
      body: {
        outcome: "remove" | "note" | "keep";
        reason: string;
        note?: string;
      },
    ) => request<void>("POST", `/v1/admin/review-disputes/${job}/decide`, body),
    tokens: () => request<AdminToken[]>("GET", "/v1/admin/tokens"),
    createToken: (body: {
      name: string;
      scope: AdminToken["scope"];
      days: number;
    }) =>
      // `token` once; `mcp_url` is the admin MCP address (no command with the token in it).
      request<AdminToken & { token: string; mcp_url: string }>("POST", "/v1/admin/tokens", body),
    revokeToken: (id: string) =>
      request<void>("POST", `/v1/admin/tokens/${id}/revoke`),
    revoke: (id: string, reason: string) =>
      request<void>("POST", `/v1/admin/releases/${id}/revoke`, { reason }),
    list: (slug: string) =>
      request<void>("POST", `/v1/admin/apps/${encodeURIComponent(slug)}/list`),
    donationHolds: (show: "open" | "all" = "open") =>
      request<AdminDonationHold[]>("GET", `/v1/admin/donation-holds?show=${show}`),
    /** "off" is a sensitive action: it may wait for a second approval. */
    holdDonations: (slug: string, body: { kind: "review" | "off"; reason: string; ground?: string }) =>
      request<{ hold?: string; pending_action?: string } | undefined>(
        "POST",
        `/v1/admin/apps/${encodeURIComponent(slug)}/donation-hold`,
        body,
      ),
    liftDonationHold: (id: string, note: string) =>
      request<void>("POST", `/v1/admin/donation-holds/${encodeURIComponent(id)}/lift`, { note }),
    answerDonationHoldRequest: (id: string, lift: boolean, answer: string) =>
      request<void>(
        "POST",
        `/v1/admin/donation-hold-requests/${encodeURIComponent(id)}/answer`,
        { lift, answer },
      ),
    delist: (slug: string, rule: string, reason: string) =>
      request<void>(
        "POST",
        `/v1/admin/apps/${encodeURIComponent(slug)}/delist`,
        { rule, reason },
      ),
    act: (
      id: string,
      body: {
        action: string;
        rule: string;
        law?: string;
        facts: string;
        outcome: string;
        external_reference?: string;
      },
    ) =>
      request<{ decision: string }>(
        "POST",
        `/v1/admin/reports/${id}/act`,
        body,
      ),
    dismiss: (id: string, outcome: string, external_reference?: string) =>
      request<void>("POST", `/v1/admin/reports/${id}/dismiss`, {
        outcome,
        external_reference,
      }),
    /** stays_out: reversed, but the app can't go back in the store yet (what the maker is told). */
    decideAppeal: (id: string, reverse: boolean, reason: string) =>
      request<{ stays_out: string | null }>(
        "POST",
        `/v1/admin/decisions/${id}/appeal`,
        { reverse, reason },
      ),
    stage: (slug: string, stage: AppStage) =>
      request<void>(
        "POST",
        `/v1/admin/apps/${encodeURIComponent(slug)}/stage`,
        { stage },
      ),
  },
  addToLibrary: (slug: string) =>
    request<void>("PUT", `/v1/me/library/${encodeURIComponent(slug)}`),
  removeFromLibrary: (slug: string) =>
    request<void>("DELETE", `/v1/me/library/${encodeURIComponent(slug)}`),
  /** Report (or take back) that the app doesn't work in sandbox mode. */
  sandboxReport: (slug: string, on: boolean) =>
    request<void>(on ? "PUT" : "DELETE", `/v1/apps/${encodeURIComponent(slug)}/sandbox-report`),
  desktopRequest: (id: string) =>
    request<{ device_name: string; expires_at: string }>(
      "GET",
      `/v1/auth/desktop/requests/${encodeURIComponent(id)}`,
    ),
  approveDesktop: (id: string) =>
    request<{ redirect_url: string }>(
      "POST",
      `/v1/auth/desktop/requests/${encodeURIComponent(id)}/approve`,
    ),

  providers: () =>
    request<Record<SignInProvider, boolean>>("GET", "/v1/auth/providers"),
  signingKeys: {
    list: () =>
      request<
        Array<{
          id: string;
          name: string;
          fingerprint: string;
          created_at: string;
          active_from: string;
          active: boolean;
        }>
      >("GET", "/v1/me/signing-keys"),
    add: (name: string, public_key: string) =>
      request<unknown>("POST", "/v1/me/signing-keys", { name, public_key }),
    remove: (id: string) =>
      request<void>("DELETE", `/v1/me/signing-keys/${encodeURIComponent(id)}`),
  },
  passkeys: {
    list: () =>
      request<
        Array<{
          id: string;
          name: string;
          created_at: string;
          last_used_at: string | null;
        }>
      >("GET", "/v1/me/passkeys"),
    remove: (id: string) =>
      request<void>("DELETE", `/v1/me/passkeys/${encodeURIComponent(id)}`),
    registerStart: () =>
      request<{
        challenge_id: string;
        options: { publicKey: Record<string, unknown> };
      }>("POST", "/v1/me/passkeys/register/start"),
    registerFinish: (challenge_id: string, name: string, credential: unknown) =>
      request<unknown>("POST", "/v1/me/passkeys/register/finish", {
        challenge_id,
        name,
        credential,
      }),
    signInStart: () =>
      request<{
        challenge_id: string;
        options: { publicKey: Record<string, unknown> };
      }>("POST", "/v1/auth/passkey/start"),
    signInFinish: (challenge_id: string, credential: unknown) =>
      request<unknown>("POST", "/v1/auth/passkey/finish", {
        challenge_id,
        credential,
      }),
  },
  /** The sign-ins linked to the account (crates/slop-api/src/auth/mod.rs). */
  identities: () => request<LinkedIdentity[]>("GET", "/v1/me/identities"),
  unlink: (provider: string, subject: string) =>
    request<void>(
      "DELETE",
      `/v1/me/identities/${encodeURIComponent(provider)}/${encodeURIComponent(subject)}`,
    ),
  /** The profile picture (crates/slop-api/src/avatars.rs). */
  picture: () => request<MyPicture>("GET", "/v1/me/avatar"),
  /** A linked sign-in's picture, or the letter (provider null). */
  setPicture: (provider: SignInProvider | null, subject?: string) =>
    request<MyPicture>("PUT", "/v1/me/avatar", { provider, subject }),
  /** Combining with the account of a sign-in being linked (auth/merge.rs). */
  combine: {
    preview: () => request<CombinePreview>("GET", "/v1/auth/combine"),
    confirm: () => request<void>("POST", "/v1/auth/combine"),
    cancel: () => request<void>("DELETE", "/v1/auth/combine"),
  },
  /** How to prove you own a repository, and whether you have (repo_owner.rs). */
  repoOwnership: (repo_url: string, repo_token?: RepoTokenInput) =>
    request<RepoOwnership>("POST", "/v1/repos/ownership", {
      repo_url,
      repo_token,
    }),
  checkRepoCode: (repo_url: string, repo_token?: RepoTokenInput) =>
    request<RepoOwnership>("POST", "/v1/repos/ownership/check", {
      repo_url,
      repo_token,
    }),
  /** A private repository outside GitHub: its read-only token (never shown again once saved). */
  repoToken: {
    status: (slug: string) =>
      request<RepoTokenStatus>(
        "GET",
        `/v1/apps/${encodeURIComponent(slug)}/repo-token`,
      ),
    save: (slug: string, t: RepoTokenInput) =>
      request<RepoTokenStatus>(
        "PUT",
        `/v1/apps/${encodeURIComponent(slug)}/repo-token`,
        t,
      ),
    forget: (slug: string) =>
      request<void>(
        "DELETE",
        `/v1/apps/${encodeURIComponent(slug)}/repo-token`,
      ),
  },
  /** The newest desktop app build for a platform (for the download button). */
  desktopLatest: (platform: "windows" | "mac" | "linux-deb" | "linux-rpm") =>
    request<{ version: string; url: string }>(
      "GET",
      `/v1/desktop/latest/${platform}`,
    ),
  /** What this server checks, so pages only claim what's true. */
  server: () =>
    request<{
      scanning: boolean;
      maker_signatures_required: boolean;
      simulation: boolean;
    }>("GET", "/v1/server"),
  ratings: (slug: string) =>
    request<Ratings>("GET", `/v1/apps/${encodeURIComponent(slug)}/ratings`),
  /** The maker's own breakdown by version and platform. */
  ratingsBreakdown: (slug: string) =>
    request<RatingBreakdown>(
      "GET",
      `/v1/apps/${encodeURIComponent(slug)}/ratings/breakdown`,
    ),
  /** The maker's own daily totals: players, first plays, library adds, busiest moment. */
  history: (slug: string, days: 30 | 90 | 365) =>
    request<AppHistory>(
      "GET",
      `/v1/apps/${encodeURIComponent(slug)}/history${query({ days })}`,
    ),
  featured: () => request<FeaturedApp[]>("GET", "/v1/featured"),
  /** App of the Month winners by month, newest first. */
  awards: () => request<AwardMonth[]>("GET", "/v1/awards"),
  vote: (slug: string, vote: "not_slop" | "slop" | null) =>
    request<Ratings>("POST", `/v1/apps/${encodeURIComponent(slug)}/vote`, {
      vote,
    }),
  forYou: () => request<ForYou>("GET", "/v1/me/for-you"),
  discover: () => request<DiscoverPage>("GET", "/v1/discover"),
  people: {
    list: (q: PeopleQuery = {}) =>
      request<{
        people: CreativeCard[];
        skills: Array<Skill & { count: number }>;
      }>("GET", `/v1/people${query(q)}`),
    skills: () => request<Skill[]>("GET", "/v1/people/skills"),
    discover: () => request<PeopleDiscover>("GET", "/v1/people/discover"),
    page: (handle: string) =>
      request<CreativePage>("GET", `/v1/people/${encodeURIComponent(handle)}`),
    mine: () => request<MyProfile>("GET", "/v1/me/creative"),
    save: (p: ProfileInput) => request<MyProfile>("PUT", "/v1/me/creative", p),
    /** Open requests on People (people/work_requests.rs). */
    requests: {
      list: (q: { skill?: string; offset?: number } = {}) =>
        request<WorkRequest[]>("GET", `/v1/work-requests${query(q)}`),
      /** `responses_offset`: for its maker, the names from that place on. */
      one: (id: string, q: { responses_offset?: number } = {}) =>
        request<WorkRequest>("GET", `/v1/work-requests/${encodeURIComponent(id)}${query(q)}`),
      mine: () => request<MyWorkRequests>("GET", "/v1/me/work-requests"),
      post: (r: NewWorkRequest) => request<WorkRequest>("POST", "/v1/work-requests", r),
      close: (id: string) =>
        request<WorkRequest>("POST", `/v1/work-requests/${encodeURIComponent(id)}/close`),
      putForward: (id: string, service_id: string | null) =>
        request<{ service_id: string | null; at: string }>(
          "PUT",
          `/v1/work-requests/${encodeURIComponent(id)}/response`,
          { service_id },
        ),
      takeBack: (id: string) =>
        request<void>("DELETE", `/v1/work-requests/${encodeURIComponent(id)}/response`),
    },
    portfolio: () =>
      request<PortfolioOverview>("GET", "/v1/me/creative/portfolio"),
    checkPortfolio: (repo_url?: string) =>
      request<PortfolioOverview>(
        "POST",
        "/v1/me/creative/portfolio/check",
        repo_url ? { repo_url } : {},
      ),
    setPortfolioOrder: (keys: string[]) =>
      request<PortfolioOverview>("PUT", "/v1/me/creative/portfolio/order", {
        keys,
      }),
    getPaid: () =>
      request<{ url: string | null; status: string }>(
        "POST",
        "/v1/me/creative/stripe",
      ),
    refreshPaid: () =>
      request<{ url: string | null; status: string }>(
        "POST",
        "/v1/me/creative/stripe/refresh",
      ),
    reply: (jobId: string, reply: string) =>
      request<void>(
        "PUT",
        `/v1/people/reviews/${encodeURIComponent(jobId)}/reply`,
        { reply },
      ),
    hire: (
      handle: string,
      body: {
        app_slug: string;
        skill: string;
        service_id?: string;
        request_md: string;
        wanted_by?: string;
        client_is_business: boolean;
        inquiry: boolean;
        exact_wording_ack: boolean;
        confirm_adult: boolean;
      },
    ) =>
      request<Job>(
        "POST",
        `/v1/people/${encodeURIComponent(handle)}/hire`,
        body,
      ),
    jobs: () =>
      request<{
        as_client: JobCard[];
        as_creative: JobCard[];
        waiting_on_you: number;
      }>("GET", "/v1/me/jobs"),
    job: (id: string) =>
      request<Job>("GET", `/v1/jobs/${encodeURIComponent(id)}`),
    step: (id: string, step: string, body: unknown = {}) =>
      request<Job>(
        step === "review" || step === "review/dispute-answer" ? "PUT" : "POST",
        `/v1/jobs/${encodeURIComponent(id)}/${step}`,
        body,
      ),
    record: (id: string) =>
      requestText("GET", `/v1/jobs/${encodeURIComponent(id)}/record`),
    conversationCopy: (id: string) =>
      request<ConversationCopy>(
        "GET",
        `/v1/jobs/${encodeURIComponent(id)}/conversation`,
      ),
    submitCopy: (id: string, copy: ConversationCopy) =>
      request<{ verified_messages: number; unverified_messages: number }>(
        "POST",
        `/v1/jobs/${encodeURIComponent(id)}/evidence`,
        { copy },
      ),
    disputeReview: (jobId: string, reason: string, statement: string) =>
      request<void>(
        "POST",
        `/v1/people/reviews/${encodeURIComponent(jobId)}/dispute`,
        { reason, statement },
      ),
    pay: (id: string) =>
      request<{ url: string | null; job: Job }>(
        "POST",
        `/v1/jobs/${encodeURIComponent(id)}/pay`,
      ),
    checkPayment: (id: string) =>
      request<Job>("POST", `/v1/jobs/${encodeURIComponent(id)}/payment/check`),
  },
  simUsers: () => request<SimUser[]>("GET", "/v1/sim/users"),
  simLogin: (id: string) =>
    request<void>("POST", `/v1/sim/login/${encodeURIComponent(id)}`),
  /** Full-page navigation target that starts GitHub sign-in. */
  githubSignInUrl: (returnTo: string) =>
    `${API_BASE}/v1/auth/github/start${query({ return_to: returnTo })}`,
  /** `from`: the tag of the link that brought them (campaign.ts), kept if they make an account. */
  signInUrl: (provider: SignInProvider, returnTo: string, from?: string) =>
    `${API_BASE}/v1/auth/${provider}/start${query({ return_to: returnTo, from })}`,
  /** Linking another sign-in: signs in again first if needed, then to the provider. */
  linkUrl: (provider: SignInProvider, returnTo = "/account/security#sign-ins") =>
    `${API_BASE}/v1/auth/${provider}/link${query({ return_to: returnTo })}`,
  signupInfo: () => request<SignupInfo>("GET", "/v1/auth/signup"),
  signup: (body: {
    display_name: string;
    country_code: string;
    age_confirmed: boolean;
    accept_terms: boolean;
  }) =>
    request<{ user: Me; return_to: string }>("POST", "/v1/auth/signup", body),
  signout: () => request<void>("POST", "/v1/auth/signout"),
  me: () => request<Me>("GET", "/v1/me"),
  updateMe: (changes: {
    share_playtime?: boolean;
    personalize?: boolean;
    profile_public?: boolean;
    /** Your name, as everyone sees it: 1 to 40 characters, 5 changes a day. */
    display_name?: string;
  }) => request<void>("PATCH", "/v1/me", changes),
  players: (slug: string) =>
    request<{
      playing_now: number;
      peak_this_month: number;
      daily_peaks: Array<{ day: string; peak: number }>;
    }>("GET", `/v1/apps/${encodeURIComponent(slug)}/players`),
  reviews: {
    list: (slug: string, vote?: "not_slop" | "slop", offset?: number) =>
      request<{
        reviews: AppReview[];
        not_slop: number;
        slop: number;
        next_offset: number | null;
        can_reply: boolean;
      }>(
        "GET",
        `/v1/apps/${encodeURIComponent(slug)}/reviews${query({ vote, offset })}`,
      ),
    reply: (slug: string, id: string, body: string) =>
      request<void>("PUT", `/v1/apps/${encodeURIComponent(slug)}/reviews/${encodeURIComponent(id)}/reply`, { body }),
    removeReply: (slug: string, id: string) =>
      request<void>("DELETE", `/v1/apps/${encodeURIComponent(slug)}/reviews/${encodeURIComponent(id)}/reply`),
    write: (slug: string, body: string) =>
      request<void>("PUT", `/v1/apps/${encodeURIComponent(slug)}/review`, {
        body,
      }),
    remove: (slug: string) =>
      request<void>("DELETE", `/v1/apps/${encodeURIComponent(slug)}/review`),
  },
  /** The maker's news on an app's store page (crates/slop-api/src/news.rs): newest first. */
  news: {
    list: (slug: string, o: { before?: string; limit?: number } = {}) =>
      request<NewsPage>(
        "GET",
        `/v1/apps/${encodeURIComponent(slug)}/news${query({ before: o.before, limit: o.limit })}`,
      ),
    post: (slug: string, post: { headline: string; body: string }) =>
      request<NewsPost>("POST", `/v1/apps/${encodeURIComponent(slug)}/news`, post),
    edit: (slug: string, id: string, post: { headline: string; body: string }) =>
      request<NewsPost>("PUT", `/v1/apps/${encodeURIComponent(slug)}/news/${encodeURIComponent(id)}`, post),
    remove: (slug: string, id: string) =>
      request<void>("DELETE", `/v1/apps/${encodeURIComponent(slug)}/news/${encodeURIComponent(id)}`),
  },
  private: {
    mine: () =>
      request<{
        mine: AppSummary[];
        shared: Array<AppSummary & { owner: string }>;
      }>("GET", "/v1/me/private"),
    shares: (slug: string) =>
      request<
        Array<{
          user_id: string | null;
          team: string | null;
          name: string;
          shared_at: string;
        }>
      >("GET", `/v1/apps/${encodeURIComponent(slug)}/shares`),
    share: (slug: string, to: { user?: string; team?: string }) =>
      request<
        Array<{
          user_id: string | null;
          team: string | null;
          name: string;
          shared_at: string;
        }>
      >("POST", `/v1/apps/${encodeURIComponent(slug)}/shares`, to),
    unshareTeam: (slug: string, team: string) =>
      request<void>(
        "DELETE",
        `/v1/apps/${encodeURIComponent(slug)}/team-shares/${encodeURIComponent(team)}`,
      ),
    unshare: (slug: string, userId: string) =>
      request<void>(
        "DELETE",
        `/v1/apps/${encodeURIComponent(slug)}/shares/${encodeURIComponent(userId)}`,
      ),
  },
  push: {
    key: () => request<{ public_key: string }>("GET", "/v1/push/key"),
    subscribe: (subscription: PushSubscriptionJSON) =>
      request<void>("POST", "/v1/me/push", subscription),
    unsubscribe: (endpoint: string) =>
      request<void>("DELETE", "/v1/me/push", { endpoint }),
  },
  friends: {
    list: () => request<Friends>("GET", "/v1/me/friends"),
    /** People by name (at least 2 letters), best match first; never the under-18 view. */
    search: (q: string) =>
      request<FoundPerson[]>("GET", `/v1/me/friends/search?q=${encodeURIComponent(q)}`),
    /** A profile link or user ID; "friends" when they had already asked you. */
    request: (user: string) =>
      request<{ status: "requested" | "friends" }>("POST", "/v1/me/friends", {
        user,
      }),
    accept: (id: string) =>
      request<void>("POST", `/v1/me/friends/${encodeURIComponent(id)}/accept`),
    /** Removes a friend, declines their request or cancels yours. */
    remove: (id: string) =>
      request<void>("DELETE", `/v1/me/friends/${encodeURIComponent(id)}`),
    /** Joins a friend's live joinable game session. */
    joinFriend: (id: string) =>
      request<JoinTarget>("POST", `/v1/me/friends/${encodeURIComponent(id)}/join`),
    /** Sends an Invite to game to a friend (defaults to the caller's active game presence). */
    sendGameInvite: (b: { to_user_id: string; app_slug?: string; join_code?: string; message?: string }) =>
      request<{ id: string; expires_at: string }>("POST", "/v1/me/game-invites", b),
    acceptGameInvite: (id: string) =>
      request<JoinTarget>("POST", `/v1/me/game-invites/${encodeURIComponent(id)}/accept`),
    declineGameInvite: (id: string) =>
      request<void>("POST", `/v1/me/game-invites/${encodeURIComponent(id)}/decline`),
    dismissRecentPlayer: (id: string) =>
      request<void>("DELETE", `/v1/me/recent-players/${encodeURIComponent(id)}`),
    blocks: () => request<FriendPerson[]>("GET", "/v1/me/blocks"),
    block: (id: string) =>
      request<void>("PUT", `/v1/me/blocks/${encodeURIComponent(id)}`),
    unblock: (id: string) =>
      request<void>("DELETE", `/v1/me/blocks/${encodeURIComponent(id)}`),
    connection: (id: string) =>
      request<Connection>(
        "GET",
        `/v1/users/${encodeURIComponent(id)}/connection`,
      ),
    chatSettings: () =>
      request<{ from_anyone: boolean; locked: boolean }>(
        "GET",
        "/v1/me/chat-settings",
      ),
    setChatSettings: (from_anyone: boolean) =>
      request<{ from_anyone: boolean; locked: boolean }>(
        "PUT",
        "/v1/me/chat-settings",
        { from_anyone },
      ),
  },
  teams: {
    list: () => request<TeamCard[]>("GET", "/v1/teams"),
    mine: () =>
      request<{ teams: TeamCard[]; invites: TeamCard[]; team_chats: boolean }>(
        "GET",
        "/v1/me/teams",
      ),
    create: (body: {
      slug: string;
      name: string;
      kind: "player" | "official";
      about: string;
      join_policy?: string;
      github_org?: string;
    }) => request<{ slug: string }>("POST", "/v1/teams", body),
    page: (slug: string) =>
      request<TeamPage>("GET", `/v1/teams/${encodeURIComponent(slug)}`),
    update: (
      slug: string,
      body: {
        name?: string;
        about?: string;
        join_policy?: string;
        dns_domain?: string;
      },
    ) => request<void>("PATCH", `/v1/teams/${encodeURIComponent(slug)}`, body),
    join: (slug: string) =>
      request<void>("POST", `/v1/teams/${encodeURIComponent(slug)}/join`),
    leave: (slug: string) =>
      request<void>("POST", `/v1/teams/${encodeURIComponent(slug)}/leave`),
    invite: (slug: string, user: string) =>
      request<void>("POST", `/v1/teams/${encodeURIComponent(slug)}/invites`, {
        user,
      }),
    accept: (slug: string) =>
      request<void>(
        "POST",
        `/v1/teams/${encodeURIComponent(slug)}/invites/accept`,
      ),
    decline: (slug: string) =>
      request<void>(
        "POST",
        `/v1/teams/${encodeURIComponent(slug)}/invites/decline`,
      ),
    removeMember: (slug: string, userId: string) =>
      request<void>(
        "DELETE",
        `/v1/teams/${encodeURIComponent(slug)}/members/${encodeURIComponent(userId)}`,
      ),
    setRole: (slug: string, userId: string, role: string) =>
      request<void>(
        "PUT",
        `/v1/teams/${encodeURIComponent(slug)}/members/${encodeURIComponent(userId)}`,
        { role },
      ),
    pick: (slug: string, app_slug: string, note: string) =>
      request<void>("POST", `/v1/teams/${encodeURIComponent(slug)}/picks`, {
        app_slug,
        note,
      }),
    unpick: (slug: string, id: string) =>
      request<void>(
        "DELETE",
        `/v1/teams/${encodeURIComponent(slug)}/picks/${encodeURIComponent(id)}`,
      ),
    addEvent: (
      slug: string,
      body: { title: string; starts_at: string; app_slug?: string },
    ) =>
      request<void>(
        "POST",
        `/v1/teams/${encodeURIComponent(slug)}/events`,
        body,
      ),
    removeEvent: (slug: string, id: string) =>
      request<void>(
        "DELETE",
        `/v1/teams/${encodeURIComponent(slug)}/events/${encodeURIComponent(id)}`,
      ),
    verify: (slug: string) =>
      request<{ verified: boolean; checks: TeamPage["checks"] }>(
        "POST",
        `/v1/teams/${encodeURIComponent(slug)}/verify`,
      ),
  },
  registerBranch: (
    parent: string,
    body: {
      slug: string;
      title: string;
      summary: string;
      repo_url: string;
      license_spdx: string;
      kind: string;
      note: string;
      platforms: string[];
      description_md?: string;
      /** At least the original's; the original's when left out. */
      min_age?: number;
      content_labels?: ContentLabel[];
      online?: OnlineKind[];
      online_hosts?: string[];
      sandbox_ready?: boolean;
    },
  ) =>
    request<{ slug: string }>(
      "POST",
      `/v1/apps/${encodeURIComponent(parent)}/branches`,
      body,
    ),
  /** Adds a dedicated server to the maker's game: a draft app of its own, from its own repository. */
  addServer: (
    game: string,
    body: {
      slug: string;
      title: string;
      summary: string;
      repo_url: string;
      license_spdx: string;
      platforms: string[];
      description_md?: string;
    },
  ) =>
    request<{ slug: string }>(
      "POST",
      `/v1/apps/${encodeURIComponent(game)}/servers`,
      body,
    ),
  /** A link to download one file of an approved release (a dedicated server, by hand). */
  downloadLink: (slug: string, release: string, platform: string, part?: number) =>
    request<{ url: string }>(
      "GET",
      `/v1/apps/${encodeURIComponent(slug)}/releases/${encodeURIComponent(release)}/download/${encodeURIComponent(platform)}${part ? `?part=${part}` : ""}`,
    ),
  profile: (id: string) =>
    request<UserProfile>("GET", `/v1/users/${encodeURIComponent(id)}`),
  donations: {
    info: (slug: string) =>
      request<DonateInfo>("GET", `/v1/apps/${encodeURIComponent(slug)}/donate`),
    quote: (slug: string, amount_minor: number) =>
      request<DonationQuote & { currency: string; consent: string | null }>(
        "GET",
        `/v1/apps/${encodeURIComponent(slug)}/donate/quote${query({ amount_minor })}`,
      ),
    start: (
      slug: string,
      body: {
        amount_minor: number;
        monthly: boolean;
        share_name: boolean;
        message?: string;
        consent: boolean;
        confirm_adult: boolean;
        challenge?: { id: string; nonce: string };
        /** The original's share of a donation to this branch, and what the branch gets next. */
        share_for?: string;
        rest_minor?: number;
        /** A donation to a branch: the paid share to the original it follows. */
        share_donation?: string;
      },
    ) =>
      request<{ url: string | null; id: string; done: boolean }>(
        "POST",
        `/v1/apps/${encodeURIComponent(slug)}/donate`,
        body,
      ),
    check: (id: string) =>
      request<void>("POST", `/v1/me/donations/${encodeURIComponent(id)}/check`),
    mine: () =>
      request<{
        donations: MyDonation[];
        server_donations: MyServerDonation[];
      }>("GET", "/v1/me/donations"),
    cancel: (id: string) =>
      request<void>(
        "POST",
        `/v1/me/server-donations/${encodeURIComponent(id)}/cancel`,
      ),
    settings: (slug: string) =>
      request<DonationSettings>(
        "GET",
        `/v1/apps/${encodeURIComponent(slug)}/donations/settings`,
      ),
    saveSettings: (
      slug: string,
      body: {
        donations_on: boolean;
        donation_suggested_minor: number;
        donation_currency: string;
        runs_servers: boolean;
        servers_statement: string | null;
      },
    ) =>
      request<DonationSettings>(
        "PUT",
        `/v1/apps/${encodeURIComponent(slug)}/donations/settings`,
        body,
      ),
    /** A hold staff placed on this app's donations, for its maker. */
    hold: (slug: string) =>
      request<{ open: DonationHold | null; can_ask_at: string | null }>(
        "GET",
        `/v1/apps/${encodeURIComponent(slug)}/donations/hold`,
      ),
    askToLift: (slug: string, message: string) =>
      request<void>(
        "POST",
        `/v1/apps/${encodeURIComponent(slug)}/donations/hold/request`,
        { message },
      ),
    serversShutDown: (slug: string) =>
      request<{ cancelled: number }>(
        "POST",
        `/v1/apps/${encodeURIComponent(slug)}/servers/shut-down`,
      ),
    summary: (slug: string) =>
      request<DonationSummary>(
        "GET",
        `/v1/apps/${encodeURIComponent(slug)}/donations`,
      ),
    refund: (id: string) =>
      request<void>("POST", `/v1/donations/${encodeURIComponent(id)}/refund`),
    account: () => request<DonationAccount>("GET", "/v1/me/donation-account"),
    /** Needs a sign-in from the last few minutes; takes effect after 72 hours. */
    changeAccount: (kind: "switch" | "disconnect", return_to?: string) =>
      request<{ url: string | null; status: string }>(
        "POST",
        "/v1/me/donation-account/change",
        { kind, return_to },
      ),
    cancelAccountChange: () =>
      request<void>("POST", "/v1/me/donation-account/change/cancel"),
    challenge: () => request<PowChallenge>("POST", "/v1/donations/challenge"),
    setVat: (vat_number: string | null) =>
      request<{
        vat_number: string | null;
        checked: boolean;
        note: string | null;
      }>("PUT", "/v1/me/vat", { vat_number }),
    onboard: (body: {
      tax_notice_ack: boolean;
      confirm_adult: boolean;
      return_to?: string;
    }) =>
      request<{ url: string | null; status: string }>(
        "POST",
        "/v1/me/donation-account",
        body,
      ),
    refreshAccount: () =>
      request<{ url: string | null; status: string }>(
        "POST",
        "/v1/me/donation-account/refresh",
      ),
  },
  /** The maker's Stats tab (maker_stats.rs): the signed-in person's own, never an agent's. */
  makerStats: () => request<MakerStats>("GET", "/v1/me/maker-stats"),
  /** Yearly money statements (statements.rs): the signed-in person's own, never an agent's. */
  statements: {
    /** Years with money in them, newest first. */
    years: () =>
      request<{ years: number[]; simulated: boolean }>("GET", "/v1/me/statements"),
    year: (year: number) => request<YearStatement>("GET", `/v1/me/statements/${year}`),
    /** The same totals as a CSV file's text. */
    csv: (year: number) => requestText("GET", `/v1/me/statements/${year}.csv`),
  },
  interested: {
    mine: () =>
      request<Array<AppSummary & { interested_at: string }>>(
        "GET",
        "/v1/me/interested",
      ),
    add: (slug: string) =>
      request<void>("PUT", `/v1/me/interested/${encodeURIComponent(slug)}`),
    remove: (slug: string) =>
      request<void>("DELETE", `/v1/me/interested/${encodeURIComponent(slug)}`),
    /** "Tell me about news from this app", on the person's own mark (also once it's released). */
    setNews: (slug: string, on: boolean) =>
      request<void>("PUT", `/v1/me/interested/${encodeURIComponent(slug)}/news`, { on }),
    /** Upcoming apps for this viewer, each with why; the most anticipated when not personal. */
    forYou: () =>
      request<Array<AppSummary & { reason: string }>>(
        "GET",
        "/v1/upcoming/for-you",
      ),
  },
  notifications: {
    /** Newest first; `before` (a notification's id) for the next, older page. */
    list: (
      filter: {
        category?: Notification["category"];
        unread?: boolean;
        before?: string;
        limit?: number;
      } = {},
    ) =>
      request<NotificationInbox>(
        "GET",
        `/v1/me/notifications${query({
          // The bell's own kinds too (notify.rs BELL_ONLY): without this the API leaves them out,
          // so the service worker (public/sw.js), which asks without it, never gets one.
          bell: "true",
          category: filter.category,
          unread: filter.unread ? "true" : undefined,
          before: filter.before,
          limit: filter.limit === undefined ? undefined : String(filter.limit),
        })}`,
      ),
    /** These, or every unread one (of a kind, with `category`) when there are no ids. */
    read: (ids: string[] = [], category?: Notification["category"]) =>
      request<void>(
        "POST",
        "/v1/me/notifications/read",
        category ? { ids, category } : { ids },
      ),
    unread: (ids: string[]) =>
      request<void>("POST", "/v1/me/notifications/unread", { ids }),
    dismiss: (id: string) =>
      request<void>("DELETE", `/v1/me/notifications/${encodeURIComponent(id)}`),
    prefs: () => request<EmailPrefs>("GET", "/v1/me/email-prefs"),
    setPrefs: (changes: Partial<Record<Notification["category"], boolean>>) =>
      request<EmailPrefs>("PUT", "/v1/me/email-prefs", changes),
  },
  legal: {
    index: () => request<LegalIndexEntry[]>("GET", "/v1/legal"),
    document: (kind: string, version?: string) =>
      request<LegalDocument>(
        "GET",
        `/v1/legal/${encodeURIComponent(kind)}${query({ version })}`,
      ),
    notices: () => request<LegalNotice[]>("GET", "/v1/me/legal"),
    mine: (kind: LegalKind) =>
      request<MyLegalDocument>("GET", `/v1/me/legal/${encodeURIComponent(kind)}`),
    accept: (kind: LegalKind, version: string) =>
      request<void>("POST", "/v1/me/legal/accept", { kind, version }),
  },
  reports: {
    /** The reasons for reporting `kind`; with `app` (an app's address), worded for it (a browser game's, say). */
    reasons: (kind: ReportKind, app?: string) =>
      request<ReportReason[]>("GET", `/v1/reports/reasons${query({ kind, app })}`),
    send: (body: ReportBody) =>
      request<{ reference: string; due_at: string }>(
        "POST",
        "/v1/reports",
        body,
      ),
    mine: () => request<MyReport[]>("GET", "/v1/me/reports"),
  },
  decisions: {
    mine: () => request<ModerationDecision[]>("GET", "/v1/me/decisions"),
    appeal: (id: string, appeal: string, counter_notice?: CounterNotice) =>
      request<ModerationDecision>(
        "POST",
        `/v1/me/decisions/${encodeURIComponent(id)}/appeal`,
        { appeal, counter_notice },
      ),
  },
  /** Everything linked to the account, as JSON text to save. */
  exportData: () => requestText("GET", "/v1/me/export"),
  agentTokens: () => request<AgentToken[]>("GET", "/v1/me/maker-tokens"),
  createAgentToken: (body: {
    name: string;
    scope: AgentToken["scope"];
    publish_live?: boolean;
    apps: string[];
    people: boolean;
    days: number;
  }) =>
    request<AgentToken & { secret: string; mcp_url: string }>(
      "POST",
      "/v1/me/maker-tokens",
      body,
    ),
  revokeAgentToken: (id: string) => request<void>("DELETE", `/v1/me/maker-tokens/${encodeURIComponent(id)}`),
  gameSignin: {
    settings: (slug: string) => request<GameSigninSettings>("GET", `/v1/apps/${encodeURIComponent(slug)}/game-signin`),
    turnOn: (slug: string) => request<GameSigninSettings>("POST", `/v1/apps/${encodeURIComponent(slug)}/game-signin`),
    newSecret: (slug: string) => request<GameSigninSettings>("POST", `/v1/apps/${encodeURIComponent(slug)}/game-signin/secret`),
    setReturns: (slug: string, return_addresses: string[]) =>
      request<GameSigninSettings>("PUT", `/v1/apps/${encodeURIComponent(slug)}/game-signin/returns`, { return_addresses }),
    turnOff: (slug: string) => request<GameSigninSettings>("DELETE", `/v1/apps/${encodeURIComponent(slug)}/game-signin`),
    choice: (slug: string) => request<GameSigninChoice>("GET", `/v1/apps/${encodeURIComponent(slug)}/signin-choice`),
    answer: (slug: string, allowed: boolean) =>
      request<GameSigninChoice>("PUT", `/v1/apps/${encodeURIComponent(slug)}/signin-choice`, { allowed }),
    mine: () => request<MyGameSignin[]>("GET", "/v1/me/game-signins"),
    request: (id: string) => request<GameSigninRequest>("GET", `/v1/game-signin/requests/${encodeURIComponent(id)}`),
    allow: (id: string) => request<{ redirect_url: string }>("POST", `/v1/game-signin/requests/${encodeURIComponent(id)}/allow`),
    deny: (id: string) => request<{ redirect_url: string }>("POST", `/v1/game-signin/requests/${encodeURIComponent(id)}/deny`),
  },
  aiConnect: {
    request: (id: string) => request<AiConnectRequest>("GET", `/v1/oauth/requests/${encodeURIComponent(id)}`),
    approve: (id: string, choices: AiConnectChoices) =>
      request<{ redirect_url: string }>("POST", `/v1/oauth/requests/${encodeURIComponent(id)}/approve`, choices),
    deny: (id: string) => request<{ redirect_url: string }>("POST", `/v1/oauth/requests/${encodeURIComponent(id)}/deny`),
    deviceRequest: (code: string) => request<AiDeviceRequest>("GET", `/v1/oauth/device/${encodeURIComponent(code)}`),
    deviceApprove: (code: string, choices: AiConnectChoices) =>
      request<void>("POST", `/v1/oauth/device/${encodeURIComponent(code)}/approve`, choices),
    deviceDeny: (code: string) => request<void>("POST", `/v1/oauth/device/${encodeURIComponent(code)}/deny`),
  },
  /** Fixes for the problems in an app's newest release. */
  fixes: (slug: string) =>
    request<AppFixes>(
      "GET",
      `/v1/apps/${encodeURIComponent(slug)}/fixes`,
    ),
  offers: (slug: string) => request<UpstreamOffer[]>("GET", `/v1/apps/${encodeURIComponent(slug)}/offers`),
  offerFix: (slug: string, pull_request_url: string, message: string) =>
    request<UpstreamOffer>("POST", `/v1/apps/${encodeURIComponent(slug)}/offers`, { pull_request_url, message }),
  answerOffer: (slug: string, id: string, decision: "accepted" | "declined", message: string) =>
    request<void>("POST", `/v1/apps/${encodeURIComponent(slug)}/offers/${encodeURIComponent(id)}/answer`, {
      decision,
      message: message.trim() || undefined,
    }),
  withdrawOffer: (slug: string, id: string) =>
    request<void>("POST", `/v1/apps/${encodeURIComponent(slug)}/offers/${encodeURIComponent(id)}/withdraw`),
  setReleaseNotes: (slug: string, id: string, notes: string) =>
    request<Release>("PATCH", `/v1/apps/${encodeURIComponent(slug)}/releases/${encodeURIComponent(id)}`, { notes }),
  closeAccount: (confirm: string) =>
    request<void>("POST", "/v1/me/close", { confirm }),
  sessions: () => request<SessionInfo[]>("GET", "/v1/me/sessions"),
  revokeSession: (id: string) =>
    request<void>("DELETE", `/v1/me/sessions/${encodeURIComponent(id)}`),
};

/** A request from police, a court or an authority (crates/slop-api/src/legal_requests.rs). */
export interface LegalRequest {
  id: string;
  reference: string;
  received_at: string;
  country: string;
  authority: string;
  kind: LegalRequestKind;
  legal_basis: string;
  asked: string;
  subject_user_id: string | null;
  subject_name: string | null;
  deadline: string | null;
  status: "open" | "answered" | "partly_answered" | "refused" | "withdrawn";
  response: string | null;
  user_notice: "pending" | "notified" | "barred" | "not_needed";
  created_by: string;
  answered_by: string | null;
  answered_at: string | null;
}

export type LegalRequestKind =
  | "subpoena"
  | "court_order"
  | "warrant"
  | "eu_production_order"
  | "preservation"
  | "emergency"
  | "uk_daa"
  | "removal_order"
  | "other";

export interface NewLegalRequest {
  received_at: string;
  country: string;
  authority: string;
  kind: LegalRequestKind;
  legal_basis: string;
  asked: string;
  subject_user_id?: string | null;
  deadline?: string | null;
}

export interface TransparencyReport {
  year: number;
  /** False while the year is still going. */
  complete: boolean;
  legal_requests: Record<"by_country" | "by_kind" | "by_outcome", Array<{ key: string; count: number }>>;
  reports: {
    by_reason: Array<{ key: string; count: number }>;
    by_outcome: Array<{ key: string; count: number }>;
    median_hours_to_decide: number | null;
  };
  decisions: { by_action: Array<{ key: string; count: number }>; automated: number };
  appeals: { by_outcome: Array<{ key: string; count: number }> };
}
