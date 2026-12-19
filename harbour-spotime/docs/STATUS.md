# Status

## Phase 0 — Skeleton, toolchain, Docker (in progress)

- [x] Layout, scripts copied from Threesea and renamed (`harbour-spotime`, `spotime-core`)
- [x] Rust pinned (`rust-toolchain.toml`, 1.95.0), SDK image derived from the platform SDK
- [x] Core crate: runtime, JSON command loop, `status`/`settings`, C ABI + header
- [x] Bridge: backend, `JsonListModel`, `ListFilter`, D-Bus activation
- [x] Minimal Silica app: start-up page, cover, translations
- [x] `.pro`, RPM spec (Lite/Full bconds), `.desktop` with Sailjail, CI
- [x] Checks pass on the host (`scripts/check.sh`)
- [ ] Installable RPM built in the SDK and run in the emulator
- [~] Probe: librespot 0.8 (`rustls-tls-webpki-roots`, no discovery) compiles for
      aarch64/armv7hl/i486 — host-only `cargo check` passes for all three targets; the SDK
      cross-link, RPM and emulator run are still open — see `docs/research/librespot-probe.md`

Phase 0's risk gate is the librespot probe: if it doesn't build for the three targets, the pinned
version or feature set changes before Phase 1 (ADR 0007).
