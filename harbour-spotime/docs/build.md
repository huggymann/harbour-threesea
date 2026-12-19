# Building

## Pinned versions

| What | Version | Where |
|---|---|---|
| Rust | 1.95.0 (librespot 0.8's MSRV is 1.88) | `rust-toolchain.toml`, `scripts/sdk/Dockerfile` |
| Sailfish OS build target | 5.1.0.11 (Qt 5.6.3) | `coderus/sailfishos-platform-sdk:5.1.0.11`, digest in `scripts/ci-prepare-sdk.sh` |
| rustup-init | 1.29.2, sha256 `01c158bb…e1acb` | `scripts/sdk/Dockerfile` |
| librespot (audio, session, Web API's sibling) | 0.8.0, features `rustls-tls-webpki-roots`, no discovery, no audio backend | `core/Cargo.toml` (Phase 0 probe: `docs/research/librespot-probe.md`) |
| Patched crates | vergen-gitcl 1.0.2 (vergen-lib 9.1.0), hyper-proxy2 0.1.0 (hyper-rustls 0.27/tokio-rustls 0.26), librespot-core 0.8.0 (quick-xml 0.41) | `third_party/`, `[patch.crates-io]` in `Cargo.toml` |

## Prerequisites

Linux host with Docker (non-rootless, user in the `docker` group), git, curl. For host-side
development also rustup with the pinned toolchain.

## Host development (Rust core only)

```sh
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

All checks in one go: `scripts/check.sh` (private data, logging, format, clippy, tests, a release
build, the UI's commands and imports against the core and the Jolla Store's list
(`scripts/check-qml.py`), the licence notices, how many texts await translation, `cargo audit` if
installed); `--quick` does only the first three; `--release` fails while a text is missing from
`translations/`.

## Host cross-build without Docker

`scripts/build-core.sh` also works outside the SDK image, given Jolla's cross toolchain and a target
sysroot extracted from the SDK (or a Sailfish SDK installation):

```sh
export SFOS_CROSS=/opt/cross                       # aarch64-meego-linux-gnu-gcc etc.
export SFOS_SYSROOT=/srv/mer/targets/SailfishOS-5.1.0.11-aarch64
scripts/build-core.sh aarch64                      # -> target/aarch64-unknown-linux-gnu/release/libspotime_core.a
```

Rust must be the pinned 1.95 (rust-toolchain.toml) with the three target std libraries installed.
The packaging step (`mb2`) still needs the SDK image; only the core's link can be done this way.

## Device RPMs

```sh
scripts/sdk-build.sh                # Full flavour (default): aarch64 armv7hl i486
scripts/sdk-build.sh aarch64        # just one
FLAVOUR=lite scripts/sdk-build.sh   # Lite flavour (Jolla Store rules) into RPMS/lite
ls RPMS/
```

What it does: builds the image `harbour-spotime-sdk:5.1.0.11` once
(`scripts/sdk/Dockerfile`: the SDK plus rustup 1.95.0 with the three targets), cross-compiles
`core` to `target/<triple>/release/libspotime_core.a` with Jolla's cross gcc and the target sysroot
(`scripts/build-core.sh`), then runs `mb2 build` on a copy of the tree inside the container and
extracts the RPMs. The spec only runs qmake and links the prebuilt archive (ADR 0007).

`FLAVOUR_SUFFIX=0` keeps the plain RPM name the Jolla Store requires. `STORE=1` leaves out the
GitHub update check (ADR 0008).

## Looking inside a package

```sh
scripts/check-package.sh RPMS/full/harbour-spotime-*-1.aarch64-full.rpm
scripts/validate-rpm.sh RPMS/lite/harbour-spotime-*-1.aarch64.rpm   # Jolla's validator
```
