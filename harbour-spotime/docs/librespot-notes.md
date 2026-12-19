# librespot notes

librespot (MIT) is the only open implementation of Spotify's audio. Spotime uses its libraries, not
its binary: `Session`, `Player`/`Spirc`, and the Mercury metadata APIs, with `rustls-tls-webpki-roots`
(no OpenSSL) and the pure-Rust Vorbis decoder `symphonia` (no C), so it cross-builds for SFOS; the
only C it needs is rustls's ring, which the SDK's cross gcc builds. Version pinned: 0.8.0
(`Cargo.toml`), MSRV 1.88 (ADR 0007).

## Authentication

- OAuth PKCE through a loopback listener (`librespot-oauth` or our own `auth.rs`); the token is
  handed to `Session` with `Credentials::with_access_token`.
- Device authorization (`https://spotify.com/pair`) as the fallback for a phone without a usable
  browser. It needs a Spotify-whitelisted Client ID; librespot uses the desktop client's. Documented
  in ADR 0003.
- Refresh tokens (expiry introduced June 2026): a refresh that fails means logging in again
  (`authRequired`).

## The audio-key error

Many accounts — newer ones especially — get `audio key error 0 1`: Spotify phased out the DRM
scheme librespot implements, so no audio key is issued. No librespot version has a workaround
(upstream issue #1649). Spotime treats it as a first-class error: `audioKeyRefused`, the track is
marked, the queue skips it, and the app explains once with a link to the issue. It never hides the
failure or pretends to play.

## Sink and features

A custom PCM sink (44.1 kHz stereo s16) writes to PulseAudio through the bridge (Full: an
`AudioSink` so MPRIS and the volume keys work; Lite: QtMultimedia where possible). Bitrate 96, 160
or 320 from Settings. No discovery in either flavour for now (`with-libmdns`/`with-avahi` stay off;
ADR 0004).

## What it does not do

Its `--cache` holds encrypted chunks, not playable files, so offline playback needs our own store
(`docs/offline-store.md`).
