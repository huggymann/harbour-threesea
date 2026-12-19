// SPDX-License-Identifier: GPL-3.0-only
//! The command table and the state behind it: the one place the bridge's JSON requests are
//! turned into work. Phase 0 answers `status` and `settings`; later phases add the rest of the
//! commands in the plan (auth, catalog, playback, offline) as their modules land.

use std::{path::PathBuf, sync::Arc};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::error::{Error, ErrorKind, Result};

/// What the bridge passes to [`crate::runtime::CoreHandle::start`] (`docs/ffi.md`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StartConfig {
    /// The app's own data directory (`/home/<user>/.local/share/harbour-spotime`).
    pub data_dir: PathBuf,
    /// The app's version, for `status`.
    pub app_version: Option<String>,
    /// The UI's language tag (`en_GB`, `de`), for Spotify's own language preference.
    pub language: Option<String>,
    /// `debug`, `info`, `warn` (the default) or `error`.
    pub log_level: Option<String>,
    /// The Full flavour, where Secrets and the offline store exist (ADR 0006).
    pub full: Option<bool>,
}

/// The commands the UI and the bridge send. The field names are the JSON argument names, so no
/// argument may be called `id` or `cmd` (`docs/ffi.md`). Phase 0: `status`, `settings`.
#[derive(Debug, Deserialize)]
#[serde(tag = "cmd", rename_all = "camelCase")]
pub enum Command {
    /// What the core is doing, for the UI's start-up and for a reconnect.
    Status,
    /// The settings the core acts on (bitrate, offline limits); `set` changes some.
    Settings {
        #[serde(default)]
        set: Option<SettingsUpdate>,
    },
}

/// What `settings` may change. Fields left out stay as they are.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SettingsUpdate {
    /// The stream's bitrate in kbit/s: 96, 160 (the default) or 320 (Premium).
    pub bitrate: Option<u32>,
    /// The offline store's limit in MiB.
    pub offline_limit_mib: Option<u32>,
}

/// The settings as the UI sees them.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub bitrate: u32,
    pub offline_limit_mib: u32,
    /// Whether the offline store exists here (Full with Secrets: ADR 0006).
    pub offline_available: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            bitrate: 160,
            offline_limit_mib: 4096,
            offline_available: false,
        }
    }
}

/// The core's state for the command loop.
pub struct App {
    config: StartConfig,
    settings: Settings,
}

impl App {
    /// Open the app: the data directory must be there (the bridge creates it before starting the
    /// core, `docs/ffi.md`); a store that can't be opened is a `storeUnreadable` fatal.
    pub fn open(config: StartConfig) -> Result<Self> {
        std::fs::create_dir_all(&config.data_dir).map_err(|error| {
            Error::with_code(
                ErrorKind::Internal,
                format!("os {}", error.raw_os_error().unwrap_or(0)),
            )
        })?;
        let full = config.full.unwrap_or(false);
        Ok(Self {
            settings: Settings {
                offline_available: full,
                ..Settings::default()
            },
            config,
        })
    }

    /// Handle one request: its reply as JSON (the caller adds nothing else).
    pub fn handle(&mut self, request: &str) -> Value {
        let object: Map<String, Value> = match serde_json::from_str(request) {
            Ok(Value::Object(object)) => object,
            _ => {
                return reply(
                    None,
                    Err(Error::with_code(ErrorKind::InvalidRequest, "not an object")),
                );
            }
        };
        let id = object.get("id").cloned();
        let id = id.filter(|value| value.is_number() || value.is_string());
        let command: Command = match serde_json::from_value(Value::Object(object)) {
            Ok(command) => command,
            Err(_) => {
                return reply(id, Err(Error::new(ErrorKind::InvalidRequest)));
            }
        };
        let result = match command {
            Command::Status => self.status(),
            Command::Settings { set } => self.settings(set),
        };
        reply(id, result)
    }

    fn status(&self) -> Result<Value> {
        Ok(json!({
            "version": crate::VERSION,
            "appVersion": self.config.app_version,
            "state": "idle",
            "full": self.config.full.unwrap_or(false),
        }))
    }

    fn settings(&mut self, set: Option<SettingsUpdate>) -> Result<Value> {
        if let Some(set) = set {
            if let Some(bitrate) = set.bitrate {
                if ![96, 160, 320].contains(&bitrate) {
                    return Err(Error::with_code(ErrorKind::InvalidRequest, "bitrate"));
                }
                self.settings.bitrate = bitrate;
            }
            if let Some(limit) = set.offline_limit_mib {
                self.settings.offline_limit_mib = limit.clamp(256, 32_768);
            }
        }
        Ok(serde_json::to_value(&self.settings).unwrap_or(Value::Null))
    }
}

/// A reply: `{"reply": id, "ok": true, "result": …}` or `{"reply": id, "ok": false, "error": …}`.
fn reply(id: Option<Value>, result: Result<Value>) -> Value {
    let mut object = Map::new();
    if let Some(id) = id {
        object.insert("reply".into(), id);
    }
    match result {
        Ok(result) => {
            object.insert("ok".into(), Value::Bool(true));
            object.insert("result".into(), result);
        }
        Err(error) => {
            object.insert("ok".into(), Value::Bool(false));
            object.insert("error".into(), error.to_json());
        }
    }
    Value::Object(object)
}

/// The `App` behind a lock, shared with the runtime's handle for commands that run beside the
/// loop (ADR 0028's shape from Threesea). Phase 0 only runs commands on the loop.
pub type Shared = Arc<std::sync::Mutex<App>>;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn app() -> App {
        App::open(StartConfig {
            data_dir: std::env::temp_dir().join(format!("spotime-test-{}", std::process::id())),
            app_version: Some("9.9.9".into()),
            full: Some(true),
            ..StartConfig::default()
        })
        .expect("open")
    }

    #[test]
    fn status_replies_with_the_id() {
        let reply = app().handle(r#"{"id": 7, "cmd": "status"}"#);
        assert_eq!(reply["reply"], json!(7));
        assert_eq!(reply["ok"], json!(true));
        assert_eq!(reply["result"]["full"], json!(true));
        assert_eq!(reply["result"]["state"], json!("idle"));
    }

    #[test]
    fn settings_start_with_the_defaults() {
        let reply = app().handle(r#"{"id": 1, "cmd": "settings"}"#);
        assert_eq!(reply["result"]["bitrate"], json!(160));
        assert_eq!(reply["result"]["offlineAvailable"], json!(true));
    }

    #[test]
    fn settings_change_and_refuse_a_bad_bitrate() {
        let mut app = app();
        let reply = app.handle(r#"{"id": 1, "cmd": "settings", "set": {"bitrate": 320}}"#);
        assert_eq!(reply["result"]["bitrate"], json!(320));
        let reply = app.handle(r#"{"id": 2, "cmd": "settings", "set": {"bitrate": 123}}"#);
        assert_eq!(reply["ok"], json!(false));
        assert_eq!(reply["error"]["kind"], json!("invalidRequest"));
    }

    #[test]
    fn an_unknown_command_is_refused() {
        let reply = app().handle(r#"{"id": 3, "cmd": "noSuchThing"}"#);
        assert_eq!(reply["reply"], json!(3));
        assert_eq!(reply["ok"], json!(false));
        assert_eq!(reply["error"]["kind"], json!("invalidRequest"));
    }

    #[test]
    fn malformed_json_is_refused_without_an_id() {
        let reply = app().handle("{not json");
        assert!(reply.get("reply").is_none());
        assert_eq!(reply["ok"], json!(false));
    }
}
