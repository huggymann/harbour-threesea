# Release steps (Phase 6)

1. Every text translated (`scripts/check.sh --release`), CHANGELOG.md written.
2. `scripts/check.sh --release` green; CI green for both flavours on all three architectures.
3. Lite built with `FLAVOUR=lite FLAVOUR_SUFFIX=0` and passed through `scripts/validate-rpm.sh`.
4. Full built with `FLAVOUR=full`, named `harbour-spotime-<version>-1.<arch>-full.rpm`.
5. GitHub release with the RPMs, the disclaimer (unofficial, made with AI, Premium/free caveats,
   the audio-key limitation) and the licence notices.
6. Not the Jolla Store for Full (ADR 0008); Lite only if review accepts it.
