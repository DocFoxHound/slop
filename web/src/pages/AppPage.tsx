// SPDX-License-Identifier: AGPL-3.0-or-later
import { useEffect, useState, type FormEvent, type MouseEvent, type ReactNode } from "react";
import { Link, Navigate, useParams } from "react-router";

import { api, type AppDetail, type AppPlatform, type Credit } from "../api";
import { engines } from "../components/Checks";
import { Gallery } from "../components/Gallery";
import { RatingHeader, RatingPanel } from "../components/RatingPanel";
import { ReportButton } from "../components/Report";
import { AppLabel, LabelNotes } from "../components/AppLabel";
import { AppBounties } from "./Bounties";
import { DemoButton } from "../components/Demo";
import { BugReports } from "../components/BugReports";
import { usePlayStopped } from "../components/AppUpdates";
import { Reviews } from "../components/Reviews";
import { AppIcon, appIconProps } from "../components/AppIcon";
import { Art, ErrorState, ExternalLink, Loading, ReleaseDate, SectionHeader, Shelf, StageBadge, StatusBadge, VerdictRibbon } from "../components/ui";
import { ageLabel, CONTENT_LABEL, daysSince, deadlineText, formatDate, ONLINE_LABEL, playsInBrowser, STAGE_LABEL } from "../format";
import { useDocumentTitle, useLoad, useMediaQuery } from "../hooks";
import { renderMarkdown } from "../markdown";
import { BrowserPlayLink, InstallControls } from "../components/InstallControls";
import { StoreNav } from "../components/StoreNav";
import { InlineIcon, StoreIcon } from "../components/StoreIcons";
import { ModControls } from "../components/ModControls";
import { DedicatedServers } from "../components/DedicatedServers";
import { DonateButton } from "../components/Donate";
import { AwardBadges, JamWinnerBadges } from "../components/Awards";
import { InterestedButton } from "../components/Interested";
import { AppNews } from "../components/News";
import { workflowName } from "./Releases";
import { isDesktop, openExternal } from "../platform";
import { useSession } from "../session";

export function AppPage() {
  const { slug = "" } = useParams();
  const app = useLoad(() => api.app(slug), [slug]);
  useDocumentTitle(app.data?.title);
  // Play found the address withdrawn since this page loaded: load it again, so Play goes away.
  usePlayStopped(slug, app.reload);

  if (app.error) {
    return (
      <div className="page">
        <ErrorState error={app.error} onRetry={app.reload} />
      </div>
    );
  }
  if (!app.data) return <Loading />;
  // A dedicated server has no store page of its own: it's on its game's (docs/DEDICATED-SERVERS.md §3).
  if (app.data.server_game) return <Navigate replace to={`/app/${encodeURIComponent(app.data.server_game.slug)}`} />;
  return <AppView app={app.data} />;
}

/** The width where the store page becomes one column (styles.css, "smaller windows"). */
const useNarrow = () => useMediaQuery("(max-width: 900px)");

function AppView({ app }: { app: AppDetail }) {
  const { me } = useSession();
  const narrow = useNarrow();
  // A game that plays on its maker's website: nothing to install, here or in the SLAPorSLOP app.
  const inBrowser = playsInBrowser(app);
  // The desktop app adds to the library by installing; a browser game is added with its own button there too.
  const library = useLoad(() => (me && (!isDesktop || inBrowser) ? api.library() : Promise.resolve([])), [me?.id, inBrowser]);
  const inLibrary = library.data?.some((e) => e.slug === app.slug);
  const sandboxHint = { suggested: app.sandbox_suggested, offline: !app.sandbox_suggested };
  // Its dedicated servers players can get now, offered (unticked) with the game.
  const servers = (app.servers ?? []).filter((s) => s.release && !s.status).map((s) => ({ slug: s.slug, title: s.title }));
  const players = useLoad(() => (app.kind === "game" ? api.players(app.slug) : Promise.resolve(undefined)), [app.slug]);
  const counted = players.data && (players.data.playing_now > 0 || players.data.peak_this_month > 0);
  const releases = useLoad(() => (app.stage === "coming_soon" ? Promise.resolve([]) : api.releases(app.slug)), [app.slug]);
  const latest = releases.data?.find((r) => r.status === "approved");
  // What the files of the newest release show: a browser game has none, and is never built, signed or scanned by SLAPorSLOP.
  const files = (!inBrowser && latest?.files) || [];
  const provenance = files.length > 0 && files.every((f) => f.provenance) ? files[0].provenance : null;
  const scannedWith = files.length > 0 ? engines(files.find((f) => f.scan_report)?.scan_report) : "";
  const windowsFile = files.find((f) => f.platform === "windows" && f.defender);
  const packages = files.filter((f) => f.platform === "linux-deb" || f.platform === "linux-rpm");
  const upcoming = app.stage !== "released";
  const deadline = deadlineText(app);
  const age = ageLabel(app.min_age);
  const firstCategory = app.kind === "game" ? { slug: "games", name: "Games" } : null;
  const hasGallery = app.gallery.length > 0;
  // Donate, next to Play/Install in the Get it box (not for Coming soon or Private).
  const donate =
    app.stage !== "coming_soon" && !app.private ? <DonateButton slug={app.slug} title={app.title} isMine={app.is_mine} /> : null;
  // The Play/Install control: in the Get it box with Donate, and offered again (without it) by the
  // rating to players who haven't played yet (in the desktop app; a browser game's Play everywhere).
  const getItWith = (donate: ReactNode) =>
    app.stage === "coming_soon" ? null : inBrowser ? (
      <InstallControls slug={app.slug} title={app.title} inLibrary={inLibrary} browser={{ address: app.play_address }} donate={donate} />
    ) : app.platforms.includes("any") && app.branch ? (
      <>
        <ModControls slug={app.slug} game={{ slug: app.branch.parent_slug, title: app.branch.parent_title }} />
        {donate && <div className="get-row">{donate}</div>}
      </>
    ) : app.branch && !app.is_mine ? (
      <CommunityGate app={app} donate={donate}>
        <InstallControls slug={app.slug} title={app.title} inLibrary={inLibrary} sandbox={sandboxHint} donate={donate} />
      </CommunityGate>
    ) : (
      <InstallControls slug={app.slug} title={app.title} inLibrary={inLibrary} sandbox={sandboxHint} donate={donate} servers={servers} />
    );
  const getIt = getItWith(donate);
  // The viewer's Interested mark and its news switch: the checkbox under the Interested button and
  // the one in the News section are the same switch, so they never disagree.
  const [marked, setMarked] = useState(app.is_interested);
  const [newsOn, setNewsOn] = useState(app.interested_news);
  useEffect(() => {
    // Another app's page: start from its own answer.
    setMarked(app.is_interested);
    setNewsOn(app.interested_news);
  }, [app.slug]); // eslint-disable-line react-hooks/exhaustive-deps
  // Coming soon: Interested goes with "Ratings open when it's playable" at the top; in Beta it's
  // in the Get it box. A mark starts with news on (also marked again after taking it back).
  const interested = !app.private && (
    <InterestedButton
      key={app.slug}
      app={app}
      isInterested={app.is_interested}
      isMine={app.is_mine}
      news={newsOn}
      onNews={setNewsOn}
      onMarked={(on) => {
        setMarked(on);
        if (on) setNewsOn(true);
      }}
    />
  );

  // Links inside the maker's Markdown leave SLAPorSLOP.
  const onDescriptionClick = (e: MouseEvent) => {
    const link = (e.target as HTMLElement).closest("a[data-external]");
    if (link) {
      e.preventDefault();
      void openExternal((link as HTMLAnchorElement).href);
    }
  };

  // The side panels after "Get it": in the right column on a wide window; on a narrow one they
  // come after the description, so it isn't pushed far down the page.
  const sidePanels = (
    <>
      <div className="panel panel-pad trust">
        {/* A browser game: SLAPorSLOP checks its address, never what the site serves, so no build,
            scan or sale claims for it (DESIGN A6). */}
        {inBrowser && (
          <div className="trust-row">
            <span className="ic">
              <StoreIcon name="browser" />
            </span>
            <span>
              <b>Runs on the maker's website.</b> SLAPorSLOP checked the address, not what the site serves.
            </span>
          </div>
        )}
        {provenance && (
          <div className="trust-row">
            <span className="ic">
              <StoreIcon name="signing" />
            </span>
            <span>
              <b>{provenance.built_by_slop_build ? "Built by Slop Build from source" : "Built from source"}</b> · signed by{" "}
              {provenance.run_url ? (
                <ExternalLink href={provenance.run_url}>{workflowName(provenance.signer_workflow)}</ExternalLink>
              ) : (
                workflowName(provenance.signer_workflow)
              )}{" "}
              at <code>{provenance.commit.slice(0, 7)}</code>
            </span>
          </div>
        )}
        {(scannedWith || windowsFile) && (
          <div className="trust-row">
            <span className="ic">
              <StoreIcon name="verify" />
            </span>
            <span>
              <b>Scanned</b>
              {scannedWith && ` with ${scannedWith}`}
              {windowsFile?.defender && windowsFile.defender.detections.length === 0 && " · Microsoft Defender found nothing"}
              {windowsFile?.defender?.signed_by && ` · Windows program signed by ${windowsFile.defender.signed_by}`}
            </span>
          </div>
        )}
        <div className="trust-row">
          <span className="ic">
            <StoreIcon name="source" />
          </span>
          <span>
            <b>Open source</b> · {app.license_spdx} · <ExternalLink href={app.repo_url}>view code</ExternalLink>
          </span>
        </div>
        {!inBrowser && (
          <div className="trust-row">
            <span className="ic">
              <StoreIcon name="bag" />
            </span>
            <span>
              <b>Nothing for sale</b> · donations never unlock anything
            </span>
          </div>
        )}
      </div>
      <DedicatedServers
        servers={app.servers ?? []}
        isMine={app.is_mine}
        library={(library.data ?? []).map((e) => e.slug)}
      />
      {/* Mods and community builds are installed beside a game: a browser game can't have them yet. */}
      {!app.branch && !app.private && !inBrowser && <CommunityBuilds app={app} />}
      {!app.is_mine && (
        <p className="report-row">
          <ReportButton kind="app" subject={app.slug} label="this app" />
        </p>
      )}
    </>
  );

  return (
    <div className="page">
      <StoreNav />
      <div className="crumbs">
        <Link to="/">Store</Link> ›{" "}
        {upcoming ? <Link to="/upcoming">Upcoming</Link> : firstCategory ? <Link to={`/browse/${firstCategory.slug}`}>{firstCategory.name}</Link> : <Link to="/search">Apps</Link>} ›{" "}
        {app.title}
      </div>

      {app.is_mine && app.status && app.status !== "listed" && (
        <div className="notice">
          <StatusBadge app={app} /> Only you can see this page.{" "}
          {app.status === "draft" && (
            <>
              {app.stage === "coming_soon"
                ? "Put it in the store from"
                : inBrowser
                  ? "Once you've published its play address, put it in the store from"
                  : "Once you've published a release that passed the checks, put it in the store from"}{" "}
              <Link to={`/publish/${app.slug}/manage`}>Manage</Link>.
            </>
          )}{" "}
          <Link to={`/publish/${app.slug}`}>Edit draft</Link>
        </div>
      )}

      {app.private && (
        <div className="notice">
          <span className="badge neutral">PRIVATE</span>{" "}
          {app.is_mine
            ? "Only you and the people you share it with can see this. It's never in the store."
            : `${app.maker.display_name} shared this with you. Only the people it's shared with can see it.`}
        </div>
      )}
      {app.private && app.is_mine && <SharePanel slug={app.slug} />}

      {app.branch && (
        <div className="notice community-notice">
          <span className="badge neutral">COMMUNITY</span> A {app.branch.kind_label.toLowerCase()} of{" "}
          <Link to={`/app/${app.branch.parent_slug}`}>{app.branch.parent_title}</Link>, made by{" "}
          <b>{app.maker.display_name}</b>, not {app.branch.parent_maker}.
          {app.branch.note && <> {app.branch.note}</>}
        </div>
      )}

      {/* A browser game runs on its maker's website, which the trust panel says; no sandbox advice for it. */}
      {app.online.length > 0 && !inBrowser && <OnlineNotice app={app} />}

      {/* Two columns that run down the page, as on Steam: the pictures and then the description
          on the left; the title, "Get it" and the side panels on the right. On a narrow window it
          is one column in this order. */}
      <div className="app-head">
        <div className="app-media">
          {hasGallery ? (
            <Gallery items={app.gallery} title={app.title} />
          ) : (
            <div className="art-frame">
              <Art app={app} withName={false} className="hero-art" />
              <VerdictRibbon percent={app.not_slop_percent} />
            </div>
          )}
        </div>
        <div className="app-rail">
          <div className="app-side">
            {hasGallery && app.thumbnail_url && (
              <div className="art-frame">
                <Art app={app} withName={false} className="capsule" />
                <VerdictRibbon percent={app.not_slop_percent} />
              </div>
            )}
            <div>
              <div className="title-row">
                <AppIcon {...appIconProps(app)} size={48} className="app-head-icon" />
                <h1>{app.title}</h1>
                <StageBadge app={app} />
                <ReleaseDate app={app} />
                {age && <span className="badge neutral" title={`Rated ${age}`}>{age}</span>}
                {inBrowser && (
                  <span className="badge official">
                    <StoreIcon name="browser" size={12} />
                    PLAYS IN YOUR BROWSER
                  </span>
                )}
                <AwardBadges awards={app.awards} />
                <JamWinnerBadges prizes={app.jam_prizes} />
              </div>
              {app.content_labels.length > 0 && (
                <div className="label-chips" aria-label="Content labels">
                  {app.content_labels.map((l) => (
                    <span key={l} className="badge neutral">
                      {CONTENT_LABEL[l].toUpperCase()}
                    </span>
                  ))}
                </div>
              )}
              <div className="muted">
                by <b className="text">{app.maker.display_name}</b>
                {app.official_team && (
                  <>
                    {" "}
                    of{" "}
                    <Link to={`/teams/${app.official_team.slug}`} className="official-team">
                      {app.official_team.name} <span className="badge official" title="A studio verified through its GitHub organization">✓ OFFICIAL</span>
                    </Link>
                  </>
                )}{" "}
                · {app.kind === "game" ? "Game" : "App"}
              </div>
              {!app.private && (
                <RatingHeader
                  slug={app.slug}
                  title={app.title}
                  isMine={app.is_mine}
                  signedIn={Boolean(me)}
                  play={inBrowser ? <BrowserPlayLink slug={app.slug} address={app.play_address} /> : getItWith(null)}
                  interested={app.stage === "coming_soon" ? interested : undefined}
                  browser={inBrowser}
                />
              )}
            </div>
            {upcoming && (
              <div className="panel panel-pad stage-panel">
                {app.is_dead ? (
                  <>
                    <b className="bad">Dead project</b>
                    <div className="muted">
                      No code changes in {app.last_commit_at ? daysSince(app.last_commit_at) : "90+"} days
                    </div>
                  </>
                ) : (
                  <>
                    <b>{deadline}</b>
                    <div className="muted">
                      {STAGE_LABEL[app.stage]} since {formatDate(app.stage_entered_at)}
                    </div>
                  </>
                )}
              </div>
            )}
            {counted && players.data && (
              <div className="playing" title="Counted by Slop Pulse: players who launched it from SLAPorSLOP">
                <b>{players.data.playing_now.toLocaleString()}</b> playing now ·{" "}
                {players.data.peak_this_month.toLocaleString()} peak this month
              </div>
            )}
            <p className="lede">{app.summary}</p>
            {app.credits.length > 0 && (
              <div className="credits">
                <span className="badge official" title="This app's maker hired these creatives through People">
                  <StoreIcon name="made" size={12} />
                  MADE WITH PEOPLE
                </span>
                <span className="small">
                  {creditsByRole(app.credits).map(([role, people], i) => (
                    <span key={role}>
                      {i > 0 && " · "}
                      {role} by{" "}
                      {people.map((c, k) => (
                        <span key={c.handle}>
                          {k > 0 && (k === people.length - 1 ? " and " : ", ")}
                          <Link to={`/people/${c.handle}`}>{c.name}</Link>
                        </span>
                      ))}
                    </span>
                  ))}
                </span>
              </div>
            )}
            <div className="chips">
              {app.tag_details.map((t) => (
                <Link className="chip" key={t.slug} to={`/tag/${t.slug}`}>
                  {t.name}
                </Link>
              ))}
            </div>
            {app.is_mine && (
              <div className="row-actions">
                <Link className="btn" to={`/publish/${app.slug}`}>
                  <InlineIcon name="edit" /> Edit store page &amp; media
                </Link>
                <Link className="btn" to={`/publish/${app.slug}/releases`}>
                  <InlineIcon name="publish" /> Releases
                </Link>
              </div>
            )}
            <dl className="kv">
              <dt>Source</dt>
              <dd>
                <ExternalLink href={app.repo_url}>{app.repo_url.replace(/^https:\/\//, "")}</ExternalLink>
              </dd>
              <dt>Licence</dt>
              <dd>
                <code>{app.license_spdx}</code>
              </dd>
              <dt>Stage</dt>
              <dd>{STAGE_LABEL[app.stage]}</dd>
              {app.platforms.length > 0 && (
                <>
                  <dt>Runs on</dt>
                  <dd>{runsOn(app.platforms)}</dd>
                </>
              )}
              {app.last_commit_at && (
                <>
                  <dt>Last commit</dt>
                  <dd>{formatDate(app.last_commit_at)}</dd>
                </>
              )}
            </dl>
          </div>
          <aside className="side-col">
            <div className="panel panel-pad install-box">
              <h3>{app.stage === "coming_soon" ? "Coming soon" : inBrowser ? "Play it" : "Get it"}</h3>
              {app.stage === "coming_soon" ? (
                <p className="muted">{inBrowser ? "Not playable yet." : "No builds yet."} This is a Coming soon page.</p>
              ) : (
                getIt
              )}
              {/* Sandbox mode and demos are for what the SLAPorSLOP app installs; a browser game already plays in the browser. */}
              {app.stage !== "coming_soon" && !app.platforms.includes("any") && !inBrowser && <SandboxNote app={app} />}
              {!inBrowser && <DemoButton demo={app.demo} />}
              {app.stage !== "coming_soon" && <LabelNotes slug={app.slug} browser={inBrowser} />}
              {app.stage !== "coming_soon" && interested}
              {packages.length > 0 && (
                <p className="muted small packages">
                  Linux packages:{" "}
                  {packages.map((f, i) => (
                    <span key={f.platform}>
                      {i > 0 && " · "}
                      <ExternalLink href={f.url}>{f.platform === "linux-deb" ? ".deb" : ".rpm"}</ExternalLink>
                    </span>
                  ))}{" "}
                  <span className="faint">(installed by your system, not by SLAPorSLOP)</span>
                </p>
              )}
            </div>
            {!narrow && sidePanels}
          </aside>
        </div>
        <div className="app-body">
          {app.description_md.trim() ? (
            <div
              className="prose"
              onClick={onDescriptionClick}
              // Rendered with raw HTML disabled; see markdown.ts.
              dangerouslySetInnerHTML={{ __html: renderMarkdown(app.description_md) }}
            />
          ) : (
            <p className="muted">The maker hasn't written a description yet.</p>
          )}
          {/* A dedicated server has no page of its own, so no news (it's shown on its game's page). */}
          {!app.private && !app.server_game && (
            <AppNews key={app.slug} app={app} marked={marked} newsOn={newsOn} onNewsOn={setNewsOn} />
          )}
          {!app.private && <RatingPanel slug={app.slug} isMine={app.is_mine} signedIn={Boolean(me)} browser={inBrowser} />}
          {!app.private && <Reviews slug={app.slug} />}
          <AppLabel slug={app.slug} />
          {me && app.stage !== "coming_soon" && <BugReports slug={app.slug} browser={inBrowser} />}
          {!app.private && !app.platforms.includes("any") && <AppBounties slug={app.slug} title={app.title} />}
        </div>
        {narrow && <aside className="side-col app-more">{sidePanels}</aside>}
      </div>

      <SimilarShelves slug={app.slug} kind={app.kind} />
    </div>
  );
}

/** More like this (tags), what's popular, and something new to discover. Empty shelves are left out. */
function SimilarShelves({ slug, kind }: { slug: string; kind: AppDetail["kind"] }) {
  const similar = useLoad(() => api.similar(slug), [slug]);
  if (!similar.data) return null;
  const things = kind === "game" ? "games" : "apps";
  const shelves = [
    { title: "More like this", sub: "Shares the most tags", apps: similar.data.like_this },
    { title: "Popular right now", sub: `The most played ${things} this week`, apps: similar.data.popular },
    { title: "Discover something new", sub: `Fresh ${things} that haven't been found yet`, apps: similar.data.discover },
  ].filter((s) => s.apps.length > 0);
  return (
    <div className="similar">
      {shelves.map((s) => (
        <section key={s.title}>
          <SectionHeader title={s.title} sub={s.sub} />
          <Shelf apps={s.apps} empty={null} />
        </section>
      ))}
    </div>
  );
}

/** "Art by A and B · Music by C": each creative once per role, in the order they were credited. */
export function creditsByRole(credits: Credit[]): Array<[string, Credit[]]> {
  const roles: Array<[string, Credit[]]> = [];
  for (const c of credits) {
    let entry = roles.find(([r]) => r === c.role);
    if (!entry) roles.push((entry = [c.role, []]));
    if (!entry[1].some((x) => x.handle === c.handle)) entry[1].push(c);
  }
  return roles;
}

/** What the store page's "Runs on" says: "Windows · Linux (also as .deb)", or "Your browser". */
export function runsOn(platforms: AppPlatform[]): string {
  if (platforms.includes("browser")) return "Your browser";
  const parts: string[] = [];
  if (platforms.includes("windows")) parts.push("Windows");
  if (platforms.includes("linux")) {
    const pkgs = [platforms.includes("linux-deb") && ".deb", platforms.includes("linux-rpm") && ".rpm"].filter(Boolean);
    parts.push(pkgs.length ? `Linux (also as ${pkgs.join(" and ")})` : "Linux");
  }
  return parts.join(" · ");
}

const BRANCH_LABEL: Record<string, string> = {
  mod: "Modded version",
  fix: "Fix",
  translation: "Translation",
  port: "Port",
  other: "Other",
};
const PLATFORM_NAME: Record<string, string> = { windows: "Windows", linux: "Linux", "linux-deb": ".deb", "linux-rpm": ".rpm" };

/** A community build's caveats (DESIGN §9), ticked before it can be installed. Donating doesn't
 * wait for the tick. */
function CommunityGate({ app, donate, children }: { app: AppDetail; donate?: ReactNode; children: ReactNode }) {
  const [ok, setOk] = useState(false);
  if (!app.branch) return <>{children}</>;
  if (ok) return <>{children}</>;
  return (
    <>
      <div className="community-gate">
        <ul className="small">
          <li>
            Made by {app.maker.display_name}, not {app.branch.parent_maker}.
          </li>
          <li>Checked the same way as every app on SLAPorSLOP.</li>
          <li>May lag behind {app.branch.parent_title}'s official updates.</li>
          <li>
            Read <ExternalLink href={app.repo_url}>its README</ExternalLink> first.
          </li>
        </ul>
        <label className="check">
          <input type="checkbox" checked={ok} onChange={(e) => setOk(e.target.checked)} />
          <span>I understand this is a community build.</span>
        </label>
      </div>
      {donate && <div className="get-row">{donate}</div>}
    </>
  );
}

/** The Community area: mods for this app, then community builds (ones that fill a platform gap
 * first). Both are made by other people and checked and reviewed like any app. */
function CommunityBuilds({ app }: { app: AppDetail }) {
  const mods = app.community.filter((b) => b.branch_kind === "addon");
  const builds = app.community.filter((b) => b.branch_kind !== "addon");
  return (
    <div className="panel panel-pad community-builds">
      <h3>Community</h3>
      <h4>Mods</h4>
      {mods.length === 0 ? (
        <p className="muted small">None yet. Mods are checked like apps; only published ones are listed.</p>
      ) : (
        <ul className="plain">
          {mods.map((b) => (
            <li key={b.slug}>
              <Link to={`/app/${b.slug}`}>
                <b>{b.title}</b>
              </Link>{" "}
              <span className="badge neutral">MOD</span>
              {b.mod_code && <span className="badge neutral">CONTAINS CODE</span>}
              {b.mod_online && <span className="badge warn">GOES ONLINE</span>}
              <div className="muted small">
                by {b.author}
                {b.branch_note && <> · {b.branch_note}</>}
                {b.not_slop_percent !== null && <> · {b.not_slop_percent}% Slaps</>}
              </div>
            </li>
          ))}
        </ul>
      )}
      <h4>Community builds</h4>
      {builds.length === 0 ? (
        <p className="muted small">None yet. Modded versions, fixes, translations and ports from forks show here.</p>
      ) : (
        <ul className="plain">
          {builds.map((b) => (
            <li key={b.slug}>
              <Link to={`/app/${b.slug}`}>
                <b>{b.title}</b>
              </Link>{" "}
              <span className="badge neutral">COMMUNITY</span>
              <div className="muted small">
                {BRANCH_LABEL[b.branch_kind] ?? b.branch_kind} by {b.author}
                {b.adds.length > 0 && <> · adds {b.adds.map((p) => PLATFORM_NAME[p] ?? p).join(", ")}</>}
                {b.not_slop_percent !== null && <> · {b.not_slop_percent}% Slaps</>}
              </div>
            </li>
          ))}
        </ul>
      )}
      {!app.is_mine && (
        <div className="row-actions small">
          <Link to={`/app/${app.slug}/branch?kind=addon`}>Publish a mod →</Link>
          <Link to={`/app/${app.slug}/branch`}>Register a branch from your fork →</Link>
        </div>
      )}
    </div>
  );
}

/** Who a private app is shared with (the owner's view): people, and player teams. */
function SharePanel({ slug }: { slug: string }) {
  const shares = useLoad(() => api.private.shares(slug), [slug]);
  const myTeams = useLoad(() => api.teams.mine().then((m) => m.teams.filter((t) => t.kind === "player")), []);
  const friends = useLoad(() => api.friends.list().then((f) => f.friends), []);
  const [friend, setFriend] = useState("");
  const [who, setWho] = useState("");
  const [team, setTeam] = useState("");
  const [error, setError] = useState<string>();
  const run = async (action: () => Promise<unknown>) => {
    setError(undefined);
    try {
      await action();
      shares.reload();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
  };
  const add = async (e: FormEvent) => {
    e.preventDefault();
    await run(() => api.private.share(slug, { user: who }));
    setWho("");
  };
  const teamsLeft = (myTeams.data ?? []).filter((t) => !shares.data?.some((s) => s.team === t.slug));
  const friendsLeft = (friends.data ?? []).filter((f) => !shares.data?.some((s) => s.user_id === f.id));
  return (
    <div className="panel panel-pad share-panel">
      <h3>Shared with</h3>
      {shares.data?.length ? (
        <ul className="plain">
          {shares.data.map((s) => (
            <li key={s.user_id ?? s.team ?? s.name}>
              {s.user_id ? <Link to={`/u/${s.user_id}`}>{s.name}</Link> : <Link to={`/teams/${s.team}`}>
                  <InlineIcon name="teams" /> {s.name}
                </Link>}{" "}
              <button
                type="button"
                className="link-btn small muted"
                onClick={() =>
                  void run(() => (s.user_id ? api.private.unshare(slug, s.user_id) : api.private.unshareTeam(slug, s.team!)))
                }
              >
                Stop sharing
              </button>
            </li>
          ))}
        </ul>
      ) : (
        <p className="muted small">Nobody yet.</p>
      )}
      {friendsLeft.length > 0 && (
        <div className="row-actions">
          <select aria-label="One of your friends" value={friend} onChange={(e) => setFriend(e.target.value)}>
            <option value="">Pick a friend…</option>
            {friendsLeft.map((f) => (
              <option key={f.id} value={f.id}>
                {f.name}
              </option>
            ))}
          </select>
          <button
            type="button"
            className="btn small"
            disabled={!friend}
            onClick={() => void run(() => api.private.share(slug, { user: friend })).then(() => setFriend(""))}
          >
            Share with them
          </button>
        </div>
      )}
      <form className="row-actions" onSubmit={(e) => void add(e)}>
        <input
          aria-label="Their profile link"
          placeholder={friendsLeft.length > 0 ? "Or paste someone's profile link" : "Paste their profile link"}
          value={who}
          onChange={(e) => setWho(e.target.value)}
        />
        <button className="btn small" disabled={!who.trim()}>
          Share
        </button>
      </form>
      {teamsLeft.length > 0 && (
        <div className="row-actions">
          <select aria-label="One of your teams" value={team} onChange={(e) => setTeam(e.target.value)}>
            <option value="">Or one of your player teams…</option>
            {teamsLeft.map((t) => (
              <option key={t.slug} value={t.slug}>
                {t.name}
              </option>
            ))}
          </select>
          <button type="button" className="btn small" disabled={!team} onClick={() => void run(() => api.private.share(slug, { team })).then(() => setTeam(""))}>
            Share with the team
          </button>
        </div>
      )}
      <p className="faint small">
        They see it once a release is published, and download it straight from your release page through short-lived links.
        Never with official teams.
      </p>
      {error && (
        <p className="form-error" role="alert">
          {error}
        </p>
      )}
    </div>
  );
}

/** What's known about running the app in sandbox mode (DESIGN §6). */
function SandboxNote({ app }: { app: AppDetail }) {
  // The maker's word holds until a release's code shows saves outside the save folder.
  const ready = app.sandbox_ready && !app.sandbox_mismatch;
  if (!ready && !app.sandbox_trouble) return null;
  return (
    <p className="small sandbox-note">
      {ready && (
        <>
          <span className="badge neutral">WORKS IN SANDBOX MODE</span>{" "}
          <span className="muted">The maker says so: it keeps its saves in SLAPorSLOP's save folder.</span>
        </>
      )}
      {app.sandbox_trouble && (
        <span className="muted">
          {ready && " "}Some players say it doesn't start in sandbox mode.
        </span>
      )}
    </p>
  );
}

/** Apps that go online talk to servers SLAPorSLOP can't check (SECURITY §6.1). */
function OnlineNotice({ app }: { app: AppDetail }) {
  return (
    <div className="notice online-notice" role="note">
      <span className="badge warn">PLAYS ONLINE · SERVERS NOT CHECKED</span>{" "}
      SLAPorSLOP checked this {app.kind === "game" ? "game" : "app"}'s code, but it can't check the servers it connects to, and
      those can change at any time. A server could send something that harms your computer through a bug in the{" "}
      {app.kind === "game" ? "game" : "app"}. We suggest running it in <b>sandbox mode</b> in the SLAPorSLOP app, where it can use
      only its own files and saves.
      <ul className="small">
        {app.online.map((k) => (
          <li key={k}>{ONLINE_LABEL[k]}</li>
        ))}
        {app.online_hosts.length > 0 && <li>Servers: {app.online_hosts.join(", ")}</li>}
      </ul>
    </div>
  );
}
