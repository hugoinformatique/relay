//! Certificat propre à l'agent. Les clients exigent son empreinte, reçue par SSH à l'installation.

use std::io;
use std::sync::Arc;

use rcgen::{CertificateParams, DnType, KeyPair};
use rustls::ServerConfig;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};

use crate::paths::Paths;
use crate::util::{sha256_hex, write_atomic};

pub struct Identity {
    pub config: Arc<ServerConfig>,
    /// SHA-256 du certificat, en hexadécimal.
    pub fingerprint: String,
}

/// Charge le certificat, ou le crée à la première exécution.
pub fn identity(paths: &Paths) -> io::Result<Identity> {
    let certificate_path = paths.config().join("cert.pem");
    let key_path = paths.config().join("key.pem");
    if !certificate_path.exists() || !key_path.exists() {
        let key = KeyPair::generate().map_err(io::Error::other)?;
        let mut params =
            CertificateParams::new(vec!["relay-agent".to_owned()]).map_err(io::Error::other)?;
        params.distinguished_name.push(DnType::CommonName, "relay-agent");
        // La confiance vient de l'empreinte. Une expiration couperait l'accès sans rien protéger.
        params.not_before = rcgen::date_time_ymd(2025, 1, 1);
        params.not_after = rcgen::date_time_ymd(2125, 1, 1);
        let certificate = params.self_signed(&key).map_err(io::Error::other)?;
        write_atomic(&key_path, key.serialize_pem().as_bytes())?;
        write_atomic(&certificate_path, certificate.pem().as_bytes())?;
    }
    let certificate = CertificateDer::from_pem_file(&certificate_path).map_err(io::Error::other)?;
    let key = PrivateKeyDer::from_pem_file(&key_path).map_err(io::Error::other)?;
    let fingerprint = sha256_hex(&certificate);
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let mut config = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(io::Error::other)?
        .with_no_client_auth()
        .with_single_cert(vec![certificate], key)
        .map_err(io::Error::other)?;
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(Identity { config: Arc::new(config), fingerprint })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn the_certificate_is_stable_and_its_key_private() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::at(dir.path());
        let first = identity(&paths).unwrap().fingerprint;
        assert_eq!(first.len(), 64);
        assert_eq!(identity(&paths).unwrap().fingerprint, first);
        let mode = std::fs::metadata(paths.config().join("key.pem")).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}
