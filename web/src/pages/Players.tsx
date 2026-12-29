// SPDX-License-Identifier: AGPL-3.0-or-later
// An app's Players tab (/publish/{slug}/players): what players say and do. Bug reports first, since
// they wait for an answer, then news to write, ratings and how each release landed, and each day's
// numbers.

import { Link, useParams } from "react-router";

import { api, type RatingGroup } from "../api";
import { BugReportsPanel, ReleaseFeedbackPanel } from "../components/BugReports";
import { Explain } from "../components/Fold";
import { MakerFrame } from "../components/MakerFrame";
import { HistoryPanel } from "../components/MakerHistory";
import { useMakerApp } from "../components/MakerPage";
import { NewsPanel } from "../components/News";
import { ErrorState, Loading } from "../components/ui";
import { useLoad } from "../hooks";

export function Players() {
  const { slug = "" } = useParams();
  const { app, instead } = useMakerApp(slug, "players", "Players of");
  if (instead) return instead;
  if (!app.data) return <Loading />;
  // Nothing is counted for a Private app or a dedicated server (crates/slop-api/src/history.rs),
  // and neither has news (news.rs) or votes.
  const counted = !app.data.private && !app.data.server_game;
  return (
    <MakerFrame app={app.data} tab="players" onStageMoved={app.reload}>
      <div className={counted ? "maker-cols" : undefined}>
        <div className="maker-main">
          <BugReportsPanel slug={slug} repoUrl={app.data.repo_url} accepting={app.data.bug_reports} />
          {counted && <HistoryPanel slug={slug} />}
          {!counted && !app.data.private && <ReleaseFeedbackPanel slug={slug} />}
        </div>
        {counted && (
          <div className="maker-side">
            <NewsPanel slug={slug} />
            {app.data.stage !== "coming_soon" && <RatingBreakdown slug={slug} />}
            <ReleaseFeedbackPanel slug={slug} />
          </div>
        )}
      </div>
    </MakerFrame>
  );
}

const PLATFORM_NAME: Record<string, string> = { windows: "Windows", linux: "Linux", browser: "In the browser" };

function GroupTable({ caption, groups, name }: { caption: string; groups: RatingGroup[]; name: (key: string | null) => string }) {
  return (
    <table className="kv-table">
      <caption className="sr-only">{caption}</caption>
      <thead>
        <tr>
          <th scope="col">{caption}</th>
          <th scope="col">Weighted</th>
          <th scope="col">Unweighted</th>
          <th scope="col">Slaps / Slop</th>
        </tr>
      </thead>
      <tbody>
        {groups.map((g) => (
          <tr key={g.key ?? "none"}>
            <td>{name(g.key)}</td>
            <td>{g.percent_weighted !== null ? `${g.percent_weighted}%` : "—"}</td>
            <td>{g.percent !== null ? `${g.percent}%` : "—"}</td>
            <td>
              {g.not_slop.toLocaleString()} / {g.slop.toLocaleString()}
            </td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

/** The maker's ratings by version and platform, and what each version did to votes (METRICS §3, §5). */
function RatingBreakdown({ slug }: { slug: string }) {
  const b = useLoad(() => api.ratingsBreakdown(slug), [slug]);
  return (
    <section className="panel panel-pad" id="ratings">
      <h2>Ratings</h2>
      {b.error && <ErrorState error={b.error} onRetry={b.reload} />}
      {b.data && b.data.by_version.length === 0 && <p className="muted">No votes yet.</p>}
      {b.data && b.data.by_version.length > 0 && (
        <>
          <div className="rating-tables">
          <GroupTable caption="Version" groups={b.data.by_version} name={(k) => (k ? `v${k}` : "Before versions were recorded")} />
          <GroupTable caption="Platform" groups={b.data.by_platform} name={(k) => (k ? (PLATFORM_NAME[k] ?? k) : "Not recorded")} />
          {(b.data.by_stage ?? []).some((g) => g.key === "beta") && (
            <GroupTable caption="Stage" groups={b.data.by_stage ?? []} name={(k) => (k === "beta" ? "Rated in Beta" : "Rated after release")} />
          )}
          </div>
          {b.data.impact.some((i) => i.to_not_slop + i.to_slop > 0) && (
            <>
              <h3>Update impact</h3>
              <ul>
                {b.data.impact
                  .filter((i) => i.to_not_slop + i.to_slop + i.new_votes > 0)
                  .map((i) => (
                    <li key={i.version}>
                      On v{i.version}: {i.to_not_slop.toLocaleString()} changed Slop → Slaps, {i.to_slop.toLocaleString()} changed Slaps → Slop,{" "}
                      {i.new_votes.toLocaleString()} new votes.
                    </li>
                  ))}
              </ul>
            </>
          )}
        </>
      )}
      <Explain summary="What counts">
        <p>
          Each player's current vote, by the version, platform and stage (Beta or released) they voted on. Percentages show from
          5 votes. <Link to="/ratings">How ratings work</Link>.
        </p>
      </Explain>
    </section>
  );
}
