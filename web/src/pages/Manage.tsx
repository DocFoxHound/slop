// SPDX-License-Identifier: AGPL-3.0-or-later
// An app's Overview (/publish/{slug}/manage), where "Manage" leads: where it is on its way into the
// store and the one thing to do next, anything that needs its maker (a freeze, releases not
// published yet, a jam to enter), how it's doing in a few numbers, and the way to the everyday
// jobs. What's done rarely is under Settings (AppSettings.tsx), and what players say and do under
// Players (Players.tsx). Older links to parts of this page go where those parts are now.

import { useEffect, useState, type ReactNode } from "react";
import { Link, useLocation, useNavigate, useParams } from "react-router";

import { api, ApiError, type AppDetail, type ManageOverview, type WaitingRelease } from "../api";
import { HoldNotice } from "../components/DonationsManage";
import { JamPanel } from "../components/Jams";
import { MakerFrame } from "../components/MakerFrame";
import { useMakerApp, useSubmit } from "../components/MakerPage";
import { PublishProgress, refreshEvery } from "../components/PublishProgress";
import { ErrorState, Loading } from "../components/ui";
import { formatDate, playsInBrowser } from "../format";
import { useInterval, useLoad } from "../hooks";
import { useSession } from "../session";

/** Where a part of the old Manage page is now, by its place in the address. Exported for tests. */
export function movedTo(slug: string, hash: string): string | undefined {
  const base = `/publish/${slug}`;
  switch (hash) {
    case "#bug-reports":
      return `${base}/players#bug-reports`;
    case "#donations":
      return `${base}#donations`;
    case "#offers":
      return `${base}/settings#offers`;
    default:
      return undefined;
  }
}

export function Manage() {
  const { slug = "" } = useParams();
  const { me } = useSession();
  const { app, instead } = useMakerApp(slug, "manage", "Manage");
  const overview = useLoad(() => (me ? api.manage(slug) : Promise.resolve(undefined)), [slug, me?.id]);
  const releases = useLoad(() => (me ? api.releases(slug) : Promise.resolve([])), [slug, me?.id]);
  const server = useLoad(() => api.server(), []);
  const { hash } = useLocation();
  const navigate = useNavigate();
  useEffect(() => {
    const to = movedTo(slug, hash);
    if (to) navigate(to, { replace: true });
  }, [slug, hash, navigate]);
  useInterval(releases.reload, refreshEvery(releases.data));

  if (instead) return instead;
  if (overview.error) {
    return (
      <div className="page">
        <ErrorState error={overview.error} onRetry={overview.reload} />
      </div>
    );
  }
  if (!app.data || !overview.data) return <Loading />;
  const m = overview.data;
  const browser = playsInBrowser(app.data);
  // A dedicated server (docs/DEDICATED-SERVERS.md): no votes, donations or demos of its own.
  const dedicated = Boolean(app.data.server_game);
  const changed = () => {
    overview.reload();
    releases.reload();
  };
  const moved = () => {
    app.reload();
    changed();
  };

  return (
    <MakerFrame app={app.data} tab="manage" overview={m} onStageMoved={moved}>
      <div className="maker-main">
        {m.frozen && <Frozen slug={slug} frozen={m.frozen} isPrivate={app.data.private} browser={browser} onChanged={changed} />}
        {!app.data.private && !dedicated && <HoldNotice slug={slug} />}
        {m.pulse_required !== null && <PulseNeeded received={m.pulse_required} />}
        {releases.data && server.data && (
          <PublishProgress app={app.data} releases={releases.data} server={server.data} action onListed={moved} />
        )}
        <WaitingReleases slug={slug} waiting={m.waiting} browser={browser} onChanged={changed} />
        {!dedicated && <JamPanel slug={slug} title={app.data.title} />}
        <Glance app={app.data} overview={m} browser={browser} dedicated={dedicated} />
        <Jobs app={app.data} dedicated={dedicated} />
      </div>
    </MakerFrame>
  );
}

/** How it's doing: each number leads to the part of the maker's pages that has the rest. */
function Glance({
  app,
  overview: m,
  browser,
  dedicated,
}: {
  app: AppDetail;
  overview: ManageOverview;
  browser: boolean;
  dedicated: boolean;
}) {
  // Nothing is counted for a Private app or a dedicated server (crates/slop-api/src/history.rs).
  const counted = !app.private && !dedicated;
  const history = useLoad(() => (counted ? api.history(app.slug, 30) : Promise.resolve(undefined)), [app.slug, counted]);
  const bugs = useLoad(() => api.bugReports.list(app.slug, "open"), [app.slug]);
  const total = (key: "first_plays" | "library_adds") => history.data?.days.reduce((n, d) => n + (d[key] ?? 0), 0);
  const base = `/publish/${app.slug}`;
  const tile = (label: string, value: ReactNode, note: string, to: string) => (
    <li>
      <Link className="glance-tile" to={to}>
        <span className="muted small">{label}</span>
        <b>{value ?? "—"}</b>
        <span className="muted small">{note}</span>
      </Link>
    </li>
  );
  const open = bugs.data?.reports.length;
  return (
    <ul className="glance" aria-label="At a glance">
      {browser
        ? tile("Play opens", m.serving ? `v${m.serving.version}` : "Nothing yet", m.serving ? "the newest address" : "no address published", `${base}/releases#what-players-get`)
        : tile(
            "Players get",
            m.serving ? `v${m.serving.version}` : "Nothing yet",
            m.serving ? (m.held ? "held at this release" : "the newest release") : "no release published",
            `${base}/releases#what-players-get`,
          )}
      {counted &&
        app.stage !== "coming_soon" &&
        tile(
          "Rating",
          app.not_slop_percent !== null ? `${app.not_slop_percent}% Slaps` : "Not rated yet",
          app.vote_count === 1 ? "1 vote" : `${app.vote_count.toLocaleString()} votes`,
          `${base}/players#ratings`,
        )}
      {counted && tile("First plays", total("first_plays")?.toLocaleString(), "last 30 days", `${base}/players#history`)}
      {counted && tile("Library adds", total("library_adds")?.toLocaleString(), "last 30 days", `${base}/players#history`)}
      {tile("Open bug reports", open?.toLocaleString(), app.bug_reports ? "from players" : "reports are off", `${base}/players#bug-reports`)}
    </ul>
  );
}

/** The everyday jobs, each one press away. */
function Jobs({ app, dedicated }: { app: AppDetail; dedicated: boolean }) {
  const base = `/publish/${app.slug}`;
  const browser = playsInBrowser(app);
  const jobs: Array<[string, string, string]> = [
    [browser ? "Change the play address" : "Send an update", browser ? "Where Play sends players" : "A new version for players", `${base}/releases#new-release`],
    ["Edit the store page", "Text, pictures, tags and age rating", base],
    ...(!app.private && !dedicated
      ? ([
          ["Write news", "Tell people who are Interested", `${base}/players#news`],
          ["Get paid", "Donations through your Stripe account", `${base}#donations`],
        ] as Array<[string, string, string]>)
      : []),
  ];
  return (
    <section aria-labelledby="jobs-title">
      <h2 id="jobs-title" className="section-title">
        Shortcuts
      </h2>
      <ul className="jobs">
        {jobs.map(([name, about, to]) => (
          <li key={name}>
            <Link className="job panel" to={to}>
              <b>{name}</b>
              <span className="muted small">{about}</span>
            </Link>
          </li>
        ))}
      </ul>
    </section>
  );
}

/** What players keep while an app is frozen: installed copies keep working wherever it is, but a
 *  browser game's Play opens nothing for players once it has left the store. Exported for tests. */
export function stillWorks(browser: boolean, outOfStore: boolean): string {
  if (!browser) return "Copies people installed keep working.";
  return outOfStore ? "Players can't open it from SLAPorSLOP while it's out of the store." : "Play keeps opening the published address.";
}

/** SLAPorSLOP can't read the repository (SECURITY §12.2): no new releases, and out after 14 days. */
function Frozen({
  slug,
  frozen,
  isPrivate,
  browser,
  onChanged,
}: {
  slug: string;
  frozen: NonNullable<ManageOverview["frozen"]>;
  isPrivate: boolean;
  browser: boolean;
  onChanged: () => void;
}) {
  const past = new Date(frozen.until).getTime() < Date.now();
  const keeps = stillWorks(browser, past && !isPrivate);
  const [busy, setBusy] = useState(false);
  const [still, setStill] = useState(false);
  const [error, setError] = useState<string>();
  const check = async () => {
    setBusy(true);
    setError(undefined);
    setStill(false);
    try {
      const after = await api.repoCheck(slug);
      if (after.frozen) setStill(true);
      else onChanged();
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };
  if (frozen.by_staff)
    return (
      <section className="panel panel-pad notice-panel" role="status">
        <h2>Frozen by SLAPorSLOP</h2>
        <p>
          Since {formatDate(frozen.since)}, this app takes no new releases: {frozen.reason}
        </p>
        <p>It stays in the store. {keeps} SLAPorSLOP lifts the freeze once it's dealt with.</p>
      </section>
    );
  return (
    <section className="panel panel-pad notice-panel" role="status">
      <h2>Frozen: SLAPorSLOP can't check the repository</h2>
      <p>
        Since {formatDate(frozen.since)}, {frozen.reason}. Until SLAPorSLOP can read it again, this app takes no new releases.{" "}
        {keeps}
      </p>
      <p>
        {past
          ? isPrivate
            ? "It's no longer shared, since it stayed frozen for 14 days."
            : "It left the store, since it stayed frozen for 14 days. It comes back once SLAPorSLOP can read the repository."
          : isPrivate
            ? `If it's still frozen on ${formatDate(frozen.until)}, it stops being shared.`
            : `If it's still frozen on ${formatDate(frozen.until)}, it leaves the store.`}
      </p>
      <div className="row-actions">
        <button type="button" className="btn" disabled={busy} onClick={() => void check()}>
          {busy ? "Checking…" : "Check now"}
        </button>
        {still && <span className="muted small">Still can't read it. Check the repository's address and SLAPorSLOP's access.</span>}
      </div>
      {error && (
        <p className="form-error" role="alert">
          {error}
        </p>
      )}
    </section>
  );
}

/** Community builds of games whose original counts players with Slop Pulse need it too (DESIGN §9). */
function PulseNeeded({ received }: { received: boolean }) {
  return (
    <section className="panel panel-pad">
      <h2>Slop Pulse</h2>
      {received ? (
        <p>✓ SLAPorSLOP has had a Pulse handshake from this build, so it can go in the store.</p>
      ) : (
        <p>
          The game this branches from counts players with Slop Pulse, so community builds of it must include it too, and this
          one can't go in the store before its first Pulse handshake. Keep the Pulse code from the original, then install
          your published build through SLAPorSLOP and launch it once. See the{" "}
          <Link to="/publish/guide#slop-pulse-player-counts">publishing guide</Link>.
        </p>
      )}
    </section>
  );
}

/** Where a release not published yet is, and where it came from; a browser game's is a play address. Exported for tests. */
export function describeWaiting(r: Pick<WaitingRelease, "status" | "source">, browser = false): string {
  const where =
    r.status === "fetching"
      ? browser
        ? "Checking the address"
        : "Checking files"
      : r.status === "ready"
        ? "Passed, not published"
        : "On hold";
  const from = { maker: "submitted from your account", slop_build: "from Slop Build", github_release: "picked up from GitHub" }[
    r.source
  ];
  return `${where}, ${from}`;
}

/** Releases not published yet: one the maker didn't send, or sent by mistake, can be withdrawn;
 *  one that passed is published from the Releases page. */
function WaitingReleases({
  slug,
  waiting,
  browser,
  onChanged,
}: {
  slug: string;
  waiting: WaitingRelease[];
  browser: boolean;
  onChanged: () => void;
}) {
  const { busy, error, submit } = useSubmit(onChanged);
  if (waiting.length === 0) return null;
  const withdraw = (r: WaitingRelease) => {
    if (!window.confirm(`Withdraw v${r.version}? It won't be published or reach players.`)) return;
    void submit(async () => {
      await api.withdrawRelease(slug, r.id);
    });
  };
  return (
    <section className="panel panel-pad">
      <h2>Not published yet</h2>
      <p className="muted small">
        Players don't have these. Didn't send one? Withdraw it, and secure your accounts and repository.
      </p>
      {error && <p className="form-error">{error}</p>}
      <ul className="release-list">
        {waiting.map((r) => (
          <li key={r.id} className="title-row spread">
            <span>
              <b>v{r.version}</b> <span className="muted small">{describeWaiting(r, browser)}, {formatDate(r.created_at)}</span>
            </span>
            <span className="row-actions">
              {r.status === "ready" && (
                <Link className="btn small" to={`/publish/${slug}/releases#release-${r.id}`}>
                  Publish it on Releases
                </Link>
              )}
              {r.status === "awaiting_review" && (
                <Link className="btn small" to={`/publish/${slug}/releases#release-${r.id}`}>
                  See what holds it
                </Link>
              )}
              <button type="button" className="btn small" disabled={busy} onClick={() => withdraw(r)}>
                Withdraw
              </button>
            </span>
          </li>
        ))}
      </ul>
    </section>
  );
}
