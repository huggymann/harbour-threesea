#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only
# scripts/check.sh on a machine that has Docker but no Rust: the checks run in a container
# (scripts/check-image) as the host user, on this tree, with the toolchain rust-toolchain.toml
# pins. Crates and build output stay in target/ (target/docker-cargo for the crates).
#
# Usage: scripts/docker-check.sh [--quick] [--release] [--full]
#   --full  also what CI runs in its own jobs: libthreema's tests and the C ABI under
#           AddressSanitizer (in the container), and every SDK test (scripts/run-sdk-tests.sh, on
#           the host: it starts the Sailfish SDK image itself, which scripts/sdk-build.sh builds).
# The RPMs come from scripts/sdk-build.sh, which needs nothing but Docker either.
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
cd "$ROOT"
RUST=$(sed -n 's/^channel = "\(.*\)"/\1/p' rust-toolchain.toml)
IMAGE=harbour-threesea-check:$RUST

full=false
args=
for arg in "$@"; do
    case $arg in
        --full) full=true ;;
        --quick|--release) args="$args $arg" ;;
        *) echo "usage: $0 [--quick] [--release] [--full]" >&2; exit 2 ;;
    esac
done

docker image inspect "$IMAGE" >/dev/null 2>&1 ||
    docker build --build-arg RUST="$RUST" -t "$IMAGE" scripts/check-image

mkdir -p target/docker-cargo target/docker-home
run() {
    docker run --rm -u "$(id -u):$(id -g)" \
        -e HOME="$ROOT/target/docker-home" -e CARGO_HOME="$ROOT/target/docker-cargo" \
        -e PATH="$ROOT/target/docker-cargo/bin:/usr/local/cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin" \
        -e CARGO_INCREMENTAL=0 -e CI="${CI:-}" \
        -v "$ROOT:$ROOT" -w "$ROOT" "$IMAGE" sh -euc "$1" sh
}

failed=0
# protoc for libthreema's build, fetched once into tools/ (scripts/fetch-protoc.sh).
# shellcheck disable=SC2086 # args: zero or more single-word flags
run "export PROTOC=\$(scripts/fetch-protoc.sh); scripts/check.sh$args" || failed=1

if $full; then
    echo "== libthreema"
    run 'export PROTOC=$(scripts/fetch-protoc.sh); scripts/libthreema-tests.sh' ||
        { echo "FAILED: libthreema tests" >&2; failed=1; }
    echo "== C ABI under AddressSanitizer"
    run 'export PROTOC=$(scripts/fetch-protoc.sh); scripts/test-ffi-asan.sh' ||
        { echo "FAILED: C ABI under AddressSanitizer" >&2; failed=1; }
    echo "== SDK tests"
    scripts/run-sdk-tests.sh || { echo "FAILED: SDK tests" >&2; failed=1; }
fi

[ $failed -eq 0 ] && echo "ALL OK" || exit 1
