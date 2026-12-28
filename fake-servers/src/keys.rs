// SPDX-License-Identifier: AGPL-3.0-only
//! The fake's keys, made on its first start and kept in its folder: a CA, a TLS certificate for
//! every fake host signed by it, and the chat server's permanent key. A build for the fake
//! compiles in `ca.der`, `leaf.pin` and `chat.pub` (core/src/fake_servers.rs); the CA's own key is
//! thrown away at once, so nothing can be signed for it later.

use std::{fs, io, path::Path};

use data_encoding::BASE64;
use libthreema::common::keys::ClientKey;
use rcgen::{
    BasicConstraints, CertificateParams, DnType, IsCa, Issuer, KeyPair, PublicKeyData as _,
};
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use sha2::{Digest as _, Sha256};

/// Every fake host is under this name (`.test`: reserved for tests, RFC 6761).
pub const DOMAIN: &str = "fake.threesea.test";

pub struct Keys {
    pub leaf: CertificateDer<'static>,
    pub leaf_key: PrivateKeyDer<'static>,
    pub chat: ClientKey,
}

fn invalid(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what.to_owned())
}

/// The keys in `dir`, made first if there are none.
pub fn load_or_make(dir: &Path) -> io::Result<Keys> {
    if !dir.join("ca.der").exists() {
        make(dir)?;
        println!("made new keys in {}", dir.display());
    }
    let chat: [u8; 32] = fs::read(dir.join("chat.key"))?
        .try_into()
        .map_err(|_| invalid("chat.key"))?;
    Ok(Keys {
        leaf: CertificateDer::from(fs::read(dir.join("leaf.der"))?),
        leaf_key: PrivateKeyDer::try_from(fs::read(dir.join("leaf.key"))?)
            .map_err(|_| invalid("leaf.key"))?,
        chat: ClientKey::from(chat),
    })
}

/// A private key: for the owner alone.
pub fn secret(file: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::{io::Write as _, os::unix::fs::OpenOptionsExt as _};
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(file)?
        .write_all(bytes)
}

fn make(dir: &Path) -> io::Result<()> {
    let error = |error: rcgen::Error| io::Error::other(error.to_string());
    fs::create_dir_all(dir)?;

    let ca_key = KeyPair::generate().map_err(error)?;
    let mut ca = CertificateParams::new(Vec::<String>::new()).map_err(error)?;
    ca.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    ca.distinguished_name
        .push(DnType::CommonName, "Threesea fake servers CA");
    let ca_der = ca.self_signed(&ca_key).map_err(error)?.der().clone();
    let issuer = Issuer::new(ca, ca_key);

    let leaf_key = KeyPair::generate().map_err(error)?;
    let mut leaf =
        CertificateParams::new(vec![format!("*.{DOMAIN}"), DOMAIN.to_owned()]).map_err(error)?;
    leaf.distinguished_name.push(DnType::CommonName, DOMAIN);
    let leaf_der = leaf
        .signed_by(&leaf_key, &issuer)
        .map_err(error)?
        .der()
        .clone();
    let pin = BASE64.encode(&Sha256::digest(leaf_key.subject_public_key_info()));

    let chat = ClientKey::random();
    let chat_public = data_encoding::HEXLOWER
        .decode(chat.public_key().to_string().as_bytes())
        .map_err(|_| invalid("chat public key"))?;

    fs::write(dir.join("ca.der"), ca_der.as_ref())?;
    fs::write(dir.join("leaf.der"), leaf_der.as_ref())?;
    secret(&dir.join("leaf.key"), &leaf_key.serialize_der())?;
    // No newline: the core takes the file as it is.
    fs::write(dir.join("leaf.pin"), pin)?;
    secret(&dir.join("chat.key"), chat.as_bytes())?;
    fs::write(dir.join("chat.pub"), chat_public)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_made_once_and_kept() {
        let dir = std::env::temp_dir().join(format!("fake-keys-{}", rand::random::<u64>()));
        let first = load_or_make(&dir).unwrap();
        let pin = fs::read_to_string(dir.join("leaf.pin")).unwrap();
        assert_eq!(BASE64.decode(pin.as_bytes()).unwrap().len(), 32);
        assert_eq!(fs::read(dir.join("chat.pub")).unwrap().len(), 32);
        let again = load_or_make(&dir).unwrap();
        assert_eq!(first.leaf, again.leaf);
        assert_eq!(first.chat.as_bytes(), again.chat.as_bytes());
        fs::remove_dir_all(dir).unwrap();
    }
}
