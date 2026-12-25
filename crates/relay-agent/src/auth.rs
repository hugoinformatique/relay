//! Appareils autorisés. Seule l'empreinte de chaque jeton est conservée.

use std::collections::HashMap;
use std::io;
use std::net::IpAddr;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use relay_protocol::system::{Device, DeviceCredentials, PairingCode};
use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq;
use tokio::sync::watch;

use crate::paths::Paths;
use crate::util::{now_ms, random_hex, read_json, sha256_hex, write_json};

const PAIRING_LIFETIME: Duration = Duration::from_secs(300);
/// Une offre faite à un téléphone est renouvelée quand il lui reste moins que cela.
const OFFER_MARGIN: Duration = Duration::from_secs(90);
const PAIRING_ATTEMPTS: u8 = 5;
/// Adresses différentes au-delà desquelles le code est abandonné : 5 × 32 essais sur 2^40 codes.
const PAIRING_PEERS: usize = 32;
/// Contrôle de secours, si la liste des appareils est modifiée hors de l'agent.
const REVOCATION_CHECK: Duration = Duration::from_secs(60);
/// Écart minimal entre deux enregistrements de la dernière visite.
const SEEN_INTERVAL_MS: i64 = 60_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Record {
    id: String,
    name: String,
    token_sha256: String,
    created_at_ms: i64,
    last_seen_ms: Option<i64>,
}

#[derive(Debug)]
struct Pairing {
    code: String,
    expires: Instant,
    /// Essais faux par adresse : un voisin ne doit pas pouvoir épuiser ceux de l'utilisateur.
    failures: HashMap<IpAddr, u8>,
}

impl Pairing {
    fn new() -> io::Result<Self> {
        Ok(Self {
            code: random_hex(5)?.to_uppercase(),
            expires: Instant::now() + PAIRING_LIFETIME,
            failures: HashMap::new(),
        })
    }

    fn check(&mut self, code: &str, peer: IpAddr) -> Result<(), PairingError> {
        let failed = self.failures.get(&peer).copied().unwrap_or(0);
        if Instant::now() >= self.expires
            || self.failures.len() > PAIRING_PEERS
            || failed >= PAIRING_ATTEMPTS
        {
            return Err(PairingError::Unavailable);
        }
        if bool::from(self.code.as_bytes().ct_eq(code.trim().to_uppercase().as_bytes())) {
            return Ok(());
        }
        self.failures.insert(peer, failed + 1);
        Err(PairingError::Wrong)
    }
}

#[derive(Debug)]
struct State {
    records: Vec<Record>,
    /// Date du fichier lu : `relay-agent install` peut y ajouter un appareil pendant que l'agent tourne.
    modified: Option<SystemTime>,
    pairing: Option<Pairing>,
    /// Codes proposés à un téléphone précis, inutilisables depuis une autre adresse.
    offers: HashMap<IpAddr, Pairing>,
}

#[derive(Debug)]
pub struct Devices {
    path: PathBuf,
    state: Mutex<State>,
    revocations: watch::Sender<()>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum PairingError {
    /// Code absent, expiré ou épuisé.
    Unavailable,
    Wrong,
}

impl Devices {
    pub fn load(paths: &Paths) -> io::Result<Self> {
        let path = paths.config().join("devices.json");
        let state = State {
            records: read_json(&path)?.unwrap_or_default(),
            modified: modified(&path),
            pairing: None,
            offers: HashMap::new(),
        };
        Ok(Self { path, state: Mutex::new(state), revocations: watch::Sender::new(()) })
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn save(&self, state: &mut State) -> io::Result<()> {
        write_json(&self.path, &state.records)?;
        state.modified = modified(&self.path);
        Ok(())
    }

    fn reload(&self, state: &mut State) {
        let current = modified(&self.path);
        if current == state.modified {
            return;
        }
        match read_json(&self.path) {
            Ok(records) => {
                state.records = records.unwrap_or_default();
                state.modified = current;
            }
            Err(error) => tracing::error!(%error, "device list is unreadable"),
        }
    }

    /// Autorise un appareil. Le jeton n'est rendu que cette fois.
    pub fn add(&self, name: &str) -> io::Result<DeviceCredentials> {
        let token = random_hex(32)?;
        let device_id = random_hex(6)?;
        let mut state = self.lock();
        self.reload(&mut state);
        state.records.push(Record {
            id: device_id.clone(),
            name: clean_name(name),
            token_sha256: sha256_hex(token.as_bytes()),
            created_at_ms: now_ms(),
            last_seen_ms: None,
        });
        self.save(&mut state)?;
        Ok(DeviceCredentials { device_id, token })
    }

    /// Identifiant de l'appareil auquel appartient ce jeton.
    pub fn verify(&self, token: &str) -> Option<String> {
        let digest = sha256_hex(token.as_bytes());
        let mut state = self.lock();
        self.reload(&mut state);
        let now = now_ms();
        // Toutes les empreintes sont comparées, en temps constant.
        let mut found = None;
        for (index, record) in state.records.iter().enumerate() {
            if bool::from(record.token_sha256.as_bytes().ct_eq(digest.as_bytes())) {
                found = Some(index);
            }
        }
        let record = state.records.get_mut(found?)?;
        let id = record.id.clone();
        if record.last_seen_ms.is_none_or(|seen| now - seen > SEEN_INTERVAL_MS) {
            record.last_seen_ms = Some(now);
            if let Err(error) = self.save(&mut state) {
                tracing::warn!(%error, "last visit not saved");
            }
        }
        Some(id)
    }

    /// Se termine quand l'appareil est révoqué. Chaque connexion et chaque requête l'attend en
    /// parallèle de son travail, pour être coupée même si celui-ci ne s'arrête jamais.
    pub async fn revoked(&self, id: Option<&str>) {
        let Some(id) = id else { return std::future::pending().await };
        let mut revocations = self.revocations.subscribe();
        while self.exists(id) {
            let _ = tokio::time::timeout(REVOCATION_CHECK, revocations.changed()).await;
        }
    }

    fn exists(&self, id: &str) -> bool {
        let mut state = self.lock();
        self.reload(&mut state);
        state.records.iter().any(|record| record.id == id)
    }

    pub fn list(&self, current: Option<&str>) -> Vec<Device> {
        let mut state = self.lock();
        self.reload(&mut state);
        let device = |record: &Record| Device {
            id: record.id.clone(),
            name: record.name.clone(),
            created_at_ms: record.created_at_ms,
            last_seen_ms: record.last_seen_ms,
            current: current == Some(&record.id),
        };
        state.records.iter().map(device).collect()
    }

    pub fn revoke(&self, id: &str) -> io::Result<bool> {
        let mut state = self.lock();
        self.reload(&mut state);
        let before = state.records.len();
        state.records.retain(|record| record.id != id);
        let removed = state.records.len() != before;
        if removed {
            // Un code demandé par cet appareil lui rendrait son accès.
            state.pairing = None;
            state.offers.clear();
            self.save(&mut state)?;
            self.revocations.send_replace(());
        }
        Ok(removed)
    }

    /// Crée un code à usage unique. Il remplace le précédent.
    pub fn open_pairing(&self) -> io::Result<PairingCode> {
        let pairing = Pairing::new()?;
        let lifetime = i64::try_from(PAIRING_LIFETIME.as_millis()).unwrap_or(0);
        let code = pairing.code.clone();
        self.lock().pairing = Some(pairing);
        Ok(PairingCode { code, expires_at_ms: now_ms() + lifetime })
    }

    /// Code réservé au téléphone qui a cette adresse. Le même tant qu'il reste valable : l'app le
    /// reçoit plusieurs fois, et l'utilisateur peut hésiter.
    pub fn offer(&self, phone: IpAddr) -> io::Result<String> {
        let mut state = self.lock();
        let now = Instant::now();
        state.offers.retain(|_, offer| now < offer.expires);
        if let Some(offer) = state.offers.get(&phone)
            && offer.expires - now > OFFER_MARGIN
        {
            return Ok(offer.code.clone());
        }
        let offer = Pairing::new()?;
        let code = offer.code.clone();
        state.offers.insert(phone, offer);
        Ok(code)
    }

    pub fn check_pairing(&self, code: &str, peer: IpAddr) -> Result<(), PairingError> {
        let mut state = self.lock();
        if state.offers.get_mut(&peer).is_some_and(|offer| offer.check(code, peer).is_ok()) {
            state.offers.remove(&peer);
            return Ok(());
        }
        state.pairing.as_mut().ok_or(PairingError::Unavailable)?.check(code, peer)?;
        state.pairing = None;
        Ok(())
    }
}

fn modified(path: &std::path::Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|metadata| metadata.modified()).ok()
}

/// Nom affichable : sans caractère de contrôle, de longueur raisonnable.
#[must_use]
pub fn clean_name(name: &str) -> String {
    let name: String = name.chars().filter(|character| !character.is_control()).take(80).collect();
    name.trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PEER: IpAddr = IpAddr::V4(std::net::Ipv4Addr::LOCALHOST);

    fn devices() -> (tempfile::TempDir, Paths, Devices) {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::at(dir.path());
        let devices = Devices::load(&paths).unwrap();
        (dir, paths, devices)
    }

    #[test]
    fn a_neighbour_cannot_use_up_the_pairing_attempts() {
        let dir = tempfile::tempdir().unwrap();
        let devices = Devices::load(&Paths::at(dir.path())).unwrap();
        let neighbour = IpAddr::from([100, 64, 0, 9]);
        let code = devices.open_pairing().unwrap().code;
        for _ in 0..PAIRING_ATTEMPTS {
            assert_eq!(devices.check_pairing("X", neighbour), Err(PairingError::Wrong));
        }
        assert_eq!(devices.check_pairing(&code, neighbour), Err(PairingError::Unavailable));
        assert_eq!(devices.check_pairing(&code, PEER), Ok(()));
    }

    #[test]
    fn an_offer_only_serves_the_phone_that_received_it() {
        let (_dir, _paths, devices) = devices();
        let phone = IpAddr::from([100, 64, 0, 7]);
        let neighbour = IpAddr::from([100, 64, 0, 9]);
        let shown = devices.open_pairing().unwrap().code;
        let offered = devices.offer(phone).unwrap();
        assert_eq!(devices.offer(phone).unwrap(), offered, "le téléphone garde le même code");
        assert_ne!(devices.offer(neighbour).unwrap(), offered);
        assert_eq!(devices.check_pairing(&offered, PEER), Err(PairingError::Wrong));
        assert_eq!(devices.check_pairing(&offered, neighbour), Err(PairingError::Wrong));
        assert_eq!(devices.check_pairing(&offered, phone), Ok(()));
        assert_eq!(devices.check_pairing(&offered, phone), Err(PairingError::Wrong));
        // Le code affiché en même temps dans le QR code reste utilisable.
        assert_eq!(devices.check_pairing(&shown, PEER), Ok(()));
        // Une révocation annule aussi les offres.
        let offered = devices.offer(phone).unwrap();
        let mac = devices.add("Mac").unwrap().device_id;
        assert!(devices.revoke(&mac).unwrap());
        assert_eq!(devices.check_pairing(&offered, phone), Err(PairingError::Unavailable));
    }

    #[tokio::test]
    async fn revocation_wakes_connections_and_cancels_the_code() {
        let dir = tempfile::tempdir().unwrap();
        let devices = Devices::load(&Paths::at(dir.path())).unwrap();
        let id = devices.add("Mac").unwrap().device_id;
        let code = devices.open_pairing().unwrap().code;
        let brief = Duration::from_millis(50);
        assert!(tokio::time::timeout(brief, devices.revoked(Some(&id))).await.is_err());
        let (revoked, ()) = tokio::join!(
            tokio::time::timeout(Duration::from_secs(2), devices.revoked(Some(&id))),
            async { assert!(devices.revoke(&id).unwrap()) }
        );
        assert!(revoked.is_ok());
        assert_eq!(devices.check_pairing(&code, PEER), Err(PairingError::Unavailable));
    }

    #[test]
    fn tokens_are_accepted_until_revoked_and_never_stored() {
        let (_dir, paths, devices) = devices();
        let mac = devices.add("Mac\u{7} de test").unwrap();
        let phone = devices.add("iPhone").unwrap();
        assert_eq!(mac.token.len(), 64);
        assert_eq!(devices.verify(&mac.token), Some(mac.device_id.clone()));
        assert_eq!(devices.verify(""), None);
        assert_eq!(devices.verify(&mac.token[..63]), None);
        let stored = std::fs::read_to_string(paths.config().join("devices.json")).unwrap();
        assert!(!stored.contains(&mac.token) && !stored.contains(&phone.token));
        assert_eq!(devices.list(Some(&mac.device_id))[0].name, "Mac de test");
        assert!(devices.revoke(&mac.device_id).unwrap());
        assert!(!devices.revoke(&mac.device_id).unwrap());
        assert_eq!(devices.verify(&mac.token), None);
        assert!(devices.verify(&phone.token).is_some());
    }

    #[test]
    fn a_device_added_by_another_process_is_seen() {
        let (_dir, paths, running) = devices();
        running.add("premier").unwrap();
        std::thread::sleep(Duration::from_millis(20));
        let added = Devices::load(&paths).unwrap().add("second").unwrap();
        assert_eq!(running.verify(&added.token), Some(added.device_id));
    }

    #[test]
    fn pairing_codes_work_once_and_resist_guessing() {
        let (_dir, _paths, devices) = devices();
        assert_eq!(devices.check_pairing("X", PEER), Err(PairingError::Unavailable));
        let code = devices.open_pairing().unwrap().code;
        assert_eq!(devices.check_pairing(&code.to_lowercase(), PEER), Ok(()));
        assert_eq!(devices.check_pairing(&code, PEER), Err(PairingError::Unavailable));
        let code = devices.open_pairing().unwrap().code;
        for _ in 0..PAIRING_ATTEMPTS {
            assert_eq!(devices.check_pairing("0000000000", PEER), Err(PairingError::Wrong));
        }
        assert_eq!(devices.check_pairing(&code, PEER), Err(PairingError::Unavailable));
    }
}
