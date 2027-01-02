-- Game social integration (game_signin.rs, friends.rs): lets games using Sign in with SLAPorSLOP
-- integrate with the player's friends list (pairwise per-game IDs only), publish joinable
-- presence ("Join game"), send friend game invites ("Invite to game"), and record recently
-- played-with encounters so players can add people they just played with as friends.

-- Live presence for a player in a game: who is playing what right now, and whether friends can
-- join. Expires automatically after a few minutes without a refresh from the game.
create table game_presence (
    user_id         uuid primary key references users (id) on delete cascade,
    app_id          uuid not null references apps (id) on delete cascade,
    status_text     text not null default '' check (char_length(status_text) <= 120),
    join_code       text check (join_code is null or (char_length(join_code) between 1 and 200)),
    joinable_by     text not null default 'friends' check (joinable_by in ('friends', 'invite_only', 'none')),
    updated_at      timestamptz not null default now(),
    expires_at      timestamptz not null
);

create index game_presence_app on game_presence (app_id, expires_at);

comment on table game_presence is
    'purpose: live playing status and optional join code shared with friends for Join game; expires after minutes without refresh and deleted when the account closes';

-- Friend-to-friend game invites ("Invite to game"): expires after 15 minutes.
create table game_invites (
    id              uuid primary key,
    app_id          uuid not null references apps (id) on delete cascade,
    from_user_id    uuid not null references users (id) on delete cascade,
    to_user_id      uuid not null references users (id) on delete cascade,
    join_code       text not null check (char_length(join_code) between 1 and 200),
    message         text not null default '' check (char_length(message) <= 140),
    status          text not null default 'pending' check (status in ('pending', 'accepted', 'declined')),
    created_at      timestamptz not null default now(),
    expires_at      timestamptz not null,
    answered_at     timestamptz,
    check (from_user_id <> to_user_id)
);

create index game_invites_to on game_invites (to_user_id, created_at desc);
create index game_invites_from on game_invites (from_user_id, created_at desc);
create index game_invites_expires on game_invites (expires_at);

comment on table game_invites is
    'purpose: friend-to-friend game session invites (Invite to game); expires after 15 minutes and deleted by cleanup or when either account closes';

-- Recently played with: reported by games via pairwise per-game player IDs so players can find
-- and add people they just played with on SLAPorSLOP. Kept for 30 days.
create table recent_players (
    user_id         uuid not null references users (id) on delete cascade,
    met_user_id     uuid not null references users (id) on delete cascade,
    app_id          uuid not null references apps (id) on delete cascade,
    last_played_at  timestamptz not null default now(),
    primary key (user_id, met_user_id, app_id),
    check (user_id <> met_user_id)
);

create index recent_players_user on recent_players (user_id, last_played_at desc);
create index recent_players_met on recent_players (met_user_id);

comment on table recent_players is
    'purpose: shows who a player recently played a game with so they can send a friend request; kept 30 days and deleted when dismissed or when either account closes';
