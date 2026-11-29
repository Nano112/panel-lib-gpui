#!/bin/sh
# Run scripts/smoke.py on the Linux test machine: sync this checkout there, run it, copy the screenshots back.
#   scripts/remote-smoke.sh [host] [smoke.py args...]      (host defaults to $SMOKE_HOST or harrison-work)
set -e
host=${1:-${SMOKE_HOST:-harrison-work}}
[ $# -gt 0 ] && shift
here=$(cd "$(dirname "$0")/.." && pwd)
dest=code/panel-lib-gpui
rsync -az --delete --exclude native/target --exclude fabric/build --exclude 'fabric/versions/*/build' \
  --exclude .gradle --exclude fabric/run --exclude .idea --exclude build/smoke "$here/" "$host:$dest/"
status=0
ssh "$host" "[ -f ~/fleet-env.sh ] && . ~/fleet-env.sh; cd ~/$dest && python3 scripts/smoke.py --out ~/$dest/build/smoke $*" || status=$?
mkdir -p "$here/build/smoke"
rsync -az "$host:$dest/build/smoke/" "$here/build/smoke/"
echo "screenshots: $here/build/smoke"
exit $status
