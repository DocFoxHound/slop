-- Opt-in live publishing for AI agent tokens (maker_agents.rs, publish.rs, manage.rs) and
-- OAuth 2.0 Device Authorization Grant (RFC 8628, agent_oauth.rs) so coding agents with no
-- MCP configuration can connect with a single browser approval link.

-- Whether an AI agent with `publish` scope may also publish ready releases and put draft apps
-- into the store once SLAPorSLOP's checks pass. Off by default so existing tokens stay draft-only.
alter table maker_tokens
    add column publish_live boolean not null default false
    check (not publish_live or scope = 'publish');

comment on column maker_tokens.publish_live is
    'purpose: whether the maker opted into letting this AI agent publish checked releases and list apps';

alter table agent_auth_requests
    add column publish_live boolean not null default false;

-- OAuth 2.0 Device Authorization requests (RFC 8628): an AI agent starts a request with no
-- pre-registration, prints the verification URL + user code for the maker, and polls `/v1/oauth/token`
-- until the maker approves (signing in or up and accepting the Publisher Agreement in the same
-- browser flow) or denies it.
create table agent_device_requests (
    id                  uuid primary key,
    device_code_hash    bytea not null unique,
    user_code           text not null unique check (user_code ~ '^[A-Z0-9]{4}-[A-Z0-9]{4}$'),
    client_name         text not null check (char_length(client_name) between 1 and 60),
    requested_scope     text check (char_length(requested_scope) <= 500),
    expires_at          timestamptz not null,
    last_polled_at      timestamptz,
    status              text not null default 'pending'
                        check (status in ('pending', 'approved', 'denied', 'redeemed')),
    -- Filled in when the maker approves: who, and what they chose (as for a maker token).
    approved_by         uuid references users (id) on delete cascade,
    name                text check (char_length(name) between 1 and 60),
    scope               text check (scope in ('read', 'publish')),
    publish_live        boolean not null default false,
    app_ids             uuid[],
    people              boolean not null default false,
    days                integer check (days between 1 and 365),
    redeemed_at         timestamptz,
    session_id          uuid references sessions (id) on delete set null
);

create index agent_device_requests_expires on agent_device_requests (expires_at);

comment on table agent_device_requests is
    'purpose: OAuth device authorization requests letting a maker approve an AI agent in their browser';
comment on column agent_device_requests.approved_by is
    'purpose: the account that approved the AI agent, until the agent collects its token (minutes)';
comment on column agent_device_requests.name is
    'purpose: the name the maker gave the connection, copied to maker_tokens.name';
