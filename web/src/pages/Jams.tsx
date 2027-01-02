// SPDX-License-Identifier: AGPL-3.0-or-later
// Game jams (crates/slop-api/src/jams.rs): the list, and a jam's own page with its theme, dates,
// prizes and rules, entering, and the entries (prize winners first, then by rating). The theme
// stays hidden until the jam starts.

import { useState, type FormEvent } from "react";
import { Link, useParams } from "react-router";

import { api, type JamPage as Jam, type JamSummary } from "../api";
import { CopyLine, siteAddress } from "../components/CopyLine";
import { Explain } from "../components/Fold";
import { daysLeft, entriesText, isSpring2027Active, jamWhen, JamSaid, useJamEntry } from "../components/Jams";
import { StoreFrame } from "../components/StoreNav";
import { AppTile, ErrorState, Loading, SectionHeader } from "../components/ui";
import { useDocumentTitle, useLoad } from "../hooks";
import { useSession } from "../session";

const PHASES: Array<[JamSummary["phase"], string]> = [
  ["running", "On now"],
  ["upcoming", "Coming up"],
  ["ended", "Past Build-Offs"],
];

export function jamAgentPrompt(origin: string, slug: string): string {
  return `Read ${origin}/start.md and publish this project on SLAPorSLOP (connect via ${origin}/v1/oauth/device or ${origin}/mcp, create the store page, pull media, submit and publish the release), then help me enter the Build-Off at ${origin}/jams/${slug}.`;
}

export function Jams() {
  useDocumentTitle("Build-Offs");
  const jams = useLoad(() => api.jams.list(), []);
  return (
    <StoreFrame sidebar>
      <div className="crumbs">
        <Link to="/">Store</Link> › Discover
      </div>
      <h1 className="page-title">Build-Offs</h1>
      <p className="muted">
        SLAPorSLOP runs themed Build-Offs with judged prizes, alongside community Slaps / Slop ratings from players.
        {isSpring2027Active() && (
          <>
            {" "}
            <Link to="/build-off">See the Spring 2027 Build-Off rules &amp; prizes</Link>.
          </>
        )}
      </p>
      {jams.error ? (
        <ErrorState error={jams.error} onRetry={jams.reload} />
      ) : !jams.data ? (
        <Loading />
      ) : jams.data.length === 0 ? (
        <div className="empty-state">
          No Build-Offs yet. Until there's one, <Link to="/publish">publish what you're making</Link>.
        </div>
      ) : (
        PHASES.map(([phase, name]) => {
          const list = jams.data!.filter((j) => j.phase === phase);
          return (
            list.length > 0 && (
              <section key={phase} aria-labelledby={`jams-${phase}`}>
                <h2 className="section-title" id={`jams-${phase}`}>
                  {name}
                </h2>
                {list.map((j) => (
                  <article key={j.slug} className="panel panel-pad">
                    <h3>
                      <Link to={`/jams/${j.slug}`}>{j.title}</Link>
                    </h3>
                    <p>
                      {j.theme ? (
                        <>
                          Theme: <b>{j.theme}</b>
                        </>
                      ) : (
                        "The theme is a surprise until it starts."
                      )}
                    </p>
                    <p className="muted small">
                      {jamWhen(j)}
                      {phase !== "upcoming" && ` · ${entriesText(j.entries)}`}
                      {j.prizes.length > 0 && ` · First prize: ${j.prizes[0]}`}
                    </p>
                    {j.winners && j.winners.length > 0 && (
                      <div className="jam-winners-row">
                        {j.winners.slice(0, 4).map((w) => (
                          <Link key={w.slug} to={`/app/${w.slug}`} className="badge award">
                            <span aria-hidden="true">🏆</span> {w.title} · {w.prize}
                          </Link>
                        ))}
                      </div>
                    )}
                  </article>
                ))}
              </section>
            )
          );
        })
      )}
    </StoreFrame>
  );
}

export function JamPage() {
  const { slug = "" } = useParams();
  const { me } = useSession();
  const loaded = useLoad(() => api.jams.one(slug), [slug, me?.id]);
  const [changed, setChanged] = useState<Jam>();
  // What entering or leaving answered, until the page is about another jam or loads again.
  const [from, setFrom] = useState(loaded.data);
  if (from !== loaded.data) {
    setFrom(loaded.data);
    setChanged(undefined);
  }
  const jam = changed ?? loaded.data;
  useDocumentTitle(jam?.title ?? "Build-Offs");
  const remaining = jam?.phase === "running" ? daysLeft(jam.ends_at) : null;
  return (
    <StoreFrame sidebar>
      <div className="crumbs">
        <Link to="/">Store</Link> › <Link to="/jams">Build-Offs</Link>
      </div>
      {loaded.error ? (
        <ErrorState error={loaded.error} onRetry={loaded.reload} />
      ) : !jam ? (
        <Loading />
      ) : (
        <>
          <h1 className="page-title">{jam.title}</h1>
          <p>
            {jam.theme ? (
              <>
                The theme is <b>{jam.theme}</b>.
              </>
            ) : (
              "The theme is a surprise until it starts."
            )}
          </p>
          <p className="muted">
            {jam.phase === "upcoming" ? `${jamWhen(jam)} and ends ${jamWhen({ ...jam, phase: "running" }).slice(5)}` : jamWhen(jam)}
            {remaining !== null && ` (${remaining} ${remaining === 1 ? "day" : "days"} left)`}. Times are in your own time zone.
          </p>
          <EnterPanel jam={jam} signedIn={!!me} onChanged={setChanged} />
          {jam.about && (
            <section aria-labelledby="jam-about">
              <h2 id="jam-about" className="section-title">
                About
              </h2>
              <p className="pre-wrap">{jam.about}</p>
            </section>
          )}
          {jam.prizes.length > 0 && (
            <section aria-labelledby="jam-prizes">
              <h2 id="jam-prizes" className="section-title">
                Prizes
              </h2>
              <ol>
                {jam.prizes.map((p, i) => (
                  <li key={i}>{p}</li>
                ))}
              </ol>
            </section>
          )}
          <section aria-labelledby="jam-rules">
            <h2 id="jam-rules" className="section-title">
              Rules
            </h2>
            <ul>
              <li>Every eligible new application submitted during the Build-Off is entered automatically.</li>
              <li>Users may only win one prize across all of their applications.</li>
              <li>Entries are ordinary store pages, open source and checked like any other. Only those in the store show here.</li>
              <li>Prizes are judged by SLAPorSLOP and awarded with a winner badge on the app's store page; players also rate entries Slaps or Slop.</li>
            </ul>
            {jam.rules && <p className="pre-wrap">{jam.rules}</p>}
          </section>
          {jam.phase !== "upcoming" && (
            <section id="entries" aria-label="Entries">
              <SectionHeader
                title="Entries"
                sub="Prize winners first, then the most Slaps. Prizes are judged by SLAPorSLOP; ratings show from 5 player votes."
              />
              {jam.apps.length === 0 ? (
                <div className="empty-state">
                  {jam.phase === "running" ? "No entries in the store yet." : "No entries made it to the store."}
                </div>
              ) : (
                <div className="shelf">
                  {jam.apps.map((a) => (
                    <AppTile key={a.slug} app={a} reason={a.prize ? `🏆 ${a.prize}` : undefined} />
                  ))}
                </div>
              )}
            </section>
          )}
        </>
      )}
    </StoreFrame>
  );
}

/** Entering, and what the maker entered. Only while the jam runs (or when they have entries). */
function EnterPanel({ jam, signedIn, onChanged }: { jam: Jam; signedIn: boolean; onChanged: (jam: Jam) => void }) {
  const [app, setApp] = useState("");
  const entry = useJamEntry(jam.slug, onChanged);
  const mine = jam.mine;
  const enteredList = mine?.entries ?? (mine?.entry ? [mine.entry] : []);
  const running = jam.phase === "running";
  if (!running && enteredList.length === 0) return null;
  const chosen = mine?.can_enter.find((a) => a.slug === app) ?? mine?.can_enter[0];
  const newAppPath = `/publish/new?jam=${encodeURIComponent(jam.slug)}`;
  const enter = (e: FormEvent) => {
    e.preventDefault();
    if (chosen) void entry.enter(chosen.slug, chosen.title);
  };
  return (
    <section id="enter" className="panel panel-pad" aria-labelledby="jam-enter">
      <h2 id="jam-enter">
        {enteredList.length > 1 ? "Your entries" : enteredList.length === 1 ? "Your entry" : "Enter the Build-Off"}
      </h2>
      {enteredList.length > 0 && (
        <ul className="plain">
          {enteredList.map((item) => (
            <li key={item.slug}>
              <p>
                <b>{item.title}</b>
                {item.in_store ? (
                  <>
                    {" "}
                    is in. <Link to={`/app/${item.slug}`}>See its page</Link>
                  </>
                ) : (
                  <>
                    {running ? " isn't in the store yet, so it doesn't show here. " : " didn't show here: it isn't in the store. "}
                    <Link to={`/publish/${item.slug}/manage`}>Put it in the store</Link>
                    {jam.skip_wait && ". Entries don't wait between new apps."}
                  </>
                )}
              </p>
              {running && (
                <button
                  type="button"
                  className="btn small"
                  disabled={entry.busy}
                  onClick={() => void entry.leave(item.slug, item.title)}
                >
                  {entry.busy ? "Taking it out…" : `Take ${enteredList.length > 1 ? item.title : "it"} out of the Build-Off`}
                </button>
              )}
            </li>
          ))}
        </ul>
      )}
      {!signedIn || !mine ? (
        <>
          <p className="muted">
            Every eligible open-source browser game or Windows/Linux app you submit is entered automatically. Users may only win
            one prize across all of their applications.
          </p>
          <div className="row-actions">
            <Link className="btn slime" to={`/signin?return_to=/jams/${jam.slug}`}>
              Sign in
            </Link>
            <Link className="btn" to="/publish/guide">
              How publishing works
            </Link>
          </div>
        </>
      ) : running && chosen ? (
        <form className="form" onSubmit={enter}>
          <label>
            {enteredList.length > 0 ? "Enter another app" : "Your app"}
            <select value={chosen.slug} onChange={(e) => setApp(e.target.value)}>
              {mine.can_enter.map((a) => (
                <option key={a.slug} value={a.slug}>
                  {a.title}
                  {a.in_store ? "" : " (not in the store yet)"}
                </option>
              ))}
            </select>
          </label>
          {jam.skip_wait && (
            <p className="faint small">Your entry can go in the store without the wait between new apps.</p>
          )}
          <div className="row-actions">
            <button type="submit" className="btn small slime" disabled={entry.busy}>
              {entry.busy ? "Entering…" : "Enter"}
            </button>
            <Link to={newAppPath} className="btn small ghost">
              Add another app
            </Link>
          </div>
        </form>
      ) : running ? (
        <>
          <p>
            {enteredList.length > 0
              ? "Every new application you submit is entered automatically. Users may only win one prize across all of their applications."
              : "Every new application you submit is entered automatically. Add what you're making as a draft to get started."}
          </p>
          <Link to={newAppPath} className="btn small slime">
            {enteredList.length > 0 ? "Add another app" : "Add your app"}
          </Link>
        </>
      ) : null}
      {running && (
        <Explain summary="Using an AI coding agent? Copy this prompt">
          <p>Give this to Claude Code, Antigravity, Cursor, Gemini CLI, Codex or any coding agent to set up your repository and store page:</p>
          <CopyLine text={jamAgentPrompt(siteAddress(), jam.slug)} label="Copy prompt for your AI agent" />
        </Explain>
      )}
      <JamSaid said={entry.said} error={entry.error} />
    </section>
  );
}
