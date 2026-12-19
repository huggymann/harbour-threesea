# Spotime

An unofficial, native Spotify client for Sailfish OS.

**Not affiliated with or supported by Spotify.** Spotime is made with AI assistance and exists
because Sailfish deserves a Spotify client. It never brands itself as Spotify, it carries no
Spotify logo, and it plays audio through [librespot](https://github.com/librespot-org/librespot),
an open implementation of Spotify's protocol that likely does not fit Spotify's terms of service.
Use it at your own risk; distribution is GitHub-first, not the Jolla Store, for the full app.

## What works

| | Premium account | Free account |
|---|---|---|
| Log in (your own Developer Dashboard Client ID) | yes | yes |
| Browse, search, library, playlists | yes | yes |
| Play audio on the phone | yes, locally through librespot | **no**: Spotify locks Free audio to its own clients |
| Encrypted offline downloads | yes (Full flavour) | no |
| Background playback, MPRIS, headset keys | yes (Full flavour) | — |
| Control Spotify Connect devices | yes | yes |

## Things to know before you start

- **You need your own Client ID.** Spotify's Developer Dashboard gives each user their own app
  credentials; Spotime asks for the Client ID on its setup page. Create an app at
  <https://developer.spotify.com/dashboard> with the redirect URI `http://127.0.0.1:8888/callback`
  and the scopes listed in `docs/spotify-api.md`. A Spotify Premium account is needed to create
  and own an app on the Personal tier.
- **Some accounts can't play at all.** Spotify phased out the DRM scheme librespot implements;
  newer accounts get `audio key error 0 1` and no audio key. Every librespot-based client is
  affected. Spotime tells you plainly ("Spotify refused the audio key") and skips the track. See
  `docs/librespot-notes.md`.
- **Premium is needed for playback on the phone.** Free accounts browse and remote-control.

## Building

The app builds on a Linux host with Docker; no Sailfish SDK installer is needed.

```sh
git clone https://github.com/penttimus/harbour-spotime
cd harbour-spotime
scripts/sdk-build.sh                # Full flavour, aarch64 + armv7hl + i486
scripts/sdk-build.sh aarch64        # one architecture
FLAVOUR=lite scripts/sdk-build.sh   # Lite (Jolla Store rules)
ls RPMS/
```

The first build creates the Sailfish SDK image (about 16 GB) and takes a while. `docs/build.md`
has the exact steps and pinned versions. Host-side checks: `scripts/check.sh`.

## Install

Copy the RPM matching your device (`aarch64` for most phones, `armv7hl` for older ones) to the
phone and install it (`pkcon install-local` or File Browser). The Full flavour's RPMs are named
`…-full.rpm`.

## Credits

- [librespot](https://github.com/librespot-org/librespot) (MIT): the Spotify session and audio.
- [Futify](https://gitlab.com/frenchutouch/futify) (GPL-3.0): the first Sailfish Spotify client;
  its approach to the login loopback and the Web API inspired this one.
- Jolla's Sailfish Silica and the Sailfish community's Qt tooling.
- The template of this repository, [Threesea](https://github.com/penttimus/harbour-threesea):
  its build scripts, bridge patterns and UI conventions.

## Licence

GPL-3.0-only (`LICENSE`); third-party notices in `THIRD-PARTY-NOTICES.txt`.
