#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only
# Install the i486 RPM into the running emulator VM (see docs/emulator.md) and stop any running
# instance so the next launch uses the new build.
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
KEY=${THREESEA_EMU_KEY:-$HOME/SailfishOS/emulator/share/id_ed25519}
OPTS="-i $KEY -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o LogLevel=ERROR"
# FLAVOUR=full (default), lite or linked (Threesea D, ADR 0042): which build (RPMS/<flavour>).
FLAVOUR=${FLAVOUR:-full}
DIR=$ROOT/RPMS/$FLAVOUR
# FAKE_SERVERS=1: the build for the fake servers (ADR 0043; RPMS/<flavour>-fake, …-fake.rpm).
FAKE=
[ "${FAKE_SERVERS:-0}" = 1 ] && { DIR=$DIR-fake; FAKE=-fake; }
if [ "$FLAVOUR" = linked ]; then
  PACKAGE=harbour-threesail-d
  RPM=$(ls -t "$DIR"/harbour-threesail-d-[0-9]*.i486$FAKE.rpm | head -1)
else
  PACKAGE=harbour-threesail
  RPM=$(ls -t "$DIR"/harbour-threesail-[0-9]*.i486-"$FLAVOUR"$FAKE.rpm | head -1)
fi
scp -P 2223 $OPTS "$RPM" root@127.0.0.1:/tmp/threesea.rpm
# Only this package's instance: Threesea and Threesea D can run side by side.
ssh -p 2223 $OPTS root@127.0.0.1 \
  "pkill -f '^/usr/bin/$PACKAGE( |\$)' || true; sleep 1; rpm -Uvh --force --nodeps /tmp/threesea.rpm >/dev/null && rpm -q $PACKAGE"
