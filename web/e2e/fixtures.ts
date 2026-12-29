// SPDX-License-Identifier: AGPL-3.0-or-later
// What the tests share: the test server's address, its seeded accounts, and the IDs of what's
// seeded. The seed is crates/slop-api/examples/e2e_server/seed.rs; read it for the details.
//
// Accounts (sign in with `signIn(page, "<key>")`; all US unless said, agreements accepted):
//   maker           Mia Maker: Mia's First Game (mias-first, listed), Lantern Keep (lantern-keep:
//                   the busy store page), Starship Draft (starship-draft, a draft). Her AI agent
//                   wrote the admins four messages: "Release upload times out" and "Show scan
//                   progress" stay open; ai-messages.e2e.ts closes "Saving a draft fails" and
//                   deletes "Let players pick a theme".
//   player          Pat Player: played, rated and reviewed Lantern Keep, donated to it, opened and
//                   pledged to the "Controller support" bounty, reported a bug, friends with Bo and
//                   Tia, owns the Night Owls team, chats with Bo. Cleo's friend request waits.
//   admin           Ada Admin: staff, owner role (everything).
//   overdue         Olly Overdue: no passkey, past the deadline publishers had before passkeys
//                   became optional (2026-10-25); publishing doesn't ask (passkeys.e2e.ts).
//   teen            Tia Teen (GB): the under-18 view. Friends with Pat, invited to Night Owls.
//   maker2          Bo Builder: Pocket Golf (pocket-golf: release 1.1.0 on hold for SLAPorSLOP staff
//                   (a scanner flagged it; publishing-holds.e2e.ts writes to staff about it, and it
//                   stays on hold), pictures waiting for review, a repository move waiting, a re-scan
//                   flag), Frozen Fjord (frozen-fjord,
//                   frozen by staff), Delisted Dash (delisted-dash, taken out of the store; Bo
//                   appealed), the Linux build (lantern-keep-linux) and mod
//                   (lantern-keep-more-lanterns) of Lantern Keep; claimed the "A Linux build"
//                   bounty. Owns the open team Open Crew. Has a Stripe account (bounty payouts).
//   creative        Vera Okafor: People page vera-pixels (live, portfolio approved, taking work,
//                   Stripe active). Five jobs from Cleo (see the ids).
//   client          Cleo Client: owns Cleo's Tavern (cleos-tavern), hired Vera; pays a monthly
//                   server donation to Lantern Keep; opened the "A Linux build" bounty; in Night
//                   Owls and Open Crew.
//   requester       Rhea Requester: owns Rhea's Rooftops (rheas-rooftops, listed) and one open
//                   request on People, "Rooftop theme" (music), which no test changes. Only
//                   people-requests.e2e.ts signs in as her, and each of its tests ends with that
//                   request her only open one.
//   pendingCreative Remy Pending: People page remy-sounds, portfolio waiting for review.
//   inboxCreative   Ivy Inbox: People page ivy-inbox, first portfolio waiting for review; the
//                   review inbox's test (admin-inbox.e2e.ts) approves it, so it's live after.
//   designer        Dee Designer: People page dee-design, no portfolio yet; her linked GitHub
//                   account ("dee-gh") owns e2e/dee-design, a portfolio with its own page design
//                   (e2e_server/main.rs), which people-design.e2e.ts checks and approves.
//   previewer       Pip Preview: People page pip-preview, live (portfolio approved: Knight, Tavern,
//                   Dragon), with a newer portfolio waiting for review (Moth and Lighthouse, a new
//                   banner and a page design, "Pip's new look"), which only she sees, as a preview.
//   moderator, reviewer, support, finance, security
//                   Mo Moderator, Rae Reviewer, Sue Support, Fin Finance, Sec Security: staff with
//                   that one role (crates/slop-api/src/staff.rs).
//   suspended       Sid Suspended: suspended by staff for harassment; appealed.
//   pictured        Pia Picture: the only account with a linked sign-in besides Dee (GitHub "pia-gh", whose
//                   picture the fake GitHub serves), for the profile picture tests.
//   newcomer        Nia Newcomer: accepted only the Terms of Service (no Publisher Agreement or
//                   People Terms yet), no apps.
//   bystander       Bea Bystander: nothing done, and no test may change that: for the empty
//                   states ("No donations yet", no reports sent) in any order of the files.
//   sam             Sam Seed: castle-rock; neon-drift, which plays online; orbit-tap, which plays
//                   in the browser. Signed in only on Orbit Tap's Releases tab
//                   (publishing-browser.e2e.ts), which withdraws the address it sends.
// Without a sign-in: players Kai Kestrel, Lu Lark and Noor Nightjar (votes, a review and bug
// reports on Lantern Keep, bounty pledges, reports).
//
// Objects (server.ids):
//   browserApp "orbit-tap": Sam's game that plays in the browser, listed and released, tag
//     arcade. Its 1.0.0 is a play address, browserPlayAddress (an http page on the fake GitHub,
//     which only a test server allows): it passed the checks, Sam published it and put the game in
//     the store himself. Nobody has played it and
//     it's in nobody's library: a test that presses Play on it as someone answers the launch
//     itself (page.route), so that stays true; tests that need a recorded play make their own
//     browser game (store-helpers.ts listedApp with platforms ["browser"]).
//   A bad-link list with one site, bad-games.example (the e2e test list): a play address there
//     is refused.
//   listedApp "lantern-keep" (listedAppId): signed release 1.0.0, store pictures, 7 votes,
//     3 reviews (Mia answered crashReview), 2 open bug reports (bugReport has a "me too") and a
//     fixed one (fixedBugReport), donations on (server donations too): Pat's paid donation
//     (donation) and Cleo's monthly server donation (serverDonation); bounties openBounty (open,
//     Pat pledged) and claimedBounty (Cleo's, claimed by Bo's Linux build, waiting for Mia).
//   communityBuild "lantern-keep-linux", mod "lantern-keep-more-lanterns", draftApp
//     "starship-draft", frozenApp "frozen-fjord", delistedApp "delisted-dash", maker2App
//     "pocket-golf", releaseInReview (on releaseInReviewApp, "pocket-golf"), clientApp
//     "cleos-tavern", requesterApp "rheas-rooftops".
//   People: creativeHandle "vera-pixels", pendingCreativeHandle "remy-sounds", inboxCreativeHandle
//     "ivy-inbox", previewerHandle "pip-preview". Jobs, all Cleo
//     hiring Vera: deliveredJob (talked over in its conversation; delivered, Cleo to pay),
//     workingJob (paid up front through Stripe, in progress), requestedJob (just asked),
//     problemJob (in progress; Cleo opened a problem), completedJob (paid and done; Cleo's review
//     is disputed by Vera). Open requests: seededRequest, Rhea's "Rooftop theme" (music, nobody
//     has put their name forward).
//   Teams: inviteTeam "night-owls" (Pat owns it; Bo and Cleo are members, Tia is invited; a pick
//     and a game night), openTeam "open-crew" (Bo's; Cleo joined). Chat is in the desktop app
//     only, end-to-end encrypted: directChat (Pat and Bo), teamChat (Night Owls). The seed's chat
//     devices are removed afterwards, so a test's device is the account's first.
//   Admin queues: 3 open reports (report is one's reference), 2 appeals (suspensionDecision,
//     delistDecision), staffAction (an AI agent asked to make Sam support staff: it waits for a
//     person), a server alert, a possible-abuse signal, and the release on hold, pictures,
//     repository move, portfolios (Remy's, Ivy's and Pip's newer one), People problem and review
//     dispute above. Every other seeded release passed its checks and was published by its maker.
//     The fake GitHub serves any repository's source (an MIT licence), so releases sent in the
//     tests get a source check and can be published. No donation pauses and no shelves (admin.e2e.ts expects none), and no AI messages
//     beyond Mia's four.
//   Unread notifications: most accounts have some.
//
// Payments are Stripe, faked (e2e_server/fake_stripe.rs): checkout links lead to its "Fake
// Stripe Checkout" page, whose Pay button completes the payment, sends SLAPorSLOP the webhooks and
// returns to the site (donations open it in a new tab). Stripe sign-up links finish at once.
import { expect, test as base, type Locator, type Page } from "@playwright/test";
import { readFileSync } from "node:fs";
import { STATE } from "./setup";

export type Who =
  | "maker"
  | "player"
  | "admin"
  | "overdue"
  | "teen"
  | "maker2"
  | "creative"
  | "client"
  | "requester"
  | "pendingCreative"
  | "inboxCreative"
  | "designer"
  | "previewer"
  | "moderator"
  | "reviewer"
  | "support"
  | "finance"
  | "security"
  | "suspended"
  | "pictured"
  | "newcomer"
  | "bystander"
  | "sam";

export type Id =
  | Who
  | "sam"
  | "browserApp"
  | "browserPlayAddress"
  | "listedApp"
  | "listedAppId"
  | "crashReview"
  | "bugReport"
  | "fixedBugReport"
  | "donation"
  | "serverDonation"
  | "maker2App"
  | "releaseInReview"
  | "releaseInReviewApp"
  | "communityBuild"
  | "mod"
  | "draftApp"
  | "frozenApp"
  | "delistedApp"
  | "openBounty"
  | "claimedBounty"
  | "creativeHandle"
  | "pendingCreativeHandle"
  | "inboxCreativeHandle"
  | "designerHandle"
  | "previewerHandle"
  | "clientApp"
  | "requesterApp"
  | "seededRequest"
  | "deliveredJob"
  | "workingJob"
  | "requestedJob"
  | "problemJob"
  | "completedJob"
  | "inviteTeam"
  | "openTeam"
  | "directChat"
  | "teamChat"
  | "report"
  | "suspensionDecision"
  | "delistDecision"
  | "staffAction";

export interface Server {
  url: string;
  /** The fake GitHub (release files). */
  fake: string;
  /** The fake Stripe (its checkout pages). */
  stripe: string;
  cookie_name: string;
  cookies: Record<Who, string>;
  ids: Record<Id, string>;
}

export const server: Server = JSON.parse(readFileSync(STATE, "utf8"));
export const ids = server.ids;

/** Signs the page's browser in as one of the seeded accounts. */
export async function signIn(page: Page, who: Who) {
  await page.context().addCookies([
    { name: server.cookie_name, value: server.cookies[who], url: server.url, httpOnly: true, sameSite: "Lax" },
  ]);
}

export const test = base.extend<{ closeOwnWindows: void }>({
  baseURL: async ({}, use) => use(server.url),
  // Tests open windows of their own for other people (browser.newPage()). Each is closed when its
  // test ends: left open, hundreds pile up over a run and the browser starts dropping page loads.
  closeOwnWindows: [
    async ({ browser }, use) => {
      const before = new Set(browser.contexts());
      await use();
      await Promise.all(browser.contexts().filter((c) => !before.has(c)).map((c) => c.close().catch(() => {})));
    },
    { auto: true },
  ],
});
export { expect } from "@playwright/test";

/** A folded section of a maker's page (components/Fold.tsx) by its heading, opened. */
export async function openFold(page: Page, name: string): Promise<Locator> {
  const fold = page.getByRole("region", { name, exact: true });
  const details = fold.locator("details").first();
  await expect(details).toBeAttached();
  if (!(await details.evaluate((d) => (d as HTMLDetailsElement).open))) await details.locator("summary").first().click();
  await expect(details).toHaveAttribute("open", "");
  return fold;
}
