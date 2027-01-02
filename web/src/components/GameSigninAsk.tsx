// SPDX-License-Identifier: AGPL-3.0-or-later
// Sign in with SLAPorSLOP for games (crates/slop-api/src/game_signin.rs): asking the player once
// per game, before the first launch of a game that offers it, and the list of games they answered
// on their account page, where either answer can be changed.

import { useState } from "react";
import { Link } from "react-router";

import { api, ApiError } from "../api";
import { formatDate } from "../format";
import { useLoad } from "../hooks";

/** What a game learns, and what it never does: said wherever the player answers. */
export function WhatGamesLearn({ title }: { title: string }) {
  return (
    <p className="small">
      {title} gets your SLAPorSLOP name, your picture, an ID that only this game uses, and which of your SLAPorSLOP friends
      also play this game (for Join game, invites, and recently played with). Never your email, your real account ID, friends
      who don't play this game, your country, or what you've donated. Change your answer any time on your account page.
    </p>
  );
}

/** "Let <game> sign you in?" before a launch. `onAnswered` launches either way: a no just means no code. */
export function GameSigninAsk({
  slug,
  title,
  who,
  onAnswered,
  onCancel,
}: {
  slug: string;
  title: string;
  who: string;
  onAnswered: () => void;
  onCancel: () => void;
}) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();
  const answer = async (allowed: boolean) => {
    setBusy(true);
    setError(undefined);
    try {
      await api.gameSignin.answer(slug, allowed);
      onAnswered();
    } catch (e) {
      setBusy(false);
      setError(e instanceof ApiError ? e.message : "Couldn't save your answer. Try again.");
    }
  };
  return (
    <div className="notice small" role="dialog" aria-label={`Sign in to ${title}`}>
      <p>
        <b>{title}</b> can sign you in with your SLAPorSLOP account, as <b>{who}</b>, so there's nothing to type. SLAPorSLOP
        asks once.
      </p>
      <WhatGamesLearn title={title} />
      {error && (
        <p className="form-error" role="alert">
          {error}
        </p>
      )}
      <div className="actions">
        <button type="button" className="btn ghost small" disabled={busy} onClick={onCancel}>
          Cancel
        </button>
        <button type="button" className="btn small" disabled={busy} onClick={() => void answer(false)}>
          Play without
        </button>
        <button type="button" className="btn slime small" disabled={busy} onClick={() => void answer(true)}>
          Sign me in and play
        </button>
      </div>
    </div>
  );
}

/** Account → Profile: the games the player answered, with Stop or Allow. Nothing when there are none. */
export function MyGameSignins() {
  const list = useLoad(() => api.gameSignin.mine(), []);
  const [error, setError] = useState<string>();
  const [busy, setBusy] = useState<string>();
  const games = list.data ?? [];
  if (games.length === 0 && !list.error) return null;
  const change = async (slug: string, allowed: boolean) => {
    setBusy(slug);
    setError(undefined);
    try {
      await api.gameSignin.answer(slug, allowed);
      list.reload();
    } catch (e) {
      setError(e instanceof ApiError ? e.message : "Couldn't change that. Try again.");
    } finally {
      setBusy(undefined);
    }
  };
  return (
    <section id="game-signins" className="account-panel" aria-labelledby="game-signins-title">
      <h3 className="account-panel-title" id="game-signins-title">
        Games you sign in to
      </h3>
      <div className="panel panel-pad">
        <p className="muted small">
          Games that sign you in with your SLAPorSLOP account get your name, your picture and an ID only that game uses. Stop one,
          and it isn't told who you are any more; what it already knows stays with its maker.
        </p>
        {list.error && <p className="form-error">Couldn't load your games.</p>}
        <ul className="sessions">
          {games.map((g) => (
            <li key={g.slug}>
              <div>
                <Link to={`/app/${encodeURIComponent(g.slug)}`}>{g.title}</Link>{" "}
                <span className="muted small">
                  {g.allowed ? "signs you in" : "you said no"}
                  {g.last_signin_at ? ` · last signed in ${formatDate(g.last_signin_at)}` : ""}
                  {!g.offered && " · sign-in is off for this game now"}
                </span>
              </div>
              {g.allowed ? (
                <button
                  type="button"
                  className="btn small"
                  aria-label={`Stop ${g.title} signing you in`}
                  disabled={busy === g.slug}
                  onClick={() => void change(g.slug, false)}
                >
                  Stop
                </button>
              ) : (
                g.offered && (
                  <button
                    type="button"
                    className="btn small"
                    aria-label={`Let ${g.title} sign you in`}
                    disabled={busy === g.slug}
                    onClick={() => void change(g.slug, true)}
                  >
                    Allow
                  </button>
                )
              )}
            </li>
          ))}
        </ul>
        {error && (
          <p className="form-error" role="alert">
            {error}
          </p>
        )}
      </div>
    </section>
  );
}
