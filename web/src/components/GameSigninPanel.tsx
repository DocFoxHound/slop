// SPDX-License-Identifier: AGPL-3.0-or-later
// Sign in with SLAPorSLOP, on Manage (crates/slop-api/src/game_signin.rs; publishing guide "Sign
// in with SLAPorSLOP"): the maker turns it on and gets their game's client ID and secret (the
// secret shown once), lists the browser's return addresses, makes a new secret, or turns it off.
// Not shown for a dedicated server: its game signs players in.

import { useState } from "react";
import { Link } from "react-router";

import { api, ApiError, type GameSigninSettings } from "../api";
import { formatDate, formatDateTime } from "../format";
import { useLoad } from "../hooks";
import { CopyLine } from "./CopyLine";

/** The return addresses as the maker typed them: one a line. Exported for tests. */
export function parseReturns(text: string): string[] {
  return text
    .split("\n")
    .map((l) => l.trim())
    .filter(Boolean);
}

export function GameSigninPanel({ slug }: { slug: string }) {
  const settings = useLoad(() => api.gameSignin.settings(slug), [slug]);
  const [fresh, setFresh] = useState<GameSigninSettings>();
  const [secret, setSecret] = useState<string>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();
  const [confirm, setConfirm] = useState<"secret" | "off">();
  const [returns, setReturns] = useState<string>();
  const [saved, setSaved] = useState(false);
  const s = fresh ?? settings.data;

  const run = async (action: () => Promise<GameSigninSettings>) => {
    setBusy(true);
    setError(undefined);
    setConfirm(undefined);
    setSaved(false);
    try {
      const answer = await action();
      setFresh(answer);
      if (answer.secret) setSecret(answer.secret);
      return answer;
    } catch (e) {
      setError(e instanceof ApiError ? e.message : "Couldn't save that. Try again.");
    } finally {
      setBusy(false);
    }
  };

  if (!s) {
    return (
      <section className="panel panel-pad" aria-labelledby="game-signin-title">
        <h2 id="game-signin-title">Sign in with SLAPorSLOP</h2>
        <p className="muted small">{settings.error ? "Couldn't load this." : "Loading…"}</p>
      </section>
    );
  }
  const typed = returns ?? s.return_addresses.join("\n");

  return (
    <section className="panel panel-pad game-signin-panel" aria-labelledby="game-signin-title">
      <h2 id="game-signin-title">Sign in with SLAPorSLOP</h2>
      <p className="muted small">
        For games with their own accounts: players are signed in to your game with their SLAPorSLOP account, with nothing to type.
        Your game's server learns their name, picture and an ID only your game gets, never their email. Players say yes once. You
        need a server to keep the secret: see <Link to="/publish/guide#sign-in-with-slaporslop">the guide</Link>.
      </p>
      {!s.on ? (
        <button type="button" className="btn small slime" disabled={busy} onClick={() => void run(() => api.gameSignin.turnOn(slug))}>
          Turn on
        </button>
      ) : (
        <>
          <dl className="kv game-signin-ids">
            <dt>Client ID</dt>
            <dd>
              <CopyLine text={s.client_id ?? ""} label="Copy the client ID" />
            </dd>
            <dt>Client secret</dt>
            <dd>
              {secret ? (
                <>
                  <CopyLine text={secret} label="Copy the client secret" />
                  <p className="notice small" role="status">
                    Put it in your game's server settings now: it isn't shown again. Never put it in the game itself, its
                    repository or an AI chat.
                  </p>
                </>
              ) : (
                <span className="small">
                  Ends in <code>…{s.secret_hint}</code>, made {formatDate(s.secret_made_at ?? "")}
                </span>
              )}
            </dd>
            <dt>Issuer</dt>
            <dd>
              <CopyLine text={s.issuer} label="Copy the issuer address" />
            </dd>
          </dl>
          <p className="small muted">
            {s.players === 1 ? "1 player has" : `${s.players} players have`} said yes.{" "}
            {s.last_used_at
              ? `Your server last signed someone in ${formatDateTime(s.last_used_at)}.`
              : "Your server hasn't signed anyone in yet."}
          </p>
          <form
            className="form"
            onSubmit={(e) => {
              e.preventDefault();
              void run(() => api.gameSignin.setReturns(slug, parseReturns(typed))).then((a) => {
                if (a) {
                  setReturns(undefined);
                  setSaved(true);
                }
              });
            }}
          >
            <label>
              Return addresses for the browser
              <textarea
                rows={3}
                value={typed}
                placeholder="https://your-game.example/signed-in"
                onChange={(e) => {
                  setReturns(e.target.value);
                  setSaved(false);
                }}
              />
              <span className="hint">
                One a line, up to 10: https, or http://127.0.0.1/… for a program on the player's computer (any port). Only for
                signing in from the browser; launches from SLAPorSLOP need none.
              </span>
            </label>
            <div className="actions">
              {saved && (
                <span className="small" role="status">
                  Saved.
                </span>
              )}
              <button className="btn small" disabled={busy || returns === undefined}>
                Save addresses
              </button>
            </div>
          </form>
          {confirm === "secret" ? (
            <div className="notice small">
              <p>Make a new secret? The one your server has stops working at once, so players can't sign in until it has the new one.</p>
              <div className="actions">
                <button type="button" className="btn small ghost" onClick={() => setConfirm(undefined)}>
                  Cancel
                </button>
                <button type="button" className="btn small" disabled={busy} onClick={() => void run(() => api.gameSignin.newSecret(slug))}>
                  Make a new secret
                </button>
              </div>
            </div>
          ) : confirm === "off" ? (
            <div className="notice small">
              <p>
                Turn sign-in off? The client ID and secret stop working at once. Players keep the same ID in your game if you turn it
                on again.
              </p>
              <div className="actions">
                <button type="button" className="btn small ghost" onClick={() => setConfirm(undefined)}>
                  Cancel
                </button>
                <button
                  type="button"
                  className="btn small danger"
                  disabled={busy}
                  onClick={() =>
                    void run(() => api.gameSignin.turnOff(slug)).then(() => {
                      setSecret(undefined);
                      setReturns(undefined);
                    })
                  }
                >
                  Turn off
                </button>
              </div>
            </div>
          ) : (
            <div className="row-actions">
              <button type="button" className="btn small" disabled={busy} onClick={() => setConfirm("secret")}>
                Make a new secret
              </button>
              <button type="button" className="btn small ghost" disabled={busy} onClick={() => setConfirm("off")}>
                Turn off
              </button>
            </div>
          )}
        </>
      )}
      {error && (
        <p className="form-error" role="alert">
          {error}
        </p>
      )}
    </section>
  );
}
