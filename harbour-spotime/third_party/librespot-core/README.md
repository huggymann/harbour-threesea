# librespot-core 0.8.0, patched

librespot-core 0.8.0 requires `quick-xml = "0.38"`, which has RUSTSEC-2026-0194 and
RUSTSEC-2026-0195 (fixed in 0.41.0), and `rsa = "0.9"`, which has RUSTSEC-2023-0071 (fixed in
0.10.0). Neither can be moved by `cargo update`, because the manifest requirement excludes the
fixed versions; a direct `quick-xml` dependency in `core/Cargo.toml` does not unify with 0.38
either.

This copy is `librespot-core` 0.8.0's files (MIT), with its `Cargo.toml` changed to
`quick-xml = "0.41"` and `rsa = "0.10"`. The workspace `[patch.crates-io]` points crates.io at it.

Source change (0.41 API): `src/session.rs` product-info parsing calls
`xml_content(quick_xml::XmlVersion::Implicit1_0)`; 0.41 requires the XML version argument. Product
info is XML 1.0 without a declaration, so `Implicit1_0` keeps the previous behaviour.

`rsa = "0.10"` is pinned here but does not build: 0.10 removed `BigUint`/`Pkcs1v15Sign::new` in
favour of `BoxedUint`/`PublicKey`, and `src/connection/handshake.rs` (server signature check)
would need a port. Revert that line until the port is done.

Remove this once librespot ships with quick-xml 0.41 and rsa 0.10.
