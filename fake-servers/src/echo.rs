// SPDX-License-Identifier: AGPL-3.0-only
//! A contact to talk to: `ECHOECHO`, an ID of the fake's own whose key it keeps (`echo.key` in
//! its folder). A text sent to it is marked read and comes back as "Echo: …", so a test sees
//! incoming messages, receipts and their reflection to linked devices without a second phone.
//! Everything else sent to it (receipts, typing, files) is dropped. It has no forward secrecy
//! (feature mask 0), so clients send it plain end-to-end messages.

use std::{io, path::Path};

use crypto_secretbox::{KeyInit as _, XSalsa20Poly1305, aead::Aead as _};
use data_encoding::BASE64;
use libthreema::{
    common::{
        Delta, MessageId, Nonce, ThreemaId,
        keys::{ClientKey, PublicKey},
    },
    csp_e2e::message::task::outgoing::encode_outgoing_contact_message,
    model::message::{
        ContactMessageBody, DeliveryReceiptMessage, DeliveryReceiptType, MessageOverrides,
        OutgoingContactMessageBody, OutgoingMessage, OutgoingMessageBody, TextMessage,
    },
};

use crate::{
    chat::now_ms,
    directory::libthreema_public,
    keys,
    state::{Identity, State},
};

pub const ID: [u8; 8] = *b"ECHOECHO";
const NICKNAME: &str = "Echo";
const TEXT: u8 = 0x01;

/// `message-with-metadata-box` up to the metadata: sender, receiver, id, created at, flags,
/// reserved, metadata length, legacy nickname.
const HEADER: usize = 8 + 8 + 8 + 4 + 1 + 1 + 2 + 32;
const NONCE: usize = 24;

/// A message's type, id and data, opened with the receiver's key and the sender's public key.
fn open(key: &ClientKey, sender: &PublicKey, body: &[u8]) -> Option<(u8, u64, Vec<u8>)> {
    let id = u64::from_le_bytes(body.get(16..24)?.try_into().ok()?);
    let metadata = usize::from(u16::from_le_bytes(body.get(30..32)?.try_into().ok()?));
    let nonce: [u8; NONCE] = body
        .get(HEADER + metadata..HEADER + metadata + NONCE)?
        .try_into()
        .ok()?;
    let sealed = body.get(HEADER + metadata + NONCE..)?;
    let shared = key.derive_shared_secret(sender)?;
    let container = XSalsa20Poly1305::new((&*shared).into())
        .decrypt((&nonce).into(), sealed)
        .ok()?;
    let padding = usize::from(*container.last()?);
    let data = container.get(1..container.len().checked_sub(padding)?)?;
    Some((*container.first()?, id, data.to_vec()))
}

pub struct Echo {
    key: ClientKey,
}

/// A reply for the chat server to deliver: receiver, message id, payload body.
pub struct Reply {
    pub receiver: [u8; 8],
    pub id: [u8; 8],
    pub body: Vec<u8>,
}

impl Echo {
    /// Its key from `dir`, made on the first start; its ID in the directory.
    pub fn load_or_make(dir: &Path, state: &State) -> io::Result<Self> {
        let file = dir.join("echo.key");
        if !file.exists() {
            keys::secret(&file, &rand::random::<[u8; 32]>())?;
        }
        let bytes: [u8; 32] = std::fs::read(&file)?
            .try_into()
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "echo.key"))?;
        let key = ClientKey::from(bytes);
        let public_key = BASE64.encode(&libthreema_public(&key));
        state.change(|saved| {
            saved.identities.insert(
                String::from_utf8_lossy(&ID).into_owned(),
                Identity {
                    public_key,
                    feature_mask: 0,
                    server_group: "01".to_owned(),
                },
            );
        });
        Ok(Self { key })
    }

    /// What it answers to a message's payload body (empty for anything it cannot read or
    /// does not answer).
    pub fn answer(&self, state: &State, body: &[u8]) -> Vec<Reply> {
        self.try_answer(state, body).unwrap_or_default()
    }

    fn try_answer(&self, state: &State, body: &[u8]) -> Option<Vec<Reply>> {
        let sender = std::str::from_utf8(body.get(..8)?).ok()?;
        let public: [u8; 32] = state
            .read(|saved| {
                saved
                    .identities
                    .get(sender)
                    .map(|identity| BASE64.decode(identity.public_key.as_bytes()))
            })?
            .ok()?
            .try_into()
            .ok()?;
        let public = PublicKey::from(public);
        let sender_id = ThreemaId::try_from(sender).ok()?;
        let (kind, id, data) = open(&self.key, &public, body)?;
        if kind != TEXT {
            return None;
        }
        let text = String::from_utf8_lossy(&data);

        let read = ContactMessageBody::DeliveryReceipt(DeliveryReceiptMessage {
            receipt_type: DeliveryReceiptType::Read,
            message_ids: vec![MessageId(id)],
        });
        let echo = ContactMessageBody::Text(TextMessage {
            text: format!("Echo: {text}"),
        });
        [read, echo]
            .into_iter()
            .map(|body| self.reply(sender_id, &public, body))
            .collect()
    }

    fn reply(
        &self,
        receiver: ThreemaId,
        public: &PublicKey,
        body: ContactMessageBody,
    ) -> Option<Reply> {
        let id: u64 = rand::random();
        let message = OutgoingMessage {
            id: MessageId(id),
            overrides: MessageOverrides::default(),
            created_at: now_ms(),
            body: OutgoingMessageBody::Contact(OutgoingContactMessageBody {
                receiver_identity: receiver,
                body,
            }),
        };
        let encoded = encode_outgoing_contact_message(
            ThreemaId::try_from(std::str::from_utf8(&ID).ok()?).ok()?,
            &self.key,
            Delta::Update(NICKNAME),
            receiver,
            public,
            &message,
            Nonce(rand::random()),
        )
        .ok()?;
        Some(Reply {
            receiver: receiver.to_bytes(),
            id: id.to_le_bytes(),
            body: encoded.bytes,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_read_and_echoed() {
        let dir = std::env::temp_dir().join(format!("fake-echo-{}", rand::random::<u64>()));
        std::fs::create_dir_all(&dir).unwrap();
        let state = State::load(&dir).unwrap();
        let echo = Echo::load_or_make(&dir, &state).unwrap();
        let echo_public = PublicKey::from(libthreema_public(&echo.key));

        let user = ClientKey::random();
        state.change(|saved| {
            saved.identities.insert(
                "ABCD1234".to_owned(),
                Identity {
                    public_key: BASE64.encode(&libthreema_public(&user)),
                    feature_mask: 0,
                    server_group: "01".to_owned(),
                },
            );
        });
        let user_id = ThreemaId::try_from("ABCD1234").unwrap();
        let echo_id = ThreemaId::try_from("ECHOECHO").unwrap();
        let sent = encode_outgoing_contact_message(
            user_id,
            &user,
            Delta::Unchanged,
            echo_id,
            &echo_public,
            &OutgoingMessage {
                id: MessageId(7),
                overrides: MessageOverrides::default(),
                created_at: 1,
                body: OutgoingMessageBody::Contact(OutgoingContactMessageBody {
                    receiver_identity: echo_id,
                    body: ContactMessageBody::Text(TextMessage { text: "hi".into() }),
                }),
            },
            Nonce([1; 24]),
        )
        .unwrap();

        let replies = echo.answer(&state, &sent.bytes);
        assert_eq!(replies.len(), 2);
        assert!(replies.iter().all(|reply| &reply.receiver == b"ABCD1234"));
        let (kind, _, data) = open(&user, &echo_public, &replies[0].body).unwrap();
        assert_eq!(kind, 0x80, "a delivery receipt");
        assert_eq!(data[0], DeliveryReceiptType::Read as u8);
        assert_eq!(data[1..9], 7u64.to_le_bytes());
        let (kind, _, data) = open(&user, &echo_public, &replies[1].body).unwrap();
        assert_eq!(kind, TEXT);
        assert_eq!(data, b"Echo: hi");

        // Nothing comes back from a sender the directory does not know.
        state.change(|saved| saved.identities.remove("ABCD1234"));
        assert!(echo.answer(&state, &sent.bytes).is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
