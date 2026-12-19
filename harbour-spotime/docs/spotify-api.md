# Spotify's Web API, as Spotime uses it

Verified 2026-12-19 against Spotify's developer update and changelogs of Feb/Dec 2026; see
`docs/research/spotify-2026.md`. This document is the contract for `core/src/webapi.rs` (Phase 2).

## Access tiers (Dec 2026)

| Tier | Who | Users | Quota |
|---|---|---|---|
| Personal | app owner has Premium | up to 5 | account-wide, unpublished |
| Extended/Business | registered business, KYB | more | larger |

Spotime ships no credentials. The user creates an app on the Personal tier and enters its
**Client ID**; PKCE means no Client Secret. Redirect URI: `http://127.0.0.1:8888/callback`.

## Scopes

`user-read-private user-read-email playlist-read-private playlist-read-collaborative
playlist-modify-private playlist-modify-public user-library-read user-library-modify
user-read-playback-state user-modify-playback-state streaming user-read-recently-played
user-top-read`

## Endpoints

- Catalog: `GET /search` (limit ≤ 10), `/tracks/{id}`, `/albums/{id}`, `/albums/{id}/tracks`,
  `/artists/{id}`, `/artists/{id}/albums`.
- Library: `GET/PUT/DELETE /me/library`, `GET /me/library/contains`, `GET /me/tracks`, `/me/albums`,
  `/me/playlists`.
- Playlists: `POST /me/playlists`, `PUT /playlists/{id}`, `GET/POST/DELETE/PUT /playlists/{id}/items`.
- Player control: `/me/player`, `/me/player/devices`, `/me/player/play|pause|next|previous|seek|
  repeat|shuffle|volume`, `/me/player/queue`, `/me/player/currently-playing`.
- Personalisation: `/me/top/{type}`, `/me/player/recently-played`.

## Rules

- Cache aggressively in the SQLCipher store (ADR 0009): the quota is account-wide and unpublished.
- Respect `Retry-After`; tell `429 QUOTA_EXCEEDED` (stop, tell the user) from a rate-limit `429`
  (back off, ≤5 retries, then `rateLimited`).
- Never call endpoints Spotify removed: bulk `several-*`, new-releases, top-tracks, markets, other
  users' profiles or playlists.
- Free accounts: the Player endpoints need Premium and act only on Connect devices. Spotime shows
  "Premium required" rather than failing silently.

## What free accounts can do

Browse, search, read the library and playlists, and remote-control Connect devices (a device
plays the audio, not the phone). No local audio.
