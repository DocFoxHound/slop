-- Sign in with SLAPorSLOP for games (game_signin.rs, DESIGN §8, SECURITY §8.4.4): a game's own server learns
-- which player it is, without the player typing anything. Two ways in, one exchange: the
-- SLAPorSLOP app hands a launched game a one-time code, or the game sends the browser to
-- SLAPorSLOP and gets a code back (OpenID Connect's authorization code flow). The game's server
-- swaps the code, with its secret, for the player's ID in that game, name and picture.

-- A game that offers it: what its server signs in with. Turning it off deletes the row (players'
-- answers and IDs stay, in game_players), and turning it on again makes a new ID and secret.
create table game_signin_clients (
    app_id              uuid primary key references apps (id) on delete cascade,
    -- What the game's server sends as `client_id`: SLAPorSLOP made it.
    client_id           text not null unique check (char_length(client_id) between 1 and 100),
    -- SHA-256 of the secret, shown to the maker once.
    secret_hash         bytea not null,
    -- Its last 4 characters, so the maker can tell which secret their server has.
    secret_hint         text not null check (char_length(secret_hint) <= 8),
    secret_made_at      timestamptz not null default now(),
    -- Where the browser may be sent back to (https, or http to the player's own computer).
    -- Empty: only launches from the SLAPorSLOP app.
    redirect_uris       text[] not null default '{}' check (cardinality(redirect_uris) <= 10),
    created_at          timestamptz not null default now(),
    -- When its server last swapped a code.
    last_used_at        timestamptz
);

-- A player's answer for a game ("Let <game> sign you in?"), asked once, and the ID that game
-- knows them by. A different random ID for each game, so makers can't match players across games.
-- It stays the same if the player says no and later yes, or the maker turns sign-in off and on.
create table game_players (
    app_id              uuid not null references apps (id) on delete cascade,
    user_id             uuid not null references users (id) on delete cascade,
    player_id           uuid not null unique,
    allowed             boolean not null,
    answered_at         timestamptz not null default now(),
    -- When the game's server last swapped a code for this player.
    last_signin_at      timestamptz,
    primary key (app_id, user_id)
);

create index game_players_user on game_players (user_id);

comment on table game_players is 'purpose: whether a player lets a game sign them in, and the ID only that game sees; listed on the account page, deleted when the account closes';

-- A code, from when it's made until the game's server swaps it (minutes). `launch`: made by a
-- launch from the SLAPorSLOP app, already approved. `browser`: an approval in progress, from the
-- game sending the browser here.
create table game_signin_requests (
    id                  uuid primary key,
    app_id              uuid not null references apps (id) on delete cascade,
    kind                text not null check (kind in ('launch', 'browser')),
    -- The browser flow only: where to send the browser back, the game's own values, and the PKCE
    -- challenge (the code is only redeemable with the matching verifier).
    redirect_uri        text,
    state               text check (char_length(state) <= 500),
    nonce               text check (char_length(nonce) <= 500),
    code_challenge      text,
    expires_at          timestamptz not null,
    -- Filled in when the player is known and has allowed it.
    user_id             uuid references users (id) on delete cascade,
    code_hash           bytea unique,
    -- The code works once: using it again ends what its first use made.
    redeemed_at         timestamptz
);

create index game_signin_requests_app on game_signin_requests (app_id);
create index game_signin_requests_user on game_signin_requests (user_id);

comment on column game_signin_requests.user_id is 'purpose: the player a sign-in code is for, until the game swaps it (minutes)';

-- Access tokens for the userinfo endpoint (an hour). Saying no to the game, or the maker turning
-- sign-in off, deletes them.
create table game_signin_tokens (
    token_hash          bytea primary key,
    app_id              uuid not null references apps (id) on delete cascade,
    user_id             uuid not null references users (id) on delete cascade,
    expires_at          timestamptz not null
);

create index game_signin_tokens_player on game_signin_tokens (app_id, user_id);

comment on table game_signin_tokens is 'purpose: lets a game re-read the name of a player who signed in, for an hour';

-- The keys ID tokens are signed with (RS256), made on first use. The private key is sealed with
-- SLOP_FIELD_KEY where the server has one (fields.rs). Several rows only while a key is replaced.
create table game_signin_keys (
    kid                 text primary key,
    private_key         text not null,
    created_at          timestamptz not null default now()
);
