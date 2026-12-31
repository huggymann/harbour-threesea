# 0044 — Threesail: the fork is an app of its own

Status: accepted (2026-12-31, user decision)

## Context

This fork had the same names as the Threesea it comes from (penttimus/harbour-threesea). The user
wants it to be called Threesail, the package and the folder in Pictures included.

The names are more than labels. Sailjail derives the data folder from the application name, and
the database key is in a Sailfish Secrets collection that only the app that made it can read
(`OwnerOnlyMode`, `bridge/secretstore.cpp`). A renamed app can't open the old database.

## Decision

- Everything that identifies the app on the phone is renamed: package and binary
  `harbour-threesail`, D-Bus `org.threesail.harbour-threesail`, Secrets collection
  `harbourthreesail`, notification category `x-threesail.call`, data folder
  `~/.local/share/org.threesail/harbour-threesail`, pictures in `Pictures/Threesail`; Threesail D
  (ADR 0042) likewise with `-d`.
- The package neither obsoletes nor conflicts with `harbour-threesea`: replacing it would leave the
  user with a database nothing can open. ID and chats move with a Data backup (README).
- Names inside the code stay (`threesea-core`, `THREESEA_…`, text ids, the database's file name), and
  so does what the app tells Threema's servers (`Threesea/<version>`, ADR 0015), so that
  changes from Threesea can still be merged.

## Consequences

- Both apps can be installed, but only one may use an ID at a time.
- Installed versions up to 0.5.4 don't get this one as an update.
- Older decisions, audits and changelog entries keep the old names.
