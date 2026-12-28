// SPDX-License-Identifier: AGPL-3.0-only
//! The fake mediator (D2M): device groups with their devices, the handshake, reflection queues,
//! transactions, the leader, dropping devices, and each device's chat server connection proxied
//! to the fake chat server.
//!
//! The challenge's answer is not checked: whoever knows a device group's id is in it. A device
//! that expects its slot to be new where it exists, or the other way round (it was dropped), is
//! closed with 4115, as Threema's mediator does; a device dropped by another with 4113.

use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    sync::{Arc, Mutex},
};

use data_encoding::{BASE64, HEXLOWER, HEXLOWER_PERMISSIVE};
use futures_util::{SinkExt as _, StreamExt as _};
use libthreema::{
    common::keys::ClientKey,
    protobuf::d2m::{
        self as protobuf, ClientHello, ClientUrlInfo, DeviceSlotState, DevicesInfo, ServerHello,
        ServerInfo, devices_info::AugmentedDeviceInfo,
        devices_info::augmented_device_info::ConnectionState,
    },
};
use prost::Message as _;
use tokio::{
    io::{AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _},
    sync::mpsc,
};
use tokio_tungstenite::{
    WebSocketStream,
    tungstenite::{
        Message,
        protocol::{CloseFrame, frame::coding::CloseCode},
    },
};

use crate::{
    chat::{Chat, now_ms},
    state::{SavedDevice, SavedGroup, State},
};

const MAX_DEVICE_SLOTS: usize = 4;
const DROPPED: u16 = 4113;
const SLOT_MISMATCH: u16 = 4115;
const EPHEMERAL: u16 = 0x0001;

mod to_device {
    pub const PROXY: u8 = 0x00;
    pub const SERVER_HELLO: u8 = 0x10;
    pub const SERVER_INFO: u8 = 0x12;
    pub const REFLECTION_QUEUE_DRY: u8 = 0x20;
    pub const ROLE_PROMOTED_TO_LEADER: u8 = 0x21;
    pub const DEVICES_INFO: u8 = 0x31;
    pub const DROP_DEVICE_ACK: u8 = 0x33;
    pub const BEGIN_TRANSACTION_ACK: u8 = 0x41;
    pub const COMMIT_TRANSACTION_ACK: u8 = 0x43;
    pub const TRANSACTION_REJECTED: u8 = 0x44;
    pub const TRANSACTION_ENDED: u8 = 0x45;
    pub const REFLECT_ACK: u8 = 0x81;
    pub const REFLECTED: u8 = 0x82;
}
mod from_device {
    pub const PROXY: u8 = 0x00;
    pub const CLIENT_HELLO: u8 = 0x11;
    pub const GET_DEVICES_INFO: u8 = 0x30;
    pub const DROP_DEVICE: u8 = 0x32;
    pub const SET_SHARED_DEVICE_DATA: u8 = 0x34;
    pub const BEGIN_TRANSACTION: u8 = 0x40;
    pub const COMMIT_TRANSACTION: u8 = 0x42;
    pub const REFLECT: u8 = 0x80;
    pub const REFLECTED_ACK: u8 = 0x83;
}

fn datagram(kind: u8, body: &[u8]) -> Vec<u8> {
    [&[kind, 0, 0, 0][..], body].concat()
}

enum Out {
    Datagram(Vec<u8>),
    Close(u16, &'static str),
}

struct Reflected {
    id: u32,
    datagram: Vec<u8>,
}

struct Connection {
    serial: u64,
    since: u64,
    tx: mpsc::UnboundedSender<Out>,
}

struct Device {
    saved: SavedDevice,
    connection: Option<Connection>,
    queue: VecDeque<Reflected>,
    next_reflect_id: u32,
}

#[derive(Default)]
struct Group {
    devices: BTreeMap<u64, Device>,
    shared_data: Vec<u8>,
    leader: Option<u64>,
    transaction: Option<(u64, Vec<u8>)>,
}

impl Group {
    fn send(&self, device: u64, out: Out) {
        if let Some(connection) = self
            .devices
            .get(&device)
            .and_then(|d| d.connection.as_ref())
        {
            let _ = connection.tx.send(out);
        }
    }

    fn connected(&self) -> impl Iterator<Item = u64> + '_ {
        self.devices
            .iter()
            .filter(|(_, device)| device.connection.is_some())
            .map(|(id, _)| *id)
    }

    /// A leader, if there is none connected: the first device connected.
    fn elect(&mut self) {
        if self
            .leader
            .is_some_and(|leader| self.connected().any(|id| id == leader))
        {
            return;
        }
        let leader = self.connected().next();
        self.leader = leader;
        if let Some(leader) = leader {
            self.send(
                leader,
                Out::Datagram(datagram(to_device::ROLE_PROMOTED_TO_LEADER, &[])),
            );
            println!("mediator: device {leader:016x} leads");
        }
    }

    /// The transaction of `device` ends, if it holds one.
    fn end_transaction_of(&mut self, device: u64) {
        if self
            .transaction
            .as_ref()
            .is_some_and(|(holder, _)| *holder == device)
        {
            let (_, scope) = self.transaction.take().expect("held");
            let ended = protobuf::TransactionEnded {
                device_id: device,
                encrypted_scope: scope,
            }
            .encode_to_vec();
            for other in self
                .connected()
                .filter(|id| *id != device)
                .collect::<Vec<_>>()
            {
                self.send(
                    other,
                    Out::Datagram(datagram(to_device::TRANSACTION_ENDED, &ended)),
                );
            }
        }
    }

    fn saved(&self) -> SavedGroup {
        SavedGroup {
            devices: self
                .devices
                .iter()
                .map(|(id, device)| (*id, device.saved.clone()))
                .collect(),
            shared_data: BASE64.encode(&self.shared_data),
        }
    }
}

pub struct Mediator {
    state: Arc<State>,
    chat: Arc<Chat>,
    groups: Mutex<HashMap<[u8; 32], Group>>,
    next_serial: Mutex<u64>,
}

/// The device group id in the WebSocket's path: `/{prefix}/{client url info in hex}`.
fn group_of(path: &str) -> Option<[u8; 32]> {
    let info = path
        .split('?')
        .next()?
        .rsplit('/')
        .find(|segment| !segment.is_empty())?;
    let info =
        ClientUrlInfo::decode(HEXLOWER_PERMISSIVE.decode(info.as_bytes()).ok()?.as_slice()).ok()?;
    info.device_group_id.try_into().ok()
}

impl Mediator {
    pub fn new(state: Arc<State>, chat: Arc<Chat>) -> Self {
        let groups = state.read(|saved| {
            saved
                .groups
                .iter()
                .filter_map(|(id, group)| {
                    let id: [u8; 32] = HEXLOWER.decode(id.as_bytes()).ok()?.try_into().ok()?;
                    let devices = group
                        .devices
                        .iter()
                        .map(|(device, saved)| {
                            (
                                *device,
                                Device {
                                    saved: saved.clone(),
                                    connection: None,
                                    queue: VecDeque::new(),
                                    next_reflect_id: 1,
                                },
                            )
                        })
                        .collect();
                    let shared_data = BASE64
                        .decode(group.shared_data.as_bytes())
                        .unwrap_or_default();
                    Some((
                        id,
                        Group {
                            devices,
                            shared_data,
                            ..Group::default()
                        },
                    ))
                })
                .collect()
        });
        Self {
            state,
            chat,
            groups: Mutex::new(groups),
            next_serial: Mutex::new(0),
        }
    }

    fn save(&self, id: &[u8; 32], group: &Group) {
        let saved = group.saved();
        self.state.change(|state| {
            if saved.devices.is_empty() {
                state.groups.remove(&HEXLOWER.encode(id));
            } else {
                state.groups.insert(HEXLOWER.encode(id), saved);
            }
        });
    }

    fn with_group<T>(&self, id: &[u8; 32], change: impl FnOnce(&mut Group) -> T) -> T {
        let mut groups = self.groups.lock().expect("groups");
        change(groups.entry(*id).or_default())
    }

    /// One device's connection, from the mediator's hello to its end.
    pub async fn serve<S: AsyncRead + AsyncWrite + Unpin + Send + 'static>(
        self: Arc<Self>,
        mut socket: WebSocketStream<S>,
        path: &str,
    ) {
        let Some(group_id) = group_of(path) else {
            println!("mediator: no device group in the path");
            return;
        };
        let hello = ServerHello {
            version: 0,
            esk: crate::directory::libthreema_public(&ClientKey::random()).to_vec(),
            challenge: rand::random::<[u8; 32]>().to_vec(),
        };
        if socket
            .send(Message::binary(datagram(
                to_device::SERVER_HELLO,
                &hello.encode_to_vec(),
            )))
            .await
            .is_err()
        {
            return;
        }
        let hello = loop {
            match socket.next().await {
                Some(Ok(Message::Binary(data)))
                    if data.len() >= 4 && data[0] == from_device::CLIENT_HELLO =>
                {
                    match ClientHello::decode(&data[4..]) {
                        Ok(hello) => break hello,
                        Err(_) => return,
                    }
                }
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                _ => return,
            }
        };
        let device_id = hello.device_id;

        let (tx, mut rx) = mpsc::unbounded_channel::<Out>();
        let serial = {
            let mut next = self.next_serial.lock().expect("serial");
            *next += 1;
            *next
        };
        let admitted = self.with_group(&group_id, |group| {
            let exists = group.devices.contains_key(&device_id);
            let state = if exists {
                DeviceSlotState::Existing
            } else {
                DeviceSlotState::New
            };
            if hello.expected_device_slot_state != state as i32 {
                return Err(SLOT_MISMATCH);
            }
            if !exists && group.devices.len() >= MAX_DEVICE_SLOTS {
                let least_recent = group
                    .devices
                    .iter()
                    .filter(|(_, device)| device.connection.is_none())
                    .min_by_key(|(_, device)| device.saved.last_disconnect_at)
                    .map(|(id, _)| *id);
                let drops = hello.device_slots_exhausted_policy
                    == protobuf::client_hello::DeviceSlotsExhaustedPolicy::DropLeastRecent as i32;
                match least_recent {
                    Some(least_recent) if drops => {
                        group.devices.remove(&least_recent);
                    }
                    _ => return Err(SLOT_MISMATCH),
                }
            }
            let device = group.devices.entry(device_id).or_insert_with(|| Device {
                saved: SavedDevice::default(),
                connection: None,
                queue: VecDeque::new(),
                next_reflect_id: 1,
            });
            device.saved.info = BASE64.encode(&hello.encrypted_device_info);
            device.saved.policy = hello.device_slot_expiration_policy;
            if let Some(old) = device.connection.take() {
                let _ = old
                    .tx
                    .send(Out::Close(1000, "Another connection of this device"));
            }
            device.connection = Some(Connection {
                serial,
                since: now_ms(),
                tx: tx.clone(),
            });
            let info = ServerInfo {
                current_time: now_ms(),
                max_device_slots: u32::try_from(MAX_DEVICE_SLOTS).expect("small"),
                device_slot_state: state as i32,
                encrypted_shared_device_data: group.shared_data.clone(),
                reflection_queue_length: u32::try_from(device.queue.len()).unwrap_or(u32::MAX),
            };
            let _ = tx.send(Out::Datagram(datagram(
                to_device::SERVER_INFO,
                &info.encode_to_vec(),
            )));
            for reflected in &device.queue {
                let _ = tx.send(Out::Datagram(reflected.datagram.clone()));
            }
            let _ = tx.send(Out::Datagram(datagram(
                to_device::REFLECTION_QUEUE_DRY,
                &[],
            )));
            group.elect();
            self.save(&group_id, group);
            Ok(state)
        });
        match admitted {
            Ok(state) => println!(
                "mediator: device {device_id:016x} in group {}… ({})",
                &HEXLOWER.encode(&group_id)[..8],
                if state == DeviceSlotState::New {
                    "new"
                } else {
                    "existing"
                }
            ),
            Err(code) => {
                println!("mediator: device {device_id:016x} refused ({code})");
                let _ = socket
                    .send(Message::Close(Some(CloseFrame {
                        code: CloseCode::from(code),
                        reason: "Device slot state mismatch".into(),
                    })))
                    .await;
                return;
            }
        }

        // The device's chat server connection, proxied.
        let (csp, ours) = tokio::io::duplex(1 << 16);
        let chat = Arc::clone(&self.chat);
        let chatting = tokio::spawn(async move {
            let _ = chat.serve(csp, true).await;
        });
        let (mut from_chat, mut to_chat) = tokio::io::split(ours);
        let proxy_tx = tx.clone();
        let proxying = tokio::spawn(async move {
            let mut buffer = vec![0; 1 << 15];
            while let Ok(read) = from_chat.read(&mut buffer).await {
                if read == 0 {
                    break;
                }
                let _ = proxy_tx.send(Out::Datagram(datagram(to_device::PROXY, &buffer[..read])));
            }
        });

        loop {
            tokio::select! {
                out = rx.recv() => match out {
                    Some(Out::Datagram(data)) => {
                        if socket.send(Message::binary(data)).await.is_err() {
                            break;
                        }
                    }
                    Some(Out::Close(code, reason)) => {
                        let _ = socket.send(Message::Close(Some(CloseFrame {
                            code: CloseCode::from(code),
                            reason: reason.into(),
                        }))).await;
                        break;
                    }
                    None => break,
                },
                incoming = socket.next() => match incoming {
                    Some(Ok(Message::Binary(data))) if data.len() >= 4 => {
                        if data[0] == from_device::PROXY {
                            if to_chat.write_all(&data[4..]).await.is_err() {
                                break;
                            }
                        } else {
                            self.handle(&group_id, device_id, data[0], &data[4..]);
                        }
                    }
                    Some(Ok(Message::Ping(_) | Message::Pong(_) | Message::Binary(_) | Message::Text(_) | Message::Frame(_))) => {}
                    Some(Ok(Message::Close(_)) | Err(_)) | None => break,
                },
            }
        }

        chatting.abort();
        proxying.abort();
        self.with_group(&group_id, |group| {
            if let Some(device) = group.devices.get_mut(&device_id)
                && device
                    .connection
                    .as_ref()
                    .is_some_and(|c| c.serial == serial)
            {
                device.connection = None;
                device.saved.last_disconnect_at = now_ms();
            }
            group.end_transaction_of(device_id);
            group.elect();
            self.save(&group_id, group);
        });
        println!("mediator: device {device_id:016x} left");
    }

    fn handle(&self, group_id: &[u8; 32], device_id: u64, kind: u8, body: &[u8]) {
        self.with_group(group_id, |group| match kind {
            from_device::GET_DEVICES_INFO => {
                let info = DevicesInfo {
                    augmented_device_info: group
                        .devices
                        .iter()
                        .map(|(id, device)| {
                            let connection_state = match &device.connection {
                                Some(connection) => {
                                    ConnectionState::ConnectedSince(connection.since)
                                }
                                None => ConnectionState::LastDisconnectAt(
                                    device.saved.last_disconnect_at,
                                ),
                            };
                            (
                                *id,
                                AugmentedDeviceInfo {
                                    encrypted_device_info: BASE64
                                        .decode(device.saved.info.as_bytes())
                                        .unwrap_or_default(),
                                    connection_state: Some(connection_state),
                                    device_slot_expiration_policy: device.saved.policy,
                                },
                            )
                        })
                        .collect(),
                };
                group.send(
                    device_id,
                    Out::Datagram(datagram(to_device::DEVICES_INFO, &info.encode_to_vec())),
                );
            }
            from_device::DROP_DEVICE => {
                let Ok(drop) = protobuf::DropDevice::decode(body) else {
                    return;
                };
                let ack = protobuf::DropDeviceAck {
                    device_id: drop.device_id,
                }
                .encode_to_vec();
                group.send(
                    device_id,
                    Out::Datagram(datagram(to_device::DROP_DEVICE_ACK, &ack)),
                );
                if let Some(dropped) = group.devices.remove(&drop.device_id) {
                    println!(
                        "mediator: device {:016x} dropped by {device_id:016x}",
                        drop.device_id
                    );
                    if let Some(connection) = dropped.connection {
                        let code = if drop.device_id == device_id {
                            1000
                        } else {
                            DROPPED
                        };
                        let _ = connection
                            .tx
                            .send(Out::Close(code, "Dropped by another device"));
                    }
                    if group
                        .transaction
                        .as_ref()
                        .is_some_and(|(holder, _)| *holder == drop.device_id)
                    {
                        group.transaction = None;
                    }
                }
                group.elect();
                self.save(group_id, group);
            }
            from_device::SET_SHARED_DEVICE_DATA => {
                if let Ok(data) = protobuf::SetSharedDeviceData::decode(body) {
                    group.shared_data = data.encrypted_shared_device_data;
                    self.save(group_id, group);
                }
            }
            from_device::BEGIN_TRANSACTION => {
                let Ok(begin) = protobuf::BeginTransaction::decode(body) else {
                    return;
                };
                match &group.transaction {
                    Some((holder, scope)) if *holder != device_id => {
                        let rejected = protobuf::TransactionRejected {
                            device_id: *holder,
                            encrypted_scope: scope.clone(),
                        }
                        .encode_to_vec();
                        group.send(
                            device_id,
                            Out::Datagram(datagram(to_device::TRANSACTION_REJECTED, &rejected)),
                        );
                    }
                    _ => {
                        group.transaction = Some((device_id, begin.encrypted_scope));
                        group.send(
                            device_id,
                            Out::Datagram(datagram(to_device::BEGIN_TRANSACTION_ACK, &[])),
                        );
                    }
                }
            }
            from_device::COMMIT_TRANSACTION => {
                group.send(
                    device_id,
                    Out::Datagram(datagram(to_device::COMMIT_TRANSACTION_ACK, &[])),
                );
                group.end_transaction_of(device_id);
            }
            from_device::REFLECT if body.len() >= 8 => {
                let header = usize::from(body[0]).max(8).min(body.len());
                let flags = u16::from_le_bytes([body[2], body[3]]);
                let reflect_id = u32::from_le_bytes([body[4], body[5], body[6], body[7]]);
                let envelope = &body[header..];
                let timestamp = now_ms();
                let others: Vec<u64> = group
                    .devices
                    .keys()
                    .copied()
                    .filter(|id| *id != device_id)
                    .collect();
                for other in others {
                    let device = group.devices.get_mut(&other).expect("listed");
                    if flags & EPHEMERAL != 0 && device.connection.is_none() {
                        continue;
                    }
                    let id = device.next_reflect_id;
                    device.next_reflect_id = device.next_reflect_id.wrapping_add(1);
                    let mut reflected = vec![16, 0];
                    reflected.extend_from_slice(&flags.to_le_bytes());
                    reflected.extend_from_slice(&id.to_le_bytes());
                    reflected.extend_from_slice(&timestamp.to_le_bytes());
                    reflected.extend_from_slice(envelope);
                    let data = datagram(to_device::REFLECTED, &reflected);
                    if let Some(connection) = &device.connection {
                        let _ = connection.tx.send(Out::Datagram(data.clone()));
                    }
                    if flags & EPHEMERAL == 0 {
                        device.queue.push_back(Reflected { id, datagram: data });
                    }
                }
                let mut ack = vec![0; 4];
                ack.extend_from_slice(&reflect_id.to_le_bytes());
                ack.extend_from_slice(&timestamp.to_le_bytes());
                group.send(
                    device_id,
                    Out::Datagram(datagram(to_device::REFLECT_ACK, &ack)),
                );
            }
            from_device::REFLECTED_ACK if body.len() >= 8 => {
                let id = u32::from_le_bytes([body[4], body[5], body[6], body[7]]);
                if let Some(device) = group.devices.get_mut(&device_id) {
                    device.queue.retain(|reflected| reflected.id != id);
                }
            }
            _ => println!("mediator: payload 0x{kind:02x} not handled"),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_group_is_found_in_the_path() {
        let info = ClientUrlInfo {
            device_group_id: vec![0x4d; 32],
            server_group: "01".into(),
        };
        let path = format!("/4d/{}", HEXLOWER.encode(&info.encode_to_vec()));
        assert_eq!(group_of(&path), Some([0x4d; 32]));
        assert_eq!(group_of("/4d/"), None);
    }
}
