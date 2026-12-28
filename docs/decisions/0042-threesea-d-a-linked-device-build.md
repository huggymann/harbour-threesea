# 0042 — Threesea D: a linked device, built from this repository

Status: accepted (2026-12-27, user decisions)

## Context

harbour-threesea is always the *existing* device of a Threema ID: it is licensed, creates or
restores the ID, and links Threema for Desktop to itself (ADR 0011). The user wants the other
role too: a Sailfish app that joins the device group of an ID whose main app runs elsewhere
(Threema for Android or iOS, or harbour-threesea), runs beside it and does what Threema for
Desktop does.

What the protocol gives (Device Join Protocol, `md-d2d-join.proto`): the new device (ND) shows a
`threema://device-group/join#…` QR code (variant *request to join*, ND is RID), the existing
device (ED) scans it, both compare the rendezvous path hash (three emojis), and ED sends `Begin`,
the blobs and the `EssentialData` (identity with its client key, profile, settings, contacts,
groups, device group key, hashed nonces). ND registers with the mediator and answers
`Registered`. Android 6.6.1 accepts exactly this variant from any ND (`DeviceLinkingPartOneTask`)
and has no history transfer: messages from before linking stay on the phone, as with Threema
for Desktop. Details: docs/protocol-notes.md, "Joining as the new device".

On 2026-12-27 the user first chose an app of its own in a repository of its own
(`huggymann/threesea-d`), a one-time copy of harbour-threesea 0.5.4. The first steps there (the
names, joining in the core, the setup page) showed what a copy costs: about a quarter of the core
(Threema Web, the Android data backup, Threema Safe, license and ID creation) is the main app's
alone and would be carried along unused, every fix in the shared code would be carried over by
hand, and the main app's assumptions are spread through the code without a name. Four of them
would have done real harm on a linked device: removing the ID dropped *every* device of the group
(the main app included), a device alone in its group left it and went on as a main app, the
feature mask (the ID's, in the directory) was published from every device, and maintenance
stopped without a stored license. After that analysis the user chose (2026-12-27) to build
Threesea D from this repository instead.

## Decision

- **Threesea D is a build of this repository**: `rpm/harbour-threesea.spec --with linked`
  (`scripts/sdk-build.sh` with `FLAVOUR=linked`), always with the Full flavour's parts, **released
  on GitHub only** (no Lite, no store): its licensing (below) keeps it out of a store anyway.
- The difference is one **role**, decided at build time and passed to the core when it opens
  (`linkedDevice`): the core keeps it as a value, not a Cargo feature, so that one test run covers
  both roles. Everything that depends on it asks that one value; the main app's assumptions above
  become explicit decisions of it.
- Its own names, so it installs and runs beside Threesea without touching its data: package
  `harbour-threesea-d`, launcher name "Threesea D", D-Bus `org.threesea.harbour-threesea-d` /
  `org.threesea.harbourthreesead`, Secrets collection `harbourthreesead`, notification category
  `x-threesea-d.call`, systemd unit `harbour-threesea-d.service`, data folder
  `~/.local/share/org.threesea/harbour-threesea-d`, its pictures in `Pictures/Threesea D`.
- **It only works as a linked device of a licensed main app**, like Threema for Desktop: no
  license key, no ID creation, no restore from Safe, ID backup or data backup. Setup is linking
  only. What is the main app's alone is not offered in the UI and refused by the core: the license
  check, Threema Safe, the ID export, the revocation password, linking the own e-mail address or
  phone number, linking and removing other devices, Threema Web, the data backup, PFS (off in
  every device group). "Delete ID and data" becomes "Remove this device", which takes this device
  alone out of the group; a device dropped from the group wipes its data and returns to linking.
  It never publishes the feature mask: that is the main app's.
- It names itself honestly to the group: `DeviceInfo` platform `UNSPECIFIED`, label
  "Threesea D (Sailfish OS)". Whether its `client-info` says "Threesea D" waits for Threema's
  answer (the user asked them, 2026-12-27), as does any connection of it to Threema's servers.
- Version: the same as Threesea's; both come from one tree and one release.

## Consequences

- The licensing question stays open with Threema. Threema's texts (read 2026-12-27): the Shop
  licence is "to use the Product on a single device only"; the desktop app needs "no additional
  license"; "A Threema ID cannot be used on multiple mobile devices … at the same time"; the
  multi-device beta allows "one mobile device … and up to two computers". Threesea D on a phone
  is a second mobile device of the ID, which Threema's own apps don't offer. The user decided to
  build it like Threema for Desktop, without a licence of its own, and asked Threema; the README
  states it, and Threema's tolerance of third-party clients (CLAUDE.md §11: clearly unofficial,
  no circumvention of the licensing) is the reason to keep its limits exact.
- The main app's code is in the Threesea D binary but never runs: the core refuses its commands
  and its maintenance skips it; its pages (`rpm/main-app-pages.txt`) are not installed in the
  Threesea D package, and the pages both keep ask `backend.linked` before offering them.
- The repository `huggymann/threesea-d` and its local copy are superseded: what was done there
  (D0–D2 in part) is carried over here (complete with DB4, 2026-12-28), and the local copy is
  gone.
