# harbour-spotime — implementation plan

An unofficial, native Sailfish OS Spotify client in a new sibling folder `harbour-spotime/`, built
from the same template as `harbour-threesea`. Premium-focused: local playback via librespot and
an encrypted offline store. Free accounts get browse/search/library but no local audio (Spotify's
ads are DRM-locked to official clients; no third-party client can play them).

Everything below is a plan. No source is written yet.

---

## 0. What the analysis of harbour-threesea tells us (reuse as a template)

The existing app is a mature, well-documented reference for every layer we need. We copy its
*patterns*, not its protocol code.

| Layer | In Threesea | What Spotime reuses |
|---|---|---|
| Rust core | `core/` crate, single-thread tokio runtime (`core/src/runtime.rs`), `#![deny(unsafe_code)]` + `allow` in `ffi.rs` | Same runtime shape; Spotify client + player + offline store live here |
| FFI | C ABI, JSON message/event protocol (`core/include/threesea_core.h`, `docs/ffi.md`, `core/src/ffi.rs`) | Same: one start/stop/send + JSON events; binary buffers only for cached audio/pictures |
| Bridge | thin Qt 5.6 C++ (`bridge/threesebackend.*`), `JsonListModel` keyed row updates, `ListFilter`, `SecretStore` (Sailfish Secrets) | Same backend pattern; `JsonListModel` reused verbatim for playlists/tracks/library/search results |
| UI | QML + Sailfish Silica, cover page, pulley menus, remorse, `qsTrId` translations | Same conventions (`docs/ui-guidelines.md` applies unchanged) |
| Build | Docker `scripts/sdk/Dockerfile` (SFOS 5.1.0.11 SDK + pinned Rust), `scripts/sdk-build.sh`, `scripts/build-core.sh`, RPM spec with `%bcond_with full` | Same Docker flow, renamed; Rust toolchain pinned like Threesea (ADR 0002 pattern) |
| Flavours | Lite (Harbour/Jolla Store rules) + Full (Chum/GitHub, systemd user service, extra libs) | Same split; Full adds Sailfish Secrets, Amber.Mpris/Nemo, background playback |
| Checks | `scripts/check.sh`, `check-qml.py`, `check-package.sh`, CI on every push, release branch | Same scripts adapted to Spotime |

Decisions inherited and re-justified for Spotime are recorded as ADRs (see §8).

---

## 1. Goal, scope and hard truths

**Goal.** A Sailfish-native Spotify client that logs into Spotify, browses/searches the catalog,
manages the user's library and playlists, plays Premium audio locally (librespot), and keeps a
chosen subset of tracks in an encrypted on-device store for offline playback.

**Premium-focused scope (user decision).**
- Premium: full app — local playback, encrypted offline downloads, background playback.
- Free: login + browse/search/library + remote-control of Spotify Connect devices (Web API Player
  endpoints). No local audio. The UI says why ("Premium required for playback").

**Hard truths we design around (verified 2026-12-19, record in `docs/research/spotify-2026.md`).**
1. No third-party client can stream Free accounts (ad-supported audio is DRM-locked). The Web API
   Player endpoints only act on a Premium account and only on *Spotify Connect devices*, never on
   the calling device.
2. librespot (the only open way to play Spotify audio) fails for many accounts with
   `audio key error 0 1`: Spotify phased out the older DRM scheme; accounts created after a cutoff
   (and increasingly more) cannot obtain keys. No workaround known. This affects *all* librespot
   versions. Spotime must surface this as a first-class error ("Spotify refused the audio key"),
   not crash, and document it.
3. librespot likely violates Spotify's terms. The app must be clearly unofficial, never brand as
   Spotify, and carry a disclaimer. Distribution stays GitHub-first (not Jolla Store) for the
   Full build; Lite exists for the store's rules but is not guaranteed to pass review.
4. Spotify Developer access (Dec 2026): Personal tier = app owner needs Premium, up to 5 users,
   account-wide quota. Extended/Business tier needs a registered business + KYB. So **each user
   must register their own Client ID** in the Spotify Developer Dashboard (like Futify's `.envrc`).
   The app takes a Client ID at setup; no shared secret ships.

---

## 2. Stack decision (record as ADR 0001)

| Layer | Technology | Why |
|---|---|---|
| Spotify audio + metadata session | **Rust `librespot`** (pinned version; MIT) + **`librespot-oauth`** (PKCE + device-auth) | The only open implementation of Spotify audio; pure Rust with `with-lewton` Vorbis (no C) so it cross-builds for SFOS. We use its `Session`, `Player`, `Spirc` (Connect) and `Mercury` metadata APIs directly, not its binary. |
| Web API (metadata/library/search/player control) | **Rust `reqwest` + `rustls`**, same families as Threesea | Browse/search/library/playlist edits/remote control; TLS via rustls, WebPKI roots. |
| Auth | **OAuth PKCE** (loopback redirect) via librespot-oauth; **device authorization** (`spotify.com/pair`) as a fallback for headless/no-browser | PKCE works with a local `http://127.0.0.1:<port>` redirect; device-auth needs a Spotify-whitelisted client ID (desktop ID) and is the robust path on a phone. |
| Audio output | librespot PCM sink → **PulseAudio sink** (SFOS uses PulseAudio); exposed to Qt/MPRIS | librespot decodes to 44.1 kHz stereo s16; we own the sink so we can also write to the offline store. |
| Offline store | **Our own encrypted store** (SQLCipher DB + AES-GCM-encrypted Ogg files), key in **Sailfish Secrets** (Full) | librespot's `--cache` holds *encrypted chunks*, not playable files, so it can't serve offline. We decode to Ogg/Opus or keep the decrypted Vorbis and encrypt it ourselves. |
| Bridge | **C++14 / Qt 5.6** thin wrappers, JSON FFI | As Threesea (ADR 0001). |
| UI | **QML + Sailfish Silica**, `qsTrId` translations | Native look; Harbour-compliant imports in Lite. |
| Packaging | RPM via Sailfish SDK in Docker, Lite + Full | As Threesea (ADR 0004/0014 pattern). |

Rejected: Go/qml-go (Futify's stack) — brings a second toolchain and its own Qt binding; the Rust
core already exists as a pattern and librespot is Rust. PyOtherSide — no.

---

## 3. Repository layout (`harbour-spotime/`)

```
harbour-spotime/
  AGENTS.md                 standing brief (see §9)
  README.md                 user-facing: what works, Premium/free, how to build/install, disclaimer
  LICENSE                   GPL-3.0-only (librespot is MIT; we stay GPL-3.0 to match Futify-style clients) — decide in ADR 0002
  THIRD-PARTY-NOTICES.txt   generated (scripts/make-notices.py)
  docs/
    decisions/              ADRs 0001.. (one per non-obvious choice)
    architecture.md         data flow core↔bridge↔QML, the FFI protocol, the offline store
    spotify-api.md          which Web API endpoints, scopes, quota/rate limits, what free can do
    librespot-notes.md      auth flows, sink, audio-key error, what we pin
    offline-store.md        encryption scheme, layout, eviction, key handling
    ui-guidelines.md        copy of Threesea's, Spotime-specific notes
    build.md                exact Docker/SDK steps, pinned versions
    emulator.md             driving the SFOS emulator (copy, adapted)
    release.md              GitHub release steps, Lite/Full naming
    STATUS.md               phase status
  core/                     Rust crate `spotime-core`
    Cargo.toml
    include/spotime_core.h  C ABI (hand-written, mirrors ffi.rs)
    src/
      lib.rs ffi.rs runtime.rs
      auth.rs               PKCE + device-auth, token refresh, token storage handoff
      webapi.rs             typed Web API client (browse/search/library/playlists/player)
      librespot.rs          Session/Spirc/Player wiring, sink
      player.rs             our queue/shuffle/repeat, PCM sink, position, events
      offline.rs            encrypted offline store + download pipeline
      store.rs              SQLCipher metadata DB (library cache, playlists, offline index)
      models.rs             JSON rows for the bridge
      error.rs              error kinds (audioKeyRefused, premiumRequired, quotaExceeded, …)
  bridge/                   C++: SpotimeBackend, JsonListModel, ListFilter, SecretStore,
                            AudioSink (PulseAudio→Qt), MprisPlayer, DownloadManager
  qml/
    harbour-spotime.qml
    pages/                  Login, Setup (Client ID), Home, Search, Library, Playlist, Album,
                            Artist, Player, Queue, Offline, Settings, About
    cover/                  CoverPage.qml (now-playing + controls)
    components/
  icons/                    launcher icons (generated)
  translations/             id-based .ts (en base + de/fr/fi like Threesea)
  rpm/                      harbour-spotime.spec, rpmlintrc
  systemd/                  Full only: harbour-spotime.service (background playback)
  scripts/
    sdk/Dockerfile          SFOS SDK + pinned Rust (copy of Threesea's, renamed)
    sdk-build.sh            Docker build → RPMS/{lite,full}
    build-core.sh           cross-build core per arch
    check.sh check-qml.py check-logging.py check-package.sh validate-rpm.sh
    make-icons.py make-notices.py fetch-protoc.sh (if needed) update-translations.sh
  .github/workflows/ci.yml  checks + builds (lite/full × aarch64/armv7hl/i486)
  harbour-spotime.pro
  rust-toolchain.toml       pinned (match librespot's MSRV; SFOS ships 1.75, so bring our own)
  Cargo.toml                workspace: core
  .gitignore
```

`futify-master/` stays as a read-only reference; we credit Futify in the README.

---

## 4. Architecture and data flow (write into `docs/architecture.md`)

```
QML (Silica)  ──calls──▶  SpotimeBackend (QObject)  ──JSON──▶  spotime-core (Rust, own thread)
   ▲                         │                                   │
   │  models (JsonListModel) │  callbacks/events                 ├─ webapi (reqwest/rustls) ──▶ api.spotify.com
   │                         │                                   ├─ librespot Session/Spirc ──▶ Spotify AP
   │                         ├─ SecretStore (Secrets)            ├─ player PCM sink ──▶ PulseAudio
   │                         ├─ AudioSink / MprisPlayer           └─ offline store (SQLCipher + AES-GCM)
   │                         └─ DownloadManager
```

- **FFI**: exactly Threesea's shape — `spotime_core_start(config_json, secrets, cb, ud)`,
  `spotime_core_send(request_json[, binary])`, `spotime_core_stop`, `spotime_core_quit`. Every
  request/event is a JSON object with `id`/`cmd` or `event`. Binary only for cached album art and
  offline audio reads. Documented in `docs/ffi.md`.
- **Commands (initial set):** `login` (start PKCE/device flow), `logout`, `status`, `search`,
  `browse`, `library`, `playlist`, `album`, `artist`, `playTrack`, `pause`, `resume`, `next`,
  `prev`, `seek`, `setVolume`, `setShuffle`, `setRepeat`, `queue`, `saveOffline`, `removeOffline`,
  `offlineList`, `settings`, `devices`, `transferPlayback`.
- **Events:** `authState`, `authUrl`, `deviceCode`, `libraryChanged`, `playbackState`, `trackChanged`,
  `position`, `offlineProgress`, `offlineDone`, `error`.
- **Threading**: librespot `Session` is `Send`/`Sync`; its `Player` runs its own thread. The core
  runtime drives Web API calls and librespot async work. No blocking on the GUI thread.
- **Secrets**: tokens (access/refresh) and the offline-store key are handed to Sailfish Secrets by
  the bridge (`SecretStore`, copied from Threesea). The core never writes tokens to plain files.

---

## 5. Authentication design (ADR 0003)

- **Setup**: user enters a **Client ID** created in the Spotify Developer Dashboard (redirect URI
  `http://127.0.0.1:<port>/callback`, scopes in §6). No Client Secret (PKCE). Stored in QSettings
  (not secret). README and Settings explain how to create it (Futify's `.envrc` model, but in-app).
- **Primary flow — PKCE**: core starts a tiny loopback HTTP listener on `127.0.0.1:<port>`, opens
  `accounts.spotify.com/authorize` via `Qt.openUrlExternally` (browser) or an in-app WebView in
  Full. The redirect's `code` is exchanged at `accounts.spotify.com/api/token`. `state` + PKCE
  verifier validated. Refresh tokens handled by librespot-oauth/token source; refresh token expiry
  (introduced June 2026) handled by re-login when refresh fails.
- **Fallback — device authorization** (`https://spotify.com/pair?code=…`): used when no browser is
  usable or the user prefers it. Requires a Spotify-whitelisted client ID (librespot uses the
  desktop client ID); we document that this path uses the desktop identity.
- **librespot session**: we pass the OAuth access token (`Credentials::with_access_token`) to
  `Session::connect`. If Spotify rejects it (audio-key path), we report `audioKeyRefused`.
- **Free detection**: `GET /me` (Personal tier returns `product` only if present; if omitted, infer
  from a failed Player call). Show a clear banner: browse works, playback needs Premium.

---

## 6. Web API usage (write into `docs/spotify-api.md`)

Scopes (minimal): `user-read-private user-read-email playlist-read-private playlist-read-collaborative
playlist-modify-private playlist-modify-public user-library-read user-library-modify
user-read-playback-state user-modify-playback-state streaming user-read-recently-played user-top-read`.

Endpoints used (all still available in Personal tier per the Dec 2026 changelog):
- Catalog: `GET /search` (limit ≤ 10), `/tracks/{id}`, `/albums/{id}`, `/albums/{id}/tracks`,
  `/artists/{id}`, `/artists/{id}/albums`.
- Library: `GET/PUT/DELETE /me/library`, `GET /me/library/contains` (replaces old save/follow),
  `GET /me/tracks`, `/me/albums`, `/me/playlists`.
- Playlists: `POST /me/playlists`, `PUT /playlists/{id}`, `GET/POST/DELETE/PUT /playlists/{id}/items`.
- Player control: `/me/player`, `/me/player/devices`, `/me/player/play|pause|next|previous|seek|
  repeat|shuffle|volume`, `/me/player/queue`, `/me/player/currently-playing`.
- Personalisation: `/me/top/{type}`, `/me/player/recently-played`.

Rules: cache aggressively in the SQLCipher store (quota is account-wide and unpublished);
respect `Retry-After`; distinguish `429 QUOTA_EXCEEDED` (stop, tell the user) from rate-limit `429`
(back off, ≤5 retries). Never call removed endpoints (bulk several-*, new-releases, top-tracks,
markets, other users' profiles/playlists).

---

## 7. Playback and offline store (ADRs 0004, 0005)

**Playback (Premium).**
- `librespot` with `with-lewton` (pure-Rust Vorbis), `rustls-tls` (no OpenSSL), no discovery
  (or libmdns only in Full). `SessionConfig` bitrate 96/160/320 from Settings.
- Our `Player` wraps librespot's `Player`/`Spirc`: our queue model (play next, shuffle, repeat),
  position from `PlayerEvent`, end-of-track → next.
- Sink: a custom PCM sink writing to PulseAudio via the bridge (Qt audio or libpulse; Harbour
  allows `libpulse.so.0`). In Full, an `AudioSink` C++ class so Qt/MPRIS and the system volume keys
  work; Lite uses QtMultimedia's audio where possible.
- Background playback (Full): the app keeps running after the window closes (same mechanism as
  Threesea, `quitOnLastWindowClosed=false` + `X-Maemo-Service` D-Bus activation), plus a systemd
  user service in the Full RPM. MPRIS (`Amber.Mpris`) exposes title/artist/album/art/position and
  handles headset buttons.
- **audio-key error**: catch it, mark the track, notify, continue the queue (skip), and show a
  one-time explanation with a link to the librespot issue.

**Offline store (Premium, Full primarily).**
- Download = decode the track through librespot (PCM) → encode to **Ogg/Opus** (we already depend
  on `opus-pure` patterns; or store the decrypted Ogg-Vorbis bytes with `passthrough` and wrap
  them). Simplest robust path: decode PCM and encode Opus 160 kbps mono/stereo with a Rust encoder,
  then encrypt.
- Encryption: per-track AES-256-GCM with a random nonce; a per-store key derived from a key kept
  in **Sailfish Secrets** (Full). Lite without Secrets: offline disabled (clear message) — or a
  passphrase-derived key (ADR 0006 decides; default: disabled in Lite).
- Index in SQLCipher (`offline` table: track id, size, status, album art ref). Album art cached
  encrypted too. Eviction by size limit (Settings → Offline storage). Progress events per track.
- Reads: the player reads decrypted bytes in memory only, streams to the sink; never a plain file
  on disk. Wipe buffers on stop.
- Download only from librespot's decrypted stream (so it also proves the account can decrypt).

**Free accounts.** No local audio. Player control only for Connect devices; a `devices` page lets
the user pick a device and `transferPlayback`. Clear "Premium required" messaging on play buttons.

---

## 8. Decisions to record as ADRs (`docs/decisions/`)

- 0001 — librespot (Rust) + thin C++/Qt bridge + Silica (why, not Go/qml-go).
- 0002 — License: GPL-3.0-only (librespot MIT, Futify GPL-3.0 as inspiration; Threesea is AGPL but
  its code is not reused verbatim — only patterns). *(Confirm in implementation.)*
- 0003 — Authentication: PKCE loopback + device-auth fallback; per-user Client ID.
- 0004 — Playback: librespot + our PCM sink + MPRIS; audio-key error handling.
- 0005 — Offline: decode→Opus→AES-GCM→SQLCipher index; key in Secrets (Full).
- 0006 — Lite vs Full feature split (Secrets, Amber.Mpris/Nemo, background, offline).
- 0007 — Rust toolchain pinned inside the SDK (SFOS ships 1.75; librespot MSRV higher).
- 0008 — Distribution: GitHub-first, Lite for store rules, disclaimer/unofficial.
- 0009 — Web API caching and quota strategy.
- 0010 — Emulator demo data (only i486 builds, via D-Bus like Threesea).

---

## 9. AGENTS.md (write to `harbour-spotime/AGENTS.md`)

Contents (concise standing brief, modelled on CLAUDE.md):
- **Goal**: unofficial Premium-focused Spotify client for SFOS; free = browse/remote; clearly
  unofficial; no Spotify branding.
- **Stack** (§2 table) and "do not re-litigate without an ADR".
- **Layout** (§3).
- **Security rules**: tokens and offline key only in Sailfish Secrets (Full); never log tokens,
  e-mails, or track contents; encrypted offline store; no third-party endpoints except Spotify's
  own hosts; TLS via rustls; pinned versions; `cargo audit` in CI.
- **Platform constraints**: Qt 5.6.3, QtQuick ≤ 2.6 in Lite; SFOS ≥ 5.1; Sailjail permissions in
  the `.desktop` (`Internet`, `Music`, `Documents`, `MediaIndexing`; Full adds what Secrets needs);
  Harbour forbids `Amber.*`/`Nemo.*` imports — Lite uses plain Qt/`Sailfish.Silica`/`Sailfish.Share`.
- **UI rules**: reuse `docs/ui-guidelines.md`; `qsTrId("spotime-…")`, translations in `translations/`.
- **Build**: Docker only (`scripts/sdk-build.sh [aarch64|armv7hl|i486]`, `FLAVOUR=lite|full`).
- **Checks**: `scripts/check.sh`, `check-qml.py`, `check-package.sh`; CI on every push.
- **Phases** (§10 below) and "update AGENTS.md and docs when layout/stack/phases change".
- **Public repo hygiene**: no real Client IDs, tokens, e-mails, test credentials.

---

## 10. Phased implementation (ordered tasks)

Each phase ends with: builds in the SDK, checks pass, docs + STATUS.md updated. Don't start the
next while the current has broken core functionality.

### Phase 0 — Skeleton, toolchain, Docker (highest risk; do first)
1. Create `harbour-spotime/` with the layout in §3; copy and rename Threesea's `scripts/sdk/Dockerfile`,
   `sdk-build.sh`, `build-core.sh`, `check.sh`, `check-qml.py`, `check-logging.py`, `check-package.sh`,
   `validate-rpm.sh`, `make-notices.py`, `make-icons.py`; adjust names (`harbour-spotime`, `spotime`).
2. Pin Rust toolchain in `rust-toolchain.toml` (choose ≥ librespot's MSRV; verify librespot version).
3. `core` crate with a trivial FFI function; minimal Silica app showing its result; produce an
   installable RPM and run it in the emulator (reuse `docs/emulator.md` steps).
4. `harbour-spotime.pro`, `rpm/harbour-spotime.spec` (Lite/Full bconds), `.desktop` with Sailjail
   block, `.github/workflows/ci.yml` (checks + builds). Write `docs/build.md`, `docs/emulator.md`.
5. **Probe (critical)**: build `librespot` (with-lewton, rustls, no discovery) as a dependency for
   all three SFOS targets inside the SDK; prove it compiles and links. If it doesn't, record why
   and pick the next option (pin an older librespot; drop default features; use tremor). This is
   the phase-0 risk gate.

### Phase 1 — Authentication
6. `auth.rs`: PKCE loopback listener + token exchange + refresh; device-auth fallback; store tokens
   via the bridge's `SecretStore` (Full). `Setup` and `Login` pages (Client ID entry, instructions).
7. `GET /me`; detect Premium/free; `authState` events; logout. `docs/spotify-api.md`, ADR 0003.

### Phase 2 — Catalog, library, playlists (Web API)
8. `webapi.rs` typed client; SQLCipher metadata store with caching; `search`, `browse`, `library`,
   `playlist`, `album`, `artist` commands returning `JsonListModel` rows.
9. Pages: Home (playlists/albums/top/recently played), Search, Library, Playlist, Album, Artist;
   `PullDownMenu` actions (save/unsave via `/me/library`, add to playlist via `/playlists/{id}/items`).
10. Quota/rate-limit handling; ADR 0009; `docs/spotify-api.md` complete.

### Phase 3 — Playback (Premium)
11. `librespot.rs` + `player.rs`: session from access token, our queue/shuffle/repeat, PCM sink to
    PulseAudio, position/end events. Bridge `AudioSink` (Full) / Qt audio (Lite).
12. Player page + cover page + `MediaSession.qml`-style MPRIS (Full, Amber.Mpris) + headset keys;
    background keep-running (Full) + systemd unit.
13. `audioKeyRefused` and other error kinds; skip + explain. ADR 0004.

### Phase 4 — Offline store (Premium)
14. `offline.rs`: decode→Opus→AES-GCM→SQLCipher index; key in Secrets (Full); `saveOffline`,
    `removeOffline`, `offlineList`, progress events; size limit/eviction.
15. Offline page; "download" buttons on tracks/albums/playlists; play from offline when the network
    is down. ADR 0005, `docs/offline-store.md`. Lite: offline disabled with a clear message (ADR 0006).

### Phase 5 — Free-account remote control and polish
16. `devices` + `transferPlayback` + Player API controls for Connect devices; free banner.
17. UI polish pass against Jolla apps (copy Threesea's Phase 4.5 habits); settings (quality,
    normalisation, theme, language, offline size); About with licences + disclaimer + credits
    (librespot, Futify, Jolla).

### Phase 6 — Hardening and release
18. Audits (security + logging), regression tests, CI green on all arches × flavours, Lite passes
    `mb2 check`, `check-package.sh`; German/French/Finnish translations; README/CHANGELOG/SECURITY;
    GitHub release workflow; disclaimer ("made with AI", unofficial, Premium/free caveats,
    audio-key limitation). ADR 0008.

---

## 11. Validation

- **Unit (Rust)**: auth token refresh, PKCE verifier/challenge, webapi JSON parsing, offline
  encrypt/decrypt round-trip, store migrations, quota handling. `cargo test`, `cargo clippy -D warnings`.
- **FFI**: AddressSanitizer run on `ffi.rs` (Threesea's `test-ffi-asan.sh` pattern).
- **SDK tests**: a C++/QML page-load test (Threesea's `test-pages.sh` pattern) that opens every page
  with a fake backend; model tests.
- **Emulator**: build i486, deploy, drive with a script (Threesea's `emulator.py` pattern); screenshots.
- **Package**: `scripts/check-package.sh` (no demo data in phone builds; licences installed);
  `scripts/validate-rpm.sh` on Lite.
- **Manual (phone)**: real Premium login (PKCE and device-auth), playback, background, MPRIS/headset,
  offline download + airplane-mode playback, audio-key error path on a refused account, free-account
  remote control.

---

## 12. Risks and mitigations

| Risk | Mitigation |
|---|---|
| librespot fails to build for SFOS (MSRV, C deps) | Phase 0 probe gate; `with-lewton` + `rustls` to avoid C; pin a compatible version; fallback to tremor or a vendored older version |
| librespot audio-key error affects the tester's account | Surface as a first-class error, document, test with a known-working account if available; never hide it |
| Spotify changes API again (2026 was fast-moving) | Isolate all endpoints in `webapi.rs`; cache; ADR 0009; a changelog watch note in `docs/spotify-api.md` |
| Offline store decode cost/CPU on device | Encode Opus at modest bitrate; do it on a worker; progress; eviction |
| Secrets unavailable (Lite/emulator) | Full-only offline; Lite disables it; clear message; ADR 0006 |
| Terms/legal (unofficial client) | Disclaimer, no Spotify branding, GitHub-first distribution, document in README/SECURITY |
| Per-user Client ID is cumbersome | In-app setup wizard with a link and copy-paste; device-auth as an easier alternative |

---

## 13. Open questions (resolve during implementation, each with an ADR)

1. Exact pinned librespot version and feature set that builds for aarch64/armv7hl/i486 in the SDK
   (Phase 0 gate).
2. Audio sink: libpulse directly vs QtMultimedia vs GStreamer — decide after the probe (affects
   Lite's Harbour compliance).
3. Lite offline: disabled vs passphrase-derived key (ADR 0006).
4. Device-auth client ID: use librespot's desktop ID (documented) vs require the user's own
   whitelisted ID — decide with the first real-device test.
5. License (GPL-3.0 vs AGPL-3.0) — ADR 0002.

---

## 14. Sources

- Threesea repo (this repo): CLAUDE.md, docs/build.md, docs/ui-guidelines.md, docs/decisions/*,
  scripts/*, core/src/runtime.rs, bridge/*.
- Futify (reference client): `futify-master/` — Go/qml-go + librespot-golang + zmb3/spotify;
  auth via loopback `/callback`; audio served as HTTP `/song`; Web API for catalog/library.
- Spotify: Feb 2026 developer update, Dec 2026 update/access tiers, Feb/Dec 2026 changelogs,
  PKCE flow, quotas, Soloist.
- librespot: repo README (audio-key warning), issue #1649, Options/Audio Backends wiki, device-auth PR.
- Sailfish: Amber.Mpris docs, Harbour allowed APIs (Amber/Nemo disallowed), Sailfish.Media.
