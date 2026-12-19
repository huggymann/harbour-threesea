# 0002 — Licence: GPL-3.0-only

**Context.** librespot is MIT. Futify, the closest reference, is GPL-3.0. Threesea is AGPL, but
Spotime reuses its *patterns* (scripts, bridge structure), not its code.

**Decision.** GPL-3.0-only, in `LICENSE`; third-party notices in `THIRD-PARTY-NOTICES.txt` (generated
by `scripts/make-notices.py`). Code adapted from Threesea keeps its origin noted in the file.

**Consequences.** A desktop-oriented GPL matches a Spotify client better than AGPL's network clause;
librespot's MIT is compatible. Revisit only with a written reason.
