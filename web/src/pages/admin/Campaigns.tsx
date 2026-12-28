// SPDX-License-Identifier: AGPL-3.0-or-later
// Front page → Links we hand out (crates/slop-api/src/campaigns.rs): a tagged link for each post,
// video or partner, and how many people each one brought. Totals only: nothing about a visitor.

import { useState, type FormEvent } from "react";

import { api, type Campaign } from "../../api";
import { ErrorState } from "../../components/ui";
import { CopyLine } from "../../components/CopyLine";
import { useLoad } from "../../hooks";
import { ActionMessages, useAction } from "./shared";

/** "/jams/tiny" from a page's address, whether or not it was pasted whole. */
export function pageOf(text: string): string {
  const t = text.trim();
  if (!t) return "/";
  const path = t.replace(/^https?:\/\/[^/]+/, "") || "/";
  return path.startsWith("/") ? path : `/${path}`;
}

export function CampaignsEditor() {
  const current = useLoad(() => api.admin.campaigns(), []);
  const [list, setList] = useState<Campaign[]>();
  const [name, setName] = useState("");
  const [tag, setTag] = useState("");
  const [path, setPath] = useState("");
  const action = useAction(() => undefined);
  const shown = list ?? current.data;
  const make = (e: FormEvent) => {
    e.preventDefault();
    void action.run("make", async () => {
      setList(await api.admin.createCampaign({ tag: tag.trim(), name: name.trim(), path: pageOf(path) }));
      setName("");
      setTag("");
      setPath("");
    });
  };
  const remove = (c: Campaign) => {
    if (!confirm(`Remove "${c.name}"? Its link keeps opening the page, but its counts are deleted.`)) return;
    void action.run(c.tag, async () => setList(await api.admin.deleteCampaign(c.tag)));
  };
  return (
    <details className="panel panel-pad" open>
      <summary>
        <b>Links we hand out</b> <span className="muted">({shown?.length ?? "…"})</span>
      </summary>
      <p className="muted small">
        Make a link for each post, video or partner, and see which ones bring people. Sign-ups are accounts made after
        opening it, while the page stayed open; makers are those who have put an app in the store. These are totals: nothing is
        stored on a visitor's device. The rating badge's own link is always here. Changes are logged.
      </p>
      {current.error && <ErrorState error={current.error} onRetry={current.reload} />}
      {shown && (
        <div className="table-scroll">
          <table className="kv-table">
            <caption className="sr-only">Links and what they brought</caption>
            <thead>
              <tr>
                <th scope="col">Link</th>
                <th scope="col">Opened</th>
                <th scope="col">Last 30 days</th>
                <th scope="col">Sign-ups</th>
                <th scope="col">Makers</th>
                <th scope="col">
                  <span className="sr-only">Remove</span>
                </th>
              </tr>
            </thead>
            <tbody>
              {shown.map((c) => (
                <tr key={c.tag}>
                  <td>
                    <b>{c.name}</b>
                    {c.built_in ? (
                      <div className="muted small">On makers' own pages: each has its badge under Manage.</div>
                    ) : (
                      <CopyLine text={c.link} label={`Copy the link for ${c.name}`} />
                    )}
                  </td>
                  <td>{c.visits.toLocaleString()}</td>
                  <td>{c.visits_30d.toLocaleString()}</td>
                  <td>{c.signups.toLocaleString()}</td>
                  <td>{c.makers.toLocaleString()}</td>
                  <td>
                    {!c.built_in && (
                      <button
                        type="button"
                        className="btn small ghost danger"
                        disabled={action.busy !== undefined}
                        aria-label={`Remove ${c.name}`}
                        onClick={() => remove(c)}
                      >
                        Remove
                      </button>
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      <form className="form" onSubmit={make}>
        <label>
          What it's for
          <input value={name} required maxLength={80} placeholder="Reddit launch post" onChange={(e) => setName(e.target.value)} />
        </label>
        <label>
          Tag, at the end of the link
          <input
            value={tag}
            required
            minLength={2}
            maxLength={40}
            pattern="[a-z0-9]+(-[a-z0-9]+)*"
            title="Lowercase letters, digits and single dashes"
            placeholder="reddit-launch"
            autoComplete="off"
            spellCheck={false}
            onChange={(e) => setTag(e.target.value.toLowerCase())}
          />
        </label>
        <label>
          Page it opens (empty: the front page)
          <input value={path} placeholder="/jams/tiny-worlds" maxLength={200} onChange={(e) => setPath(e.target.value)} />
        </label>
        <div className="row-actions">
          <button className="btn small slime" disabled={action.busy !== undefined}>
            {action.busy === "make" ? "Making it…" : "Make the link"}
          </button>
        </div>
      </form>
      <ActionMessages {...action} />
    </details>
  );
}
