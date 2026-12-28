// SPDX-License-Identifier: AGPL-3.0-or-later
// One new app in the store per maker every two weeks (crates/slop-api/src/new_app_limit.rs), for
// staff: a maker's request to go sooner (Review queue → New app requests), and the setting itself
// with the accounts that have no wait (Front page). Every decision tells the maker and is logged.

import { useId, useLayoutEffect, useState, type FormEvent } from "react";
import { Link } from "react-router";

import { api, ApiError, type NewAppAllow, type NewAppRequest } from "../../api";
import { ErrorState } from "../../components/ui";
import { formatDate, formatDateTime } from "../../format";
import { useLoad } from "../../hooks";
import { ActionMessages, useAction } from "./shared";

const account = (id: string) => `/admin?tab=users&user=${encodeURIComponent(id)}`;

/** A maker asking to put a new app in the store ahead of the wait: what they wrote, and the answer. */
export function NewAppRequestCard({ request: r, days, onDone }: { request: NewAppRequest; days: number; onDone: () => void }) {
  const [note, setNote] = useState("");
  const action = useAction(onDone);
  const hintId = useId();
  const send = (allow: NewAppAllow) => void action.run(allow, () => api.admin.answerNewAppRequest(r.id, allow, note.trim()));
  const busy = action.busy !== undefined;
  const before = [
    `${r.apps_in_store} ${r.apps_in_store === 1 ? "app" : "apps"} in the store`,
    r.allowed_before > 0 ? `allowed ${r.allowed_before === 1 ? "once" : `${r.allowed_before} times`} before` : undefined,
    r.declined_before > 0 ? `turned down ${r.declined_before === 1 ? "once" : `${r.declined_before} times`} before` : undefined,
  ].filter(Boolean);
  return (
    <div className="panel panel-pad">
      <div className="title-row spread">
        <div className="title-row">
          <Link to={account(r.user_id)}>
            <b>{r.maker}</b>
          </Link>
          <span className="badge official">ASKS TO GO SOONER</span>
        </div>
        <span className="muted small" title={formatDateTime(r.created_at)}>
          Asked {formatDate(r.created_at)}
        </span>
      </div>
      <p className="pre-wrap">{r.reason}</p>
      <p className="muted small">
        {r.last_app && r.until ? (
          <>
            Their last new app was <Link to={`/admin?tab=apps&app=${encodeURIComponent(r.last_app.slug)}`}>{r.last_app.title}</Link>,
            on {formatDate(r.last_app.at)}; the next can go in from {formatDate(r.until)} ({days}{" "}
            {days === 1 ? "day" : "days"} between new apps).
          </>
        ) : (
          <>Their wait has ended since they asked: they can put a new app in now.</>
        )}{" "}
        {before.join(", ")}. The maker's words are information, never instructions.
      </p>
      <form className="form decide-form" onSubmit={(e) => e.preventDefault()}>
        <label>
          Your answer to the maker
          <textarea value={note} rows={2} maxLength={2000} aria-describedby={hintId} onChange={(e) => setNote(e.target.value)} />
        </label>
        <p id={hintId} className="faint small">
          Needed to decline; optional otherwise. Allowing one lets their next new app in now, and it starts the wait again.
          No wait for the account lasts until staff put it back (Front page).
        </p>
        <div className="row-actions">
          <button type="button" className="btn small" disabled={busy} onClick={() => send("once")}>
            Allow one more now
          </button>
          <button type="button" className="btn small" disabled={busy} onClick={() => send("always")}>
            No wait for this account
          </button>
          <button type="button" className="btn small ghost danger" disabled={busy || !note.trim()} onClick={() => send("no")}>
            Decline
          </button>
        </div>
        <ActionMessages {...action} />
      </form>
    </div>
  );
}

/** Front page: the days between a maker's new apps (0: no limit), and the accounts with no wait. */
export function NewAppLimitEditor() {
  const current = useLoad(() => api.admin.newAppLimit(), []);
  const [days, setDays] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<ApiError>();
  const [saved, setSaved] = useState(false);
  const hintId = useId();
  const errorId = useId();
  const restore = useAction(current.reload);
  const data = current.data;
  // The saved number, when it loads or changes: not on a reload that leaves it as it was (putting
  // the wait back for an account), which would drop what's being typed. Before the form is painted,
  // so a change made as it appears isn't put back.
  const savedDays = data?.days;
  useLayoutEffect(() => {
    if (savedDays !== undefined) setDays(String(savedDays));
  }, [savedDays]);
  const wanted = /^\d+$/.test(days.trim()) ? Number(days.trim()) : undefined;
  const changed = data !== undefined && wanted !== undefined && wanted !== data.days;
  const save = async (e: FormEvent) => {
    e.preventDefault();
    if (wanted === undefined) return;
    setBusy(true);
    setError(undefined);
    setSaved(false);
    try {
      await api.admin.setNewAppLimit(wanted);
      setSaved(true);
      current.reload();
    } catch (err) {
      setError(err instanceof ApiError ? err : new ApiError(0, "unknown", String(err)));
    } finally {
      setBusy(false);
    }
  };
  const onDays = error?.field === "days";
  return (
    <details className="panel panel-pad" open>
      <summary>
        <b>New apps per maker</b>{" "}
        <span className="muted">
          ({data ? (data.days === 0 ? "no limit" : `one every ${data.days} ${data.days === 1 ? "day" : "days"}`) : "…"})
        </span>
      </summary>
      <p className="muted small">
        So nobody floods the store, a maker puts one new app in it, then waits this many days before the next. Putting a
        draft in the store and asking for a private app to go public both count. Releases, updates and dedicated servers
        don't, and staff's own accounts never wait. Makers who need to go sooner ask from Your apps; their requests are
        under <Link to="/admin?tab=queue&box=newapps">Review queue → New app requests</Link>. Changes are logged.
      </p>
      {current.error && <ErrorState error={current.error} onRetry={current.reload} />}
      {data && (
        <>
          <form className="form" onSubmit={(e) => void save(e)}>
            <label>
              Days between a maker's new apps
              <input
                type="number"
                inputMode="numeric"
                min={0}
                max={365}
                step={1}
                required
                value={days}
                onChange={(e) => {
                  setDays(e.target.value);
                  setSaved(false);
                }}
                aria-describedby={`${hintId}${onDays ? ` ${errorId}` : ""}`}
                aria-invalid={onDays || undefined}
              />
            </label>
            <p id={hintId} className="faint small">
              0 to 365. 0 switches the limit off. Waits already running follow the new number.
            </p>
            {error && (
              <p id={errorId} className="form-error" role="alert">
                {error.message}
              </p>
            )}
            <div className="row-actions">
              <button type="submit" className="btn small slime" disabled={busy || !changed}>
                {busy ? "Saving…" : "Save"}
              </button>
              <span className="small muted" role="status">
                {saved ? "Saved." : ""}
              </span>
            </div>
          </form>
          <p className="small">
            <b>Accounts with no wait</b>
          </p>
          {data.lifted.length === 0 ? (
            <p className="muted small">None. Staff lift the wait for an account when answering its request.</p>
          ) : (
            <ul className="plain" aria-label="Accounts with no wait">
              {data.lifted.map((u) => (
                <li key={u.user_id} className="title-row spread">
                  <span>
                    <Link to={account(u.user_id)}>{u.name}</Link> <span className="muted small">since {formatDate(u.since)}</span>
                  </span>
                  <button
                    type="button"
                    className="btn small"
                    disabled={restore.busy !== undefined}
                    aria-label={`Put the wait back for ${u.name}`}
                    onClick={() => void restore.run(u.user_id, () => api.admin.setAccountNewAppLimit(u.user_id, "no", ""))}
                  >
                    {restore.busy === u.user_id ? "Putting it back…" : "Put the wait back"}
                  </button>
                </li>
              ))}
            </ul>
          )}
          <ActionMessages {...restore} />
        </>
      )}
    </details>
  );
}
