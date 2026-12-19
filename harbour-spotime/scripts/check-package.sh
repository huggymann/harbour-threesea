#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-only
# Looks inside built RPMs for what must not be in them (check the package, don't assume), in the
# SDK image that scripts/sdk-build.sh uses (rpm2cpio, cpio and strings are there):
# - in every RPM: the licence texts (LICENSE, THIRD-PARTY-NOTICES.txt) are installed;
# - in every RPM: no test Client ID, token or e-mail left in the binary (AGENTS.md, public repo
#   hygiene: a placeholder is fine, a real credential is not);
# - with --store (a Jolla Store build): no GitHub update check (its host in any file).
# Fails, naming the file and the marker, on anything found.
#
# Usage: scripts/check-package.sh [--store] RPMS/full/harbour-spotime-0.2.0-1.aarch64-full.rpm ...
set -eu
SFOS=${SFOS_VERSION:-5.1.0.11}
IMAGE=harbour-spotime-sdk:$SFOS
ROOT=$(cd "$(dirname "$0")/.." && pwd)
STORE=0
if [ "${1:-}" = --store ]; then
  STORE=1
  shift
fi
[ $# -gt 0 ] || { echo "usage: $0 [--store] <rpm> ..." >&2; exit 2; }
docker image inspect "$IMAGE" >/dev/null 2>&1 ||
  docker build --build-arg SFOS_VERSION="$SFOS" -t "$IMAGE" "$ROOT/scripts/sdk"

failed=0
for RPM in "$@"; do
  case "$RPM" in /*) ABS=$RPM ;; *) ABS=$PWD/$RPM ;; esac
  [ -f "$ABS" ] || { echo "no such file: $RPM" >&2; exit 2; }
  NAME=$(basename "$ABS")
  case "$NAME" in
    *.i486.rpm|*.i486-*.rpm|*.armv7hl.rpm|*.armv7hl-*.rpm|*.aarch64.rpm|*.aarch64-*.rpm) ;;
    *) echo "cannot tell the architecture from $NAME" >&2; exit 2 ;;
  esac
  echo "== $NAME"
  docker run --rm -i -e STORE="$STORE" -v "$ABS:/in/package.rpm:ro" "$IMAGE" sh -euc '
    D=$(mktemp -d)
    cd "$D"
    rpm2cpio /in/package.rpm | cpio -idm --quiet
    S=usr/share/harbour-spotime
    bad=0
    for f in LICENSE THIRD-PARTY-NOTICES.txt; do
      [ -s "$S/licenses/$f" ] || { echo "missing: /$S/licenses/$f"; bad=1; }
    done
    # A credential left behind would show in the binary strings as well.
    for marker in SPOTIFY_TEST_TOKEN spotify-test- SPOTIME_TEST_CLIENT_ID; do
      if strings -a usr/bin/harbour-spotime | grep -q -F "$marker"; then
        echo "test credential marker $marker in /usr/bin/harbour-spotime"; bad=1
      fi
    done
    if [ "$STORE" = 1 ]; then
      if strings -a usr/bin/harbour-spotime | grep -q -F api.github.com; then
        echo "update check host in /usr/bin/harbour-spotime"; bad=1
      fi
      found=$(grep -r -l -F api.github.com "$S" || true)
      [ -z "$found" ] || { echo "update check host in: $found"; bad=1; }
    fi
    [ "$bad" = 0 ] && echo ok
    exit "$bad"' || failed=1
done
exit $failed
