# 0005 — Offline: decode → Opus → AES-GCM → SQLCipher index; key in Secrets (Full)

**Context.** librespot's cache holds encrypted chunks, not playable files. Offline playback needs
our own store, and plaintext audio must never sit on disk.

**Decision.** A track is decoded through librespot (proving the account can decrypt it), encoded to
Opus 160 kbit/s, then encrypted per track with AES-256-GCM and a random nonce. The index is a
SQLCipher database; album art is encrypted too. The store key comes from Sailfish Secrets; reads
decrypt in memory only and wipe buffers afterwards. Size limit and eviction in Settings.

**Consequences.** Download cost is CPU-bound on the phone: a worker with progress events. A Lite
build without Secrets disables the store (ADR 0006).
