// SPDX-License-Identifier: AGPL-3.0-or-later
// Game jams (crates/slop-api/src/jams.rs): the list, and a jam's own page with its theme, dates,
// prizes and rules, entering, and the entries ranked by their rating. The theme stays hidden until
// the jam starts.

import { useState, type FormEvent } from "react";
import { Link, useParams } from "react-router";

import { api, type JamPage as Jam, type JamSummary } from "../api";
import { entriesText, jamWhen, JamSaid, useJamEntry } from "../components/Jams";
import { StoreFrame } from "../components/StoreNav";
import { AppTile, ErrorState, Loading, SectionHeader } from "../components/ui";
import { useDocumentTitle, useLoad } from "../hooks";
import { useSession } from "../session";

const PHASES: Array<[JamSummary["phase"], string]> = [
  ["running", "On now"],
  ["upcoming", "Coming up"],
  ["ended", "Past jams"],
];

export function Jams() {
  useDocumentTitle("Game jams");
  const jams = useLoad(() => api.jams.list(), []);
  return (
    <StoreFrame sidebar>
      <div className="crumbs">
        <Link to="/">Store</Link> › Discover
      </div>
      <h1 className="page-title">Game jams</h1>
      <p className="muted">
        SLAPorSLOP sets a theme and a deadline, makers build something new, and players decide with their votes.
      </p>
      {jams.error ? (
        <ErrorState error={jams.error} onRetry={jams.reload} />
      ) : !jams.data ? (
        <Loading />
      ) : jams.data.length === 0 ? (
        <div className="empty-state">
          No jams yet. Until there's one, <Link to="/publish">publish what you're making</Link>.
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
  useDocumentTitle(jam?.title ?? "Game jams");
  return (
    <StoreFrame sidebar>
      <div className="crumbs">
        <Link to="/">Store</Link> › <Link to="/jams">Game jams</Link>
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
            {jam.phase === "upcoming" ? `${jamWhen(jam)} and ends ${jamWhen({ ...jam, phase: "running" }).slice(5)}` : jamWhen(jam)}. Times are
            in your own time zone.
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
              <li>Enter something new: an app that wasn't in the store before the jam started.</li>
              <li>One entry per maker. You can change it until the jam ends.</li>
              <li>Entries are ordinary store pages, open source and checked like any other. Only those in the store show here.</li>
            </ul>
            {jam.rules && <p className="pre-wrap">{jam.rules}</p>}
          </section>
          {jam.phase !== "upcoming" && (
            <section aria-label="Entries">
              <SectionHeader title="Entries" sub="Prize winners first, then the most Slaps. A rating shows from 5 votes." />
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

/** Entering, and what the maker entered. Only while the jam runs. */
function EnterPanel({ jam, signedIn, onChanged }: { jam: Jam; signedIn: boolean; onChanged: (jam: Jam) => void }) {
  const [app, setApp] = useState("");
  const entry = useJamEntry(jam.slug, onChanged);
  const mine = jam.mine;
  const entered = mine?.entry;
  const running = jam.phase === "running";
  if (!running && !entered) return null;
  const chosen = mine?.can_enter.find((a) => a.slug === app) ?? mine?.can_enter[0];
  const enter = (e: FormEvent) => {
    e.preventDefault();
    if (chosen) void entry.enter(chosen.slug, chosen.title);
  };
  return (
    <section className="panel panel-pad" aria-labelledby="jam-enter">
      <h2 id="jam-enter">{entered ? "Your entry" : "Enter the jam"}</h2>
      {entered ? (
        <>
          <p>
            <b>{entered.title}</b>
            {entered.in_store ? (
              <>
                {" "}
                is in. <Link to={`/app/${entered.slug}`}>See its page</Link>
              </>
            ) : (
              <>
                {running ? " isn't in the store yet, so it doesn't show here. " : " didn't show here: it isn't in the store. "}
                <Link to={`/publish/${entered.slug}/manage`}>Put it in the store</Link>
                {jam.skip_wait && ". Entries don't wait between new apps."}
              </>
            )}
          </p>
          {running && (
            <button type="button" className="btn small" disabled={entry.busy} onClick={() => void entry.leave()}>
              {entry.busy ? "Taking it out…" : "Take it out of the jam"}
            </button>
          )}
        </>
      ) : !signedIn || !mine ? (
        <p>
          <Link to={`/signin?return_to=/jams/${jam.slug}`}>Sign in</Link> to enter.
        </p>
      ) : chosen ? (
        <form className="form" onSubmit={enter}>
          <label>
            Your app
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
            <Link to="/publish/new" className="btn small ghost">
              Add another app
            </Link>
          </div>
        </form>
      ) : (
        <>
          <p>You have nothing new to enter yet. Add what you're making as a draft, then enter it here.</p>
          <Link to="/publish/new" className="btn small slime">
            Add your app
          </Link>
        </>
      )}
      <JamSaid said={entry.said} error={entry.error} />
    </section>
  );
}
