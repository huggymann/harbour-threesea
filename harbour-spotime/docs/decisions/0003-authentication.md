# 0003 — Authentication: PKCE loopback + device-auth fallback, per-user Client ID

**Context.** Spotify's Personal developer tier (Dec 2026) needs the app owner's Premium, allows up
to five users and has an account-wide quota. Shipping a shared Client ID would put every user on
one quota and one identity. Device authorization needs a whitelisted Client ID.

**Decision.** The user enters their own Client ID (Setup page; stored in QSettings, not secret).
Primary flow: OAuth PKCE with a loopback listener on `127.0.0.1:8888/callback`, the browser opened
with `Qt.openUrlExternally` (Full may use an in-app WebView). Fallback: device authorization
(`spotify.com/pair`), documented as using the desktop identity librespot ships. Tokens go to
Sailfish Secrets through the bridge's `SecretStore`; a failed refresh means logging in again
(`authRequired`). Premium/free comes from `/me`.

**Consequences.** No secret ships; each user creates an app. The setup wizard must make that easy
(a link and a copy-paste). The device-auth path's Client ID choice is an open question (plan §13).
