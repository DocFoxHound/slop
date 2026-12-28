-- Game jams (jams.rs, decided 2026-12-28): staff set a theme, dates and prizes; makers enter a new
-- app of theirs; the entries are ordinary store pages, ranked by players' votes.

create table jams (
    id          uuid primary key,
    slug        text not null unique check (slug ~ '^[a-z0-9]+(-[a-z0-9]+)*$' and char_length(slug) between 2 and 40),
    title       text not null check (char_length(title) between 1 and 80),
    -- Not shown to anyone but staff until the jam starts.
    theme       text not null check (char_length(theme) between 1 and 200),
    about       text not null default '' check (char_length(about) <= 6000),
    rules       text not null default '' check (char_length(rules) <= 6000),
    -- In order, the first prize first.
    prizes      text[] not null default '{}',
    starts_at   timestamptz not null,
    ends_at     timestamptz not null check (ends_at > starts_at),
    published   boolean not null default false,
    -- An entry goes in the store without the wait between new apps (new_app_limit.rs).
    skip_wait   boolean not null default false,
    created_by  uuid references users (id) on delete set null,
    created_at  timestamptz not null default now(),
    updated_at  timestamptz not null default now()
);
comment on table jams is 'purpose: game jams run by SLAPorSLOP';
comment on column jams.created_by is
    'purpose: accountability: the staff member who made the jam (also in the audit log)';

create table jam_entries (
    jam_id      uuid not null references jams (id) on delete cascade,
    app_id      uuid not null references apps (id) on delete cascade,
    entered_at  timestamptz not null default now(),
    -- What it won, in staff's words ("First place"). Null: nothing.
    prize       text check (char_length(prize) between 1 and 80),
    -- No longer in the jam: taken out by its maker, or by staff. Kept, so that one entry can't be
    -- swapped for another to skip the wait twice, and one staff took out can't come back.
    gone_at     timestamptz,
    gone_by     text check (gone_by in ('maker', 'staff')),
    primary key (jam_id, app_id),
    check ((gone_at is null) = (gone_by is null))
);
create index jam_entries_app on jam_entries (app_id);
comment on table jam_entries is
    'purpose: the apps their makers entered in a jam, and what they won; goes with the app';
