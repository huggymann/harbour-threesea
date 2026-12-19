# Architecture

```
QML (Silica)  ──calls──▶  SpotimeBackend (QObject)  ──JSON──▶  spotime-core (Rust, own thread)
   ▲                         │                                   │
   │  models (JsonListModel) │  callbacks/events                 ├─ webapi (reqwest/rustls) ──▶ api.spotify.com
   │                         │                                   ├─ librespot Session/Spirc ──▶ Spotify AP
   │                         ├─ SecretStore (Secrets)            ├─ player PCM sink ──▶ PulseAudio
   │                         ├─ AudioSink / MprisPlayer           └─ offline store (SQLCipher + AES-GCM)
   │                         └─ DownloadManager
```

## Layers

- **Core (`core/`, crate `spotime-core`)** owns everything that touches credentials, network bytes
  and plaintext at rest: authentication, the Web API client, librespot's session and player, the
  offline store and the SQLCipher metadata store. It runs on its own thread with a current-thread
  tokio runtime (`core/src/runtime.rs`); the bridge never blocks on it.
- **FFI (`core/src/ffi.rs`, `core/include/spotime_core.h`)** is Threesea's shape: `start`, `send`,
  `stop`, `quit`, a log line from the bridge, and a string free. Everything else is JSON.
- **Bridge (`bridge/`, C++14/Qt 5.6)** owns models (`JsonListModel`), filtering (`ListFilter`),
  Sailfish Secrets (`SecretStore`, Full), D-Bus activation, and later the audio sink, MPRIS and the
  download manager. No business logic: requests go out as JSON, replies and events come back and
  are posted to the GUI thread.
- **UI (`qml/`)** is QML and Sailfish Silica; texts are `qsTrId` ids (`spotime-…`).

## FFI protocol

See `docs/ffi.md`. Requests carry `id` and `cmd`; replies carry `reply`, `ok` and either `result`
or `error`; events carry `event`. Binary buffers are used only for cached album art and offline
audio reads.

## Errors

`core/src/error.rs` names the kinds the UI acts on: `audioKeyRefused`, `premiumRequired`,
`quotaExceeded`, `rateLimited`, `network`, `server`, `authRequired`, `invalidClientId`,
`loginCancelled`, `offlineKey`, `offlineUnavailable`, `diskFull`, `invalidRequest`, `internal`.
Messages are short codes for support, never Spotify's own words.

## Phases' modules (as they land)

| Module | Phase | Contents |
|---|---|---|
| `auth.rs` | 1 | PKCE loopback listener, token exchange and refresh, device-auth fallback |
| `webapi.rs` | 2 | typed Web API client (browse/search/library/playlists/player) |
| `store.rs` | 2 | SQLCipher metadata cache (library, playlists, offline index) |
| `librespot.rs` | 3 | Session from the access token, Spirc, sink wiring |
| `player.rs` | 3 | our queue/shuffle/repeat, position and end-of-track events |
| `offline.rs` | 4 | decode → Opus → AES-GCM, SQLCipher index, eviction |
