#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-only
# Build the Rust core as a static library for one Sailfish architecture.
# Runs *inside* the Sailfish platform SDK (container), where Jolla's cross gcc and target sysroots
# live, using the rustup toolchain pinned in rust-toolchain.toml (SFOS ships Rust 1.75; librespot
# needs more - see docs/decisions/0007-rust-toolchain.md). Normally called via scripts/sdk-build.sh.
#
# Usage: scripts/build-core.sh <aarch64|armv7hl|i486>
#
# On the host without Docker, cross-compiling for SFOS works too, given Jolla's toolchain and the
# target sysroot outside the SDK image:
#   export SFOS_CROSS=/opt/cross            # Jolla's cross gcc/binutils (aarch64-meego-linux-gnu-gcc …)
#   export SFOS_SYSROOT=/path/to/sysroot    # /srv/mer/targets/SailfishOS-5.1.0.11-<arch> from the SDK
#   scripts/build-core.sh aarch64
# The Rust toolchain must be installed (rust-toolchain.toml; rustup does that) with the target's
# std, and `cargo` must find the crates (the SDK image's cargo-home is used otherwise).
set -eu
ARCH=${1:?usage: $0 <aarch64|armv7hl|i486>}
SFOS=${SFOS_VERSION:-5.1.0.11}
ROOT=$(cd "$(dirname "$0")/.." && pwd)
SYSROOT=${SFOS_SYSROOT:-/srv/mer/targets/SailfishOS-$SFOS-$ARCH}
CROSS=${SFOS_CROSS:-/opt/cross}

case "$ARCH" in
  aarch64) TRIPLE=aarch64-unknown-linux-gnu;     GCC=aarch64-meego-linux-gnu-gcc ;;
  armv7hl) TRIPLE=armv7-unknown-linux-gnueabihf; GCC=armv7hl-meego-linux-gnueabi-gcc ;;
  i486)    TRIPLE=i686-unknown-linux-gnu;        GCC=i486-meego-linux-gnu-gcc ;;
  *) echo "unknown arch $ARCH" >&2; exit 1 ;;
esac

# Linker / C compiler for the target, pointed at the SFOS sysroot and Jolla's binutils. Recent
# rustc asks gcc for its bundled rust-lld (-fuse-ld=lld, -B.../gcc-ld); drop that so the SFOS
# binutils do the linking.
WRAP="$ROOT/target/cross-$ARCH-cc"
# gcc/collect2 look for plain "as"/"ld" in -B dirs, so give them the target binutils.
LDDIR="$ROOT/target/cross-$ARCH-bin"
mkdir -p "$LDDIR"
for tool in as ld; do ln -sf "$CROSS/bin/${GCC%gcc}$tool" "$LDDIR/$tool"; done
cat > "$WRAP" <<WRAPPER
#!/bin/sh
for a in "\$@"; do
  shift
  case "\$a" in -fuse-ld=lld|-B*/gcc-ld) ;; *) set -- "\$@" "\$a" ;; esac
done
exec $CROSS/bin/$GCC -B$LDDIR/ --sysroot=$SYSROOT "\$@"
WRAPPER
chmod +x "$WRAP"

TRIPLE_ENV=$(echo "$TRIPLE" | tr 'a-z-' 'A-Z_')
export "CARGO_TARGET_${TRIPLE_ENV}_LINKER=$WRAP"
TRIPLE_US=$(echo "$TRIPLE" | tr '-' '_')
export "CC_$TRIPLE_US=$WRAP"
export "AR_$TRIPLE_US=$CROSS/bin/${GCC%gcc}ar"
# The core's C code: rustls's crypto (ring) and the cc crate's hardening flags for every C file
# (the Rust around it doesn't need them). librespot's decoder is pure Rust (symphonia/lewton).
# ring's assembly is C files to cc, so these go to it like to ours.
export "CFLAGS_$TRIPLE_US=-fstack-protector-strong -D_FORTIFY_SOURCE=2"
# The SDK image ships exactly this toolchain (scripts/sdk/Dockerfile); do not let rustup fetch.
# On the host, an installed 1.95.0 does, with its own cargo home (nothing is overridden).
if [ -d /opt/rust/cargo ]; then
  export RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-1.95.0}"
  export CARGO_HOME="${CARGO_HOME_OVERRIDE:-$ROOT/target/cargo-home}"
fi

cd "$ROOT"
# A store's build (STORE=1, scripts/sdk-build.sh) leaves the GitHub update check out (ADR 0008).
FEATURES=""
if [ "${STORE:-0}" = 1 ]; then FEATURES="--features store"; fi
# shellcheck disable=SC2086 # FEATURES is empty or one flag pair
cargo build --locked --release --target "$TRIPLE" -p spotime-core $FEATURES
echo "$ROOT/target/$TRIPLE/release/libspotime_core.a"
