# Core ⇄ bridge protocol

The Rust core runs on its own thread (`core/src/runtime.rs`); the Qt bridge talks to it through a
small C API (`core/include/spotime_core.h`) and JSON messages.

## C API

| Function | Notes |
|---|---|
| `spotime_core_start(config_json, callback, user_data)` | Starts the core thread. Returns NULL on invalid arguments; a core that can't open its data emits `fatal`. |
| `spotime_core_send(core, request_json)` | Queues a request, never blocks. |
| `spotime_core_stop(core)` | Stops and joins the thread; no callbacks after it returns. |
| `spotime_core_quit(core)` | For the end of the process: what is running and queued gets 2 s, then the loop drains the queue for at most 500 ms more. True: as `spotime_core_stop`. False: the thread still runs and can still call back, so keep `user_data` and leave with `_exit`. |
| `spotime_core_version()` / `spotime_string_free()` | Version string. |
| `spotime_core_log(level, message)` | A line from the bridge (Qt warnings, QML errors) into the core's outputs. `level`: `debug`, `info`, anything else is a warning. Callable at any time. |

`callback(user_data, json)` runs **on the core thread**; the bridge copies the string and posts it
to the GUI thread (`SpotimeBackend::handleMessage`).

Start config: `{"dataDir", "appVersion", "language", "logLevel", "full"}`. `full` is the Full
flavour's flag (Secrets, offline store); Phase 0 uses it only for `settings`.

## Messages

Request: `{"id": 7, "cmd": "<name>", ...args}` →
reply `{"reply": 7, "ok": true, "result": {...}}` or
`{"reply": 7, "ok": false, "error": {"kind": "<kind>", "message": "..."}}`.

The arguments sit in the same object as `id` and `cmd`, so **no argument may be called `id` or
`cmd`**: the bridge would overwrite it and the core would refuse the request.

Events: `{"event": "started", "version"}`, `{"event": "fatal", "kind", "message"}` (the core
couldn't open its data; `kind` as in `core/src/error.rs`, `message` a short code, empty for
`internal`).

## Commands

| `cmd` | Args | Result |
|---|---|---|
| `status` | – | `{version, appVersion, state: idle, full}` |
| `settings` | `set`? `{bitrate?, offlineLimitMib?}` | `{bitrate, offlineLimitMib, offlineAvailable}`; bitrate 96, 160 or 320 |

Later phases add `login`, `logout`, `search`, `browse`, `library`, `playlist`, `album`, `artist`,
`playTrack`, `pause`, `resume`, `next`, `prev`, `seek`, `setVolume`, `setShuffle`, `setRepeat`,
`queue`, `saveOffline`, `removeOffline`, `offlineList`, `devices`, `transferPlayback` (plan §4),
and the events `authState`, `authUrl`, `deviceCode`, `libraryChanged`, `playbackState`,
`trackChanged`, `position`, `offlineProgress`, `offlineDone`, `error`.
