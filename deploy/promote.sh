#!/usr/bin/env bash
# Sends what's on dev to production (deploy/README.md, "How changes ship").
#
#   deploy/promote.sh [--yes] [--without-checks] [--over-allowance]
#
# Fast-forwards main on GitHub to dev's newest commit and refuses anything that isn't a
# fast-forward, so main only ever gets commits that are already on dev: signed by you and live on
# the test server. It also refuses until that commit's run of GitHub's pipeline on dev passed
# (every check and the Windows build); --without-checks skips that, for emergencies. On main the
# pipeline (.github/workflows/pipeline.yml) then waits for your approval before production
# deploys. It shows the month's Windows code-signing allowance (deploy/signing.conf), and once
# signing is on refuses a release that would go over it (--over-allowance sends it anyway, built
# unsigned). Run it in your own checkout, with your GitHub access (not the deploy's clone, whose key
# can only read).
set -euo pipefail

ROOT="${SLOP_DEPLOY_ROOT:-$HOME/slop-deploy}"
ACTIONS=https://github.com/DocFoxHound/slop/actions
CI_RUNS_API=https://api.github.com/repos/DocFoxHound/slop/actions/workflows/ci.yml/runs
LEGACY_RUNS_API=https://api.github.com/repos/DocFoxHound/slop/actions/workflows/pipeline.yml/runs
yes=
without_checks=
over_allowance=
for arg in "$@"; do
  case "$arg" in
    --yes | -y) yes=1 ;;
    --without-checks) without_checks=1 ;;
    --over-allowance) over_allowance=1 ;;
    -h | --help) sed -n '2,15p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "unknown option: $arg (try --help)" >&2; exit 2 ;;
  esac
done
die() { echo "promote: $*" >&2; exit 1; }

cd "$(dirname "$0")/.."
# The lists below print straight out: in a terminal, git would open a pager and wait there.
export GIT_PAGER=cat PAGER=cat
git rev-parse --git-dir >/dev/null 2>&1 || die "run it from a SLAPorSLOP checkout"

git fetch -q origin main dev || die "couldn't fetch main and dev from origin"
main=$(git rev-parse origin/main)
dev=$(git rev-parse origin/dev)
[ "$main" != "$dev" ] || { echo "main already has everything on dev (${dev:0:12})."; exit 0; }
if ! git merge-base --is-ancestor "$main" "$dev"; then
  echo "main has commits that aren't on dev:"
  git log --oneline "$dev..$main"
  die "not a fast-forward; bring them into dev first (and let the test server run them)"
fi

echo "dev is at ${dev:0:12}: $(git log -1 --format=%s "$dev")"
# What the test server runs (when this is the test server): current -> builds/<commit>.
if running=$(readlink "$ROOT/current" 2>/dev/null); then
  running=$(basename "$running")
  if [ -e "$ROOT/builds/failed-$dev" ]; then
    echo "WARNING: the test server couldn't deploy ${dev:0:12} (journalctl --user -u slop-deploy)."
  elif [ "$running" != "$dev" ]; then
    echo "Note: the test server runs ${running:0:12}, not ${dev:0:12} yet (it may still be building)."
  fi
fi
# Its CI run on dev: main only gets a commit that passed every check and built for Windows.
if [ -n "$without_checks" ]; then
  echo "WARNING: --without-checks: not checking dev's CI run for ${dev:0:12}."
else
  state=none
  url=-
  for api in "$CI_RUNS_API" "$LEGACY_RUNS_API"; do
    runs=$(curl -fsS -H "Accept: application/vnd.github+json" "$api?branch=dev&head_sha=$dev&per_page=5" 2>&1) ||
      die "couldn't ask GitHub about dev's CI run ($runs); try again in a minute, or see $ACTIONS"
    verdict=$(printf '%s' "$runs" | python3 -I -c '
import json, sys
runs = json.load(sys.stdin).get("workflow_runs") or []
if not runs:
    print("none -")
else:
    ok = [r for r in runs if r["conclusion"] == "success"]
    r = ok[0] if ok else runs[0]
    print((r["conclusion"] or r["status"]), r["html_url"])
')
    s=${verdict%% *}
    u=${verdict#* }
    if [ "$s" != none ]; then
      state=$s
      url=$u
      break
    fi
  done
  case "$state" in
    success) echo "dev's CI run passed: $url" ;;
    none) die "GitHub has no CI run for ${dev:0:12} on dev yet (it starts within a minute of the push); try again shortly" ;;
    queued | in_progress | waiting | pending | requested)
      die "dev's CI run for ${dev:0:12} is still going ($url); try again when it has passed (about 10-12 minutes after the push)" ;;
    *) die "dev's CI run for ${dev:0:12} didn't pass ($state: $url); fix it on dev first" ;;
  esac
fi
# The Windows code-signing allowance: every release on main builds, and so signs, the app.
set +e
allowance=$(deploy/signing-allowance.sh 2>&1)
fits=$?
set -e
printf '%s\n' "$allowance" | grep -v '^[a-z_]*='
if [ "$(printf '%s\n' "$allowance" | sed -n 's/^signing_on=//p')" = 1 ] && [ "$fits" -ne 0 ]; then
  if [ -n "$over_allowance" ]; then
    echo "WARNING: --over-allowance: sending it anyway; the pipeline builds it unsigned."
  elif [ "$fits" -eq 4 ]; then
    die "couldn't count this month's signings; try again in a minute (--over-allowance sends it anyway, built unsigned)"
  else
    die "this release would go over the month's signing allowance (deploy/signing.conf); let changes collect on dev until it starts again, or --over-allowance to send it now, built unsigned"
  fi
fi
echo
echo "New on main (and so on production, once you approve):"
git log --oneline "$main..$dev"
echo

if [ -z "$yes" ]; then
  read -r -p "Push ${dev:0:12} to main? [y/N] " answer
  case "$answer" in
    y | Y | yes) ;;
    *) echo "Not pushed."; exit 1 ;;
  esac
fi

# A plain push: GitHub refuses it if main moved meanwhile and it's no longer a fast-forward.
git push -q origin "$dev:refs/heads/main" || die "not pushed (main changed on GitHub?); run it again"
echo "main -> ${dev:0:12}."
echo "Open $ACTIONS, pick the newest \"Production Pipeline\" run on main, and click"
echo "Review deployments -> production -> Approve and deploy once."
echo "That deploys slaporslop.games immediately and builds/signs the Windows app in parallel."
