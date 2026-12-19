# 0010 — Emulator demo data (only i486 builds, via D-Bus)

**Context.** The emulator has no Secrets daemon and no Spotify account with working audio keys;
screenshots and UI tests need data.

**Decision.** Made-up catalog rows come only in i486 builds (`CONFIG+=demo`, a Cargo feature), asked
for over D-Bus (`scripts/emulator-demo.sh`), so no build for a phone carries them. The demo
feature is part of the emulator workflow, not of any release.

**Consequences.** `scripts/check-package.sh` checks phone builds for any trace of it. Deferred to
Phase 2, when there is a catalog to fill.
