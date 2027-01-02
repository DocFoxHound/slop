// SPDX-License-Identifier: AGPL-3.0-or-later
// Dedicated Spring 2027 Build-Off landing page (`/build-off`): intent, prize pool, rules,
// how to participate, custom artwork, and live links into the active Build-Off entries.

import { Link } from "react-router";

import { api } from "../api";
import { CopyLine, siteAddress } from "../components/CopyLine";
import { daysLeft, entriesText, jamToAnnounce, SPRING_2027_ENDS_AT } from "../components/Jams";
import { StoreFrame } from "../components/StoreNav";
import { DISCORD_URL, ExternalLink } from "../components/ui";
import { useDocumentTitle, useLoad } from "../hooks";
import { useSession } from "../session";

const CATEGORIES = [
  { name: "Games", slug: "games", desc: "Things you play (browser or desktop)" },
  { name: "Kids & Family", slug: "family", desc: "Gentle fun for ages 7+ and under" },
  { name: "Tools", slug: "tools", desc: "Things that get work done" },
  { name: "Creative", slug: "creative", desc: "Make art, music, and words" },
  { name: "Utilities", slug: "utilities", desc: "Keep your machine happy" },
  { name: "Learning", slug: "learning", desc: "Get smarter, slowly" },
];

export function buildOffAgentPrompt(origin: string): string {
  return `Read ${origin}/start.md and publish my open-source project on SLAPorSLOP for the Spring 2027 Build-Off (connect via ${origin}/v1/oauth/device or ${origin}/mcp, create the store page, pull media, submit and publish it in the Released stage).`;
}

export function BuildOff() {
  useDocumentTitle("Spring 2027 Build-Off");
  const { me } = useSession();
  const jams = useLoad(() => api.jams.list().catch(() => []), []);
  const activeJam = jams.data ? jamToAnnounce(jams.data) : undefined;
  const remaining = daysLeft(activeJam?.phase === "running" ? activeJam.ends_at : SPRING_2027_ENDS_AT);
  const enterHref = activeJam?.phase === "running" ? `/jams/${activeJam.slug}#enter` : me ? "/publish" : "/signin?return_to=/publish";

  return (
    <StoreFrame sidebar>
      <div className="crumbs">
        <Link to="/">Store</Link> › <Link to="/jams">Build-Offs</Link> › Spring 2027 Build-Off
      </div>

      <section className="panel buildoff-hero" aria-labelledby="buildoff-title">
        <div className="buildoff-hero-content">
          <div className="jam-banner-head">
            <span className="badge official">SPRING 2027 BUILD-OFF · ON NOW</span>
            <span className="badge award">
              <span aria-hidden="true">🏆</span> $1,000 1st Prize · $100 Category Prizes
            </span>
            {remaining !== null && (
              <span className="muted small">
                {remaining} {remaining === 1 ? "day" : "days"} left · Ends March 31, 2027
              </span>
            )}
          </div>
          <h1 id="buildoff-title">Ship something that slaps.</h1>
          <p className="buildoff-lead">
            Build an original, open-source AI-made game or app, take it out of Beta by <b>March 31, 2027</b>, and compete for cash
            prizes delivered straight through your app's SLAPorSLOP donation box.
          </p>
          <div className="jam-banner-actions">
            <Link to={enterHref} className="btn slime">
              {activeJam?.phase === "running" ? "Enter the Build-Off" : "Start publishing your entry"}
            </Link>
            <a href="#rules" className="btn">
              Read the rules
            </a>
            <ExternalLink href={DISCORD_URL} className="btn ghost">
              Join Discord
            </ExternalLink>
          </div>
          {activeJam?.phase === "running" && (
            <p className="small muted buildoff-live-note">
              Live now: <Link to={`/jams/${activeJam.slug}`}>{activeJam.title}</Link>
              {activeJam.entries > 0 ? ` · ${entriesText(activeJam.entries)} so far` : ""} —{" "}
              <Link to={`/jams/${activeJam.slug}#entries`}>browse entries</Link>.
            </p>
          )}
        </div>
      </section>

      <section className="panel panel-pad buildoff-section" id="why" aria-labelledby="buildoff-why">
        <h2 id="buildoff-why" className="section-title">
          Why we're running this
        </h2>
        <p>
          Other storefronts push AI-assisted builders away or bury solo open-source projects. SLAPorSLOP exists to welcome
          AI-built software while proving quality the right way: public open-source code, scanned builds (and checked browser
          addresses), free listing (just a 5% fee on player donations), and honest <b>Slaps / Slop</b> ratings from real players.
        </p>
        <p>
          The Spring 2027 Build-Off gives solo developers, vibe coders, and small teams a real deadline, a store full of curious
          players, and cash prizes for shipping something finished — not just a half-working prototype.
        </p>
      </section>

      <section className="panel panel-pad buildoff-section" id="prizes" aria-labelledby="buildoff-prizes">
        <h2 id="buildoff-prizes" className="section-title">
          Prizes &amp; payouts
        </h2>
        <figure className="buildoff-art">
          <img
            src="/buildoff-prizes.jpg"
            alt="Three-tiered obsidian podium with a golden trophy and six glowing category crystals"
          />
        </figure>
        <div className="buildoff-prizes-grid">
          <div className="panel panel-pad buildoff-prize-card top">
            <span className="badge award">
              <span aria-hidden="true">🏆</span> 1st Place
            </span>
            <p className="buildoff-amount">$1,000</p>
            <p className="small muted">Overall Build-Off winner + permanent winner badge on your store page and tiles.</p>
          </div>
          <div className="panel panel-pad buildoff-prize-card">
            <span className="badge award">
              <span aria-hidden="true">🥈</span> 2nd Place
            </span>
            <p className="buildoff-amount">$500</p>
            <p className="small muted">Overall runner-up + permanent winner badge.</p>
          </div>
          <div className="panel panel-pad buildoff-prize-card">
            <span className="badge award">
              <span aria-hidden="true">🥉</span> 3rd Place
            </span>
            <p className="buildoff-amount">$250</p>
            <p className="small muted">Third place overall + permanent winner badge.</p>
          </div>
          <div className="panel panel-pad buildoff-prize-card">
            <span className="badge official">Best in Category (×6)</span>
            <p className="buildoff-amount">$100 each</p>
            <p className="small muted">One $100 prize in each of SLAPorSLOP's 6 main categories ($600 total).</p>
          </div>
          <div className="panel panel-pad buildoff-prize-card">
            <span className="badge neutral">Honorable Mentions</span>
            <p className="buildoff-amount">$50 each</p>
            <p className="small muted">Discretionary $50 awards for standout entries that deserve recognition.</p>
          </div>
        </div>

        <h3 className="buildoff-subhead">The 6 Best-in-Category awards</h3>
        <div className="buildoff-cat-grid">
          {CATEGORIES.map((c) => (
            <Link key={c.slug} to={`/browse/${c.slug}`} className="panel panel-pad buildoff-cat-card">
              <b>{c.name}</b>
              <span className="small muted">{c.desc}</span>
            </Link>
          ))}
        </div>

        <div className="notice buildoff-payout-note" role="note">
          <b>How prize money is delivered:</b> All prizes are judged personally by SLAPorSLOP and delivered straight through the
          winning app's <b>SLAPorSLOP donation box</b>. Make sure Donations are enabled under your app's Store page settings so
          your payout can go right to you.
        </div>
      </section>

      <section className="panel panel-pad buildoff-section" id="rules" aria-labelledby="buildoff-rules">
        <h2 id="buildoff-rules" className="section-title">
          Rules &amp; what's required
        </h2>
        <ol className="buildoff-rules-list">
          <li>
            <b>Out of Beta by March 31, 2027 (23:59 UTC):</b> Your application or game must be listed in the SLAPorSLOP store in
            the <b>Released</b> stage (not Coming Soon or Beta), with a published release that passes all SLAPorSLOP checks.
          </li>
          <li>
            <b>Your own original, open-source application:</b> It must be your own work — no stealing, re-uploading someone else's
            repository, or thin clones. Source code must live in a public Git repository (GitHub, GitLab, Bitbucket, or
            self-hosted) with an OSI-approved open-source license file. AI-built and AI-assisted projects are explicitly welcome.
          </li>
          <li>
            <b>New for this Build-Off:</b> Your app or game should be newly listed on SLAPorSLOP for the competition (browser
            games and Windows/Linux downloads are both eligible).
          </li>
          <li>
            <b>Every application submitted is entered:</b> Every eligible open-source app or game you publish on SLAPorSLOP
            during the Build-Off is entered automatically — you're welcome to submit multiple projects.
          </li>
          <li>
            <b>One prize per user:</b> Users may only win one prize across all of their applications (the highest prize they
            qualify for) so rewards reach more makers.
          </li>
          <li>
            <b>Donations enabled for payout:</b> Because prizes are paid through your app's SLAPorSLOP donation box, winners must
            turn on <b>Donations</b> under Store page settings (with a Stripe-supported payout account) within 14 days of winners
            being announced.
          </li>
          <li>
            <b>Content Policy &amp; judging:</b> Entries must follow SLAPorSLOP's{" "}
            <Link to="/legal/content">Content Policy</Link> (free to play or download, no malware, no hidden paywalls or
            in-app purchases, honest age rating). Entries are judged by SLAPorSLOP on originality, craft, fun/usefulness, and
            polish — community Slaps / Slop ratings are visible alongside judging.
          </li>
        </ol>
      </section>

      <section className="panel panel-pad buildoff-section" id="participate" aria-labelledby="buildoff-participate">
        <h2 id="buildoff-participate" className="section-title">
          How to participate
        </h2>
        <ol className="buildoff-steps">
          <li>
            <b>Build your open-source game or app</b> in a public GitHub or GitLab repository with a <code>LICENSE</code> file.
            Browser games (hosted on GitHub Pages, Cloudflare Pages, Netlify, etc.) and Windows/Linux desktop downloads are both
            welcome.
          </li>
          <li>
            <b>Publish it on SLAPorSLOP</b> — either on the <Link to="/publish">Publish page</Link> or in one step using your AI
            coding agent (Claude Code, Antigravity, Cursor, Gemini CLI, Codex, etc.). Paste this prompt into your agent:
            <div className="buildoff-prompt">
              <CopyLine text={buildOffAgentPrompt(siteAddress())} label="Copy Build-Off prompt for your AI agent" />
            </div>
          </li>
          <li>
            <b>Move out of Beta &amp; enable Donations:</b> Once your release passes checks and is published, switch the app's
            stage to <b>Released</b> before March 31, 2027, and turn on <b>Donations</b> on your app's Store page tab so prize
            payouts can reach you.
          </li>
          <li>
            <b>Share it &amp; collect Slaps:</b>{" "}
            {activeJam?.phase === "running" ? (
              <>
                Every eligible app you submit is entered automatically on the{" "}
                <Link to={`/jams/${activeJam.slug}`}>{activeJam.title} page</Link>. Share your store link in the{" "}
                <ExternalLink href={DISCORD_URL}>SLAPorSLOP Discord</ExternalLink> to get playtesters and Slaps!
              </>
            ) : (
              <>
                Every eligible app you publish is entered automatically. Share your store link in the{" "}
                <ExternalLink href={DISCORD_URL}>SLAPorSLOP Discord</ExternalLink> for playtesters and feedback, and check{" "}
                <Link to="/jams">Build-Offs</Link> for the live entry list.
              </>
            )}
          </li>
        </ol>
        <div className="jam-banner-actions">
          <Link to={enterHref} className="btn slime">
            {activeJam?.phase === "running" ? "Enter the Build-Off now" : "Publish your app"}
          </Link>
          <Link to="/publish/guide" className="btn">
            Full publishing guide
          </Link>
        </div>
      </section>
    </StoreFrame>
  );
}
