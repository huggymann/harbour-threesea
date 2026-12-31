// SPDX-License-Identifier: AGPL-3.0-only
//! Device linking as the new device (Threesea D, ADR 0042): what the existing device sends after
//! the user confirmed the emojis, checked and written into our empty store.
//!
//! The counterpart of `join.rs` (what we send as the existing device). Protocol:
//! `md-d2d-join.proto`; behaviour after Threema for Desktop's `dom/backend/join.ts`
//! (docs/protocol-notes.md, "Joining as the new device"). The flow:
//!
//! 1. `rendezvous::JoinRequest::new()`, its `code` shown as a QR code;
//!    `RendezvousLink::initiate` waits until the existing device scanned it and nominated the
//!    path; both show the emojis of `RendezvousLink::emoji_indices`.
//! 2. [`receive`]: `Begin` (the user confirmed on the existing device), the pictures as
//!    `common.BlobData`, then `EssentialData`.
//! 3. [`apply`] into the store.
//! 4. Connect through the mediator (the store's multi-device properties say not registered yet:
//!    expected slot state `NEW`); once the mediator took us, [`registered_message`] goes back and
//!    the rendezvous link closes.
//!
//! Distribution lists, Threema Work credentials and MDM parameters are not taken: Android sends
//! no lists, and we are no Work client. Messages from before the linking stay on the existing
//! device (there is no history in the protocol Android 6.6.1 speaks).

use std::collections::HashMap;

use libthreema::{
    common::ThreemaId,
    protobuf::{
        common::{DeltaImage, delta_image},
        d2d::{
            ContactSync, GroupSync, SettingsSync, UserProfileSync, contact_sync, group_sync,
            settings_sync, user_profile_sync,
        },
        d2d_join::{EdToNd, EssentialData, NdToEd, Registered, ed_to_nd, nd_to_ed},
    },
};
use prost::Message as _;
use zeroize::{Zeroize as _, Zeroizing};

use crate::{
    media::MediaStore,
    multidevice::Properties,
    profile_pictures::{OWN_PICTURE, contact_picture_name},
    rendezvous::{LinkError, RendezvousLink},
    store::{Store, StoreError, StoredIdentity, keys},
};

/// The most picture data we keep while the essential data is on its way (Android sends each
/// picture at most once, JPEG, about 512 px).
const MAX_BLOB_BYTES: usize = 64 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum JoinError {
    #[error("{0}")]
    Link(#[from] LinkError),
    /// The existing device sent something the protocol doesn't allow here, or data we can't use.
    #[error("join protocol: {0}")]
    Protocol(&'static str),
    /// This device has an ID already: joining is for an empty one.
    #[error("this device has an ID already")]
    NotEmpty,
    #[error("{0}")]
    Store(#[from] StoreError),
    #[error("picture: {0}")]
    Picture(String),
}

/// What the existing device sent: the essential data and the pictures it refers to by blob id.
pub struct Received {
    essential: EssentialData,
    blobs: HashMap<Vec<u8>, Zeroizing<Vec<u8>>>,
}

impl Drop for Received {
    fn drop(&mut self) {
        if let Some(identity) = &mut self.essential.identity_data {
            identity.ck.zeroize();
        }
        if let Some(group) = &mut self.essential.device_group_data {
            group.dgk.zeroize();
        }
    }
}

impl Received {
    /// The Threema ID that joins, for the UI's "linked as …".
    #[must_use]
    pub fn identity(&self) -> &str {
        self.essential
            .identity_data
            .as_ref()
            .map_or("", |identity| identity.identity.as_str())
    }
}

fn decode(data: &[u8]) -> Result<ed_to_nd::Content, JoinError> {
    EdToNd::decode(data)
        .ok()
        .and_then(|message| message.content)
        .ok_or(JoinError::Protocol("not an EdToNd message"))
}

/// Wait for `Begin` (the user confirmed the emojis on the existing device), then take the
/// pictures and the essential data. Checked before it returns.
pub async fn receive(link: &mut RendezvousLink) -> Result<Received, JoinError> {
    let first = Zeroizing::new(link.receive().await?);
    if !matches!(decode(&first)?, ed_to_nd::Content::Begin(_)) {
        return Err(JoinError::Protocol("no Begin first"));
    }
    let mut blobs = HashMap::new();
    let mut blob_bytes = 0_usize;
    loop {
        let data = Zeroizing::new(link.receive().await?);
        match decode(&data)? {
            ed_to_nd::Content::Begin(_) => return Err(JoinError::Protocol("Begin again")),
            ed_to_nd::Content::BlobData(blob) => {
                blob_bytes = blob_bytes.saturating_add(blob.data.len());
                if blob_bytes > MAX_BLOB_BYTES {
                    return Err(JoinError::Protocol("too much picture data"));
                }
                blobs.insert(blob.id, Zeroizing::new(blob.data));
            }
            ed_to_nd::Content::EssentialData(essential) => {
                let received = Received { essential, blobs };
                check(&received.essential)?;
                return Ok(received);
            }
        }
    }
}

/// What can't be done without: a valid ID with its key and server group, the device group key.
fn check(essential: &EssentialData) -> Result<(), JoinError> {
    let identity = essential
        .identity_data
        .as_ref()
        .ok_or(JoinError::Protocol("no identity"))?;
    if identity.identity.parse::<ThreemaId>().is_err() {
        return Err(JoinError::Protocol("not a Threema ID"));
    }
    if identity.ck.len() != 32 {
        return Err(JoinError::Protocol("client key"));
    }
    if identity.csp_server_group.is_empty() {
        return Err(JoinError::Protocol("no server group"));
    }
    if essential
        .device_group_data
        .as_ref()
        .is_none_or(|group| group.dgk.len() != 32)
    {
        return Err(JoinError::Protocol("device group key"));
    }
    Ok(())
}

/// `d2d_join.NdToEd { registered }`: the mediator took us, the existing device may let go.
#[must_use]
pub fn registered_message() -> Vec<u8> {
    NdToEd {
        content: Some(nd_to_ed::Content::Registered(Registered {})),
    }
    .encode_to_vec()
}

/// Write what the existing device sent into our store, which must not have an ID yet. Pictures
/// go through the same steps as synced ones fetched from the blob mirror, but from the data
/// that came along. Returns the ID that joined.
pub fn apply(store: &Store, media: &MediaStore, received: Received) -> Result<String, JoinError> {
    if store.identity()?.is_some() {
        return Err(JoinError::NotEmpty);
    }
    let essential = &received.essential;
    let (Some(identity), Some(group)) = (&essential.identity_data, &essential.device_group_data)
    else {
        return Err(JoinError::Protocol("checked data missing"));
    };
    let threema_id = identity.identity.clone();
    let mut client_key = Zeroizing::new([0_u8; 32]);
    client_key.copy_from_slice(&identity.ck);
    let mut dgk = Zeroizing::new([0_u8; 32]);
    dgk.copy_from_slice(&group.dgk);

    let step = store.step()?;
    store.set_identity(&StoredIdentity {
        threema_id: threema_id.clone(),
        client_key,
        server_group: identity.csp_server_group.clone(),
    })?;
    // All devices of the group log in to the chat server with the same cookie.
    if identity.csp_device_cookie.len() == 16 {
        let hex = data_encoding::HEXLOWER.encode(&identity.csp_device_cookie);
        store.set_setting(keys::DEVICE_COOKIE, &hex)?;
    }
    store.set_multi_device(Some(&Properties::joined(&dgk)))?;
    store.set_setting(
        crate::multidevice::SETTING_DEVICE_LABEL,
        crate::multidevice::JOINED_DEVICE_LABEL,
    )?;
    let hashed = |nonces: &[Vec<u8>]| -> Vec<[u8; 32]> {
        nonces
            .iter()
            .filter_map(|nonce| <[u8; 32]>::try_from(nonce.as_slice()).ok())
            .collect()
    };
    store.add_hashed_nonces(false, &hashed(&essential.csp_hashed_nonces))?;
    store.add_hashed_nonces(true, &hashed(&essential.d2d_hashed_nonces))?;

    // The rest as the sync messages another device would reflect: the same checks and steps.
    // Pictures that came along are taken out first and stored from their data below; one that
    // didn't stays in the message and is fetched from the blob mirror like any synced picture.
    let mut events = Vec::new();
    let mut pictures = Vec::new();
    let mut came_along = |target: String, delta: &mut Option<DeltaImage>| {
        if let Some(DeltaImage {
            image: Some(delta_image::Image::Updated(image)),
        }) = delta
            && let Some(blob) = &image.blob
            && received.blobs.contains_key(&blob.id)
        {
            pictures.push((target, blob.id.clone()));
            *delta = None;
        }
    };
    if let Some(settings) = essential.settings.clone() {
        crate::sync::settings_sync(
            store,
            SettingsSync {
                action: Some(settings_sync::Action::Update(settings_sync::Update {
                    settings: Some(settings),
                })),
            },
            &mut events,
        )?;
    }
    if let Some(mut profile) = essential.user_profile.clone() {
        came_along(OWN_PICTURE.to_owned(), &mut profile.profile_picture);
        crate::sync::user_profile_sync(
            store,
            UserProfileSync {
                action: Some(user_profile_sync::Action::Update(
                    user_profile_sync::Update {
                        user_profile: Some(profile),
                    },
                )),
            },
            &mut events,
        )?;
    }
    // Contacts before groups: a group's members are contacts.
    let mut left_out = 0_u32;
    for augmented in &essential.contacts {
        let Some(mut contact) = augmented.contact.clone() else {
            continue;
        };
        let identity = contact.identity.clone();
        came_along(
            contact_picture_name(&identity),
            &mut contact.contact_defined_profile_picture,
        );
        crate::sync::contact_sync(
            store,
            ContactSync {
                action: Some(contact_sync::Action::Create(contact_sync::Create {
                    contact: Some(contact),
                })),
            },
            &mut events,
        )?;
        if store.contact(&identity)?.is_none() {
            left_out += 1;
        }
    }
    for augmented in &essential.groups {
        let Some(mut group) = augmented.group.clone() else {
            continue;
        };
        if let Some((key, _)) = crate::sync::group_key(group.group_identity.as_ref()) {
            came_along(key, &mut group.profile_picture);
        }
        crate::sync::group_sync(
            store,
            &threema_id,
            GroupSync {
                action: Some(group_sync::Action::Create(group_sync::Create {
                    group: Some(group),
                })),
            },
            &mut events,
        )?;
    }
    if left_out > 0 {
        tracing::warn!(
            count = left_out,
            "the join left out some of what it was sent"
        );
    }
    step.commit()?;

    // The pictures that came along, through the steps of a synced one fetched from the mirror.
    for (target, id) in pictures {
        let Some(data) = received.blobs.get(&id) else {
            continue;
        };
        // A group or contact the steps above didn't take has no place for it.
        let has_place = if target == OWN_PICTURE {
            true
        } else if let Some(identity) = target.strip_prefix("contact:") {
            store.contact(identity)?.is_some()
        } else {
            store.group(&target)?.is_some()
        };
        if !has_place {
            continue;
        }
        store.set_synced_picture(&target, None)?;
        let Some((_, generation)) = store.synced_picture(&target)? else {
            continue;
        };
        crate::app_multidevice::store_synced_picture(
            store,
            media,
            &target,
            Some(&data[..]),
            generation,
        )
        .map_err(|error| JoinError::Picture(error.to_string()))?;
    }
    Ok(threema_id)
}

#[cfg(test)]
mod tests {
    use libthreema::common::{GroupIdentity, ThreemaId};

    use super::*;

    const USER: &str = "USER0001";
    const FRIEND: &str = "FRIEND01";

    struct Device {
        _dir: tempfile::TempDir,
        store: Store,
        media: MediaStore,
    }

    fn device() -> Device {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("db"), &[2; 32]).unwrap();
        let media = MediaStore::open(dir.path(), &[5; 32]).unwrap();
        Device {
            _dir: dir,
            store,
            media,
        }
    }

    /// An existing device with an ID, a contact with a picture, a group with a picture, a
    /// nickname, a setting and an own picture.
    fn existing() -> Device {
        let ed = device();
        let store = &ed.store;
        store
            .set_identity(&StoredIdentity {
                threema_id: USER.into(),
                client_key: Zeroizing::new([9; 32]),
                server_group: "01".into(),
            })
            .unwrap();
        store
            .set_setting(keys::DEVICE_COOKIE, &"ab".repeat(16))
            .unwrap();
        store.set_setting(keys::NICKNAME, "Me").unwrap();
        let app = crate::safe::backup::Settings {
            read_receipts: false,
            block_unknown: true,
            ..crate::safe::backup::Settings::default()
        };
        store
            .set_setting(keys::APP_SETTINGS, &serde_json::to_string(&app).unwrap())
            .unwrap();
        let mut friend = crate::contacts::test_contact(FRIEND);
        friend.first_name = Some("Fr".into());
        store.upsert_contact(&friend).unwrap();
        ed.media
            .write_picture(&contact_picture_name(FRIEND), b"friend-jpeg")
            .unwrap();
        ed.media.write_picture(OWN_PICTURE, b"own-jpeg").unwrap();
        let identity = GroupIdentity {
            creator_identity: ThreemaId::try_from(USER).unwrap(),
            group_id: 77,
        };
        let group = crate::groups::Group {
            key: crate::groups::key(&identity),
            identity,
            name: "Team".into(),
            members: vec![USER.into(), FRIEND.into()],
            left: false,
            created_at: 1,
            picture: None,
            picture_version: 1,
        };
        store.upsert_group(&group).unwrap();
        ed.media.write_picture(&group.key, b"group-jpeg").unwrap();
        store.add_nonces(&[&[1; 24]]).unwrap();
        ed
    }

    /// The whole linking between our existing device and our new device, over the relay: what
    /// the existing device holds arrives, the secrets included, and the new device is ready to
    /// register with the mediator.
    #[tokio::test(flavor = "current_thread")]
    async fn a_new_device_takes_what_the_existing_device_sends() {
        let ed = existing();
        let nd = device();
        let dgk = [6_u8; 32];
        let (ours, theirs) = crate::websocket::loopback().await;
        let ak = [3_u8; 32];
        let (existing_link, new_link) = tokio::join!(
            RendezvousLink::over(ours, ak, 1),
            RendezvousLink::over_as_rid(theirs, &ak, 1)
        );
        let (mut existing_link, mut new_link) = (existing_link.unwrap(), new_link.unwrap());

        let data = crate::join::collect(&ed.store, &ed.media, &dgk).unwrap();
        let (sent, received) = tokio::join!(
            async {
                existing_link.send(crate::join::begin_message()).await?;
                for blob in data.blobs {
                    existing_link.send(blob.to_vec()).await?;
                }
                existing_link.send(data.essential_data.to_vec()).await
            },
            receive(&mut new_link)
        );
        sent.unwrap();
        let received = received.unwrap();
        assert_eq!(received.identity(), USER);
        assert_eq!(apply(&nd.store, &nd.media, received).unwrap(), USER);

        let identity = nd.store.identity().unwrap().unwrap();
        assert_eq!(identity.threema_id, USER);
        assert_eq!(*identity.client_key, [9; 32]);
        assert_eq!(identity.server_group, "01");
        assert_eq!(
            nd.store.setting(keys::DEVICE_COOKIE).unwrap().unwrap(),
            "ab".repeat(16)
        );
        let properties = nd.store.multi_device().unwrap().unwrap();
        assert_eq!(*properties.dgk().unwrap(), dgk);
        assert!(!properties.registered, "the mediator doesn't know us yet");
        assert_eq!(
            nd.store
                .setting(crate::multidevice::SETTING_DEVICE_LABEL)
                .unwrap()
                .unwrap(),
            "Threesail D (Sailfish OS)"
        );
        assert_eq!(nd.store.setting(keys::NICKNAME).unwrap().unwrap(), "Me");
        let app: crate::safe::backup::Settings =
            serde_json::from_str(&nd.store.setting(keys::APP_SETTINGS).unwrap().unwrap()).unwrap();
        assert!(!app.read_receipts);
        assert!(app.block_unknown);
        let friend = nd.store.contact(FRIEND).unwrap().unwrap();
        assert_eq!(friend.first_name.as_deref(), Some("Fr"));
        let groups = nd.store.groups().unwrap();
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].name, "Team");
        assert!(groups[0].members.iter().any(|m| m == FRIEND));
        assert!(groups[0].picture_version != 0);
        assert_eq!(
            nd.media
                .read_picture(&contact_picture_name(FRIEND))
                .unwrap()
                .unwrap()
                .as_slice(),
            b"friend-jpeg"
        );
        assert_eq!(
            nd.media
                .read_picture(OWN_PICTURE)
                .unwrap()
                .unwrap()
                .as_slice(),
            b"own-jpeg"
        );
        assert_eq!(
            nd.media
                .read_picture(&groups[0].key)
                .unwrap()
                .unwrap()
                .as_slice(),
            b"group-jpeg"
        );
        assert!(
            nd.store
                .has_nonce(&crate::messages::hash_nonce(USER, &[1; 24]))
                .unwrap(),
            "the nonces the ID used can't be used again"
        );
        assert!(
            nd.store.due_synced_pictures().unwrap().is_empty(),
            "nothing left to fetch from the mirror"
        );

        // Registered with the mediator: the existing device hears it.
        new_link.send(registered_message()).await.unwrap();
        assert!(crate::join::is_registered(
            &existing_link.receive().await.unwrap()
        ));
    }

    /// Joining fills an empty device only.
    #[tokio::test(flavor = "current_thread")]
    async fn a_device_with_an_id_is_not_joined() {
        let ed = existing();
        let (ours, theirs) = crate::websocket::loopback().await;
        let (existing_link, new_link) = tokio::join!(
            RendezvousLink::over(ours, [3; 32], 1),
            RendezvousLink::over_as_rid(theirs, &[3; 32], 1)
        );
        let (mut existing_link, mut new_link) = (existing_link.unwrap(), new_link.unwrap());
        let data = crate::join::collect(&ed.store, &ed.media, &[6; 32]).unwrap();
        let (_, received) = tokio::join!(
            async {
                existing_link.send(crate::join::begin_message()).await?;
                for blob in data.blobs {
                    existing_link.send(blob.to_vec()).await?;
                }
                existing_link.send(data.essential_data.to_vec()).await
            },
            receive(&mut new_link)
        );
        // The existing device itself has an ID.
        assert!(matches!(
            apply(&ed.store, &ed.media, received.unwrap()),
            Err(JoinError::NotEmpty)
        ));
    }

    /// Essential data before `Begin` (the user never confirmed) ends the joining.
    #[tokio::test(flavor = "current_thread")]
    async fn nothing_is_taken_without_begin() {
        let ed = existing();
        let (ours, theirs) = crate::websocket::loopback().await;
        let (existing_link, new_link) = tokio::join!(
            RendezvousLink::over(ours, [3; 32], 1),
            RendezvousLink::over_as_rid(theirs, &[3; 32], 1)
        );
        let (mut existing_link, mut new_link) = (existing_link.unwrap(), new_link.unwrap());
        let data = crate::join::collect(&ed.store, &ed.media, &[6; 32]).unwrap();
        let (_, received) = tokio::join!(
            existing_link.send(data.essential_data.to_vec()),
            receive(&mut new_link)
        );
        assert!(matches!(received, Err(JoinError::Protocol(_))));
    }

    #[test]
    fn checks_what_cant_be_done_without() {
        use libthreema::protobuf::d2d_join::essential_data::{DeviceGroupData, IdentityData};
        let good = || EssentialData {
            identity_data: Some(IdentityData {
                identity: USER.into(),
                ck: vec![1; 32],
                csp_device_cookie: vec![2; 16],
                csp_server_group: "01".into(),
            }),
            device_group_data: Some(DeviceGroupData { dgk: vec![3; 32] }),
            ..EssentialData::default()
        };
        assert!(check(&good()).is_ok());
        let mut bad = good();
        bad.identity_data.as_mut().unwrap().identity = "nope".into();
        assert!(check(&bad).is_err());
        let mut bad = good();
        bad.identity_data.as_mut().unwrap().ck = vec![1; 31];
        assert!(check(&bad).is_err());
        let mut bad = good();
        bad.identity_data.as_mut().unwrap().csp_server_group.clear();
        assert!(check(&bad).is_err());
        let mut bad = good();
        bad.device_group_data = None;
        assert!(check(&bad).is_err());
    }
}
