// SPDX-License-Identifier: AGPL-3.0-or-later
// An app's Settings tab (/publish/{slug}/settings): what's set once and rarely touched, each folded
// with how it stands now beside its name (components/Fold.tsx). Moving the repository is checked by
// SLAPorSLOP staff once players have the app; everything else the maker changes directly
// (crates/slop-api/src/manage.rs).

import { useState } from "react";
import { useParams } from "react-router";

import { api, ApiError, type AppChange, type ManageOverview } from "../api";
import { CommitStatusPanel } from "../components/CommitStatus";
import { DemoPanel } from "../components/Demo";
import { Fold } from "../components/Fold";
import { GameSigninPanel } from "../components/GameSigninPanel";
import { useInviteGate } from "../components/Invite";
import { MakerFrame } from "../components/MakerFrame";
import { Outcome, useMakerApp, useSubmit } from "../components/MakerPage";
import { AskStaffLink, daysText, newAppLimitChanged, useNewAppLimit, waitUntil } from "../components/NewAppLimit";
import { OffersPanel } from "../components/Offers";
import { RatingBadgePanel } from "../components/RatingBadge";
import { RepoAccessPanel } from "../components/RepoToken";
import { ErrorState, ExternalLink, Loading } from "../components/ui";
import { formatDate, playsInBrowser } from "../format";
import { useLoad } from "../hooks";
import { useSession } from "../session";

export function AppSettings() {
  const { slug = "" } = useParams();
  const { me } = useSession();
  const { app, instead } = useMakerApp(slug, "settings", "Settings of");
  const overview = useLoad(() => (me ? api.manage(slug) : Promise.resolve(undefined)), [slug, me?.id]);
  if (instead) return instead;
  if (overview.error) {
    return (
      <div className="page">
        <ErrorState error={overview.error} onRetry={overview.reload} />
      </div>
    );
  }
  if (!app.data || !overview.data) return <Loading />;
  const m = overview.data;
  const browser = playsInBrowser(app.data);
  // A dedicated server (docs/DEDICATED-SERVERS.md) goes public with its game, has no rating, and
  // signs nobody in: its game does (crates/slop-api/src/game_signin.rs).
  const dedicated = Boolean(app.data.server_game);
  return (
    <MakerFrame
      app={app.data}
      tab="settings"
      overview={m}
      onStageMoved={() => {
        app.reload();
        overview.reload();
      }}
    >
      <div className="settings-list">
        {app.data.private && !dedicated && <GoPublic slug={slug} requested={m.public_requested} onChanged={overview.reload} />}
        <OffersPanel slug={slug} originalSlug={app.data.branch_of} />
        <RepoMove overview={m} slug={slug} browser={browser} onChanged={overview.reload} />
        {app.data.private && <RepoAccessPanel slug={slug} repoUrl={app.data.repo_url} />}
        {m.commit_status && <CommitStatusPanel slug={slug} status={m.commit_status} onChanged={overview.reload} />}
        {!dedicated && <GameSigninPanel slug={slug} />}
        {!app.data.private && !dedicated && <RatingBadgePanel slug={slug} inStore={!app.data.status || app.data.status === "listed"} />}
        {/* A browser game already plays in the browser: a demo is for downloads. */}
        {!browser && !dedicated && <DemoPanel slug={slug} />}
        <Requests slug={slug} changes={m.changes} onChanged={overview.reload} />
      </div>
    </MakerFrame>
  );
}

/** A private app going public (SECURITY §12.3): a public repository, then a fresh review. */
export function GoPublic({ slug, requested, onChanged }: { slug: string; requested: boolean; onChanged: () => void }) {
  // Asking, and taking it back, take and give back the maker's turn (new_app_limit.rs).
  const { busy, error, submit } = useSubmit(() => {
    newAppLimitChanged();
    onChanged();
  });
  // While SLAPorSLOP is in beta, going public may need the invite code first (invites.rs).
  const invite = useInviteGate();
  // Going public is a new app in the store: one per maker every two weeks.
  const limit = useNewAppLimit(slug);
  const wait = requested ? undefined : (limit.data?.wait ?? undefined);
  const paced = limit.data && limit.data.counts && limit.data.days > 0 && !limit.data.lifted ? limit.data.days : undefined;
  return (
    <Fold id="public" title="Make it public" state={requested ? "Waiting for SLAPorSLOP staff" : "Private"} open>
      {requested ? (
        <>
          <p>
            Waiting for SLAPorSLOP staff, who check the repository again from scratch. It stays private until they put it in the
            store.
          </p>
          <button type="button" className="btn" disabled={busy} onClick={() => void submit(() => api.cancelMakePublic(slug))}>
            Keep it private
          </button>
        </>
      ) : (
        <>
          <p>
            Make the repository public under its open-source licence, then ask here. SLAPorSLOP staff check it before it goes in
            the store.
          </p>
          {wait ? (
            <p>
              <b>You can ask from {waitUntil(wait.until)}.</b> Each maker puts one new app in the store every{" "}
              {daysText(limit.data?.days ?? 0)}, and you put {wait.title} in on {formatDate(wait.since)}. To go sooner,{" "}
              <AskStaffLink />.
            </p>
          ) : (
            <>
              {paced && (
                <p className="small">
                  Asking makes it your one new app for the next {daysText(paced)}: another new app of yours can go in after
                  that.
                </p>
              )}
              <button
                type="button"
                className="btn"
                disabled={busy}
                onClick={() =>
                  void submit(() =>
                    invite.guard(() => api.makePublic(slug)).catch((err: unknown) => {
                      // Another of their apps went in since the page loaded: show the wait.
                      if (err instanceof ApiError && err.code === "new_app_wait") newAppLimitChanged();
                      throw err;
                    }),
                  )
                }
              >
                Ask to make it public
              </button>
            </>
          )}
        </>
      )}
      {error && (
        <p className="form-error" role="alert">
          {error}
        </p>
      )}
      {invite.prompt}
    </Fold>
  );
}

/** Moving the app to another repository. */
function RepoMove({
  slug,
  overview: m,
  browser,
  onChanged,
}: {
  slug: string;
  overview: ManageOverview;
  browser: boolean;
  onChanged: () => void;
}) {
  const [repo, setRepo] = useState("");
  const [note, setNote] = useState("");
  const { busy, error, result, submit } = useSubmit(() => {
    setRepo("");
    setNote("");
    onChanged();
  });
  const pending = m.changes.find((c) => c.kind === "repo" && c.status === "pending");

  return (
    <Fold
      id="repository"
      title="Repository"
      state={pending ? "Move waiting for SLAPorSLOP staff" : m.repo_url.replace(/^https?:\/\//, "")}
      open={Boolean(pending)}
    >
      <p>
        <ExternalLink href={m.repo_url}>{m.repo_url.replace(/^https:\/\//, "")}</ExternalLink>
      </p>
      {!m.repo_locked ? (
        <p className="muted small">
          No one has this app yet, so it moves straight away.
        </p>
      ) : (
        <p className="muted small">
          Players already have this app, so SLAPorSLOP staff check a move first.
          {/* Nothing of a browser game is installed, so there's nothing to reinstall. */}
          {!browser &&
            " Players who installed it from the old one are asked to reinstall before they get updates from the new one."}
        </p>
      )}
      {pending && <p className="notice">Waiting for SLAPorSLOP staff: move to {pending.repo_url}.</p>}
      <form
        className="form"
        onSubmit={(e) => {
          e.preventDefault();
          void submit(() => api.requestChange(slug, { kind: "repo", repo_url: repo, note: note || undefined }));
        }}
      >
        <label>
          Move to
          <input type="url" required value={repo} placeholder="https://github.com/you/new-repo" onChange={(e) => setRepo(e.target.value)} />
        </label>
        {m.repo_locked && (
          <label>
            Why (for SLAPorSLOP staff)
            <input value={note} maxLength={500} onChange={(e) => setNote(e.target.value)} placeholder="e.g. moved to our organisation's account" />
          </label>
        )}
        {error && <p className="form-error">{error}</p>}
        {result && <Outcome change={result} />}
        <div className="row-actions">
          <button className="btn" disabled={busy || !repo.trim()}>
            {busy ? "Sending…" : m.repo_locked ? "Request the move" : "Move"}
          </button>
        </div>
      </form>
    </Fold>
  );
}

const CHANGE_BADGE: Record<AppChange["status"], { label: string; badge: string }> = {
  pending: { label: "WAITING FOR SLAPorSLOP STAFF", badge: "soon" },
  approved: { label: "DONE", badge: "official" },
  rejected: { label: "TURNED DOWN", badge: "bad" },
  cancelled: { label: "CANCELLED", badge: "neutral" },
};

export function describeChange(c: Pick<AppChange, "kind" | "release_id" | "release_version" | "repo_url">): string {
  if (c.kind === "repo") return `Move to ${c.repo_url}`;
  return c.release_id ? `Hold players at v${c.release_version}` : "Follow the newest published release";
}

function Requests({ slug, changes, onChanged }: { slug: string; changes: AppChange[]; onChanged: () => void }) {
  const { busy, error, submit } = useSubmit(onChanged);
  if (changes.length === 0) return null;
  const waiting = changes.filter((c) => c.status === "pending").length;
  return (
    <Fold
      id="requests"
      title="Changes you made"
      state={waiting > 0 ? `${waiting} waiting for SLAPorSLOP staff` : `${changes.length}, newest first`}
      open={waiting > 0}
    >
      {error && <p className="form-error">{error}</p>}
      <ul className="release-list">
        {changes.map((c) => (
          <li key={c.id} className="request-item">
            <div className="title-row spread">
              <div className="title-row">
                <b>{describeChange(c)}</b>
                <span className={`badge ${CHANGE_BADGE[c.status].badge}`}>
                  {c.status === "approved" && c.automatic ? "DONE AUTOMATICALLY" : CHANGE_BADGE[c.status].label}
                </span>
              </div>
              <span className="muted small">{formatDate(c.created_at)}</span>
            </div>
            {c.note && <p className="muted small">Your note: {c.note}</p>}
            {c.status_reason && <p className={c.status === "rejected" ? "notice" : "muted small"}>{c.status_reason}</p>}
            {c.status === "pending" && (
              <div className="row-actions">
                <button className="btn small" disabled={busy} onClick={() => void submit(() => api.cancelChange(slug, c.id))}>
                  Cancel request
                </button>
              </div>
            )}
          </li>
        ))}
      </ul>
    </Fold>
  );
}
