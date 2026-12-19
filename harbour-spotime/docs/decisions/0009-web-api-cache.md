# 0009 — Web API caching and quota strategy

**Context.** Spotify's quota is account-wide and unpublished; its rate limits are per endpoint. The
API changed quickly through 2026.

**Decision.** Cache catalog, library and playlist data in the SQLCipher store and serve from it
while fresh; every endpoint lives in `webapi.rs` so a change is one place. `429 QUOTA_EXCEEDED`
stops calls and tells the user; a plain `429` backs off (respecting `Retry-After`) up to five times,
then reports `rateLimited`. Removed endpoints are never called.

**Consequences.** The UI must tolerate slightly stale lists; a refresh is explicit or timed. A
changelog watch note lives in `docs/spotify-api.md`.
