//! Clé SSH dédiée à Relay, créée pour un serveur et retirée avec lui.

use russh::keys::ssh_key::LineEnding;
use russh::keys::ssh_key::private::{Ed25519Keypair, KeypairData};
use russh::keys::{PrivateKey, decode_secret_key};
use zeroize::Zeroizing;

use crate::failure::{Failure, Outcome};

/// Commentaire qui permet à la désinstallation de retrouver la clé.
pub const COMMENT: &str = "relay-app:";

pub struct DedicatedKey {
    /// Format OpenSSH, à garder dans le Trousseau.
    pub private: Zeroizing<String>,
    /// Ligne à ajouter à `authorized_keys`.
    pub public: String,
}

pub fn generate(server_id: &str) -> Outcome<DedicatedKey> {
    let failed = |error: russh::keys::ssh_key::Error| Failure::with("key_failed", error);
    let mut seed = Zeroizing::new([0_u8; 32]);
    getrandom::fill(seed.as_mut_slice()).map_err(|error| Failure::with("key_failed", error))?;
    let pair = KeypairData::Ed25519(Ed25519Keypair::from_seed(&seed));
    let key = PrivateKey::new(pair, format!("{COMMENT}{server_id}")).map_err(failed)?;
    let private = key.to_openssh(LineEnding::LF).map_err(failed)?;
    let public = key.public_key().to_openssh().map_err(failed)?;
    Ok(DedicatedKey { private, public })
}

pub fn parse(private: &str, passphrase: Option<&str>) -> Outcome<PrivateKey> {
    use russh::keys::Error;
    decode_secret_key(private, passphrase).map_err(|error| match error {
        Error::KeyIsEncrypted => Failure::new("key_passphrase_needed"),
        _ if passphrase.is_some() => Failure::new("key_passphrase_wrong"),
        _ => Failure::with("key_unreadable", error),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dedicated_key_is_unique_and_marked() {
        let (one, two) = (generate("abc").unwrap(), generate("abc").unwrap());
        assert!(one.public.starts_with("ssh-ed25519 ") && one.public.ends_with(" relay-app:abc"));
        assert_ne!(one.public, two.public);
        let parsed = parse(&one.private, None).unwrap();
        assert_eq!(parsed.public_key().to_openssh().unwrap(), one.public);
        assert_eq!(parse("pas une clé", None).unwrap_err().code, "key_unreadable");
    }
}
