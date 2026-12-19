# 0004 — Playback: librespot + our PCM sink + MPRIS; the audio-key error

**Context.** librespot is the only open way to play Spotify audio. Its `Player` decodes to 44.1 kHz
stereo s16. Many accounts get `audio key error 0 1` (Spotify's newer DRM); no version works around
it.

**Decision.** librespot with its symphonia decoder and `rustls-tls-webpki-roots`, no discovery, bitrate from
Settings (96/160/320). Our own queue/shuffle/repeat in `player.rs`; position and end-of-track from
librespot's events. A custom PCM sink writes to PulseAudio through the bridge: Full has an
`AudioSink` (so MPRIS and the volume keys work), Lite uses QtMultimedia where possible. Background
playback is the Full flavour's (`quitOnLastWindowClosed=false`, D-Bus activation, systemd user
service). The audio-key error is caught as `audioKeyRefused`, the track marked, the queue skipping,
and the app explains once.

**Consequences.** Free accounts can't play locally (their audio is DRM-locked): the UI says so.
The sink choice for Lite is an open question (plan §13).
