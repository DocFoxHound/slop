// SPDX-License-Identifier: AGPL-3.0-or-later
// What every tab of a maker's workspace starts with (pages/Manage.tsx, Players.tsx,
// AppSettings.tsx): the app, once it's loaded and is theirs, or why there's nothing to show; and
// running a change request, with what came of it.

import { useState, type ReactNode } from "react";
import { Link } from "react-router";

import { api, ApiError, type AppChange, type AppDetail } from "../api";
import { useDocumentTitle, useLoad, type Loaded } from "../hooks";
import { useSession } from "../session";
import { ErrorState, Loading } from "./ui";

/** The maker's app at `slug`; `instead` is what to show while there isn't one. */
export function useMakerApp(slug: string, tab: string, title: string): { app: Loaded<AppDetail | undefined>; instead?: ReactNode } {
  const { me } = useSession();
  const app = useLoad(() => (me ? api.app(slug) : Promise.resolve(undefined)), [slug, me?.id]);
  useDocumentTitle(app.data ? `${title} ${app.data.title}` : title);
  if (me === undefined || (app.loading && !app.data)) return { app, instead: <Loading /> };
  if (!me) {
    return {
      app,
      instead: (
        <div className="page narrow">
          <p>
            <Link to={`/signin?return_to=/publish/${slug}/${tab}`}>Sign in</Link> to manage your app.
          </p>
        </div>
      ),
    };
  }
  if (app.error || (app.data && !app.data.is_mine)) {
    return {
      app,
      instead: (
        <div className="page">
          <ErrorState error={app.error ?? new ApiError(404, "not_found", "")} />
        </div>
      ),
    };
  }
  return app.data ? { app } : { app, instead: <Loading /> };
}

/** Runs a request, keeping its error for the form to show. */
export function useSubmit(onDone: () => void) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();
  const [result, setResult] = useState<AppChange>();
  const submit = async (action: () => Promise<AppChange | void>) => {
    setBusy(true);
    setError(undefined);
    setResult(undefined);
    try {
      const change = await action();
      if (change) setResult(change);
      onDone();
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };
  return { busy, error, result, submit };
}

export function Outcome({ change }: { change: AppChange }) {
  return change.status === "approved" ? (
    <p className="notice">Done. {change.status_reason}</p>
  ) : (
    <p className="notice">Sent to SLAPorSLOP staff. {change.status_reason} Their decision shows in Settings.</p>
  );
}
