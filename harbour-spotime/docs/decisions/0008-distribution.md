# 0008 — Distribution: GitHub-first, Lite for store rules, unofficial

**Context.** librespot likely violates Spotify's terms; Spotify's brand and logo are trademarks.
The Jolla Store has strict rules and may refuse an unofficial client.

**Decision.** The Full flavour ships on GitHub releases. The Lite flavour exists for the Jolla
Store's rules but is not guaranteed to pass review. The app is clearly unofficial (README, About,
start page), never brands as Spotify, carries a disclaimer ("made with AI"), and documents the
Premium/free caveats and the audio-key limitation. Builds for GitHub may check there for a newer
release; store builds (`STORE=1`) don't.

**Consequences.** No Spotify assets or names in the icon or the package name beyond "Spotify" as
the service it connects to.
