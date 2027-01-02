// SPDX-License-Identifier: AGPL-3.0-or-later
// Front page → Game jams (crates/slop-api/src/jams.rs): making and changing jams, giving prizes,
// and taking an entry out. Makers are told about a prize or a removal; every change is logged.

import { useState, type FormEvent } from "react";
import { Link } from "react-router";

import { api, type AdminJam, type JamBody } from "../../api";
import { ErrorState } from "../../components/ui";
import { entriesText, jamWhen } from "../../components/Jams";
import { useLoad } from "../../hooks";
import { ActionMessages, ReasonButton, useAction } from "./shared";

/** A `datetime-local` field's value for a moment, in this browser's time zone. */
export function localInput(iso: string): string {
  const d = new Date(iso);
  return new Date(d.getTime() - d.getTimezoneOffset() * 60_000).toISOString().slice(0, 16);
}

type Draft = Omit<JamBody, "prizes"> & { slug: string; prizes: string };

const EMPTY: Draft = {
  slug: "",
  title: "",
  theme: "",
  about: "",
  rules: "",
  prizes: "",
  starts_at: "",
  ends_at: "",
  published: false,
  skip_wait: false,
};

const draftOf = (j: AdminJam): Draft => ({
  slug: j.slug,
  title: j.title,
  theme: j.theme,
  about: j.about,
  rules: j.rules,
  prizes: j.prizes.join("\n"),
  starts_at: localInput(j.starts_at),
  ends_at: localInput(j.ends_at),
  published: j.published,
  skip_wait: j.skip_wait,
});

export function JamsEditor() {
  const current = useLoad(() => api.admin.jams(), []);
  const [list, setList] = useState<AdminJam[]>();
  const [adding, setAdding] = useState(false);
  const shown = list ?? current.data;
  return (
    <details className="panel panel-pad" open>
      <summary>
        <b>Build-Offs</b> <span className="muted">({shown?.length ?? "…"})</span>
      </summary>
      <p className="muted small">
        Set a theme, the dates and the prizes, then publish it. Everyone sees a published Build-Off under Build-Offs, and on the
        front page from two weeks before it starts (plus a winners banner for 30 days after it ends once prizes are awarded).
        Shortlist contestants privately while judging; giving a prize notifies the maker and adds a winner badge to the game.
        Changes are logged.
      </p>
      {current.error && <ErrorState error={current.error} onRetry={current.reload} />}
      {shown?.map((j) => <JamEditor key={j.slug} jam={j} onChanged={setList} />)}
      {shown?.length === 0 && !adding && <div className="empty-state">No Build-Offs yet.</div>}
      {adding ? (
        <JamForm
          initial={EMPTY}
          isNew
          onChanged={(jams) => {
            setList(jams);
            setAdding(false);
          }}
          onCancel={() => setAdding(false)}
        />
      ) : (
        <button type="button" className="btn small" onClick={() => setAdding(true)}>
          New Build-Off
        </button>
      )}
    </details>
  );
}

function JamEditor({ jam, onChanged }: { jam: AdminJam; onChanged: (jams: AdminJam[]) => void }) {
  const action = useAction(() => undefined);
  const [filter, setFilter] = useState<"all" | "shortlisted" | "winners">("all");
  const shortlistedCount = jam.entries.filter((e) => e.shortlisted).length;
  const winnersCount = jam.entries.filter((e) => Boolean(e.prize)).length;
  const visible = jam.entries.filter((e) => {
    if (filter === "shortlisted") return Boolean(e.shortlisted);
    if (filter === "winners") return Boolean(e.prize);
    return true;
  });
  return (
    <details className="panel panel-pad">
      <summary>
        <b>{jam.title}</b>{" "}
        <span className="muted small">
          {jam.published ? jamWhen(jam) : "Not published"} · {entriesText(jam.entries.length)}
          {shortlistedCount > 0 && ` · ${shortlistedCount} shortlisted`}
          {winnersCount > 0 && ` · ${winnersCount} ${winnersCount === 1 ? "winner" : "winners"}`}
        </span>
      </summary>
      {jam.published && (
        <p className="muted small">
          Its page: <Link to={`/jams/${jam.slug}`}>/jams/{jam.slug}</Link>
        </p>
      )}
      <JamForm initial={draftOf(jam)} onChanged={onChanged} />
      <h3>Entries</h3>
      {jam.entries.length === 0 ? (
        <p className="muted small">None yet.</p>
      ) : (
        <>
          <div className="jam-filter-bar" role="group" aria-label="Filter entries">
            <button
              type="button"
              className={`btn small${filter === "all" ? " slime" : ""}`}
              aria-pressed={filter === "all"}
              onClick={() => setFilter("all")}
            >
              All ({jam.entries.length})
            </button>
            <button
              type="button"
              className={`btn small${filter === "shortlisted" ? " slime" : ""}`}
              aria-pressed={filter === "shortlisted"}
              onClick={() => setFilter("shortlisted")}
            >
              Shortlisted ({shortlistedCount})
            </button>
            <button
              type="button"
              className={`btn small${filter === "winners" ? " slime" : ""}`}
              aria-pressed={filter === "winners"}
              onClick={() => setFilter("winners")}
            >
              Winners ({winnersCount})
            </button>
          </div>
          {visible.length === 0 ? (
            <p className="muted small">
              {filter === "shortlisted" ? "No shortlisted contestants yet." : "No prize winners yet."}
            </p>
          ) : (
            <ul className="plain jam-admin-entries">
              {visible.map((e) => (
                <li key={e.slug} className={`jam-admin-entry${e.shortlisted ? " shortlisted" : ""}`}>
                  <div className="jam-admin-entry-top">
                    <div className="title-row">
                      <Link to={`/app/${e.slug}`}>
                        <b>{e.title}</b>
                      </Link>
                      <span className="muted small">
                        by <Link to={`/admin?tab=users&user=${encodeURIComponent(e.maker_id)}`}>{e.maker}</Link>
                      </span>
                      {e.plays_in_browser && <span className="badge official">BROWSER</span>}
                      {!e.in_store && <span className="badge warn">NOT IN THE STORE: HIDDEN</span>}
                      {e.prize && (
                        <span className="badge award">
                          <span aria-hidden="true">🏆</span> {e.prize}
                        </span>
                      )}
                      {(e.vote_count ?? 0) > 0 && (
                        <span className="muted small">
                          {e.not_slop_percent !== null && e.not_slop_percent !== undefined ? `${e.not_slop_percent}% Slaps · ` : ""}
                          {e.vote_count} {e.vote_count === 1 ? "vote" : "votes"}
                        </span>
                      )}
                    </div>
                    <button
                      type="button"
                      className={`btn small${e.shortlisted ? " shortlisted" : ""}`}
                      aria-pressed={Boolean(e.shortlisted)}
                      disabled={action.busy !== undefined}
                      onClick={() =>
                        void action.run(`shortlist:${e.slug}`, async () =>
                          onChanged(await api.admin.setJamShortlist(jam.slug, e.slug, !e.shortlisted)),
                        )
                      }
                    >
                      <span aria-hidden="true">{e.shortlisted ? "★" : "☆"}</span>{" "}
                      {e.shortlisted ? `Shortlisted ${e.title}` : `Shortlist ${e.title}`}
                    </button>
                  </div>
                  <PrizeForm
                    key={e.prize ?? ""}
                    title={e.title}
                    prize={e.prize ?? ""}
                    busy={action.busy !== undefined}
                    onSave={(prize) => void action.run(e.slug, async () => onChanged(await api.admin.setJamPrize(jam.slug, e.slug, prize)))}
                  />
                  {!e.prize &&
                    (() => {
                      const otherWin = jam.entries.find((o) => o.maker_id === e.maker_id && o.slug !== e.slug && Boolean(o.prize));
                      return otherWin ? (
                        <p className="muted small">
                          {e.maker} already won a prize on <b>{otherWin.title}</b> ({otherWin.prize}): users may only win one
                          prize across all of their applications.
                        </p>
                      ) : null;
                    })()}
                  <ReasonButton
                    label={`Take ${e.title} out`}
                    placeholder="Why, for the maker"
                    danger
                    disabled={action.busy !== undefined}
                    onSubmit={(reason) =>
                      void action.run(e.slug, async () => onChanged(await api.admin.removeJamEntry(jam.slug, e.slug, reason)))
                    }
                  />
                </li>
              ))}
            </ul>
          )}
        </>
      )}
      <button
        type="button"
        className="btn small ghost danger"
        disabled={action.busy !== undefined}
        onClick={() => {
          if (confirm(`Delete "${jam.title}" and its list of entries? The apps stay in the store.`))
            void action.run("delete", async () => onChanged(await api.admin.deleteJam(jam.slug)));
        }}
      >
        Delete Build-Off
      </button>
      <ActionMessages {...action} />
    </details>
  );
}

function PrizeForm({ title, prize, busy, onSave }: { title: string; prize: string; busy: boolean; onSave: (prize: string | null) => void }) {
  const [text, setText] = useState(prize);
  return (
    <form
      className="reason-form"
      onSubmit={(e) => {
        e.preventDefault();
        onSave(text.trim() || null);
      }}
    >
      <input
        aria-label={`Prize for ${title}`}
        value={text}
        maxLength={80}
        placeholder="Prize, e.g. First place"
        onChange={(e) => setText(e.target.value)}
      />
      <button className="btn small" disabled={busy || text.trim() === prize}>
        {text.trim() || !prize ? "Give prize" : "Take prize back"}
      </button>
    </form>
  );
}

function JamForm({
  initial,
  isNew,
  onChanged,
  onCancel,
}: {
  initial: Draft;
  isNew?: boolean;
  onChanged: (jams: AdminJam[]) => void;
  onCancel?: () => void;
}) {
  const [d, setD] = useState(initial);
  const [dirty, setDirty] = useState(isNew ?? false);
  const [saved, setSaved] = useState(false);
  const action = useAction(() => undefined);
  const edit = (next: Partial<Draft>) => {
    setD({ ...d, ...next });
    setDirty(true);
    setSaved(false);
  };
  const save = (e: FormEvent) => {
    e.preventDefault();
    const { slug, prizes, ...rest } = d;
    const body: JamBody = {
      ...rest,
      starts_at: new Date(d.starts_at).toISOString(),
      ends_at: new Date(d.ends_at).toISOString(),
      prizes: prizes
        .split("\n")
        .map((p) => p.trim())
        .filter(Boolean),
    };
    void action.run("save", async () => {
      const jams = isNew ? await api.admin.createJam({ ...body, slug }) : await api.admin.updateJam(slug, body);
      setDirty(false);
      setSaved(true);
      onChanged(jams);
    });
  };
  return (
    <form className="form" onSubmit={save} aria-label={isNew ? "New Build-Off" : `Change ${initial.title}`}>
      {isNew && (
        <label>
          Address, after /jams/ (it can't change later)
          <input
            value={d.slug}
            required
            minLength={2}
            maxLength={40}
            pattern="[a-z0-9]+(-[a-z0-9]+)*"
            title="Lowercase letters, digits and single dashes"
            placeholder="spring-build-off"
            onChange={(e) => edit({ slug: e.target.value.toLowerCase() })}
          />
        </label>
      )}
      <label>
        Name
        <input value={d.title} required maxLength={80} onChange={(e) => edit({ title: e.target.value })} />
      </label>
      <label>
        Theme (hidden until the Build-Off starts)
        <input value={d.theme} required maxLength={200} onChange={(e) => edit({ theme: e.target.value })} />
      </label>
      <label>
        Starts (your time zone)
        <input type="datetime-local" required value={d.starts_at} onChange={(e) => edit({ starts_at: e.target.value })} />
      </label>
      <label>
        Ends (your time zone)
        <input type="datetime-local" required min={d.starts_at} value={d.ends_at} onChange={(e) => edit({ ends_at: e.target.value })} />
      </label>
      <label>
        Prizes, one a line, the first prize first
        <textarea rows={3} value={d.prizes} onChange={(e) => edit({ prizes: e.target.value })} />
      </label>
      <label>
        About
        <textarea rows={3} maxLength={6000} value={d.about} onChange={(e) => edit({ about: e.target.value })} />
      </label>
      <label>
        Extra rules (auto-entry and one prize per user are already there)
        <textarea rows={3} maxLength={6000} value={d.rules} onChange={(e) => edit({ rules: e.target.value })} />
      </label>
      <label className="check">
        <input type="checkbox" checked={d.skip_wait} onChange={(e) => edit({ skip_wait: e.target.checked })} />
        <span>Entries go in the store without the wait between new apps</span>
      </label>
      <label className="check">
        <input type="checkbox" checked={d.published} onChange={(e) => edit({ published: e.target.checked })} />
        <span>Published: everyone can see it</span>
      </label>
      <div className="row-actions">
        <button className="btn small slime" disabled={!dirty || action.busy !== undefined}>
          {action.busy ? "Saving…" : isNew ? "Make the Build-Off" : "Save"}
        </button>
        {onCancel && (
          <button type="button" className="btn small ghost" onClick={onCancel}>
            Cancel
          </button>
        )}
        <span className="small muted" role="status">
          {saved ? "Saved." : ""}
        </span>
      </div>
      <ActionMessages {...action} />
    </form>
  );
}
