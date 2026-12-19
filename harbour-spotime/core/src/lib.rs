// SPDX-License-Identifier: GPL-3.0-only
//! Application core of harbour-spotime.
//!
//! Everything that touches Spotify credentials, network bytes or plaintext at rest lives here.
//! The Qt side only talks to this crate through the C ABI in [`ffi`] (protocol: docs/ffi.md).
#![deny(unsafe_code)]

pub mod app;
pub mod error;
pub mod ffi;
pub mod models;
pub mod runtime;

/// The core's version, as the app shows it (About, `status`).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
