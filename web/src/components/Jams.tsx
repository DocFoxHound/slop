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
/** How long after ending a jam with winners stays celebrated on the front page. */
const WINNERS_DAYS = 30;
/** End of the inaugural Spring 2027 Build-Off (March 31, 2027 23:59:59 UTC). */
export const SPRING_2027_ENDS_AT = "2027-03-31T23:59:59Z";
const DISMISS_PREFIX = "slop:jam-dismissed:";

export function isSpring2027Active(now: number = Date.now()): boolean {
  return now < Date.parse(SPRING_2027_ENDS_AT);
}

function isDismissed(key: string): boolean {
  try {
    return window.localStorage.getItem(DISMISS_PREFIX + key) === "1";
  } catch {
    return false;
  }
}

function markDismissed(key: string) {
  try {
    window.localStorage.setItem(DISMISS_PREFIX + key, "1");
  } catch {
    // Private browsing or disabled storage: dismiss for this session only.
  }
}

/** "Ends Jan 11, 2027, 9:30 AM", in the viewer's own time zone. */
export function jamWhen(jam: Pick<JamSummary, "phase" | "starts_at" | "ends_at">): string {
  if (jam.phase === "upcoming") return `Starts ${waitUntil(jam.starts_at)}`;
  return jam.phase === "running" ? `Ends ${waitUntil(jam.ends_at)}` : `Ended ${waitUntil(jam.ends_at)}`;
}

/** "1 entry", "12 entries". */
export function entriesText(n: number): string {
  return `${n.toLocaleString()} ${n === 1 ? "entry" : "entries"}`;
}

/** Days remaining until `iso` (rounded up, at least 1 while in the future). */
export function daysLeft(iso: string, now: number = Date.now()): number | null {
  const ms = new Date(iso).getTime() - now;
  if (Number.isNaN(ms) || ms <= 0) return null;
  return Math.max(1, Math.ceil(ms / 86_400_000));
}

/**
 * The jam to announce on the front page and surface in the store nav: the running one ending
 * first, else one starting within two weeks, else an ended jam with winners from the last 30 days.
 */
export function jamToAnnounce(jams: JamSummary[], now: number = Date.now()): JamSummary | undefined {
  return (
    jams.find((j) => j.phase === "running") ??
    jams.find((j) => j.phase === "upcoming" && new Date(j.starts_at).getTime() - now < SOON_DAYS * 86_400_000) ??
    jams.find(
      (j) =>
        j.phase === "ended" &&
        Boolean(j.winners?.length) &&
        now - new Date(j.ends_at).getTime() < WINNERS_DAYS * 86_400_000,
    )
  );
}

/** On the front page while a jam runs, is about to start, or recently announced winners. */
export function JamNotice() {
  const jams = useLoad(() => api.jams.list(), []);
  const [dismissedKey, setDismissedKey] = useState<string | null>(null);
  const jam = jams.data && jamToAnnounce(jams.data);
  const showSpringFallback = jams.data !== undefined && !jam && isSpring2027Active();
  const key = jam ? `${jam.slug}:${jam.phase}` : showSpringFallback ? "spring-2027" : null;
  if (!key || dismissedKey === key || isDismissed(key)) return null;

  const dismiss = () => {
    markDismissed(key);
    setDismissedKey(key);
  };
  const closeBtn = (
    <button type="button" className="jam-banner-close" aria-label="Dismiss Build-Off announcement" onClick={dismiss}>
      <span aria-hidden="true">×</span>
    </button>
  );

  if (showSpringFallback) {
    const remaining = daysLeft(SPRING_2027_ENDS_AT);
    return (
      <section className="notice invite-notice jam-banner jam-banner-spring" aria-labelledby="jam-notice">
        {closeBtn}
        <div className="jam-banner-head">
          <span className="badge official">SPRING 2027 BUILD-OFF · ON NOW</span>
          <span className="badge award">
            <span aria-hidden="true">🏆</span> $1,000 1st Prize · $100 Category Prizes
          </span>
          {remaining !== null && (
            <span className="muted small">
              {remaining} {remaining === 1 ? "day" : "days"} left
            </span>
          )}
        </div>
        <h2 id="jam-notice">
          <Link to="/build-off">Spring 2027 Build-Off: Ship something that slaps</Link>
        </h2>
        <p>
          Release an original, open-source AI-made game or app out of Beta by <b>March 31, 2027</b>. Cash prizes ($1,000 1st,
          $500 2nd, $250 3rd, $100 Best in Category, $50 Honorable Mentions) delivered through your app's donation box.
        </p>
        <div className="jam-banner-actions">
          <Link to="/build-off" className="btn small slime">
            See rules &amp; prizes
          </Link>
          <Link to="/publish" className="btn small">
            Publish your app
          </Link>
        </div>
      </section>
    );
  }

  if (!jam) return null;

  if (jam.phase === "ended" && jam.winners && jam.winners.length > 0) {
    return (
      <section className="notice jam-banner jam-winners-banner" aria-labelledby="jam-notice">
        {closeBtn}
        <div className="jam-banner-head">
          <span className="badge award">
            <span aria-hidden="true">🏆</span> BUILD-OFF WINNERS
          </span>
          <span className="muted small">{jamWhen(jam)}</span>
        </div>
        <h2 id="jam-notice">
          Build-Off winners: <Link to={`/jams/${jam.slug}`}>{jam.title}</Link>
        </h2>
        <div className="jam-winners-row">
          {jam.winners.slice(0, 5).map((w) => (
            <Link key={w.slug} to={`/app/${w.slug}`} className="badge award">
              <span aria-hidden="true">🏆</span> {w.title} · {w.prize}
            </Link>
          ))}
        </div>
        <div className="jam-banner-actions">
          <Link to={`/jams/${jam.slug}`} className="btn small slime">
            See all entries
          </Link>
        </div>
      </section>
    );
  }

  const remaining = jam.phase === "running" ? daysLeft(jam.ends_at) : null;
  return (
    <section className="notice invite-notice jam-banner" aria-labelledby="jam-notice">
      {closeBtn}
      <div className="jam-banner-head">
        <span className="badge official">{jam.phase === "running" ? "BUILD-OFF · ON NOW" : "BUILD-OFF · COMING UP"}</span>
        {jam.prizes.length > 0 && (
          <span className="badge award">
            <span aria-hidden="true">🏆</span> Top prize: {jam.prizes[0]}
            {jam.prizes.length > 1 ? ` · ${jam.prizes.length} prizes` : ""}
          </span>
        )}
        {remaining !== null && (
          <span className="muted small">
            {remaining} {remaining === 1 ? "day" : "days"} left
          </span>
        )}
      </div>
      <h2 id="jam-notice">
        {jam.phase === "running" ? "Build-Off on now" : "Build-Off coming up"}: <Link to={`/jams/${jam.slug}`}>{jam.title}</Link>
      </h2>
      <p>
        {jam.theme && (
          <>
            The theme is <b>{jam.theme}</b>.{" "}
          </>
        )}
        {jamWhen(jam)}.
        {jam.phase === "running" && jam.entries > 0 && ` ${entriesText(jam.entries)} so far: play them and rate them.`}
      </p>
      <div className="jam-banner-actions">
        <Link to={`/jams/${jam.slug}${jam.phase === "running" ? "#enter" : ""}`} className="btn small slime">
          {jam.phase === "running" ? "Enter the Build-Off" : "See Build-Off details"}
        </Link>
        {jam.phase === "running" && jam.entries > 0 && (
          <Link to={`/jams/${jam.slug}#entries`} className="btn small">
            Play entries ({jam.entries.toLocaleString()})
          </Link>
        )}
        {isSpring2027Active() && (
          <Link to="/build-off" className="btn small ghost">
            Rules &amp; prizes
          </Link>
        )}
      </div>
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
    leave: (app?: string, title?: string) =>
      run(
        () => api.jams.leave(jam, app),
        `${title ? `${title} was taken` : "Taken"} out of the Build-Off. You can enter again until it ends.`,
      ),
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
  const enteredList = jam?.mine?.entries ?? (jam?.mine?.entry ? [jam.mine.entry] : []);
  const entered = enteredList.find((a) => a.slug === slug);
  const isEntry = Boolean(entered);
  if (!jam?.mine || (!isEntry && !jam.mine.can_enter.some((a) => a.slug === slug))) return null;
  return (
    <section className="panel panel-pad" aria-labelledby={`jam-${jam.slug}`}>
      <h2 id={`jam-${jam.slug}`}>
        Build-Off: <Link to={`/jams/${jam.slug}`}>{jam.title}</Link>
      </h2>
      {isEntry && entered ? (
        <>
          <p>
            <b>This app is entered in the Build-Off.</b>{" "}
            {entered.in_store
              ? "It's among the entries, ranked by its rating."
              : "It shows among the entries once it's in the store."}
            {!entered.in_store && jam.skip_wait && " Entries don't wait between new apps."}
          </p>
          <p className="muted small">
            {jamWhen(jam)}. Users may only win one prize across all of their applications.
          </p>
          <button type="button" className="btn small" disabled={entry.busy} onClick={() => void entry.leave(slug, title)}>
            {entry.busy ? "Taking it out…" : "Take it out of the Build-Off"}
          </button>
        </>
      ) : (
        <>
          <p>
            The theme is <b>{jam.theme}</b>. {jamWhen(jam)}. Every application submitted during the Build-Off is entered
            automatically; users may only win one prize across all of their applications.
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
