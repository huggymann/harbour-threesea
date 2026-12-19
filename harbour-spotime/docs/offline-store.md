# The encrypted offline store (Phase 4, ADR 0005)

Premium only, Full flavour primarily. Lite without Sailfish Secrets disables the store with a
clear message (ADR 0006).

## Download

A track is decoded through librespot (which proves the account can decrypt it), encoded to Opus
(160 kbit/s, stereo), then encrypted. A failed decode — the audio-key error included — ends the
download with its error kind; nothing half-written stays.

## Encryption

- Per track: AES-256-GCM with a random nonce; the tag and nonce are stored beside the ciphertext.
- The store key comes from Sailfish Secrets (the bridge's `SecretStore`); the core never writes it
  to a plain file.
- The index lives in a SQLCipher database (`offline` table: track id, size, status, album art ref);
  album art is encrypted too.
- Reads decrypt in memory and stream to the sink; no plain audio file is written; buffers are wiped
  when the track ends.

## Limits and eviction

Settings → Offline storage sets a size limit; the oldest tracks go first when it is reached. Each
download reports `offlineProgress`, and `offlineDone` when it is complete.
