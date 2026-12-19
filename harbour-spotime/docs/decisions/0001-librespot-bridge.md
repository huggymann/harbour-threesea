# 0001 — librespot (Rust) + thin C++/Qt bridge + Silica (not Go/qml-go)

**Context.** Futify, the first Sailfish Spotify client, is Go + qml-go + librespot-golang + zmb3/spotify.
That brings a second toolchain, its own Qt binding (qml-go), and a Go port of librespot that lags
upstream. Threesea already demonstrates a Rust core + C ABI + thin Qt bridge on this platform.

**Decision.** A Rust core (`spotime-core`) uses librespot (the upstream Rust implementation) for
the Spotify session and audio, and `reqwest` + `rustls` for the Web API. A thin C++14/Qt 5.6
bridge (`bridge/`) owns models, Secrets, D-Bus and (later) the sink and MPRIS. QML + Sailfish
Silica for the UI. The FFI is Threesea's message-based shape (`docs/ffi.md`).

**Consequences.** One Rust toolchain pinned in the SDK image (ADR 0007); the pure-Rust decoder
(lewton) and rustls keep C dependencies out, so the cross-build is feasible (the Phase 0 probe).
librespot's own release cadence has to be followed with `Cargo.lock` updates; its MSRV sets ours.
