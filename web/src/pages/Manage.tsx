// SPDX-License-Identifier: AGPL-3.0-or-later
// Manage an app: which release players get, the repository, update settings and the requests
// that change them (crates/slop-api/src/manage.rs), with ratings and bug reports beside them, in
// the maker's workspace (components/MakerFrame.tsx: the stage bar and the tabs). Holding players
// at a published release applies at once; moving the repository is checked by SLAPorSLOP staff;
// everything else the maker changes directly. A browser game has no release to hold players at:
// Play always opens its newest published address (crates/slop-api/src/catalog.rs PLAY_ADDRESS),
// so Manage only says where Play goes.

import { useState, type FormEvent } from "react";
import { Link, useParams } from "react-router";

import { api, ApiError, type AppChange, type ManageOverview, type RatingGroup, type WaitingRelease } from "../api";
import { OffersPanel } from "../components/Offers";
import { DemoPanel } from "../components/Demo";
import { GameSigninPanel } from "../components/GameSigninPanel";
import { BugReportsPanel, ReleaseFeedbackPanel } from "../components/BugReports";
import { CommitStatusPanel } from "../components/CommitStatus";
import { useInviteGate } from "../components/Invite";
import { JamPanel } from "../components/Jams";
import { AskStaffLink, daysText, newAppLimitChanged, useNewAppLimit, waitUntil } from "../components/NewAppLimit";
import { HistoryPanel } from "../components/MakerHistory";
import { NewsPanel } from "../components/News";
import { ErrorState, ExternalLink, Loading } from "../components/ui";
import { formatDate, playsInBrowser } from "../format";
import { useDocumentTitle, useLoad } from "../hooks";
import { useSession } from "../session";
import { RatingBadgePanel } from "../components/RatingBadge";
import { DonationsPanel } from "../components/DonationsManage";
import { RepoAccessPanel } from "../components/RepoToken";
import { MakerFrame } from "../components/MakerFrame";
import { UpdatesPanel } from "./Releases";

/** The value of the "follow the newest" choice in the release list. */
const NEWEST = "newest";

export function Manage() {
  const { slug = "" } = useParams();
  const { me } = useSession();
  const app = useLoad(() => (me ? api.app(slug) : Promise.resolve(undefined)), [slug, me?.id]);
  const overview = useLoad(() => (me ? api.manage(slug) : Promise.resolve(undefined)), [slug, me?.id]);
  useDocumentTitle(app.data ? `Manage ${app.data.title}` : "Manage");
  const [settingsNonce, setSettingsNonce] = useState(0);

  if (me === undefined || app.loading) return <Loading />;
  if (!me) {
    return (
      <div className="page narrow">
        <p>
          <Link to={`/signin?return_to=/publish/${slug}/manage`}>Sign in</Link> to manage your app.
        </p>
      </div>
    );
  }
  if (app.error || (app.data && !app.data.is_mine)) {
    return (
      <div className="page">
        <ErrorState error={app.error ?? new ApiError(404, "not_found", "")} />
      </div>
    );
  }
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
  const server = Boolean(app.data.server_game);
  const changed = () => {
    overview.reload();
    setSettingsNonce((n) => n + 1);
  };

  return (
    <MakerFrame
      app={app.data}
      tab="manage"
      overview={m}
      onStageMoved={() => {
        app.reload();
        changed();
      }}
    >
      {m.frozen && <Frozen slug={slug} frozen={m.frozen} isPrivate={app.data.private} browser={browser} onChanged={changed} />}
      {m.pulse_required !== null && <PulseNeeded received={m.pulse_required} />}
      <WaitingReleases slug={slug} waiting={m.waiting} browser={browser} onChanged={changed} />
      <div className="maker-cols">
        <div className="maker-main">
          {!server && <JamPanel slug={slug} title={app.data.title} />}
          {browser ? <WherePlayGoes slug={slug} overview={m} /> : <ReleaseChoice slug={slug} overview={m} onChanged={changed} />}
          {/* Nothing is counted for a Private app or a dedicated server (crates/slop-api/src/history.rs). */}
          {!app.data.private && !server && <HistoryPanel slug={slug} />}
          {!app.data.private && !server && app.data.stage !== "coming_soon" && <RatingBreakdown slug={slug} />}
          <BugReportsPanel slug={slug} repoUrl={app.data.repo_url} accepting={app.data.bug_reports} />
          {!app.data.private && <ReleaseFeedbackPanel slug={slug} />}
          {/* News is for an app whose own page is in the store: never a Private app or a dedicated
              server (crates/slop-api/src/news.rs). A frozen app's Frozen box above says how to fix it. */}
          {!app.data.private && !server && <NewsPanel slug={slug} />}
          <Requests slug={slug} changes={m.changes} onChanged={changed} />
        </div>
        <div className="maker-side">
          <UpdatesPanel key={settingsNonce} slug={slug} browser={browser} onChanged={overview.reload} />
          {/* Its own key: two siblings with one key would leave the old Updates panel behind. */}
          {m.commit_status && (
            <CommitStatusPanel key={`commit-status-${settingsNonce}`} slug={slug} status={m.commit_status} onChanged={overview.reload} />
          )}
          {/* A dedicated server goes public with its game, and has no donations of its own. */}
          {server ? null : app.data.private ? (
            <GoPublic slug={slug} requested={m.public_requested} onChanged={changed} />
          ) : (
            <DonationsPanel slug={slug} />
          )}
          {!app.data.private && !server && <RatingBadgePanel slug={slug} inStore={app.data.status === "listed"} />}
          {/* A dedicated server signs nobody in: its game does (crates/slop-api/src/game_signin.rs). */}
          {!server && <GameSigninPanel slug={slug} />}
          <RepoMove slug={slug} overview={m} browser={browser} onChanged={changed} />
          {app.data.private && <RepoAccessPanel slug={slug} repoUrl={app.data.repo_url} />}
          {/* A browser game already plays in the browser: a demo is for downloads. */}
          {!browser && !server && <DemoPanel slug={slug} />}
          <OffersPanel slug={slug} originalSlug={app.data.branch_of} />
        </div>
      </div>
    </MakerFrame>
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

const PLATFORM_NAME: Record<string, string> = { windows: "Windows", linux: "Linux", browser: "In the browser" };

function GroupTable({ caption, groups, name }: { caption: string; groups: RatingGroup[]; name: (key: string | null) => string }) {
  return (
    <table className="kv-table">
      <caption className="sr-only">{caption}</caption>
      <thead>
        <tr>
          <th scope="col">{caption}</th>
          <th scope="col">Weighted</th>
          <th scope="col">Unweighted</th>
          <th scope="col">Slaps / Slop</th>
        </tr>
      </thead>
      <tbody>
        {groups.map((g) => (
          <tr key={g.key ?? "none"}>
            <td>{name(g.key)}</td>
            <td>{g.percent_weighted !== null ? `${g.percent_weighted}%` : "—"}</td>
            <td>{g.percent !== null ? `${g.percent}%` : "—"}</td>
            <td>
              {g.not_slop.toLocaleString()} / {g.slop.toLocaleString()}
            </td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

/** The maker's ratings by version and platform, and what each version did to votes (METRICS §3, §5). */
function RatingBreakdown({ slug }: { slug: string }) {
  const b = useLoad(() => api.ratingsBreakdown(slug), [slug]);
  return (
    <section className="panel panel-pad">
      <h2>Ratings</h2>
      <p className="muted small">
        Each player's current vote, grouped by the version, platform and stage (Beta or released) they voted on. Percentages show from 5 votes.{" "}
        <Link to="/ratings">How ratings work</Link>.
      </p>
      {b.error && <ErrorState error={b.error} onRetry={b.reload} />}
      {b.data && b.data.by_version.length === 0 && <p className="muted">No votes yet.</p>}
      {b.data && b.data.by_version.length > 0 && (
        <>
          <div className="rating-tables">
          <GroupTable caption="Version" groups={b.data.by_version} name={(k) => (k ? `v${k}` : "Before versions were recorded")} />
          <GroupTable caption="Platform" groups={b.data.by_platform} name={(k) => (k ? (PLATFORM_NAME[k] ?? k) : "Not recorded")} />
          {(b.data.by_stage ?? []).some((g) => g.key === "beta") && (
            <GroupTable caption="Stage" groups={b.data.by_stage ?? []} name={(k) => (k === "beta" ? "Rated in Beta" : "Rated after release")} />
          )}
          </div>
          {b.data.impact.some((i) => i.to_not_slop + i.to_slop > 0) && (
            <>
              <h3>Update impact</h3>
              <ul>
                {b.data.impact
                  .filter((i) => i.to_not_slop + i.to_slop + i.new_votes > 0)
                  .map((i) => (
                    <li key={i.version}>
                      On v{i.version}: {i.to_not_slop.toLocaleString()} changed Slop → Slaps, {i.to_slop.toLocaleString()} changed Slaps → Slop,{" "}
                      {i.new_votes.toLocaleString()} new votes.
                    </li>
                  ))}
              </ul>
            </>
          )}
        </>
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

/** A private app going public (SECURITY §12.3): a public repository, then a fresh review. */
export function GoPublic({ slug, requested, onChanged }: { slug: string; requested: boolean; onChanged: () => void }) {
  // Asking, and taking it back, take and give back the maker's turn (new_app_limit.rs).
  const { busy, error, submit } = useSubmit(() => {
    newAppLimitChanged();
    onChanged();
  });
  // While SLAPorSLOP is in beta, going public may need the invite code first (invites.rs).
  const invite = useInviteGate();
  // Going public is a new app in the store: one per maker every two weeks.
  const limit = useNewAppLimit(slug);
  const wait = requested ? undefined : (limit.data?.wait ?? undefined);
  const paced = limit.data && limit.data.counts && limit.data.days > 0 && !limit.data.lifted ? limit.data.days : undefined;
  return (
    <section className="panel panel-pad">
      <h2>Make it public</h2>
      {requested ? (
        <>
          <p>
            Waiting for SLAPorSLOP staff. They check the repository again from scratch; once they list it, it's in the store
            for everyone, and the people you shared it with keep it like anyone else. It stays private until then.
          </p>
          <button type="button" className="btn" disabled={busy} onClick={() => void submit(() => api.cancelMakePublic(slug))}>
            Keep it private
          </button>
        </>
      ) : (
        <>
          <p>
            Apps in the store need public source. Make the repository public under its open-source licence first, then ask
            here. SLAPorSLOP staff check it again before it goes in the store.
          </p>
          {wait ? (
            <p>
              <b>You can ask from {waitUntil(wait.until)}.</b> Each maker puts one new app in the store every{" "}
              {daysText(limit.data?.days ?? 0)}, and you put {wait.title} in on {formatDate(wait.since)}. To go sooner,{" "}
              <AskStaffLink />.
            </p>
          ) : (
            <>
              {paced && (
                <p className="small">
                  Asking makes it your one new app for the next {daysText(paced)}: another new app of yours can go in after
                  that.
                </p>
              )}
              <button
                type="button"
                className="btn"
                disabled={busy}
                onClick={() =>
                  void submit(() =>
                    invite.guard(() => api.makePublic(slug)).catch((err: unknown) => {
                      // Another of their apps went in since the page loaded: show the wait.
                      if (err instanceof ApiError && err.code === "new_app_wait") newAppLimitChanged();
                      throw err;
                    }),
                  )
                }
              >
                Ask to make it public
              </button>
            </>
          )}
        </>
      )}
      {error && (
        <p className="form-error" role="alert">
          {error}
        </p>
      )}
      {invite.prompt}
    </section>
  );
}

/** Runs a request, keeping its error for the form to show. */
function useSubmit(onDone: () => void) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();
  const [result, setResult] = useState<AppChange>();
  const submit = async (action: () => Promise<AppChange | void>) => {
    setBusy(true);
    setError(undefined);
    setResult(undefined);
    try {
      const change = await action();
      if (change) setResult(change);
      onDone();
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };
  return { busy, error, result, submit };
}

function Outcome({ change }: { change: AppChange }) {
  return change.status === "approved" ? (
    <p className="notice">Done. {change.status_reason}</p>
  ) : (
    <p className="notice">Sent to SLAPorSLOP staff. {change.status_reason} You'll see the decision below.</p>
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
        Nothing here reaches players until you publish it. If you didn't send one of these, withdraw it and secure your
        accounts and repository.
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
                <Link className="btn small slime" to={`/publish/${slug}/releases#release-${r.id}`}>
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

/**
 * Where Play goes for a browser game: the address of its newest published release, which can't be
 * held at another (one published long ago may have lapsed or changed hands). After SLAPorSLOP
 * withdrew the newest, nothing, until its maker publishes a new one.
 */
function WherePlayGoes({ slug, overview: m }: { slug: string; overview: ManageOverview }) {
  const releases = <Link to={`/publish/${slug}/releases`}>Releases</Link>;
  return (
    <section className="panel panel-pad" aria-labelledby="where-play-goes">
      <h2 id="where-play-goes">Where Play goes</h2>
      {m.serving?.play_address ? (
        <>
          <p>
            Play opens <ExternalLink href={m.serving.play_address}>{m.serving.play_address}</ExternalLink>{" "}
            <span className="muted">(v{m.serving.version})</span>
          </p>
          <p className="muted small">
            Always the newest published address. To send players somewhere else, submit the new address on {releases}:
            SLAPorSLOP checks it, then you publish it.
          </p>
        </>
      ) : m.approved.length > 0 ? (
        <p className="notice">
          Play opens nothing now: SLAPorSLOP withdrew the newest published address. Submit a new one on {releases}; Play opens
          it once it passes the checks and you publish it.
        </p>
      ) : (
        <p className="muted">Nothing yet: no play address has been published. Add it on {releases}.</p>
      )}
    </section>
  );
}

/** Which published release players get: the newest, or one the maker holds them at. */
function ReleaseChoice({ slug, overview: m, onChanged }: { slug: string; overview: ManageOverview; onChanged: () => void }) {
  const current = m.held && m.serving ? m.serving.id : NEWEST;
  const [choice, setChoice] = useState(current);
  const [note, setNote] = useState("");
  const { busy, error, result, submit } = useSubmit(() => {
    setNote("");
    onChanged();
  });
  const pending = m.changes.find((c) => c.kind === "release" && c.status === "pending");
  const newest = m.approved[0];

  if (m.approved.length === 0) {
    return (
      <section className="panel panel-pad">
        <h2>What players get</h2>
        <p className="muted">
          Nothing yet: no release has been published. <Link to={`/publish/${slug}/releases`}>Submit a release</Link> and
          publish it once it passes the checks.
        </p>
      </section>
    );
  }

  const onSubmit = (e: FormEvent) => {
    e.preventDefault();
    void submit(() =>
      api.requestChange(slug, { kind: "release", release_id: choice === NEWEST ? null : choice, note: note || undefined }),
    );
  };
  // What players would get after the change, to say whether their apps show an update.
  const after = choice === NEWEST ? newest?.id : choice;
  const downloads = after !== m.serving?.id;

  return (
    <section className="panel panel-pad">
      <h2>What players get</h2>
      <p>
        Players get <b>v{m.serving?.version ?? "—"}</b>{" "}
        {m.held ? <span className="badge soon">HELD AT THIS RELEASE</span> : <span className="badge official">NEWEST PUBLISHED</span>}
      </p>
      {m.held && newest && newest.id !== m.serving?.id && (
        <p className="notice">
          v{newest.version} is published but isn't going out, because you're holding players at v{m.serving?.version}.
        </p>
      )}
      {pending && (
        <p className="notice">
          Waiting: {pending.release_id ? `hold players at v${pending.release_version}` : "go back to the newest release"}.
        </p>
      )}

      <form className="form" onSubmit={onSubmit}>
        <div className="choice-list" role="radiogroup" aria-label="Release players get">
          <label className="check">
            <input type="radio" name="release" checked={choice === NEWEST} onChange={() => setChoice(NEWEST)} />
            <span>
              <b>Always the newest published release</b>{" "}
              <span className="muted small">(recommended){newest ? ` · now v${newest.version}` : ""}</span>
              <span className="muted small" style={{ display: "block" }}>
                Each update goes out as soon as you publish it.
              </span>
            </span>
          </label>
          {m.approved.map((r) => (
            <label key={r.id} className="check">
              <input type="radio" name="release" checked={choice === r.id} onChange={() => setChoice(r.id)} />
              <span>
                Hold players at <b>v{r.version}</b>{" "}
                <span className="muted small">
                  {(r.published_at ?? r.reviewed_at) ? ` · published ${formatDate((r.published_at ?? r.reviewed_at)!)}` : ""}
                  {r.id === m.serving?.id ? " · players get this now" : ""}
                </span>
              </span>
            </label>
          ))}
        </div>
        {choice !== current && (
          <>
            <label>
              Why (optional, kept with the change)
              <input value={note} maxLength={500} onChange={(e) => setNote(e.target.value)} placeholder="e.g. 1.2 crashes on start" />
            </label>
            <p className="muted small">
              {!downloads
                ? "Players already get this release, so this changes straight away."
                : "Players' apps will show an update notice. You published this release, so it goes out straight away."}
            </p>
          </>
        )}
        {error && <p className="form-error">{error}</p>}
        {result && <Outcome change={result} />}
        <div className="row-actions">
          <button className="btn slime" disabled={busy || choice === current}>
            {busy ? "Switching…" : "Switch"}
          </button>
        </div>
      </form>
    </section>
  );
}

/** Moving the app to another repository. */
function RepoMove({
  slug,
  overview: m,
  browser,
  onChanged,
}: {
  slug: string;
  overview: ManageOverview;
  browser: boolean;
  onChanged: () => void;
}) {
  const [repo, setRepo] = useState("");
  const [note, setNote] = useState("");
  const { busy, error, result, submit } = useSubmit(() => {
    setRepo("");
    setNote("");
    onChanged();
  });
  const pending = m.changes.find((c) => c.kind === "repo" && c.status === "pending");

  return (
    <section className="panel panel-pad">
      <h2>Repository</h2>
      <p>
        <ExternalLink href={m.repo_url}>{m.repo_url.replace(/^https:\/\//, "")}</ExternalLink>
      </p>
      {!m.repo_locked ? (
        <p className="muted small">
          No one has this app yet, so you can change the repository on the{" "}
          <Link to={`/publish/${slug}`}>store page</Link> or here, straight away.
        </p>
      ) : (
        <p className="muted small">
          Players already have this app, so a move is checked by SLAPorSLOP staff. The first release from the new repository
          goes through the same checks, and you publish it.
          {/* Nothing of a browser game is installed, so there's nothing to reinstall. */}
          {!browser &&
            " Players who installed it from the old repository will be asked to reinstall before their SLAPorSLOP app takes updates from the new one."}
        </p>
      )}
      {pending && <p className="notice">Waiting for SLAPorSLOP staff: move to {pending.repo_url}.</p>}
      <form
        className="form"
        onSubmit={(e) => {
          e.preventDefault();
          void submit(() => api.requestChange(slug, { kind: "repo", repo_url: repo, note: note || undefined }));
        }}
      >
        <label>
          Move to
          <input type="url" required value={repo} placeholder="https://github.com/you/new-repo" onChange={(e) => setRepo(e.target.value)} />
        </label>
        {m.repo_locked && (
          <label>
            Why (for SLAPorSLOP staff)
            <input value={note} maxLength={500} onChange={(e) => setNote(e.target.value)} placeholder="e.g. moved to our organisation's account" />
          </label>
        )}
        {error && <p className="form-error">{error}</p>}
        {result && <Outcome change={result} />}
        <div className="row-actions">
          <button className="btn" disabled={busy || !repo.trim()}>
            {busy ? "Sending…" : m.repo_locked ? "Request the move" : "Move"}
          </button>
        </div>
      </form>
    </section>
  );
}

const CHANGE_BADGE: Record<AppChange["status"], { label: string; badge: string }> = {
  pending: { label: "WAITING FOR SLAPorSLOP STAFF", badge: "soon" },
  approved: { label: "DONE", badge: "official" },
  rejected: { label: "TURNED DOWN", badge: "bad" },
  cancelled: { label: "CANCELLED", badge: "neutral" },
};

export function describeChange(c: Pick<AppChange, "kind" | "release_id" | "release_version" | "repo_url">): string {
  if (c.kind === "repo") return `Move to ${c.repo_url}`;
  return c.release_id ? `Hold players at v${c.release_version}` : "Follow the newest published release";
}

function Requests({ slug, changes, onChanged }: { slug: string; changes: AppChange[]; onChanged: () => void }) {
  const { busy, error, submit } = useSubmit(onChanged);
  return (
    <section className="panel panel-pad" aria-labelledby="requests-title">
      <h2 id="requests-title">Requests</h2>
      <p className="muted small">Switching the release players get, or moving the repository, and what was decided.</p>
      {changes.length === 0 && <p className="muted">No changes requested yet.</p>}
      {error && <p className="form-error">{error}</p>}
      <ul className="release-list">
        {changes.map((c) => (
          <li key={c.id} className="request-item">
            <div className="title-row spread">
              <div className="title-row">
                <b>{describeChange(c)}</b>
                <span className={`badge ${CHANGE_BADGE[c.status].badge}`}>
                  {c.status === "approved" && c.automatic ? "DONE AUTOMATICALLY" : CHANGE_BADGE[c.status].label}
                </span>
              </div>
              <span className="muted small">{formatDate(c.created_at)}</span>
            </div>
            {c.note && <p className="muted small">Your note: {c.note}</p>}
            {c.status_reason && <p className={c.status === "rejected" ? "notice" : "muted small"}>{c.status_reason}</p>}
            {c.status === "pending" && (
              <div className="row-actions">
                <button className="btn small" disabled={busy} onClick={() => void submit(() => api.cancelChange(slug, c.id))}>
                  Cancel request
                </button>
              </div>
            )}
          </li>
        ))}
      </ul>
    </section>
  );
}
