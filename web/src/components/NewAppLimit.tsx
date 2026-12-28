// SPDX-License-Identifier: AGPL-3.0-or-later
// One new app in the store per maker every two weeks (crates/slop-api/src/new_app_limit.rs), so
// nobody floods the store. While a maker's next new app waits, their pages say until when, and
// they can ask SLAPorSLOP staff to go sooner right there. Releases and updates never wait.

import { useEffect, useId, useRef, useState, type FormEvent, type MouseEvent } from "react";
import { Link } from "react-router";

import { api, ApiError, type NewAppLimit } from "../api";
import { formatDate } from "../format";
import { useLoad } from "../hooks";

/** Sent on `window` when a listing or a request changed the wait, so everything showing it reloads. */
const CHANGED = "slop:new-app-limit";
/** The notice's id: "ask staff" links elsewhere on the page lead to it. */
const NOTICE_ID = "new-app-wait";
/** The longest reason (new_app_limit.rs `WORDS`). */
const REASON_MAX = 2000;

export function newAppLimitChanged() {
  window.dispatchEvent(new Event(CHANGED));
}

/** The date and time, in the viewer's own time zone: "Jan 11, 2027, 9:30 AM". */
export function waitUntil(iso: string): string {
  return new Date(iso).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });
}

/** "14 days", "1 day". */
export function daysText(days: number): string {
  return `${days} ${days === 1 ? "day" : "days"}`;
}

/**
 * The wait between this maker's new apps. `app`: one of their own (its slug), to ask about
 * putting that one in the store; an app that went in before never waits.
 */
export function useNewAppLimit(app?: string) {
  const status = useLoad(() => api.newAppLimit(app), [app]);
  const { reload } = status;
  useEffect(() => {
    window.addEventListener(CHANGED, reload);
    return () => window.removeEventListener(CHANGED, reload);
  }, [reload]);
  return status;
}

/** "ask SLAPorSLOP staff", leading to the notice on this page (which has the form). */
export function AskStaffLink() {
  const go = (e: MouseEvent) => {
    const notice = document.getElementById(NOTICE_ID);
    if (!notice) return;
    e.preventDefault();
    notice.scrollIntoView({ block: "start" });
    notice.focus();
  };
  // Without the notice on the page (it's on every maker page), Your apps has it.
  return (
    <Link to="/publish" onClick={go}>
      ask SLAPorSLOP staff
    </Link>
  );
}

/**
 * On the maker's pages while their next new app waits: until when, why, and asking SLAPorSLOP
 * staff to go sooner. Nothing otherwise. `app`: on one app's pages, the app that would go in.
 */
export function NewAppLimitNotice({ app }: { app?: string }) {
  const status = useNewAppLimit(app);
  const titleId = useId();
  const data = status.data;
  if (!data?.wait) return null;
  return (
    <section id={NOTICE_ID} tabIndex={-1} className="notice invite-notice" aria-labelledby={titleId}>
      <h2 id={titleId}>
        {app ? "This app" : "Your next new app"} can go in the store from{" "}
        <time dateTime={data.wait.until}>{waitUntil(data.wait.until)}</time>
      </h2>
      <p className="small">
        To keep the store from being flooded, each maker puts one new app in it every {daysText(data.days)}. Your last was{" "}
        <Link to={`/publish/${encodeURIComponent(data.wait.slug)}/manage`}>{data.wait.title}</Link>, on{" "}
        {formatDate(data.wait.since)}. Releases and updates of apps already in the store never wait, and you can keep working
        on drafts.
      </p>
      <GoSooner data={data} />
    </section>
  );
}

/** Asking staff to go sooner: the form, the request while it waits, and staff's no. */
function GoSooner({ data }: { data: NewAppLimit }) {
  const [open, setOpen] = useState(false);
  const [reason, setReason] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<ApiError>();
  // What just happened, said out loud and given focus: the button that did it is gone.
  const [said, setSaid] = useState("");
  const result = useRef<HTMLParagraphElement>(null);
  const hintId = useId();
  const errorId = useId();
  const { request, can_ask_at } = data;

  useEffect(() => {
    if (said) result.current?.focus();
  }, [said]);

  const run = async (action: () => Promise<unknown>, done: string) => {
    setBusy(true);
    setError(undefined);
    setSaid("");
    try {
      await action();
      setOpen(false);
      setReason("");
      setSaid(done);
      newAppLimitChanged();
    } catch (err) {
      setError(err instanceof ApiError ? err : new ApiError(0, "unknown", String(err)));
      // "Nothing to ask for", "still waiting": what's shown is out of date.
      if (err instanceof ApiError && err.status === 409) newAppLimitChanged();
    } finally {
      setBusy(false);
    }
  };
  const send = (e: FormEvent) => {
    e.preventDefault();
    void run(() => api.askNewApp(reason.trim()), "Sent. SLAPorSLOP staff answer in your notifications.");
  };

  const waiting = request?.status === "open";
  const onReason = error?.field === "reason";
  return (
    <>
      {waiting && request && (
        <>
          <p className="small">
            <b>You asked SLAPorSLOP staff to go sooner on {formatDate(request.created_at)}.</b> Their answer comes to your
            notifications. You wrote:
          </p>
          <p className="small muted pre-wrap">{request.reason}</p>
        </>
      )}
      {request?.status === "declined" && (
        <p className="small">
          <b>SLAPorSLOP staff said no{request.decided_at ? ` on ${formatDate(request.decided_at)}` : ""}:</b>{" "}
          <span className="pre-wrap">{request.note}</span>
          {can_ask_at && <> You can ask again from {waitUntil(can_ask_at)}.</>}
        </p>
      )}
      {said && (
        <p ref={result} tabIndex={-1} className="small" role="status">
          {said}
        </p>
      )}
      {waiting ? (
        <div className="row-actions">
          <button
            type="button"
            className="btn small"
            disabled={busy}
            onClick={() => void run(() => api.withdrawNewAppRequest(), "You took the request back.")}
          >
            {busy ? "Taking it back…" : "Take the request back"}
          </button>
        </div>
      ) : can_ask_at ? null : !open ? (
        <div className="row-actions">
          <button type="button" className="btn small" onClick={() => setOpen(true)}>
            {request ? "Ask again…" : "Ask to go sooner…"}
          </button>
        </div>
      ) : (
        <form className="form" onSubmit={send}>
          <label>
            Why do you need to put a new app in sooner?
            <textarea
              autoFocus
              required
              rows={3}
              maxLength={REASON_MAX}
              value={reason}
              onChange={(e) => setReason(e.target.value)}
              aria-describedby={`${hintId}${onReason ? ` ${errorId}` : ""}`}
              aria-invalid={onReason || undefined}
            />
          </label>
          <p id={hintId} className="faint small">
            SLAPorSLOP staff read this. They can allow one more new app now, lift the wait for your account, or say no.
          </p>
          <div className="row-actions">
            <button type="submit" className="btn small slime" disabled={busy || !reason.trim()}>
              {busy ? "Sending…" : "Send to SLAPorSLOP staff"}
            </button>
            <button type="button" className="btn small ghost" disabled={busy} onClick={() => setOpen(false)}>
              Cancel
            </button>
          </div>
        </form>
      )}
      {error && (
        <p id={errorId} className="form-error" role="alert">
          {error.message}
        </p>
      )}
    </>
  );
}
