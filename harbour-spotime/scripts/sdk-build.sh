#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-only
# Build installable RPMs on a Linux host that only has Docker (no Sailfish SDK installer needed).
# 1. builds the SDK+Rust image (scripts/sdk/Dockerfile) if missing,
# 2. cross-builds the Rust core per arch (scripts/build-core.sh, as the host user),
# 3. packages with mb2 inside the SDK (as the SDK user, on a private copy of the tree),
# and drops the RPMs into ./RPMS/<flavour>, named harbour-spotime-<flavour>-<version>…rpm (the
# package itself is harbour-spotime in both: one or the other is installed).
#
# Usage: scripts/sdk-build.sh [aarch64|armv7hl|i486 ...]   (default: all three)
# FLAVOUR_SUFFIX=0 keeps the plain RPM name (for a Jolla Store submission).
# STORE=1: a store's build, without the GitHub update check (ADR 0008; the spec's `store` bcond).
# scripts/check-package.sh --store checks one.
# FLAVOUR=full (default): background service, Secrets, offline store; FLAVOUR=lite: Jolla Store
# rules (ADR 0006).
set -eu
SFOS=${SFOS_VERSION:-5.1.0.11}
IMAGE=harbour-spotime-sdk:$SFOS
ROOT=$(cd "$(dirname "$0")/.." && pwd)
ARCHES=${*:-aarch64 armv7hl i486}
FLAVOUR=${FLAVOUR:-full}
case $FLAVOUR in lite|full) OUT=$ROOT/RPMS/$FLAVOUR ;; *) echo "FLAVOUR: lite|full" >&2; exit 1 ;; esac
STORE=${STORE:-0}
case $STORE in 0|1) ;; *) echo "STORE: 0|1" >&2; exit 1 ;; esac

docker image inspect "$IMAGE" >/dev/null 2>&1 ||
  docker build --build-arg SFOS_VERSION="$SFOS" -t "$IMAGE" "$ROOT/scripts/sdk"

mkdir -p "$OUT"
for ARCH in $ARCHES; do
  docker run --rm -u "$(id -u):$(id -g)" -e SFOS_VERSION="$SFOS" -e STORE="$STORE" \
    -v "$ROOT:$ROOT" -w "$ROOT" "$IMAGE" scripts/build-core.sh "$ARCH"

  # Runs as the SDK user (sb2 targets are set up for it); the RPMs come back as a tar on stdout
  # so nothing in the source tree is written with the container's uid.
  docker run --rm -i -e ARCH="$ARCH" -e SFOS="$SFOS" -e FLAVOUR="$FLAVOUR" -e STORE="$STORE" -v "$ROOT:/src:ro" "$IMAGE" sh -euc '
      B=$HOME/build
      mkdir -p $B/target
      (cd /src && tar cf - --exclude=./target --exclude=./RPMS --exclude=./tools --exclude=.git \
         --exclude=./.idea . ) | tar xf - -C $B
      for a in /src/target/*/release/libspotime_core.a; do
        d=$B/target/${a#/src/target/}; mkdir -p ${d%/*}; cp $a $d
      done
      if [ "$FLAVOUR" = full ]; then
        sed -i "s/^%bcond_with full$/%bcond_without full/" $B/rpm/harbour-spotime.spec
      fi
      if [ "$STORE" = 1 ]; then
        sed -i "s/^%bcond_with store$/%bcond_without store/" $B/rpm/harbour-spotime.spec
      fi
      # The known rpmlint noise (rpm/harbour-spotime-rpmlintrc): mb2 runs rpmlint without -f,
      # which then reads the one rpmlintrc beside the package.
      mkdir -p $B/RPMS && cp $B/rpm/harbour-spotime-rpmlintrc $B/RPMS/
      cd $B && mb2 -t SailfishOS-$SFOS-$ARCH build >&2
      tar cf - -C $B/RPMS --exclude=harbour-spotime-rpmlintrc .' | tar xf - -C "$OUT"
done
# The flavour into the file names, after the architecture (harbour-spotime-0.1.0-1.aarch64.rpm →
# harbour-spotime-0.1.0-1.aarch64-full.rpm), so both can sit side by side in a release. Not before
# the version: installers that read the package from the file name (Harpoon) take what stands there
# for its name, and the package is harbour-spotime in both flavours.
# FLAVOUR_SUFFIX=0 keeps the plain name: the Jolla Store requires the file to be called
# <package>-<version>-<release>.<arch>.rpm (scripts/validate-rpm.sh says so too).
if [ "${FLAVOUR_SUFFIX:-1}" = 0 ]; then
  ls -1 "$OUT"/*.rpm
  exit 0
fi
for f in "$OUT"/harbour-spotime-[0-9]*.rpm "$OUT"/harbour-spotime-debug*-[0-9]*.rpm; do
  [ -e "$f" ] || continue
  case "$f" in *-"$FLAVOUR".rpm) continue ;; esac
  mv -f "$f" "${f%.rpm}-$FLAVOUR.rpm"
done
ls -1 "$OUT"/*.rpm
