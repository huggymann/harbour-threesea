#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-only
# Install the i486 RPM into the running emulator VM (see docs/emulator.md) and stop any running
# instance so the next launch uses the new build.
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
KEY=${SPOTIME_EMU_KEY:-$HOME/SailfishOS/emulator/share/id_ed25519}
OPTS="-i $KEY -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o LogLevel=ERROR"
# FLAVOUR=full (default) or lite: which build (RPMS/<flavour>).
DIR=$ROOT/RPMS/${FLAVOUR:-full}
RPM=$(ls -t "$DIR"/harbour-spotime-[0-9]*.i486-"${FLAVOUR:-full}".rpm | head -1)
scp -P 2223 $OPTS "$RPM" root@127.0.0.1:/tmp/spotime.rpm
ssh -p 2223 $OPTS root@127.0.0.1 \
  'pkill -f "^/usr/bin/harbour-spotime" || true; sleep 1; rpm -Uvh --force --nodeps /tmp/spotime.rpm >/dev/null && rpm -q harbour-spotime'
