// SPDX-License-Identifier: AGPL-3.0-only
//! The fake Threema servers on the laptop (`fake-servers/`, ADR 0043), for builds made for them
//! alone: `FAKE_SERVERS=1 scripts/sdk-build.sh <arch>` (Cargo feature `fake-servers`), for the
//! emulator and the maintainer's test phone. Never in CI, a release or another phone.
//!
//! Such a build has the fake's hosts where Threema's are, the fake chat server's key, and trusts
//! the fake's CA with the fake's key pinned instead of Threema's pins: it cannot reach Threema's
//! servers at all. The CA, the pin and the key come from the fake's folder at build time
//! (`THREESEA_FAKE_SERVERS_DIR`, which `fake-servers` writes on its first start).

use libthreema::common::{
    config::{
        BlobMirrorServerConfig, BlobServerConfig, ChatServerAddress, Config, ConfigEnvironment,
    },
    keys::PublicKey,
};

/// Every fake host is under this name (`.test`: reserved for tests, RFC 6761).
pub const DOMAIN: &str = "fake.threesea.test";

/// The fake's TLS port for everything over HTTPS and WebSockets.
macro_rules! base {
    ($host:literal) => {
        concat!("https://", $host, ".fake.threesea.test:8443/")
    };
}

pub const DIRECTORY_URL: &str = base!("directory");
pub const BLOB_UPLOAD_URL: &str = concat!(base!("blob"), "upload");
pub const BLOB_HOST: &str = "https://blob.fake.threesea.test:8443";
pub const BLOB_MIRROR_HOST: &str = "https://blobmirror.fake.threesea.test:8443";
pub const RENDEZVOUS_HOST: &str = "wss://rendezvous.fake.threesea.test:8443";
pub const SAFE_URL: &str = base!("safe");
const MEDIATOR_URL: &str = "wss://mediator.fake.threesea.test:8443/{deviceGroupIdPrefix8}/";
const CHAT_HOST: &str = "chat.fake.threesea.test";
const CHAT_PORT: u16 = 5222;

/// The fake's CA (DER), the only root such a build trusts.
const CA_DER: &[u8] = include_bytes!(concat!(env!("THREESEA_FAKE_SERVERS_DIR"), "/ca.der"));
/// SHA-256 of the fake's TLS key (SPKI, base64), pinned like Threema's.
pub const LEAF_PIN: &str = include_str!(concat!(env!("THREESEA_FAKE_SERVERS_DIR"), "/leaf.pin"));
/// The fake chat server's permanent public key.
const CHAT_KEY: &[u8; 32] = include_bytes!(concat!(env!("THREESEA_FAKE_SERVERS_DIR"), "/chat.pub"));

/// Threema's production configuration with the fake's hosts and key.
///
/// # Panics
/// If one of the URLs above is not one libthreema takes (a programming error).
#[must_use]
pub fn config() -> Config {
    let mut config = Config::from(ConfigEnvironment::Production);
    config.chat_server_address = ChatServerAddress {
        hostname: CHAT_HOST.to_owned(),
        ports: vec![CHAT_PORT],
    };
    config.chat_server_public_keys = vec![PublicKey::from(*CHAT_KEY)];
    config.directory_server_url = DIRECTORY_URL.to_owned().try_into().expect("directory");
    config.safe_server_url = SAFE_URL.to_owned().try_into().expect("safe");
    config.blob_server = BlobServerConfig {
        upload_url: BLOB_UPLOAD_URL.to_owned().try_into().expect("upload"),
        download_url: format!("{BLOB_HOST}/{{blobId}}")
            .try_into()
            .expect("download"),
        done_url: format!("{BLOB_HOST}/{{blobId}}/done")
            .try_into()
            .expect("done"),
    };
    if let Some(multi_device) = config.multi_device.as_mut() {
        multi_device.rendezvous_server_url = format!("{RENDEZVOUS_HOST}/")
            .try_into()
            .expect("rendezvous");
        multi_device.mediator_server_url = MEDIATOR_URL.to_owned().try_into().expect("mediator");
        multi_device.blob_mirror_server = BlobMirrorServerConfig {
            upload_url: format!("{BLOB_MIRROR_HOST}/{{deviceGroupIdPrefix8}}/upload")
                .try_into()
                .expect("mirror upload"),
            download_url: format!("{BLOB_MIRROR_HOST}/{{deviceGroupIdPrefix8}}/{{blobId}}")
                .try_into()
                .expect("mirror download"),
            done_url: format!("{BLOB_MIRROR_HOST}/{{deviceGroupIdPrefix8}}/{{blobId}}/done")
                .try_into()
                .expect("mirror done"),
        };
    }
    config
}

/// The fake's CA, as the only root.
///
/// # Panics
/// If the CA compiled in is not a certificate (the fake's folder is broken).
#[must_use]
pub fn roots() -> rustls::RootCertStore {
    let mut roots = rustls::RootCertStore::empty();
    roots
        .add(rustls::pki_types::CertificateDer::from(CA_DER))
        .expect("the fake's CA");
    roots
}
