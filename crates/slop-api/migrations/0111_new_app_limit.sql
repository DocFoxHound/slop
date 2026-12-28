-- One new app in the store per maker every two weeks (new_app_limit.rs, decided 2026-12-28), so
-- nobody floods the store. A "new app" is a maker putting a draft in the store the first time, or
-- asking for a private app to go public. Releases and updates of apps already there aren't
-- counted, and neither are dedicated servers (they're part of their game's page). A maker who
-- needs to go sooner asks SLAPorSLOP staff from Your apps; staff allow one more now, lift the
-- limit for the account, or say no.

-- The period, set by SLAPorSLOP staff (Admin → Store). 0: no limit.
create table new_app_limit (
    id          boolean primary key default true check (id),
    days        integer not null default 14 check (days between 0 and 365),
    updated_at  timestamptz not null default now(),
    updated_by  uuid references users (id) on delete set null
);
comment on table new_app_limit is
    'purpose: how many days a maker waits between new apps in the store';
comment on column new_app_limit.updated_by is
    'purpose: accountability: the staff member who last changed the period (also in the audit log)';
insert into new_app_limit (id) values (true);

-- When its maker put the app in the store the first time, or asked for it (private) to go public:
-- what the wait counts from. Null: neither has happened.
alter table apps add column new_listing_at timestamptz;
comment on column apps.new_listing_at is
    'purpose: when the app first went in the store (or its owner asked to make it public), to pace its maker''s next new app';

-- Apps already out: from the first time the audit log has them going in, else when they were made.
update apps a
set new_listing_at = coalesce(
    (select min(l.at) from audit_log l
     where l.subject = a.slug and l.action in ('app.list', 'app.make_public')),
    a.created_at)
where a.status <> 'draft';
update apps set new_listing_at = public_requested_at
where status = 'draft' and visibility = 'private' and public_requested_at is not null;

create index apps_new_listing on apps (maker_id, new_listing_at) where new_listing_at is not null;

alter table users
    -- Staff allowed one more: new apps from before this don't count against the next.
    add column new_app_clear_at timestamptz,
    -- Staff lifted the limit for this account. Null: the limit applies.
    add column new_app_limit_off_at timestamptz;
comment on column users.new_app_clear_at is
    'purpose: when SLAPorSLOP staff last allowed the account one more new app ahead of the wait';
comment on column users.new_app_limit_off_at is
    'purpose: when SLAPorSLOP staff lifted the new-app limit for the account';

-- A maker asking to go sooner, and staff's answer. One open request per account.
create table new_app_requests (
    id          uuid primary key,
    user_id     uuid not null references users (id) on delete cascade,
    -- Why they need it, in their words: staff read it.
    reason      text not null check (char_length(reason) between 1 and 2000),
    created_at  timestamptz not null default now(),
    status      text not null default 'open' check (status in ('open', 'allowed', 'declined', 'withdrawn')),
    -- What staff allowed: one more now, or no limit for the account.
    allowed     text check (allowed in ('once', 'always')),
    decided_at  timestamptz,
    -- The staff member, as the audit log names them.
    decided_by  text,
    -- Staff's words to the maker.
    note        text check (char_length(note) <= 2000),
    check ((status = 'allowed') = (allowed is not null))
);
create unique index new_app_requests_open on new_app_requests (user_id) where status = 'open';
create index new_app_requests_user on new_app_requests (user_id, created_at desc);

comment on table new_app_requests is
    'purpose: a maker''s request to put a new app in the store ahead of the wait, and staff''s answer; deleted when the account closes';
comment on column new_app_requests.reason is
    'purpose: the maker''s own words on why they need to go sooner, for staff to decide';
comment on column new_app_requests.decided_by is
    'purpose: accountability: the staff member who answered (also in the audit log)';
comment on column new_app_requests.note is
    'purpose: staff''s answer, shown to the maker';
