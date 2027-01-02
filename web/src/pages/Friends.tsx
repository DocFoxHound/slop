// SPDX-License-Identifier: AGPL-3.0-or-later
// Friends (crates/slop-api/src/friends.rs): requests, the friends list, blocked people, and who may
// message you. Works on the website too; chatting itself is in the app (pages/Chat.tsx).

import { useEffect, useRef, useState, type FormEvent } from "react";
import { Link, useNavigate } from "react-router";

import { api, ApiError, type FoundPerson, type Friends, type JoinTarget } from "../api";
import { Avatar } from "../components/Avatar";
import { ProfileLink } from "../components/ProfileLink";
import { ErrorState, Loading } from "../components/ui";
import { formatDate } from "../format";
import { useDocumentTitle, useLoad } from "../hooks";
import { desktop, isDesktop } from "../platform";
import { useSession } from "../session";
import { ensureChat } from "./Chat";
import { InlineIcon } from "../components/StoreIcons";

export function FriendsPage() {
  useDocumentTitle("Friends");
  const { me } = useSession();
  const navigate = useNavigate();
  const friends = useLoad(() => (me ? api.friends.list() : Promise.resolve(undefined)), [me?.id]);
  const blocks = useLoad(() => (me ? api.friends.blocks() : Promise.resolve(undefined)), [me?.id]);
  const settings = useLoad(() => (me ? api.friends.chatSettings() : Promise.resolve(undefined)), [me?.id]);
  const [link, setLink] = useState("");
  const [note, setNote] = useState<string>();
  const [error, setError] = useState<string>();
  const found = usePlayerSearch(isProfileLink(link) ? "" : link, setError);

  if (me === undefined) return <Loading />;
  if (me === null) {
    return (
      <div className="page narrow">
        <div className="empty-state">
          <Link to="/signin?return_to=/friends">Sign in</Link> to see your friends.
        </div>
      </div>
    );
  }
  if (friends.error) return <ErrorState error={friends.error} onRetry={friends.reload} />;

  const run = async (f: () => Promise<unknown>, done?: string) => {
    setError(undefined);
    setNote(undefined);
    try {
      await f();
      if (done) setNote(done);
      friends.reload();
      blocks.reload();
      found.refresh();
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    }
  };
  const add = (e: FormEvent) => {
    e.preventDefault();
    if (!isProfileLink(link)) {
      found.now();
      return;
    }
    void run(async () => {
      const res = await api.friends.request(link.trim());
      setLink("");
      setNote(res.status === "friends" ? "You're friends now." : "Request sent. They'll see it in their notifications.");
    });
  };
  const message = async (id: string) => {
    try {
      navigate(await startDirectChat(id));
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
  };
  const join = async (target: JoinTarget) => {
    const status = await openJoinTarget(target, navigate);
    if (status) setNote(status);
  };
  const f = friends.data;
  return (
    <div className="page narrow">
      <h1 className="page-title">
        <InlineIcon name="friends" /> Friends
      </h1>
      <p className="muted">
        Friends can message each other in the SLAPorSLOP app, along with teammates and the people you work with on People.{" "}
        {!isDesktop && <Link to="/chat">About chat</Link>}
      </p>
      <form className="panel panel-pad form inline-form wide" onSubmit={add}>
        <label>
          Add a friend: their name, or their profile link
          <input value={link} onChange={(e) => setLink(e.target.value)} placeholder="A name, or https://…/u/…" />
        </label>
        <button className="btn slime" disabled={link.trim().length < (isProfileLink(link) ? 1 : 2)}>
          {isProfileLink(link) ? "Send request" : "Search"}
        </button>
        {note && <p className="muted small">{note}</p>}
        {error && (
          <p className="form-error" role="alert">
            {error}
          </p>
        )}
      </form>
      {found.people && (
        <FoundList
          people={found.people}
          onAdd={(p) => void run(() => api.friends.request(p.id), `Request sent to ${p.name}. They'll see it in their notifications.`)}
          onAccept={(p) => void run(() => api.friends.accept(p.id), `You and ${p.name} are friends.`)}
        />
      )}
      <div className="panel panel-pad">
        <p className="small">
          <b>Your profile link.</b> Send it to friends so they can add you, or to a team owner to be invited.
        </p>
        <ProfileLink id={me.id} label="Your profile link" />
      </div>
      <FriendsList
        friends={f}
        run={run}
        onMessage={isDesktop ? (id) => void message(id) : undefined}
        onJoin={(target) => void join(target)}
      />
      <h2 className="section-title" id="settings">
        Who can message you
      </h2>
      <div className="panel panel-pad">
        {settings.data?.locked ? (
          <p className="muted">Friends, teammates and People job partners. In the under-18 view nobody else can message you.</p>
        ) : (
          <label className="check">
            <input
              type="checkbox"
              checked={settings.data?.from_anyone ?? false}
              onChange={(e) => void run(() => api.friends.setChatSettings(e.target.checked)).then(settings.reload)}
            />
            <span>Anyone on SLAPorSLOP (otherwise only friends, teammates and People job partners)</span>
          </label>
        )}
      </div>
      {blocks.data && blocks.data.length > 0 && (
        <>
          <h2 className="section-title">Blocked</h2>
          <p className="muted small">
            Blocked people can't message you or send friend requests, and their chats leave your list. On People, neither of you is shown
            the other's open requests.
          </p>
          <ul className="panel report-list">
            {blocks.data.map((p) => (
              <li key={p.id}>
                <span>{p.name}</span>
                <button className="btn small ghost" onClick={() => void run(() => api.friends.unblock(p.id))}>
                  Unblock
                </button>
              </li>
            ))}
          </ul>
        </>
      )}
    </div>
  );
}

/** A pasted profile link (…/u/{id}) or ID rather than a name to look for. */
export function isProfileLink(value: string): boolean {
  const v = value.trim();
  return /\/u\/[^/\s]+\/?$/.test(v) || /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i.test(v);
}

/**
 * People whose names hold `q` (2 letters or more), looked up a moment after typing stops;
 * `now()` looks without waiting (Enter), `refresh()` again after adding someone.
 */
function usePlayerSearch(q: string, onError: (message: string | undefined) => void) {
  const [people, setPeople] = useState<FoundPerson[]>();
  const [tick, setTick] = useState(0);
  const soon = useRef(false);
  const term = q.trim();
  useEffect(() => {
    if (term.length < 2) {
      setPeople(undefined);
      return;
    }
    let live = true;
    const wait = soon.current ? 0 : 300;
    soon.current = false;
    const timer = setTimeout(() => {
      api.friends.search(term).then(
        (found) => {
          if (live) setPeople(found);
        },
        (err: unknown) => {
          if (live) onError(err instanceof ApiError ? err.message : String(err));
        },
      );
    }, wait);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [term, tick]);
  return {
    people,
    now: () => {
      soon.current = true;
      setTick((t) => t + 1);
    },
    refresh: () => setTick((t) => t + 1),
  };
}

/** The people a search found, each with what you can do: ask, accept, or nothing (yet). */
function FoundList({
  people,
  onAdd,
  onAccept,
}: {
  people: FoundPerson[];
  onAdd: (p: FoundPerson) => void;
  onAccept: (p: FoundPerson) => void;
}) {
  if (people.length === 0) {
    return (
      <div className="empty-state">
        Nobody by that name. Someone in the under-18 view can't be found by name: ask them for their profile link.
      </div>
    );
  }
  return (
    <ul className="panel report-list found-people" aria-label="Players found">
      {people.map((p) => (
        <li key={p.id}>
          <span className="found-person">
            <Avatar name={p.name} url={p.avatar_url} />
            <span>
              <Link to={`/u/${p.id}`}>
                <b>{p.name}</b>
              </Link>{" "}
              <span className="muted small">
                joined {new Date(p.joined).toLocaleDateString(undefined, { month: "long", year: "numeric" })}
              </span>
            </span>
          </span>
          <span className="row-actions">
            {p.friend === "none" && (
              <button className="btn small slime" onClick={() => onAdd(p)} aria-label={`Add ${p.name} as a friend`}>
                ＋ Add friend
              </button>
            )}
            {p.friend === "requested" && <span className="muted small">Request sent</span>}
            {p.friend === "incoming" && (
              <button className="btn small slime" onClick={() => onAccept(p)} aria-label={`Accept ${p.name}'s friend request`}>
                Accept
              </button>
            )}
            {p.friend === "friends" && <span className="muted small">✓ Friends</span>}
          </span>
        </li>
      ))}
    </ul>
  );
}

/**
 * Requests, game invites, friends (with Join game / Invite to game), recently played with, and
 * sent requests. The Friends page shows everything; the Friends & Chat panel (components/ChatDock.tsx)
 * is compact.
 */
export function FriendsList({
  friends: f,
  run,
  compact = false,
  onMessage,
  onJoin,
}: {
  friends: Friends | undefined;
  run: (f: () => Promise<unknown>, done?: string) => void;
  compact?: boolean;
  /** Message a friend (the app only). */
  onMessage?: (id: string) => void;
  /** Launch or navigate to a joined game session. */
  onJoin?: (target: JoinTarget) => void;
}) {
  if (!f) return <Loading />;
  const Heading = compact ? "h3" : "h2";
  const invites = f.game_invites ?? [];
  const recent = f.recent_players ?? [];
  const canInvite = Boolean(f.my_playing?.can_join && f.my_playing.join_code);
  return (
    <>
      {invites.length > 0 && (
        <section id={compact ? undefined : "invites"} aria-label="Game invites">
          <Heading className="section-title">Game invites ({invites.length})</Heading>
          <ul className="panel report-list">
            {invites.map((inv) => (
              <li key={inv.id} className="game-invite-row">
                <span className="found-person">
                  <Avatar name={inv.from_name} url={inv.from_avatar_url} />
                  <span>
                    <Link to={`/u/${inv.from_id}`}>
                      <b>{inv.from_name}</b>
                    </Link>{" "}
                    invited you to{" "}
                    <Link to={`/app/${inv.app_slug}`}>
                      <b>{inv.app_title}</b>
                    </Link>
                    {inv.message && <span className="muted small"> · “{inv.message}”</span>}
                  </span>
                </span>
                <span className="row-actions">
                  <button
                    type="button"
                    className="btn small slime"
                    onClick={() =>
                      run(async () => {
                        const target = await api.friends.acceptGameInvite(inv.id);
                        onJoin?.(target);
                      })
                    }
                  >
                    Join game
                  </button>
                  <button
                    type="button"
                    className="btn small ghost"
                    onClick={() => run(() => api.friends.declineGameInvite(inv.id), "Invite declined.")}
                  >
                    Decline
                  </button>
                </span>
              </li>
            ))}
          </ul>
        </section>
      )}
      {f.incoming.length > 0 && (
        <section id={compact ? undefined : "requests"}>
          <Heading className="section-title">Requests ({f.incoming.length})</Heading>
          <ul className="panel report-list">
            {f.incoming.map((p) => (
              <li key={p.id} id={compact ? undefined : p.id}>
                <span>
                  <Link to={`/u/${p.id}`}>
                    <b>{p.name}</b>
                  </Link>{" "}
                  {!compact && <span className="muted small">asked {formatDate(p.since)}</span>}
                </span>
                <span className="row-actions">
                  <button className="btn small slime" onClick={() => run(() => api.friends.accept(p.id), `You and ${p.name} are friends.`)}>
                    Accept
                  </button>
                  <button className="btn small ghost" onClick={() => run(() => api.friends.remove(p.id))}>
                    Decline
                  </button>
                  {!compact && (
                    <button className="btn small ghost" onClick={() => run(() => api.friends.block(p.id), `${p.name} is blocked.`)}>
                      Block
                    </button>
                  )}
                </span>
              </li>
            ))}
          </ul>
        </section>
      )}
      <Heading className="section-title">Your friends ({f.friends.length})</Heading>
      {f.friends.length === 0 ? (
        <div className="empty-state">No friends yet. Add someone by their name or profile link, or from their profile.</div>
      ) : (
        <ul className="panel report-list">
          {f.friends.map((p) => (
            <li key={p.id}>
              <div>
                <Link to={`/u/${p.id}`}>
                  <b>{p.name}</b>
                </Link>{" "}
                {!compact && !p.playing && <span className="muted small">since {formatDate(p.since)}</span>}
                {p.playing && (
                  <div className="friend-playing small">
                    <span className="friend-presence-dot" aria-hidden="true" />
                    Playing <Link to={`/app/${p.playing.slug}`}>{p.playing.title}</Link>
                    {p.playing.status && <span className="muted"> · {p.playing.status}</span>}
                  </div>
                )}
              </div>
              <span className="row-actions">
                {p.playing?.can_join && (
                  <button
                    type="button"
                    className="btn small slime"
                    aria-label={`Join ${p.name}'s game`}
                    onClick={() =>
                      run(async () => {
                        const target = await api.friends.joinFriend(p.id);
                        onJoin?.(target);
                      })
                    }
                  >
                    Join game
                  </button>
                )}
                {canInvite && (
                  <button
                    type="button"
                    className="btn small"
                    aria-label={`Invite ${p.name} to ${f.my_playing!.title}`}
                    onClick={() =>
                      run(
                        () => api.friends.sendGameInvite({ to_user_id: p.id }),
                        `Invited ${p.name} to ${f.my_playing!.title}.`,
                      )
                    }
                  >
                    Invite to game
                  </button>
                )}
                {onMessage && (
                  <button className="btn small" onClick={() => onMessage(p.id)} aria-label={`Message ${p.name}`}>
                    <InlineIcon name="chat" /> Message
                  </button>
                )}
                {!compact && (
                  <button className="btn small ghost" onClick={() => run(() => api.friends.remove(p.id))}>
                    Remove
                  </button>
                )}
              </span>
            </li>
          ))}
        </ul>
      )}
      {recent.length > 0 && (
        <section id={compact ? undefined : "recent-players"} aria-label="Recently played with">
          <Heading className="section-title">Recently played with ({recent.length})</Heading>
          <ul className="panel report-list recent-players">
            {recent.map((rp) => (
              <li key={rp.id}>
                <span className="found-person">
                  <Avatar name={rp.name} url={rp.avatar_url} />
                  <span>
                    <Link to={`/u/${rp.id}`}>
                      <b>{rp.name}</b>
                    </Link>{" "}
                    <span className="muted small">
                      in <Link to={`/app/${rp.app_slug}`}>{rp.app_title}</Link>
                      {!compact && ` · ${formatDate(rp.last_played_at)}`}
                    </span>
                  </span>
                </span>
                <span className="row-actions">
                  {rp.friend === "none" && (
                    <button
                      type="button"
                      className="btn small slime"
                      aria-label={`Add ${rp.name} as a friend`}
                      onClick={() =>
                        run(
                          () => api.friends.request(rp.id),
                          `Request sent to ${rp.name}. They'll see it in their notifications.`,
                        )
                      }
                    >
                      ＋ Add friend
                    </button>
                  )}
                  {rp.friend === "requested" && <span className="muted small">Request sent</span>}
                  {rp.friend === "incoming" && (
                    <button
                      type="button"
                      className="btn small slime"
                      aria-label={`Accept ${rp.name}'s friend request`}
                      onClick={() => run(() => api.friends.accept(rp.id), `You and ${rp.name} are friends.`)}
                    >
                      Accept
                    </button>
                  )}
                  {rp.friend === "friends" && <span className="muted small">✓ Friends</span>}
                  {!compact && (
                    <button
                      type="button"
                      className="btn small ghost"
                      aria-label={`Remove ${rp.name} from recently played with`}
                      onClick={() => run(() => api.friends.dismissRecentPlayer(rp.id))}
                    >
                      ×
                    </button>
                  )}
                </span>
              </li>
            ))}
          </ul>
        </section>
      )}
      {!compact && f.outgoing.length > 0 && (
        <>
          <h2 className="section-title">Waiting for an answer</h2>
          <ul className="panel report-list">
            {f.outgoing.map((p) => (
              <li key={p.id}>
                <Link to={`/u/${p.id}`}>{p.name}</Link>
                <button className="btn small ghost" onClick={() => run(() => api.friends.remove(p.id))}>
                  Cancel
                </button>
              </li>
            ))}
          </ul>
        </>
      )}
    </>
  );
}

/** Opens a browser game with `?slop_join=<code>` or launches an installed desktop game with `SLOP_JOIN_CODE`. */
export async function openJoinTarget(target: JoinTarget, navigate: (to: string) => void): Promise<string | undefined> {
  if (target.plays_in_browser && target.play_address) {
    void api.launch(target.app_slug).catch(() => undefined);
    const url = new URL(target.play_address);
    url.searchParams.set("slop_join", target.join_code);
    window.open(url.toString(), "_blank", "noopener,noreferrer");
    return `Opening ${target.app_title} to join the game…`;
  }
  if (isDesktop) {
    const installed = await desktop.installed().catch(() => []);
    if (installed.some((a) => a.slug === target.app_slug)) {
      await desktop.launch(target.app_slug, false, target.join_code);
      return `Launching ${target.app_title} to join the game…`;
    }
    navigate(`/app/${encodeURIComponent(target.app_slug)}`);
    return `Install ${target.app_title} to join (join code: ${target.join_code}).`;
  }
  navigate(`/app/${encodeURIComponent(target.app_slug)}`);
  return `Open ${target.app_title} in the SLAPorSLOP desktop app to join (join code: ${target.join_code}).`;
}

/** Starts (or opens) a direct chat in the app, setting chat up first if needed; where to go. */
async function startDirectChat(user: string): Promise<string> {
  const status = await ensureChat();
  // Not ready on this computer yet (waiting for approval, or removed): the chat page says why.
  if (status.state !== "active") return "/chat";
  return `/chat/${await desktop.chat<string>({ action: "start_direct", user })}`;
}

/** Friend and message buttons on someone's profile. */
export function ConnectionButtons({ userId, name }: { userId: string; name: string }) {
  const { me } = useSession();
  const navigate = useNavigate();
  const conn = useLoad(() => (me && me.id !== userId ? api.friends.connection(userId) : Promise.resolve(undefined)), [me?.id, userId]);
  const [error, setError] = useState<string>();
  if (!me || me.id === userId || !conn.data) return null;
  const c = conn.data;
  const run = async (f: () => Promise<unknown>) => {
    setError(undefined);
    try {
      await f();
      conn.reload();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
  };
  return (
    <div className="row-actions">
      {c.blocked ? (
        <button className="btn small" onClick={() => void run(() => api.friends.unblock(userId))}>
          Unblock {name}
        </button>
      ) : (
        <>
          {c.friend === "none" && (
            <button className="btn small slime" onClick={() => void run(() => api.friends.request(userId))}>
              ＋ Add friend
            </button>
          )}
          {c.friend === "requested" && <span className="muted small">Friend request sent</span>}
          {c.friend === "incoming" && (
            <button className="btn small slime" onClick={() => void run(() => api.friends.accept(userId))}>
              Accept friend request
            </button>
          )}
          {c.friend === "friends" && <span className="muted small">✓ Friends</span>}
          {c.can_message &&
            (isDesktop ? (
              <button
                className="btn small"
                onClick={() => void run(async () => navigate(await startDirectChat(userId)))}
              >
                <InlineIcon name="chat" /> Message
              </button>
            ) : (
              <Link className="btn small" to="/chat">
                <InlineIcon name="chat" /> Message in the app
              </Link>
            ))}
          <button className="btn small ghost" onClick={() => void run(() => api.friends.block(userId))}>
            Block
          </button>
        </>
      )}
      {error && (
        <span className="form-error" role="alert">
          {error}
        </span>
      )}
    </div>
  );
}
