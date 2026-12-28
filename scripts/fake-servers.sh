#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only
# The fake Threema servers on this laptop (fake-servers/, ADR 0043), built and run in the check
# image (scripts/check-image) as the host user. Their keys, IDs, device groups and blobs stay in
# target/fake-servers.
#
#   scripts/fake-servers.sh keys    make the keys a build for the fake needs (FAKE_SERVERS=1
#                                   scripts/sdk-build.sh <arch>), if there are none
#   scripts/fake-servers.sh serve   run them, until Ctrl+C: ports 8443 (HTTPS, WebSockets) and 5222
#                                   (chat server) on every interface of the laptop, for the
#                                   emulator (10.0.2.2) and the test phone over Wi-Fi
#   scripts/fake-servers.sh hosts <laptop address>
#                                   the lines for a device's /etc/hosts
#
# While they run, anyone in the network can reach them: start them for a test, stop them after.
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
cd "$ROOT"
RUST=$(sed -n 's/^channel = "\(.*\)"/\1/p' rust-toolchain.toml)
IMAGE=harbour-threesea-check:$RUST-$(sha256sum scripts/check-image/Dockerfile | cut -c1-12)
DIR=$ROOT/target/fake-servers
HOSTS="directory blob blobmirror safe mediator rendezvous chat"

case "${1:-}" in
  keys|serve) ;;
  hosts)
    ADDRESS=${2:?usage: $0 hosts <laptop address>}
    for host in $HOSTS; do echo "$ADDRESS $host.fake.threesea.test"; done
    exit 0 ;;
  *) echo "usage: $0 keys|serve|hosts <address>" >&2; exit 2 ;;
esac

docker image inspect "$IMAGE" >/dev/null 2>&1 ||
    docker build --build-arg RUST="$RUST" -t "$IMAGE" scripts/check-image
mkdir -p target/docker-cargo target/docker-home
PORTS=
[ "$1" = serve ] && PORTS="-p 8443:8443 -p 5222:5222"
# A terminal for Ctrl+C when there is one.
[ -t 0 ] && PORTS="$PORTS -t"
# shellcheck disable=SC2086 # PORTS is empty or flags
exec docker run --rm -i $PORTS -u "$(id -u):$(id -g)" \
    -e HOME="$ROOT/target/docker-home" -e CARGO_HOME="$ROOT/target/docker-cargo" \
    -e PATH="$ROOT/target/docker-cargo/bin:/usr/local/cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin" \
    -v "$ROOT:$ROOT" -w "$ROOT" "$IMAGE" sh -euc \
    'export PROTOC=$(scripts/fetch-protoc.sh); cargo build -q --locked -p threesea-fake-servers
     exec target/debug/threesea-fake-servers "$1" "$2"' sh "$1" "$DIR"
