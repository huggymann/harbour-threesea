# hyper-proxy2 0.1.0, patched

librespot 0.8.0's `librespot-core` pulls `hyper-proxy2` 0.1.0, whose rustls features depend on
`hyper-rustls` 0.26 and `tokio-rustls` 0.25, which in turn pull `rustls` 0.22.4 and
`rustls-webpki` 0.102.8 (RUSTSEC-2026-0346, -0349, -0104, -0049, -0098, -0382, -0099).

This copy is `hyper-proxy2` 0.1.0's files (MIT), with its `Cargo.toml` changed to depend on
`tokio-rustls` 0.26 and `hyper-rustls` 0.27 (default features off, `ring` like librespot) so it
shares the `rustls` 0.23.49 chain librespot already uses. No source change is needed; rustls 0.23
only deprecates `ClientConfig::builder()`, and hyper-rustls 0.27 still provides the
`ConfigBuilderExt` methods (`with_native_roots`, `with_webpki_roots`) and `with_no_client_auth`.
The root workspace `[patch.crates-io]` points crates.io at this copy.

Remove this once librespot ships with a hyper-proxy2 release built on rustls 0.23.
