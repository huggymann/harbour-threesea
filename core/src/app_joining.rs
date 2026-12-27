// SPDX-License-Identifier: AGPL-3.0-only
//! Setting Threesea D up: linking it to a main app as the new device (ADR 0042), the commands
//! the setup page runs in order. The protocol's steps are in `joining.rs` and `rendezvous.rs`.
//!
//! 1. `joinStart`: a new "request to join" code for the QR code.
//! 2. `joinWait`: until the main app scanned it; returns the emojis both show.
//! 3. `joinReceive`: until the user confirmed them on the main app and its data arrived; writes
//!    it into the store, and the app is ready. The connection starts after it (through the
//!    mediator, slot expected `NEW`).
//! 4. Once connected, `NdToEd.Registered` goes back and the link closes ([`App::joined_online`]).
//!
//! `joinCancel` ends whichever step waits.

use serde_json::{Value, json};

use crate::{
    app::{ApiError, App, Shared},
    detached::Lane,
    joining::JoinError,
    multidevice::RENDEZVOUS_EMOJIS,
    rendezvous::{JoinRequest, RendezvousLink},
};

impl From<JoinError> for ApiError {
    fn from(error: JoinError) -> Self {
        match error {
            JoinError::NotEmpty => Self::IdentityExists,
            JoinError::Store(error) => error.into(),
            other => Self::LinkFailed(other.to_string()),
        }
    }
}

fn cancelled() -> ApiError {
    ApiError::LinkFailed("cancelled".into())
}

impl Shared {
    /// `joinStart`: a fresh code (an earlier one and its link are given up).
    pub(crate) async fn join_start(&self) -> Result<Value, ApiError> {
        if self.store.identity()?.is_some() {
            return Err(ApiError::IdentityExists);
        }
        self.join_cancel.notify_waiters();
        let old = self.pending_link.take();
        if let Some(old) = old {
            old.close().await;
        }
        let request = JoinRequest::new();
        let text = request.code.clone();
        let (size, bits) =
            crate::qr::modules(&text).ok_or_else(|| ApiError::Internal("QR code".into()))?;
        self.pending_join.replace(Some(request));
        Ok(json!({ "text": text, "size": size, "bits": bits }))
    }

    /// `joinWait`: the main app scanned the code and the path is nominated: the emojis to compare.
    pub(crate) async fn join_wait(&self) -> Result<Value, ApiError> {
        let request = self
            .pending_join
            .take()
            .ok_or_else(|| ApiError::LinkFailed("no code".into()))?;
        let link = tokio::select! {
            link = RendezvousLink::initiate(&request) => {
                link.map_err(|error| ApiError::LinkFailed(error.to_string()))?
            }
            () = self.join_cancel.notified() => return Err(cancelled()),
        };
        let emojis: Vec<&str> = link
            .emoji_indices()
            .iter()
            .map(|&i| RENDEZVOUS_EMOJIS[i % 128])
            .collect();
        self.pending_link.replace(Some(link));
        Ok(json!({ "emojis": emojis }))
    }

    /// `joinReceive`: the user confirmed on the main app; its data into the store. The link stays
    /// open until the mediator took us.
    pub(crate) async fn join_receive(&self) -> Result<Value, ApiError> {
        let mut link = self
            .pending_link
            .take()
            .ok_or_else(|| ApiError::LinkFailed("not linked".into()))?;
        let received = tokio::select! {
            received = crate::joining::receive(&mut link) => received,
            () = self.join_cancel.notified() => {
                link.close().await;
                return Err(cancelled());
            }
        };
        let received = match received {
            Ok(received) => received,
            Err(error) => {
                link.close().await;
                return Err(error.into());
            }
        };
        let identity = match crate::joining::apply(&self.store, &self.media, received) {
            Ok(identity) => identity,
            Err(error) => {
                link.close().await;
                return Err(error.into());
            }
        };
        tracing::info!("joined the device group; registering with the mediator");
        self.join_registering.replace(Some(link));
        Ok(json!({ "identity": identity }))
    }

    /// `joinCancel`.
    pub(crate) async fn join_cancel(&self) -> Result<Value, ApiError> {
        self.join_cancel.notify_waiters();
        self.pending_join.take();
        let link = self.pending_link.take();
        if let Some(link) = link {
            link.close().await;
        }
        Ok(json!({}))
    }
}

impl App {
    /// Connected through the mediator after joining: the slot is ours, the main app may let go.
    pub(crate) fn joined_online(&mut self) {
        let registered = self
            .store
            .multi_device()
            .ok()
            .flatten()
            .is_some_and(|properties| properties.registered);
        if !registered {
            return;
        }
        let Some(link) = self.join_registering.take() else {
            return;
        };
        self.detached_quietly(
            Lane::Free,
            |_| async move {
                let mut link = link;
                if let Err(error) = link.send(crate::joining::registered_message()).await {
                    tracing::warn!(%error, "registered not sent to the main app");
                }
                link.close().await;
            },
            |_, ()| {},
        );
    }
}
