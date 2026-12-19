# 0007 — Rust toolchain pinned inside the SDK

**Context.** SFOS ships Rust 1.75; librespot 0.8's MSRV is 1.88. The platform SDK's userland is
32-bit x86.

**Decision.** A derived image (`scripts/sdk/Dockerfile`) adds rustup 1.95.0 (i686 host) with the
aarch64/armv7hf/i686 std. `scripts/build-core.sh` cross-compiles the core to a static library with
Jolla's `/opt/cross` gcc and the target sysroot (rustc's `-fuse-ld=lld` is filtered out). `mb2
build` only runs qmake and links the archive.

**Consequences.** Docker-only builds; the spec can't rebuild Rust alone. The Phase 0 probe must
confirm librespot builds for all three targets with this toolchain; if not, the pinned librespot
version or features change here first.

**Phase 0 note (2026-12-19).** The probe confirmed librespot 0.8 builds for all three targets on the
host (`docs/research/librespot-probe.md`); the SDK cross-link is the remaining gate. Three crates
are pinned copies in `third_party/` (vergen-gitcl, hyper-proxy2, librespot-core) to clear build and
advisory problems; `scripts/build-core.sh` also runs outside the image given `SFOS_CROSS` and
`SFOS_SYSROOT` (docs/build.md).
