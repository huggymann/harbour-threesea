// SPDX-License-Identifier: AGPL-3.0-only
//! The fake chat server (CSP): the server's half of the handshake, then messages from ID to ID,
//! acks both ways, echoes, and a queue per ID until the receiver acks. Directly over TCP, or
//! proxied by the fake mediator, where an ID's messages wait until its leader unblocks them.
//!
//! The login's vouch is not checked: anyone may be anyone here.

use std::{
    collections::HashMap,
    io,
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};

use crate::{
    echo::{self, Echo},
    state::State,
};
use crypto_secretbox::{KeyInit as _, XSalsa20Poly1305, aead::Aead as _};
use libthreema::common::keys::{ClientKey, PublicKey};
use tokio::{
    io::{AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _},
    sync::mpsc,
};

const COOKIE: usize = 16;
const KEY: usize = 32;
const TAG: usize = 16;
const LOGIN_DATA_BOX: usize = 128 + TAG;
const ID: usize = 8;

/// CSP's payload types, as on the wire.
mod from_client {
    pub const ECHO_REQUEST: u8 = 0x00;
    pub const MESSAGE: u8 = 0x01;
    pub const UNBLOCK_INCOMING_MESSAGES: u8 = 0x03;
    pub const ACK: u8 = 0x82;
}
mod to_client {
    pub const MESSAGE: u8 = 0x02;
    pub const ECHO_RESPONSE: u8 = 0x80;
    pub const ACK: u8 = 0x81;
    pub const QUEUE_SEND_COMPLETE: u8 = 0xd0;
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

/// A payload: its type, three reserved bytes, the body.
fn payload(kind: u8, body: &[u8]) -> Vec<u8> {
    [&[kind, 0, 0, 0][..], body].concat()
}

#[derive(Clone)]
struct Queued {
    sender: [u8; ID],
    id: [u8; 8],
    body: Vec<u8>,
}

struct Session {
    serial: u64,
    unblocked: bool,
    tx: mpsc::UnboundedSender<Vec<u8>>,
}

#[derive(Default)]
struct Inner {
    sessions: HashMap<[u8; ID], Vec<Session>>,
    queues: HashMap<[u8; ID], Vec<Queued>>,
    next_serial: u64,
}

pub struct Chat {
    key: ClientKey,
    inner: Mutex<Inner>,
    /// The fake's own contact, answering what is sent to it (`echo.rs`).
    echo: Option<(Echo, Arc<State>)>,
}

fn nonce(cookie: &[u8; COOKIE], sequence: &mut u64) -> [u8; 24] {
    let mut nonce = [0; 24];
    nonce[..COOKIE].copy_from_slice(cookie);
    nonce[COOKIE..].copy_from_slice(&sequence.to_le_bytes());
    *sequence += 1;
    nonce
}

fn crypto_error(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what.to_owned())
}

fn printable(id: &[u8]) -> String {
    String::from_utf8_lossy(id).into_owned()
}

impl Chat {
    pub fn new(key: ClientKey) -> Self {
        Self {
            key,
            inner: Mutex::default(),
            echo: None,
        }
    }

    #[must_use]
    pub fn with_echo(mut self, echo: Echo, state: Arc<State>) -> Self {
        self.echo = Some((echo, state));
        self
    }

    /// A message to the echo contact: answered a moment later, never queued for it.
    fn to_echo(self: &Arc<Self>, body: &[u8]) {
        let Some((echo, state)) = &self.echo else {
            return;
        };
        let replies = echo.answer(state, body);
        let chat = Arc::clone(self);
        tokio::spawn(async move {
            for reply in replies {
                tokio::time::sleep(std::time::Duration::from_millis(700)).await;
                chat.deliver(
                    reply.receiver,
                    Queued {
                        sender: echo::ID,
                        id: reply.id,
                        body: reply.body,
                    },
                );
            }
        });
    }

    fn register(&self, identity: [u8; ID], tx: mpsc::UnboundedSender<Vec<u8>>) -> u64 {
        let mut inner = self.inner.lock().expect("chat");
        inner.next_serial += 1;
        let serial = inner.next_serial;
        inner.sessions.entry(identity).or_default().push(Session {
            serial,
            unblocked: false,
            tx,
        });
        serial
    }

    fn unregister(&self, identity: [u8; ID], serial: u64) {
        let mut inner = self.inner.lock().expect("chat");
        if let Some(sessions) = inner.sessions.get_mut(&identity) {
            sessions.retain(|session| session.serial != serial);
        }
    }

    /// The session receives from now on: what waits first, then the queue's end.
    fn unblock(&self, identity: [u8; ID], serial: u64) {
        let mut inner = self.inner.lock().expect("chat");
        let waiting = inner.queues.get(&identity).cloned().unwrap_or_default();
        let Some(session) = inner
            .sessions
            .get_mut(&identity)
            .and_then(|sessions| sessions.iter_mut().find(|session| session.serial == serial))
        else {
            return;
        };
        session.unblocked = true;
        for queued in &waiting {
            let _ = session.tx.send(payload(to_client::MESSAGE, &queued.body));
        }
        let _ = session
            .tx
            .send(payload(to_client::QUEUE_SEND_COMPLETE, &[]));
    }

    fn deliver(&self, receiver: [u8; ID], queued: Queued) {
        let mut inner = self.inner.lock().expect("chat");
        for session in inner.sessions.get(&receiver).into_iter().flatten() {
            if session.unblocked {
                let _ = session.tx.send(payload(to_client::MESSAGE, &queued.body));
            }
        }
        inner.queues.entry(receiver).or_default().push(queued);
    }

    fn acked(&self, receiver: [u8; ID], sender: &[u8], id: &[u8]) {
        let mut inner = self.inner.lock().expect("chat");
        if let Some(queue) = inner.queues.get_mut(&receiver) {
            queue.retain(|queued| queued.sender != sender || queued.id != id);
        }
    }

    /// One client's connection, from its hello to its end. `proxied`: through the mediator, where
    /// messages wait for the leader's unblock; directly, they come at once.
    pub async fn serve(
        self: Arc<Self>,
        stream: impl AsyncRead + AsyncWrite + Send + 'static,
        proxied: bool,
    ) -> io::Result<()> {
        let (mut reader, mut writer) = tokio::io::split(stream);

        let mut hello = [0; KEY + COOKIE];
        reader.read_exact(&mut hello).await?;
        let client_key = PublicKey::from(<[u8; KEY]>::try_from(&hello[..KEY]).expect("32 bytes"));
        let client_cookie: [u8; COOKIE] = hello[KEY..].try_into().expect("16 bytes");
        let server_cookie: [u8; COOKIE] = rand::random();
        let temporary = ClientKey::random();
        let mut server_sequence = 1;
        let mut client_sequence = 1;

        let hello_key = self
            .key
            .derive_shared_secret(&client_key)
            .ok_or_else(|| crypto_error("client key"))?;
        let mut response = crate::directory::libthreema_public(&temporary).to_vec();
        response.extend_from_slice(&client_cookie);
        let boxed = XSalsa20Poly1305::new((&*hello_key).into())
            .encrypt(
                (&nonce(&server_cookie, &mut server_sequence)).into(),
                response.as_slice(),
            )
            .map_err(|_| crypto_error("server hello"))?;
        writer
            .write_all(&[&server_cookie[..], &boxed].concat())
            .await?;

        let session_key = temporary
            .derive_shared_secret(&client_key)
            .ok_or_else(|| crypto_error("client key"))?;
        let cipher = XSalsa20Poly1305::new((&*session_key).into());

        let mut login = [0; LOGIN_DATA_BOX];
        reader.read_exact(&mut login).await?;
        let login = cipher
            .decrypt(
                (&nonce(&client_cookie, &mut client_sequence)).into(),
                &login[..],
            )
            .map_err(|_| crypto_error("login"))?;
        let identity: [u8; ID] = login[..ID].try_into().expect("8 bytes");
        let extensions_length = usize::from(u16::from_le_bytes([login[38], login[39]]));
        let mut extensions = vec![0; extensions_length];
        reader.read_exact(&mut extensions).await?;
        cipher
            .decrypt(
                (&nonce(&client_cookie, &mut client_sequence)).into(),
                extensions.as_slice(),
            )
            .map_err(|_| crypto_error("login extensions"))?;

        let mut ack = vec![0; 4];
        ack.extend_from_slice(&now_ms().to_le_bytes());
        ack.extend_from_slice(&0_u32.to_le_bytes());
        let ack = cipher
            .encrypt(
                (&nonce(&server_cookie, &mut server_sequence)).into(),
                ack.as_slice(),
            )
            .map_err(|_| crypto_error("login ack"))?;
        writer.write_all(&ack).await?;
        println!(
            "chat: {} logged in{}",
            printable(&identity),
            if proxied { " (mediator)" } else { "" }
        );

        let (tx, mut rx) = mpsc::unbounded_channel::<Vec<u8>>();
        let serial = self.register(identity, tx.clone());
        let writer_cipher = cipher.clone();
        let writing = tokio::spawn(async move {
            while let Some(plain) = rx.recv().await {
                let Ok(boxed) = writer_cipher.encrypt(
                    (&nonce(&server_cookie, &mut server_sequence)).into(),
                    plain.as_slice(),
                ) else {
                    break;
                };
                let Ok(length) = u16::try_from(boxed.len()) else {
                    break;
                };
                let frame = [&length.to_le_bytes()[..], &boxed].concat();
                if writer.write_all(&frame).await.is_err() {
                    break;
                }
            }
        });
        if !proxied {
            self.unblock(identity, serial);
        }

        let result = async {
            loop {
                let mut length = [0; 2];
                reader.read_exact(&mut length).await?;
                let mut frame = vec![0; usize::from(u16::from_le_bytes(length))];
                reader.read_exact(&mut frame).await?;
                let plain = cipher
                    .decrypt(
                        (&nonce(&client_cookie, &mut client_sequence)).into(),
                        frame.as_slice(),
                    )
                    .map_err(|_| crypto_error("frame"))?;
                if plain.len() < 4 {
                    return Err(crypto_error("payload"));
                }
                let body = &plain[4..];
                match plain[0] {
                    from_client::ECHO_REQUEST => {
                        let _ = tx.send(payload(to_client::ECHO_RESPONSE, body));
                    }
                    from_client::MESSAGE if body.len() >= 24 => {
                        let receiver: [u8; ID] = body[8..16].try_into().expect("8 bytes");
                        let id: [u8; 8] = body[16..24].try_into().expect("8 bytes");
                        if receiver == echo::ID && self.echo.is_some() {
                            self.to_echo(body);
                        } else {
                            self.deliver(
                                receiver,
                                Queued {
                                    sender: identity,
                                    id,
                                    body: body.to_vec(),
                                },
                            );
                        }
                        let _ = tx.send(payload(to_client::ACK, &body[8..24]));
                    }
                    from_client::ACK if body.len() >= 16 => {
                        self.acked(identity, &body[..8], &body[8..16]);
                    }
                    from_client::UNBLOCK_INCOMING_MESSAGES => self.unblock(identity, serial),
                    // Push tokens, idle timeouts, the device cookie: nothing to do here.
                    _ => {}
                }
            }
        }
        .await;
        self.unregister(identity, serial);
        writing.abort();
        println!("chat: {} left", printable(&identity));
        result
    }
}

#[cfg(test)]
mod tests {
    use libthreema::{
        common::{ClientInfo, MessageFlags, MessageId, ThreemaId},
        csp::{
            CspProtocol, CspProtocolContext, CspProtocolContextInit, CspStateUpdate,
            payload::{EchoPayload, IncomingPayload, MessageWithMetadataBox, OutgoingPayload},
        },
    };
    use tokio::io::DuplexStream;

    use super::*;

    /// libthreema's own CSP client, over a pipe to the fake.
    struct Client {
        protocol: CspProtocol,
        stream: DuplexStream,
    }

    impl Client {
        async fn log_in(chat: &Arc<Chat>, identity: &str, proxied: bool) -> Self {
            let (ours, theirs) = tokio::io::duplex(1 << 16);
            tokio::spawn(Arc::clone(chat).serve(theirs, proxied));
            let context = CspProtocolContext::try_from(CspProtocolContextInit {
                permanent_server_keys: vec![chat.key.public_key()],
                identity: identity.parse::<ThreemaId>().unwrap(),
                client_key: ClientKey::random(),
                client_info: ClientInfo::Libthreema,
                device_cookie: None,
                csp_device_id: None,
            })
            .unwrap();
            let (protocol, hello) = CspProtocol::new(context);
            let mut client = Self {
                protocol,
                stream: ours,
            };
            client.stream.write_all(&hello.0).await.unwrap();
            loop {
                let instruction = client.next().await;
                if matches!(
                    instruction.state_update,
                    Some(CspStateUpdate::PostHandshake(_))
                ) {
                    return client;
                }
            }
        }

        async fn next(&mut self) -> libthreema::csp::CspProtocolInstruction {
            loop {
                if let Some(instruction) = self.protocol.poll().unwrap() {
                    if let Some(frame) = &instruction.outgoing_frame {
                        self.stream.write_all(&frame.0).await.unwrap();
                    }
                    return instruction;
                }
                let mut chunk = vec![0; self.protocol.next_required_length().unwrap()];
                self.stream.read_exact(&mut chunk).await.unwrap();
                self.protocol.add_chunks(&[&chunk]).unwrap();
            }
        }

        async fn incoming(&mut self) -> IncomingPayload {
            loop {
                if let Some(payload) = self.next().await.incoming_payload {
                    return payload;
                }
            }
        }

        async fn send(&mut self, payload: &OutgoingPayload) {
            let instruction = self.protocol.create_payload(payload).unwrap();
            self.stream
                .write_all(&instruction.outgoing_frame.unwrap().0)
                .await
                .unwrap();
        }
    }

    fn message(from: &str, to: &str, id: u64) -> OutgoingPayload {
        let mut bytes = from.as_bytes().to_vec();
        bytes.extend_from_slice(to.as_bytes());
        bytes.extend_from_slice(&id.to_le_bytes());
        // Created at, flags, reserved, metadata length, nickname, nonce, the box's tag.
        bytes.resize(bytes.len() + 4 + 1 + 1 + 2 + 32 + 24 + 16, 0);
        OutgoingPayload::MessageWithMetadataBox(MessageWithMetadataBox {
            sender_identity: from.parse::<ThreemaId>().unwrap(),
            id: MessageId(id),
            flags: MessageFlags(0),
            bytes,
        })
    }

    #[tokio::test]
    async fn messages_go_from_id_to_id_and_wait_for_the_unblock() {
        let chat = Arc::new(Chat::new(ClientKey::random()));
        let mut alice = Client::log_in(&chat, "ALICE001", false).await;
        assert!(matches!(
            alice.incoming().await,
            IncomingPayload::QueueSendComplete
        ));
        alice
            .send(&OutgoingPayload::EchoRequest(EchoPayload(vec![1, 2])))
            .await;
        assert!(
            matches!(alice.incoming().await, IncomingPayload::EchoResponse(EchoPayload(echo)) if echo == [1, 2])
        );

        // Bob is not there yet: it waits.
        alice.send(&message("ALICE001", "BOBB0002", 7)).await;
        assert!(
            matches!(alice.incoming().await, IncomingPayload::MessageAck(ack) if ack.id.0 == 7)
        );

        // Through the mediator, nothing comes before the leader's unblock.
        let mut bob = Client::log_in(&chat, "BOBB0002", true).await;
        bob.send(&OutgoingPayload::EchoRequest(EchoPayload(vec![3])))
            .await;
        assert!(matches!(
            bob.incoming().await,
            IncomingPayload::EchoResponse(_)
        ));
        bob.send(&OutgoingPayload::UnblockIncomingMessages).await;
        let IncomingPayload::MessageWithMetadataBox(got) = bob.incoming().await else {
            panic!("not the message");
        };
        assert_eq!((got.sender_identity.as_str(), got.id.0), ("ALICE001", 7));
        assert!(matches!(
            bob.incoming().await,
            IncomingPayload::QueueSendComplete
        ));

        // Once acked it is gone; a new one comes at once.
        bob.send(&OutgoingPayload::MessageAck(
            libthreema::csp::payload::MessageAck {
                sender_identity: "ALICE001".parse().unwrap(),
                id: MessageId(7),
            },
        ))
        .await;
        bob.send(&OutgoingPayload::EchoRequest(EchoPayload(vec![4])))
            .await;
        assert!(matches!(
            bob.incoming().await,
            IncomingPayload::EchoResponse(_)
        ));
        assert!(chat.inner.lock().unwrap().queues[b"BOBB0002"].is_empty());
        alice.send(&message("ALICE001", "BOBB0002", 8)).await;
        assert!(
            matches!(bob.incoming().await, IncomingPayload::MessageWithMetadataBox(got) if got.id.0 == 8)
        );
    }
}
