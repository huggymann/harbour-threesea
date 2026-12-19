# librespot probe (Phase 0 risk gate)

Verified on the host on 2026-12-19. There is no Docker on this host, so everything below that
depends on the SDK image is still open (see [What remains](#what-remains)).

## Purpose

Phase 0's risk gate: librespot 0.8 must compile for the three SFOS targets
(aarch64, armv7hl, i486) with our feature set. If it does not, the pinned version or features change
before Phase 1 (ADR 0007).

## Decision

- librespot **0.8.0** (`Cargo.lock`), `default-features = false,
  features = ["rustls-tls-webpki-roots"]` (`core/Cargo.toml`).
- No audio backend features: the app owns the PCM sink (ADR 0004).
- librespot 0.8's MSRV is 1.88 and it uses edition 2024; SFOS ships Rust 1.75. The SDK image pins
  rustup 1.95.0 (`scripts/sdk/Dockerfile`, `rust-toolchain.toml`) and installs the three target
  std libraries.

## Evidence (host only)

The host builds were run without the SFOS sysroot and without the SDK's cross gcc wrapper, so they
prove the Rust side compiles; they do not link an SFOS binary.

- `cargo check --locked --release --target aarch64-unknown-linux-gnu` — finished ("Finished release
  profile").
- The same for `armv7-unknown-linux-gnueabihf` and `i686-unknown-linux-gnu` — both finished.
- The dev-profile check passes as well.
- The target std libraries for all three triples are rustup-installed.

Dependency facts in the tree:

- No native-tls, no openssl-sys, no hyper-tls.
- rustls 0.23.49 with ring 0.17.14 is the only TLS stack. ring needs the cross C compiler, which
  the SDK's cross gcc is; `scripts/build-core.sh` exports `CC`/`CFLAGS` per target.
- Decoder: symphonia (pure Rust, mp3/ogg/vorbis/flac), no C decoder.

## Patches and why

Pinned copies in `third_party/`, applied through the workspace `[patch.crates-io]` table in
`Cargo.toml`:

| Copy | Why |
|---|---|
| `third_party/vergen-gitcl` | librespot-core's build script fails with released vergen-gitcl 1.0.2/1.0.8 + vergen 9.1.0 (two vergen-lib crates, E0277). The copy pins vergen-lib to 9.1.0 (`vergen-gitcl-lib9.patch`); `core/Cargo.toml` pins vergen and vergen-lib to 9.1.0. |
| `third_party/hyper-proxy2` | 0.1.0 with hyper-rustls 0.27.11/tokio-rustls 0.26.4 instead of 0.26/0.25, whose rustls 0.22.4 carries RUSTSEC-2026-0346/-0349 and rustls-webpki 0.102.8 carries -0104/-0049/-0098/-0382/-0099. No source change; one deprecation warning remains (`ClientConfig::builder`). |
| `third_party/librespot-core` | quick-xml 0.41 instead of 0.38.4 (RUSTSEC-2026-0194/-0195); one API call changed (`session.rs`: `xml_content(quick_xml::XmlVersion::Implicit1_0)`). |

rsa stays 0.9.10: RUSTSEC-2023-0071 is accepted in `audit.toml` because librespot only verifies
Spotify's public server key; rsa 0.10 does not build against librespot's digest 0.10 family
(hmac/pbkdf2/sha1) and would need a handshake port.

## Audit result

`cargo audit --ignore RUSTSEC-2023-0071` reports only unmaintained warnings (chrono via vergen,
rustls-pemfile), no vulnerabilities.

## What remains

Still open for the SDK gate, and all of it needs a Docker host:

1. Build the SDK image and cross-link the core for aarch64/armv7hl/i486: `scripts/sdk-build.sh
   aarch64` (the SFOS sysroot link step in the image).
2. Build an installable RPM and check it: `scripts/check-package.sh RPMS/full/…`.
3. Run the i486 RPM in the emulator.
