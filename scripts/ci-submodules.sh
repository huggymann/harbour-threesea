#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only
# CI: the submodules (shallow), tried up to five times. actions/checkout's own submodule step gave
# up after two failed connections to github.com (2026-12-18), failing builds that had nothing
# wrong with them.
set -eu
cd "$(dirname "$0")/.."
n=1
until git submodule update --init --depth 1 --jobs 2; do
    [ $n -lt 5 ] || exit 1
    echo "retrying the submodules ($n)" >&2
    n=$((n + 1))
    sleep 20
done
git submodule status
