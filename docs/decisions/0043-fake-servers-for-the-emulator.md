# 0043 — Fake Threema servers on the laptop, for the emulator and the test phone

Status: accepted (2026-12-28)

## Context

Threesea D (ADR 0042) must not connect to Threema's servers before Threema has answered the
maintainer's question about a linked device on a phone (asked 2026-12-27; user decision
2026-12-28: wait). Until then joining, reflection, removal and DB6's wipe are tested only in one
process, against our own code. The user asked for a local fake of Threema's servers to test
Threesea and Threesea D end to end. It is used in the emulator and, as the one exception to
CLAUDE.md §10 ("nothing for testing ships", user decision 2026-12-28, after first choosing the
emulator alone the same day), on the maintainer's reset test phone: a build that trusts the fake
instead of Threema's pins is installed there by hand, never on another phone, never released.

## Decision

- **`fake-servers/`**, a Rust program of its own (workspace member, never packaged), runs on the
  laptop: the directory (ID creation, license check, lookups), the chat server (CSP), the mediator
  (D2M: device slots, the CSP proxy for the leader, reflection, transactions, dropping devices),
  the rendezvous relay and the blob server and mirror. Every host is a name under
  `fake.threesea.test` (`.test` is reserved for tests, RFC 6761), served over TLS with a CA it
  makes on its first start, kept in `target/fake-servers/` (ignored by git), with the chat
  server's key there too (the CA's own key is thrown away once the certificate is signed). IDs
  are made up by the fake and exist nowhere else; they and the device groups are kept in
  `state.json` there, blobs in `blobs/`, so a restart keeps a linked device in its group.
  `scripts/fake-servers.sh keys|serve|hosts` builds and runs it in the check image (ports 8443
  and 5222). It checks nothing it would need Threema's secrets for, and nothing more: every
  license is good, a login's vouch and a mediator challenge's answer are taken as they come.
  `scripts/check.sh` lints and tests it, and lints the core as built for it.
- **A contact to talk to:** `ECHOECHO`, an ID of the fake's own (its key `echo.key` in the same
  folder, no forward secrecy). The chat server hands what is sent to it to `echo.rs` instead of
  queueing it: a text is marked read and comes back as "Echo: …", as a message from someone else
  would, so incoming messages, receipts and their reflection to a linked device can be tried
  without a second phone. Everything else sent to it is dropped.
- **The app's switch:** a build for the fake, `FAKE_SERVERS=1 scripts/sdk-build.sh <arch>` (i486
  for the emulator, aarch64 for the test phone; the core's feature `fake-servers`, nothing in
  C++ or QML; `scripts/emulator-deploy.sh` takes `FAKE_SERVERS=1` too), puts in a `Config` with
  those hosts
  and the fake chat server's key, trusts the fake CA instead of Threema's pins (so it cannot reach
  Threema's servers at all), and is marked `-fake` in its file name, in `RPMS/<flavour>-fake/`. Its CA and keys are compiled
  in at build time from the fake's folder. CI and releases never build it;
  `scripts/check-package.sh` refuses the fake hosts in every RPM not named `-fake`.
- The emulator reaches the laptop at VirtualBox's host address, the test phone over the Wi-Fi;
  their `/etc/hosts` map the fake hosts to the laptop. Threesea and Threesea D run side by side
  in the emulator or on the test phone, or one in each.

## Consequences

- What passes against the fake shows that our two sides agree with each other, as we read the
  protocol; it says nothing about Threema's servers or Threema's apps. DB7 stays as it is.
- The fake is test code with full knowledge of the keys it hands out and holds no real data. For
  the test phone it listens on the laptop's Wi-Fi address, so others on that network can reach it
  while it runs; it is started by hand and stopped after the test.
- A `-fake` build is the same package as the real one, with the same data folder: on a device
  with the real app and its ID it would replace that app and meet the real ID's data. So the
  test phone gets only Threesea D's fake build (it has no real Threesea D), and Threesea's fake
  build goes into the emulator. Going back is removing the fake package and its data folder (fake
  IDs only) and installing the real one; the `/etc/hosts` lines go too
  (`/etc/hosts.before-fake` is the file before them).
