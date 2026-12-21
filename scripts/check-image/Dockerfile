# SPDX-License-Identifier: AGPL-3.0-only
# The host side of the checks (scripts/check.sh, libthreema's tests, the C ABI under
# AddressSanitizer) for a machine with Docker but no Rust: scripts/docker-check.sh builds and runs
# it. The toolchain is the one rust-toolchain.toml pins (passed in as RUST), the same as CI's, with
# the targets that file lists: the container runs as the host user and can't add them later.
FROM rust:1
ARG RUST
ARG CARGO_AUDIT_VERSION=0.22.2
RUN test -n "$RUST" && \
    rustup toolchain install "$RUST" --profile minimal --component clippy,rustfmt \
        --target aarch64-unknown-linux-gnu,armv7-unknown-linux-gnueabihf,i686-unknown-linux-gnu && \
    rustup toolchain install nightly --profile minimal && \
    cargo +"$RUST" install cargo-audit --locked --version "$CARGO_AUDIT_VERSION" && \
    rm -rf "$CARGO_HOME/registry" "$CARGO_HOME/git" && \
    chmod -R a+rX "$RUSTUP_HOME" "$CARGO_HOME"
