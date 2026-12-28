// SPDX-License-Identifier: AGPL-3.0-or-later
// Game jams (crates/slop-api/src/jams.rs) wherever they show outside their own pages: the notice on
// the store's front page, and entering an app from its Manage page.

import { useEffect, useRef, useState } from "react";
import { Link } from "react-router";

import { api, ApiError, type JamPage, type JamSummary } from "../api";
import { useLoad } from "../hooks";
import { newAppLimitChanged, waitUntil } from "./NewAppLimit";

/** How soon a jam has to start to be announced on the front page. */
const SOON_DAYS = 14;

/** "Ends Jan 11, 2027, 9:30 AM", in the viewer's own time zone. */
export function jamWhen(jam: Pick<JamSummary, "phase" | "starts_at" | "ends_at">): string {
  if (jam.phase === "upcoming") return `Starts ${waitUntil(jam.starts_at)}`;
  return jam.phase === "running" ? `Ends ${waitUntil(jam.ends_at)}` : `Ended ${waitUntil(jam.ends_at)}`;
}

/** "1 entry", "12 entries". */
export function entriesText(n: number): string {
  return `${n.toLocaleString()} ${n === 1 ? "entry" : "entries"}`;
}

/** The jam to announce: the running one that ends first, or the next to start within two weeks. */
export function jamToAnnounce(jams: JamSummary[], now: number = Date.now()): JamSummary | undefined {
  return (
    jams.find((j) => j.phase === "running") ??
    jams.find((j) => j.phase === "upcoming" && new Date(j.starts_at).getTime() - now < SOON_DAYS * 86_400_000)
  );
}

/** On the front page while a jam runs or is about to start. Nothing otherwise. */
export function JamNotice() {
  const jams = useLoad(() => api.jams.list(), []);
  const jam = jams.data && jamToAnnounce(jams.data);
  if (!jam) return null;
  return (
    <section className="notice invite-notice" aria-labelledby="jam-notice">
      <h2 id="jam-notice">
        {jam.phase === "running" ? "Game jam on now" : "Game jam coming up"}: <Link to={`/jams/${jam.slug}`}>{jam.title}</Link>
      </h2>
      <p>
        {jam.theme && (
          <>
            The theme is <b>{jam.theme}</b>.{" "}
          </>
        )}
        {jamWhen(jam)}.
        {jam.phase === "running" && jam.entries > 0 && ` ${entriesText(jam.entries)} so far: play them and vote.`}
      </p>
    </section>
  );
}

/** Runs entering or leaving, keeping the error and what just happened. */
export function useJamEntry(jam: string, onChanged: (page: JamPage) => void) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();
  const [said, setSaid] = useState("");
  const run = async (action: () => Promise<JamPage>, done: string) => {
    setBusy(true);
    setError(undefined);
    setSaid("");
    try {
      onChanged(await action());
      setSaid(done);
      // An entry may go in the store without the wait between new apps.
      newAppLimitChanged();
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };
  return {
    busy,
    error,
    said,
    enter: (app: string, title: string) => run(() => api.jams.enter(jam, app), `${title} is entered.`),
    leave: () => run(() => api.jams.leave(jam), "Taken out of the jam. You can enter again until it ends."),
  };
}

/** What just happened, said out loud and given focus: the button that did it is gone. */
export function JamSaid({ said, error }: { said: string; error?: string }) {
  const result = useRef<HTMLParagraphElement>(null);
  useEffect(() => {
    if (said) result.current?.focus();
  }, [said]);
  return (
    <>
      {said && (
        <p ref={result} tabIndex={-1} className="small" role="status">
          {said}
        </p>
      )}
      {error && (
        <p className="form-error" role="alert">
          {error}
        </p>
      )}
    </>
  );
}

/** On an app's Manage page while a jam runs that it's in, or could enter. */
export function JamPanel({ slug, title }: { slug: string; title: string }) {
  const jams = useLoad(() => api.jams.list(), []);
  return (
    <>
      {jams.data
        ?.filter((j) => j.phase === "running")
        .map((j) => <JamForApp key={j.slug} jam={j.slug} slug={slug} title={title} />)}
    </>
  );
}

function JamForApp({ jam: jamSlug, slug, title }: { jam: string; slug: string; title: string }) {
  const loaded = useLoad(() => api.jams.one(jamSlug), [jamSlug]);
  const [changed, setChanged] = useState<JamPage>();
  const entry = useJamEntry(jamSlug, setChanged);
  const jam = changed ?? loaded.data;
  const entered = jam?.mine?.entry;
  const isEntry = entered?.slug === slug;
  if (!jam?.mine || (!isEntry && !jam.mine.can_enter.some((a) => a.slug === slug))) return null;
  return (
    <section className="panel panel-pad" aria-labelledby={`jam-${jam.slug}`}>
      <h2 id={`jam-${jam.slug}`}>
        Game jam: <Link to={`/jams/${jam.slug}`}>{jam.title}</Link>
      </h2>
      {isEntry ? (
        <>
          <p>
            <b>This app is your entry.</b>{" "}
            {entered.in_store
              ? "It's among the entries, ranked by its rating."
              : "It shows among the entries once it's in the store."}
            {!entered.in_store && jam.skip_wait && " Entries don't wait between new apps."}
          </p>
          <p className="muted small">{jamWhen(jam)}.</p>
          <button type="button" className="btn small" disabled={entry.busy} onClick={() => void entry.leave()}>
            {entry.busy ? "Taking it out…" : "Take it out of the jam"}
          </button>
        </>
      ) : (
        <>
          <p>
            The theme is <b>{jam.theme}</b>. {jamWhen(jam)}. One entry per maker.
            {jam.skip_wait && " Your entry can go in the store without the wait between new apps."}
          </p>
          <button type="button" className="btn small slime" disabled={entry.busy} onClick={() => void entry.enter(slug, title)}>
            {entry.busy ? "Entering…" : "Enter this app"}
          </button>
        </>
      )}
      <JamSaid said={entry.said} error={entry.error} />
    </section>
  );
}
