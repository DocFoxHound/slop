-- Staff shortlist of game jam contestants for judging (jams.rs). Private to staff.

alter table jam_entries
    add column shortlisted_at timestamptz,
    add column shortlisted_by uuid references users (id) on delete set null;

comment on column jam_entries.shortlisted_at is
    'purpose: when staff added this jam entry to the judging shortlist';
comment on column jam_entries.shortlisted_by is
    'purpose: accountability: the staff member who shortlisted this jam entry (also in the audit log)';
