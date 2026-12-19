# 0006 — Lite vs Full feature split

**Context.** The Jolla Store (Harbour rules) forbids `Amber.*`/`Nemo.*` imports, system services
and some permissions; Sailfish Secrets is not guaranteed on every image.

**Decision.** Lite (default in the spec, store-oriented): plain Qt, `Sailfish.Silica`, no MPRIS,
no background service, no offline store (clear message). Full (`--with full`): Sailfish Secrets,
the encrypted offline store, `Amber.Mpris`, background playback and a systemd user service.

**Consequences.** One codebase, two RPMs; the spec's bcond decides at build time. Full is
GitHub-first (ADR 0008).
