// SPDX-License-Identifier: AGPL-3.0-only
//! The fake directory: every license is good, IDs are made on request and known by their public
//! key, nothing else is checked. Requests that Threema's directory authenticates with a
//! challenge get one, and any answer to it is taken.

use data_encoding::BASE64;
use rand::Rng as _;
use serde_json::{Value, json};

use crate::{
    http::{Request, Response},
    state::{Identity, State},
};

/// The server group every fake ID is in (any will do: there is one chat server).
const SERVER_GROUP: &str = "01";
/// What IDs are made of.
const ID_CHARACTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";

/// The endpoints that answer a challenge first; the second request carries `token` and
/// `response`.
const CHALLENGED: &[&str] = &[
    "identity/create",
    "identity/fetch_priv",
    "identity/set_featuremask",
    "identity/link_email",
    "identity/link_mobileno",
    "identity/link_mobileno_call",
    "identity/set_revocation_key",
    "identity/check_revocation_key",
    "identity/turn_cred",
    "identity/sfu_cred",
    "identity/match_token",
    "identity/report_identity",
    "identity/report_group",
];

fn challenge() -> Value {
    let key: [u8; 32] = libthreema_public(&libthreema::common::keys::ClientKey::random());
    json!({
        "token": BASE64.encode(&rand::random::<[u8; 32]>()),
        "tokenRespKeyPub": BASE64.encode(&key),
    })
}

/// The bytes of a key's public part.
pub fn libthreema_public(key: &libthreema::common::keys::ClientKey) -> [u8; 32] {
    data_encoding::HEXLOWER
        .decode(key.public_key().to_string().as_bytes())
        .ok()
        .and_then(|bytes| bytes.try_into().ok())
        .expect("a public key is 32 bytes in hex")
}

fn new_id(state: &State) -> String {
    let mut random = rand::thread_rng();
    loop {
        let id: String = (0..8)
            .map(|_| char::from(ID_CHARACTERS[random.gen_range(0..ID_CHARACTERS.len())]))
            .collect();
        if state.read(|saved| !saved.identities.contains_key(&id)) {
            return id;
        }
    }
}

fn entry(id: &str, identity: &Identity) -> Value {
    json!({
        "identity": id,
        "type": 0,
        "publicKey": identity.public_key,
        "state": 0,
        "featureMask": identity.feature_mask,
    })
}

fn ids(request: &Value) -> Vec<String> {
    request["identities"]
        .as_array()
        .map(|ids| {
            ids.iter()
                .filter_map(|id| id.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

pub fn handle(state: &State, request: &Request) -> Response {
    let endpoint = request.path().trim_start_matches('/');
    let body = request.json();
    if CHALLENGED.contains(&endpoint) && body.get("response").is_none() {
        return Response::json(&challenge());
    }
    let ok = json!({ "success": true });
    match endpoint {
        "check_license" => Response::json(&ok),
        "identity/create" => {
            let Some(public_key) = body["publicKey"].as_str().map(str::to_owned) else {
                return Response::status(400);
            };
            let id = new_id(state);
            state.change(|saved| {
                saved.identities.insert(
                    id.clone(),
                    Identity {
                        public_key,
                        feature_mask: 0,
                        server_group: SERVER_GROUP.to_owned(),
                    },
                );
            });
            println!("directory: made the ID {id}");
            Response::json(&json!({ "success": true, "identity": id, "serverGroup": SERVER_GROUP }))
        }
        "identity/fetch_bulk" => {
            let found: Vec<Value> = state.read(|saved| {
                ids(&body)
                    .iter()
                    .filter_map(|id| saved.identities.get(id).map(|identity| entry(id, identity)))
                    .collect()
            });
            Response::json(&json!({ "identities": found }))
        }
        "identity/check" => {
            let (states, masks): (Vec<Value>, Vec<Value>) = state.read(|saved| {
                ids(&body)
                    .iter()
                    .map(|id| match saved.identities.get(id) {
                        Some(identity) => (json!(0), json!(identity.feature_mask)),
                        // Not known: as Threema's directory says of an ID that doesn't exist.
                        None => (json!(2), Value::Null),
                    })
                    .unzip()
            });
            Response::json(
                &json!({ "checkInterval": 86400, "states": states, "featureMasks": masks }),
            )
        }
        "identity/fetch_priv" => {
            let id = body["identity"].as_str().unwrap_or_default();
            match state.read(|saved| saved.identities.get(id).cloned()) {
                Some(identity) => Response::json(&json!({
                    "success": true,
                    "identity": id,
                    "serverGroup": identity.server_group,
                    "email": "",
                    "mobileNo": "",
                })),
                None => Response::json(&json!({ "success": false, "error": "Unknown ID" })),
            }
        }
        "identity/set_featuremask" => {
            let id = body["identity"].as_str().unwrap_or_default().to_owned();
            let mask = body["featureMask"].as_u64().unwrap_or_default();
            state.change(|saved| {
                if let Some(identity) = saved.identities.get_mut(&id) {
                    identity.feature_mask = mask;
                }
            });
            Response::json(&ok)
        }
        "identity/check_revocation_key" => Response::json(&json!({ "revocationKeySet": false })),
        "identity/match_token" => Response::json(&json!({ "matchToken": "fake" })),
        "identity/match" => Response::json(&json!({ "identities": [] })),
        // Calls and Threema Web: no TURN or SFU here.
        "identity/turn_cred" | "identity/sfu_cred" => {
            Response::json(&json!({ "success": false, "error": "Not on the fake servers" }))
        }
        _ if CHALLENGED.contains(&endpoint) => Response::json(&ok),
        _ => {
            println!("directory: no such endpoint: {endpoint}");
            Response::status(404)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn post(state: &State, path: &str, body: &Value) -> Value {
        let request = Request {
            method: "POST".into(),
            target: path.into(),
            headers: Vec::new(),
            body: body.to_string().into_bytes(),
        };
        serde_json::from_slice(&handle(state, &request).body).unwrap()
    }

    #[test]
    fn an_id_is_made_after_a_challenge_and_found_again() {
        let dir = std::env::temp_dir().join(format!("fake-directory-{}", rand::random::<u64>()));
        std::fs::create_dir_all(&dir).unwrap();
        let state = State::load(&dir).unwrap();
        let key = BASE64.encode(&[7; 32]);
        let first = post(&state, "/identity/create", &json!({ "publicKey": key }));
        assert!(first["token"].is_string() && first["tokenRespKeyPub"].is_string());
        let made = post(
            &state,
            "/identity/create",
            &json!({ "publicKey": key, "token": first["token"], "response": "x" }),
        );
        let id = made["identity"].as_str().unwrap().to_owned();
        assert_eq!(id.len(), 8);
        let found = post(
            &state,
            "/identity/fetch_bulk",
            &json!({ "identities": [id, "NOTKNOWN"] }),
        );
        assert_eq!(found["identities"].as_array().unwrap().len(), 1);
        assert_eq!(found["identities"][0]["publicKey"], key);
        let checked = post(
            &state,
            "/identity/check",
            &json!({ "identities": [id, "NOTKNOWN"] }),
        );
        assert_eq!(checked["states"], json!([0, 2]));
        // Kept across a restart.
        let again = State::load(&dir).unwrap();
        assert!(again.read(|saved| saved.identities.contains_key(&id)));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
