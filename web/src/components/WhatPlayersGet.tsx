// SPDX-License-Identifier: AGPL-3.0-or-later
// What players get, on the Releases tab: which published release a download's players have (the
// newest, or one its maker holds them at, straight away), or where a browser game's Play goes: its
// newest published address, which can't be held at another (crates/slop-api/src/catalog.rs
// PLAY_ADDRESS).

import { useState, type FormEvent } from "react";

import { api, type ManageOverview } from "../api";
import { formatDate } from "../format";
import { Outcome, useSubmit } from "./MakerPage";
import { ExternalLink } from "./ui";

/**
 * Where Play goes for a browser game: the address of its newest published release, which can't be
 * held at another (one published long ago may have lapsed or changed hands). After SLAPorSLOP
 * withdrew the newest, nothing, until its maker publishes a new one.
 */
export function WherePlayGoes({ overview: m }: { overview: ManageOverview }) {
  return (
    <section className="panel panel-pad" id="what-players-get" aria-labelledby="where-play-goes">
      <h2 id="where-play-goes">Where Play goes</h2>
      {m.serving?.play_address ? (
        <>
          <p>
            Play opens <ExternalLink href={m.serving.play_address}>{m.serving.play_address}</ExternalLink>{" "}
            <span className="muted">(v{m.serving.version})</span>
          </p>
          <p className="muted small">
            Always the newest published address. To change it, send a new one.
          </p>
        </>
      ) : m.approved.length > 0 ? (
        <p className="notice">
          Play opens nothing now: SLAPorSLOP withdrew the newest published address. Send a new one, then publish it.
        </p>
      ) : (
        <p className="muted">Nothing yet: no play address has been published.</p>
      )}
    </section>
  );
}

/** The value of the "follow the newest" choice in the release list. */
const NEWEST = "newest";

/** Which published release players get: the newest, or one the maker holds them at. */
export function ReleaseChoice({ slug, overview: m, onChanged }: { slug: string; overview: ManageOverview; onChanged: () => void }) {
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
      <section className="panel panel-pad" id="what-players-get">
        <h2>What players get</h2>
        <p className="muted small">Nothing yet: no release has been published.</p>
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
    <section className="panel panel-pad" id="what-players-get">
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
              <b>Always the newest published release</b> <span className="muted small">(recommended)</span>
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
