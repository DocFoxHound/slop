-- Which of the links we hand out bring people in (campaigns.rs, decided 2026-12-28). A link
-- carries `?from=tag`; a visit adds one to the tag's count for that day, and an account made from
-- it keeps the tag. Nothing is stored on anyone's device and nothing else about the visit is kept.

create table campaigns (
    -- In the link. Never changes, so links already out keep counting.
    tag         text primary key check (tag ~ '^[a-z0-9]+(-[a-z0-9]+)*$' and char_length(tag) between 2 and 40),
    -- What staff call it.
    name        text not null check (char_length(name) between 1 and 80),
    -- The page its link opens.
    path        text not null default '/' check (path ~ '^/' and char_length(path) <= 200),
    -- Made by SLAPorSLOP itself (the rating badge), so staff can't remove it.
    built_in    boolean not null default false,
    created_at  timestamptz not null default now(),
    created_by  uuid references users (id) on delete set null
);
comment on table campaigns is
    'purpose: the links SLAPorSLOP hands out, to see which bring people in';
comment on column campaigns.created_by is
    'purpose: accountability: the staff member who made the link (also in the audit log)';
insert into campaigns (tag, name, built_in) values ('badge', 'Rating badges on makers'' pages', true);

create table campaign_visits (
    tag     text not null references campaigns (tag) on delete cascade,
    day     date not null,
    visits  bigint not null default 0,
    primary key (tag, day)
);
comment on table campaign_visits is
    'purpose: how many times a link was opened each day: a total, with nothing about who opened it';

-- The tag on its way through sign-in, and kept with the account it led to.
alter table oauth_flows add column campaign text references campaigns (tag) on delete set null;
alter table pending_signups add column campaign text references campaigns (tag) on delete set null;
alter table users add column campaign text references campaigns (tag) on delete set null;
comment on column oauth_flows.campaign is
    'purpose: the SLAPorSLOP link that brought them here, kept if they make an account';
comment on column pending_signups.campaign is
    'purpose: the SLAPorSLOP link that brought them here, kept if they make an account';
comment on column users.campaign is
    'purpose: the SLAPorSLOP link the account came from, to see which links bring people in; cleared when the account closes';
create index users_campaign on users (campaign) where campaign is not null;
