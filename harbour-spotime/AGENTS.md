# Spotime — standing brief

An unofficial, native Sailfish OS Spotify client (`harbour-spotime`), built from the same template
as `harbour-threesea`. Premium-focused: local playback through librespot and an encrypted offline
store. Free accounts browse, search and manage their library and control Spotify Connect devices,
but play no local audio (Spotify's Free audio is DRM-locked to Spotify's own clients; no third-party
client can play it). The plan behind everything here is
`.kilo/plans/1797670556782-harbour-spotime-plan.md`; decisions live in
`docs/decisions/`.

## Hard truths (design around them, never hide them)

1. Free accounts cannot play locally. The Web API Player endpoints only act on a Premium account and
   only on Connect devices.
2. librespot fails for many accounts with `audio key error 0 1` (Spotify's newer DRM scheme). All
   librespot versions are affected; there is no workaround. The app reports `audioKeyRefused` as a
   first-class error, skips the track and explains once (`docs/librespot-notes.md`, ADR 0004).
3. librespot likely violates Spotify's terms. The app is clearly unofficial, carries a disclaimer,
   never brands as Spotify and ships GitHub-first; the Lite flavour exists for the Jolla Store's
   rules but is not guaranteed to pass review (ADR 0008).
4. Each user registers their own Developer Dashboard Client ID in the app (PKCE, no secret ships).
   Spotify's Personal tier needs the owner's Premium and has an account-wide quota (ADR 0009).

## Stack (do not re-litigate without an ADR)

| Layer | Technology |
|---|---|
| Core | Rust crate `spotime-core`: tokio (current-thread), librespot (audio + session), reqwest + rustls (Web API) |
| FFI | C ABI + JSON messages (`core/include/spotime_core.h`, `docs/ffi.md`) |
| Bridge | thin C++14 / Qt 5.6 (`bridge/`), `JsonListModel`, `ListFilter`, `SecretStore` |
| UI | QML + Sailfish Silica, `qsTrId` translations |
| Packaging | RPM through the Sailfish SDK in Docker, Lite + Full flavours |

## Layout

`core/` (Rust), `bridge/` (C++), `qml/` (`pages/`, `cover/`, `components/`), `translations/`,
`rpm/`, `systemd/` (Full), `scripts/` (Docker SDK, build, checks), `docs/`, `.github/workflows/`.

## Security rules

- Tokens (access/refresh) and the offline store's key live only in Sailfish Secrets (Full); the
  core never writes tokens to plain files. Lite keeps tokens in Secrets too where present; nothing
  secret goes to QSettings.
- Never log tokens, refresh tokens, e-mail addresses, Client IDs, track or playlist titles, or the
  offline key. Log fixed texts plus kinds, codes and counts (`scripts/check-logging.py`).
- The offline store is encrypted (per-track AES-256-GCM, SQLCipher index; ADR 0005); decrypted
  audio lives in memory only.
- No third-party endpoints except Spotify's own hosts (accounts.spotify.com, api.spotify.com and
  the hosts librespot needs). TLS through rustls; pinned versions (`Cargo.lock`); `cargo audit` in
  CI.
- The public repo carries no real Client IDs, tokens or e-mails (`scripts/check-package.sh`,
  `.local/private-patterns`).

## Platform constraints

- Qt 5.6.3; QML imports at most QtQuick 2.6 in Lite. SFOS ≥ 5.1.
- Sailjail permissions in the `.desktop` (`Internet`, `Music`, `Documents`, `MediaIndexing`; Full
  adds `Secrets`).
- Harbour forbids `Amber.*`/`Nemo.*` imports: Lite uses plain Qt, `Sailfish.Silica` and
  `Sailfish.Share`. Full may use `Amber.Mpris`.

## UI rules

Native look; reuse `docs/ui-guidelines.md` (from Threesea, unchanged). Every text is
`qsTrId("spotime-…")` with a `//%` comment; translations live in `translations/` and are updated
only before a release.

## Build and checks

- Docker only: `scripts/sdk-build.sh [aarch64|armv7hl|i486]` with `FLAVOUR=lite|full`
  (Full by default). The Rust core is cross-built by `scripts/build-core.sh` inside the SDK image
  (`scripts/sdk/Dockerfile`, Rust pinned in `rust-toolchain.toml`).
- `scripts/check.sh` (private data, logging, format, clippy, tests, build, UI/core, notices, texts,
  advisories), `scripts/check-qml.py`, `scripts/check-package.sh`, `scripts/validate-rpm.sh` (Lite).
  CI runs the checks and builds both flavours for all three architectures on every push.
- Host development: `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt`.

## Phases (plan §10)

0. Skeleton, toolchain, Docker, and the librespot build probe (the risk gate).
1. Authentication (PKCE loopback, device-auth fallback, Client ID setup, Premium/free detection).
2. Catalog, library, playlists (Web API, SQLCipher cache, quota handling).
3. Playback (librespot, our queue, PCM sink, MPRIS, background playback).
4. Offline store (decode → Opus → AES-GCM → SQLCipher index; key in Secrets).
5. Free-account remote control and polish.
6. Hardening and release.

Update this file and `docs/` when the layout, the stack or the phases change.
