// SPDX-License-Identifier: GPL-3.0-only
//! Error kinds the bridge and the UI act on. A reply carries one of these in
//! `{"error": {"kind": …, "message": …}}`; the message is a short code for support, never
//! Spotify's own words (those may carry account details).

use serde::{Deserialize, Serialize};

/// What went wrong, as far as the UI needs to know. The variants are the plan's error kinds
/// (`docs/architecture.md` §Errors) and grow with the phases.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ErrorKind {
    /// Spotify refused the audio key (`audio key error 0 1`): the account's DRM scheme is newer
    /// than librespot's. The track can't be played; say so and go on (ADR 0004).
    AudioKeyRefused,
    /// The account is Free: browse works, local playback doesn't (ADR 0003).
    PremiumRequired,
    /// Spotify's account-wide quota is exhausted: stop calling, tell the user, wait (ADR 0009).
    QuotaExceeded,
    /// A rate limit (`429`) that back-off didn't clear after a few tries (ADR 0009).
    RateLimited,
    /// No network, or the request didn't reach Spotify.
    Network,
    /// Spotify answered something we didn't expect (a changed API, a broken reply).
    Server,
    /// The access token was refused and the refresh didn't help: log in again.
    AuthRequired,
    /// The user's input is not a usable Client ID.
    InvalidClientId,
    /// The login flow was cancelled or timed out.
    LoginCancelled,
    /// The encrypted offline store's key doesn't fit its files (ADR 0005).
    OfflineKey,
    /// The offline store is unavailable here (Lite, or Secrets missing: ADR 0006).
    OfflineUnavailable,
    /// The device's storage is full.
    DiskFull,
    /// The request's JSON was malformed or named an unknown command.
    InvalidRequest,
    /// Anything else inside the core. `message` says a code for support.
    Internal,
}

impl ErrorKind {
    /// The kind's wire name, as in the reply.
    pub fn as_str(self) -> &'static str {
        match self {
            ErrorKind::AudioKeyRefused => "audioKeyRefused",
            ErrorKind::PremiumRequired => "premiumRequired",
            ErrorKind::QuotaExceeded => "quotaExceeded",
            ErrorKind::RateLimited => "rateLimited",
            ErrorKind::Network => "network",
            ErrorKind::Server => "server",
            ErrorKind::AuthRequired => "authRequired",
            ErrorKind::InvalidClientId => "invalidClientId",
            ErrorKind::LoginCancelled => "loginCancelled",
            ErrorKind::OfflineKey => "offlineKey",
            ErrorKind::OfflineUnavailable => "offlineUnavailable",
            ErrorKind::DiskFull => "diskFull",
            ErrorKind::InvalidRequest => "invalidRequest",
            ErrorKind::Internal => "internal",
        }
    }
}

/// A core error: its kind and a short code (empty when there is nothing to say).
#[derive(Debug, Clone)]
pub struct Error {
    kind: ErrorKind,
    code: String,
}

impl Error {
    pub fn new(kind: ErrorKind) -> Self {
        Self {
            kind,
            code: String::new(),
        }
    }

    /// With a code for support. Codes are ours (`os 5`, `store`, a phase's name), not Spotify's.
    pub fn with_code(kind: ErrorKind, code: impl Into<String>) -> Self {
        Self {
            kind,
            code: code.into(),
        }
    }

    pub fn kind(&self) -> ErrorKind {
        self.kind
    }

    pub fn code(&self) -> &str {
        &self.code
    }

    /// The error as a reply's `error` object.
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({"kind": self.kind.as_str(), "message": self.code})
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.kind.as_str())?;
        if !self.code.is_empty() {
            write!(f, ": {}", self.code)?;
        }
        Ok(())
    }
}

impl std::error::Error for Error {}

/// The crate's result.
pub type Result<T> = std::result::Result<T, Error>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_serialise_camel_case() {
        let error = Error::with_code(ErrorKind::AudioKeyRefused, "0 1");
        assert_eq!(
            error.to_json(),
            serde_json::json!({"kind": "audioKeyRefused", "message": "0 1"})
        );
    }

    #[test]
    fn every_kind_has_a_distinct_name() {
        let kinds = [
            ErrorKind::AudioKeyRefused,
            ErrorKind::PremiumRequired,
            ErrorKind::QuotaExceeded,
            ErrorKind::RateLimited,
            ErrorKind::Network,
            ErrorKind::Server,
            ErrorKind::AuthRequired,
            ErrorKind::InvalidClientId,
            ErrorKind::LoginCancelled,
            ErrorKind::OfflineKey,
            ErrorKind::OfflineUnavailable,
            ErrorKind::DiskFull,
            ErrorKind::InvalidRequest,
            ErrorKind::Internal,
        ];
        let mut names: Vec<_> = kinds.iter().map(|kind| kind.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), kinds.len());
    }
}
