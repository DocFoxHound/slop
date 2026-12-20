// SPDX-License-Identifier: AGPL-3.0-or-later
// Sign in with SLAPorSLOP, for games (crates/slop-api/src/game_signin.rs): a game sent the
// browser here to learn who's playing. Signed in (signing in or up first, and coming back), the
// player sees which game asks, its maker and, prominently, where answering sends the browser,
// and says yes or no. Either answer is remembered for the game (a player who said yes before
// never sees this page: the API sends them straight back). The site's pages can't be framed
// (frame-ancestors 'none'), so nobody can trick a click onto Yes.

import { useState } from "react";
import { Link, Navigate, useLocation, useParams, useSearchParams } from "react-router";

import { api, ApiError, type GameSigninRequest } from "../api";
import { WhatGamesLearn } from "../components/GameSigninAsk";
import { Loading } from "../components/ui";
import { useDocumentTitle, useLoad } from "../hooks";
import { useSession } from "../session";

const PROBLEMS: Record<string, { title: string; text: string }> = {
  client: {
    title: "SLAPorSLOP doesn't know this game",
    text: "The game asked to sign you in with an ID SLAPorSLOP doesn't have, or its maker turned sign-in off. Nothing was sent to it. Go back to the game, and if it keeps happening, tell its maker.",
  },
  redirect: {
    title: "This sign-in can't go on",
    text: "The game asked SLAPorSLOP to send you somewhere its maker hasn't listed, so nothing was sent anywhere. Go back to the game and try again; if it keeps happening, tell its maker.",
  },
};

export function GameSignin() {
  const { id } = useParams();
  const [params] = useSearchParams();
  useDocumentTitle("Sign in to a game");
  if (!id) return <Problem kind={params.get("problem") ?? ""} />;
  return <Ask id={id} />;
}

function Problem({ kind }: { kind: string }) {
  const p = PROBLEMS[kind] ?? PROBLEMS.client;
  return (
    <div className="page narrow">
      <div className="panel panel-pad auth-card">
        <h1>{p.title}</h1>
        <p>{p.text}</p>
      </div>
    </div>
  );
}

function Ask({ id }: { id: string }) {
  const location = useLocation();
  const { me } = useSession();
  const request = useLoad(() => (me ? api.gameSignin.request(id) : Promise.resolve(undefined)), [id, me?.id]);

  if (me === undefined) return <Loading />;
  if (!me) return <Navigate to={`/signin?return_to=${encodeURIComponent(location.pathname)}`} replace />;
  if (request.error) {
    return (
      <div className="page narrow">
        <div className="panel panel-pad auth-card">
          <h1>This sign-in has expired</h1>
          <p>Go back to the game and choose to sign in with SLAPorSLOP again. It opens a new page here.</p>
        </div>
      </div>
    );
  }
  if (!request.data) return <Loading />;
  return <AskForm id={id} request={request.data} who={me.display_name} />;
}

function AskForm({ id, request, who }: { id: string; request: GameSigninRequest; who: string }) {
  const [state, setState] = useState<"ask" | "sending" | "done" | "denied">("ask");
  const [error, setError] = useState<string>();
  const game = request.title;

  const answer = async (allowed: boolean) => {
    setState("sending");
    setError(undefined);
    try {
      const { redirect_url } = allowed ? await api.gameSignin.allow(id) : await api.gameSignin.deny(id);
      setState(allowed ? "done" : "denied");
      window.location.assign(redirect_url);
    } catch (e) {
      setState("ask");
      setError(e instanceof ApiError ? e.message : "Couldn't send your answer. Try again.");
    }
  };

  if (state === "done" || state === "denied") {
    return (
      <div className="page narrow">
        <div className="panel panel-pad auth-card">
          <h1>{state === "done" ? "Signed in" : "Not signed in"}</h1>
          <p>
            {state === "done"
              ? `Going back to ${game}. If nothing happens, go back to it yourself: you can close this tab.`
              : `${game} wasn't told who you are. You can close this tab.`}
          </p>
        </div>
      </div>
    );
  }

  return (
    <div className="page narrow">
      <section className="panel panel-pad auth-card connect-ai" aria-labelledby="game-signin-title">
        <h1 id="game-signin-title">Sign in to {game}?</h1>
        <p>
          <Link to={`/app/${encodeURIComponent(request.slug)}`}>{game}</Link>, by {request.maker}, wants to sign you in with your
          SLAPorSLOP account, as <b>{who}</b>.
        </p>
        <div className="connect-ai-where" role="note">
          {request.redirect_kind === "loopback" ? (
            <p>
              Answering goes back to the game <b>on this computer</b>.
            </p>
          ) : (
            <p>
              Answering sends your browser to <b className="connect-ai-host">{request.redirect_host}</b>.
            </p>
          )}
        </div>
        <WhatGamesLearn title={game} />
        {request.answer === "allowed" && <p className="small muted">You said yes to {game} before. It asked again.</p>}
        <p className="small muted">Only say yes if you just chose to sign in to {game}.</p>
        {error && (
          <p className="form-error" role="alert">
            {error}
          </p>
        )}
        <div className="actions">
          <button type="button" className="btn ghost" disabled={state === "sending"} onClick={() => void answer(false)}>
            No
          </button>
          <button type="button" className="btn slime" disabled={state === "sending"} onClick={() => void answer(true)}>
            Yes, sign me in
          </button>
        </div>
      </section>
    </div>
  );
}
