#!/usr/bin/env bash
# Puts a newly generated simulated store (docs/SIMULATION.md) into the test site's own database,
# beside its real test data (deploy/README.md, "The simulated store"). Run as the deploy user on
# the test server:
#
#   deploy/simulated-store.sh [--apps N] [--users N] [--days N] [--seed N]
#
# `slop-api simulate generate` wipes the database it runs on, so it runs on a scratch database
# (slop_seed_sim) and only its rows are copied over, in one transaction: either all of the store
# arrives or none of it. Refuses a site that isn't a test site, and a database that already has a
# simulated store (restore the backup this makes first, to start again). The test site's own
# accounts, apps and releases are never touched; SLOP_SIMULATION=true in slop.env then turns on
# the banner, "view as" (for staff) and, with slop-sim-pulse.service, the simulated players.
set -euo pipefail

CONFIG="${SLOP_CONFIG_DIR:-$HOME/.config/slop}"
ROOT="${SLOP_DEPLOY_ROOT:-$HOME/slop-deploy}"
BACKUPS="${SLOP_OPS_BACKUP_DIR:-$HOME/slop-backups}"
SCRATCH=slop_seed_sim
log() { echo "simulated-store: $*"; }
die() { echo "simulated-store: $*" >&2; exit 1; }
# Postgres runs in the slop-pg container (deploy/README.md); its superuser is slop.
psql_as() { podman exec -i slop-pg psql -U slop -v ON_ERROR_STOP=1 -At "$@"; }

set -a
# shellcheck source=/dev/null
. "$CONFIG/slop.env"
set +a
DB="${DATABASE_URL##*/}"
OWNER="${DATABASE_URL#*://}"; OWNER="${OWNER%%[:@]*}"
host=${SLOP_PUBLIC_URL#*://}; host=${host%%[/:]*}
case "$host" in
  localhost | 127.0.0.1 | *.sslip.io) ;;
  *) die "$SLOP_PUBLIC_URL isn't a test site (localhost, *.sslip.io): the simulated store never goes there" ;;
esac
[ "$(psql_as -d "$DB" -c "select to_regclass('sim_users') is not null")" = f ] ||
  die "$DB already has a simulated store; restore the backup from before it to make a new one"

stamp=$(date +%F-%H%M)
mkdir -p "$BACKUPS"
log "backing up $DB to $BACKUPS/$DB-before-simulated-store-$stamp.dump"
podman exec slop-pg pg_dump -U slop -Fc "$DB" > "$BACKUPS/$DB-before-simulated-store-$stamp.dump"
chmod 600 "$BACKUPS/$DB-before-simulated-store-$stamp.dump"

log "generating it in $SCRATCH"
psql_as -d postgres -c "drop database if exists $SCRATCH with (force)" -c "create database $SCRATCH owner $OWNER" >/dev/null
trap 'psql_as -d postgres -c "drop database if exists $SCRATCH with (force)" >/dev/null' EXIT
DATABASE_URL="${DATABASE_URL%/*}/$SCRATCH" SLOP_SIMULATION=false RUST_LOG=warn \
  "$ROOT/current/slop-api" simulate generate "$@" >/dev/null

# Everything the generator wrote, except what both databases already have (the migrations,
# tags, categories, legal documents, country rules, rates and the publishing switch) and the
# audit log, whose numbered rows would collide with the test site's own.
tables=$(psql_as -d "$SCRATCH" -q -c "analyze" -c "
  select string_agg(format('--table=public.%I', relname), ' ' order by relname) from pg_stat_user_tables
  where n_live_tup > 0 and relname not in ('_sqlx_migrations', 'tags', 'categories', 'legal_documents',
    'country_policies', 'processing_rates', 'publish_invite', 'audit_log', 'sim_users', 'sim_apps', 'sim_creatives')")
# The simulation's truth (sim_users, sim_apps, sim_creatives) comes with its tables, which only
# exist in a simulated store.
podman exec slop-pg pg_dump -U slop -Fc --schema-only --no-owner \
  --table=public.sim_users --table=public.sim_apps --table=public.sim_creatives "$SCRATCH" > "$BACKUPS/.sim-schema.dump"
# shellcheck disable=SC2086 # one --table per word
podman exec slop-pg pg_dump -U slop -Fc --data-only $tables \
  --table=public.sim_users --table=public.sim_apps --table=public.sim_creatives "$SCRATCH" > "$BACKUPS/.sim-data.dump"

log "copying it into $DB"
{
  echo "begin;"
  podman exec -i slop-pg pg_restore -f - < "$BACKUPS/.sim-schema.dump"
  echo "alter table public.sim_users owner to $OWNER; alter table public.sim_apps owner to $OWNER; alter table public.sim_creatives owner to $OWNER;"
  # Triggers off while copying: the rows they'd add (Stripe account owners, release dates) come
  # with the copy. Foreign keys are off too; everything the rows refer to is copied, or already
  # in both databases (checked above by the table list).
  echo "set session_replication_role = replica;"
  podman exec -i slop-pg pg_restore -f - < "$BACKUPS/.sim-data.dump"
  echo "set session_replication_role = default;"
  echo "commit;"
} | psql_as -d "$DB" -q >/dev/null
rm -f "$BACKUPS/.sim-schema.dump" "$BACKUPS/.sim-data.dump"
log "done: $(psql_as -d "$DB" -c "select count(*) from sim_apps") simulated apps and $(psql_as -d "$DB" -c "select count(*) from sim_users") simulated players in $DB"
