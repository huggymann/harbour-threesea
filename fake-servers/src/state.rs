// SPDX-License-Identifier: AGPL-3.0-only
//! What the fake keeps across its restarts, in `state.json` in its folder: the IDs it has made and
//! the device groups with their devices, so a linked device is still in its group after a restart.
//! Messages waiting and reflections are not kept (as if the server had lost them); blobs are
//! files of their own (`blobs/`).

use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    sync::Mutex,
};

use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
pub struct Identity {
    /// Base64.
    #[serde(rename = "publicKey")]
    pub public_key: String,
    #[serde(rename = "featureMask", default)]
    pub feature_mask: u64,
    #[serde(rename = "serverGroup")]
    pub server_group: String,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct SavedDevice {
    /// Base64: the device info, as encrypted by the device group (opaque to the server).
    pub info: String,
    pub policy: i32,
    #[serde(default)]
    pub last_disconnect_at: u64,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct SavedGroup {
    /// Device id → device.
    pub devices: BTreeMap<u64, SavedDevice>,
    /// Base64.
    #[serde(default)]
    pub shared_data: String,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Saved {
    pub identities: BTreeMap<String, Identity>,
    /// Device group id (hex) → group.
    pub groups: BTreeMap<String, SavedGroup>,
}

pub struct State {
    file: PathBuf,
    pub saved: Mutex<Saved>,
}

impl State {
    pub fn load(dir: &Path) -> io::Result<Self> {
        let file = dir.join("state.json");
        let saved = match fs::read(&file) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(io::Error::other)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => Saved::default(),
            Err(error) => return Err(error),
        };
        Ok(Self {
            file,
            saved: Mutex::new(saved),
        })
    }

    /// Runs `change` on what is kept and writes it out.
    pub fn change<T>(&self, change: impl FnOnce(&mut Saved) -> T) -> T {
        let mut saved = self.saved.lock().expect("state");
        let result = change(&mut saved);
        let json = serde_json::to_vec_pretty(&*saved).expect("state as JSON");
        let temporary = self.file.with_extension("json.new");
        if let Err(error) =
            fs::write(&temporary, json).and_then(|()| fs::rename(&temporary, &self.file))
        {
            eprintln!("could not save the state: {error}");
        }
        result
    }

    pub fn read<T>(&self, read: impl FnOnce(&Saved) -> T) -> T {
        read(&self.saved.lock().expect("state"))
    }
}
