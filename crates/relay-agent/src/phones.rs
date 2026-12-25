//! Se signaler à un iPhone qui cherche son serveur.
//!
//! iOS ne laisse pas une app voir les machines du réseau Tailscale. Le serveur, lui, voit le téléphone :
//! c'est donc lui qui appelle. L'app n'écoute que sur son écran d'accueil, et reçoit le même lien à usage
//! unique que celui du QR code. Seuls les iPhone du propriétaire du serveur sont appelés.

use std::collections::{HashMap, HashSet};
use std::io::ErrorKind;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant};

use relay_protocol::pairing::{self, PHONE_PORT};
use relay_protocol::system::{Device, PhoneOffer};
use serde::Deserialize;
use tokio::sync::Notify;

use crate::app::App;
use crate::net;
use crate::tls;
use crate::util::now_ms;

/// Après une demande explicite (« Ajouter un iPhone », `relay-agent pair`).
const SEEK_LIFETIME: Duration = Duration::from_secs(600);
const SEEK_INTERVAL: Duration = Duration::from_secs(3);
/// Sans demande, tant qu'aucun second appareil n'est autorisé : le jour de l'installation, puis ensuite.
const FRESH_LIFETIME_MS: i64 = 24 * 3_600_000;
const FRESH_INTERVAL: Duration = Duration::from_secs(10);
const CALM_INTERVAL: Duration = Duration::from_secs(60);
/// Un téléphone qui ne répond pas du tout dort, ou le réseau interdit de l'appeler.
const SILENT_INTERVAL: Duration = Duration::from_secs(600);

#[derive(Debug, Default)]
pub struct Phones {
    state: Mutex<State>,
    wake: Notify,
}

#[derive(Debug, Default)]
struct State {
    sought_until: Option<Instant>,
    /// Adresse Tailscale de chaque appareil autorisé : elle dit à qui appartient le serveur.
    seen: HashMap<String, IpAddr>,
    /// Prochain appel d'un téléphone resté muet, et son délai.
    silent: HashMap<IpAddr, (Instant, Duration)>,
}

impl Phones {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Un appareil autorisé vient de se présenter depuis cette adresse.
    pub fn seen(&self, device: &str, peer: IpAddr) {
        if net::is_tailscale(peer) {
            let mut state = self.lock();
            if state.seen.get(device) != Some(&peer) {
                state.seen.insert(device.to_owned(), peer);
            }
        }
    }

    /// Cherche activement un téléphone pendant quelques minutes.
    pub fn seek(&self) {
        let mut state = self.lock();
        state.sought_until = Some(Instant::now() + SEEK_LIFETIME);
        state.silent.clear();
        drop(state);
        self.wake.notify_one();
    }

    /// Un appareil vient d'être relié : plus rien à chercher.
    pub fn rest(&self) {
        self.lock().sought_until = None;
    }

    fn pace(&self, devices: &[Device]) -> Option<Duration> {
        if self.lock().sought_until.is_some_and(|until| Instant::now() < until) {
            Some(SEEK_INTERVAL)
        } else {
            match devices {
                [] => Some(CALM_INTERVAL),
                [only] if now_ms() - only.created_at_ms < FRESH_LIFETIME_MS => Some(FRESH_INTERVAL),
                [_] => Some(CALM_INTERVAL),
                _ => None,
            }
        }
    }

    fn is_due(&self, phone: IpAddr) -> bool {
        self.lock().silent.get(&phone).is_none_or(|(next, _)| Instant::now() >= *next)
    }

    fn answered(&self, phone: IpAddr, answered: bool) {
        let mut state = self.lock();
        if answered || state.sought_until.is_some_and(|until| Instant::now() < until) {
            state.silent.remove(&phone);
        } else {
            let delay = state.silent.get(&phone).map_or(CALM_INTERVAL, |(_, delay)| *delay * 2);
            let delay = delay.min(SILENT_INTERVAL);
            state.silent.insert(phone, (Instant::now() + delay, delay));
        }
    }
}

/// iPhone à qui proposer ce serveur, chacun avec son lien. Aucun quand il n'y a rien à chercher.
pub async fn offers(app: &App) -> Vec<PhoneOffer> {
    let devices = app.devices.list(None);
    if !app.config.get().tailscale || app.phones.pace(&devices).is_none() {
        return Vec::new();
    }
    let listening = app.listening.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let Some(address) = pairing::reachable(&listening) else { return Vec::new() };
    let Some(status) = net::tailscale(&["status", "--json"]).await else { return Vec::new() };
    let trusted: Vec<IpAddr> = {
        let mut state = app.phones.lock();
        state.seen.retain(|id, _| devices.iter().any(|device| device.id == *id));
        state.seen.values().copied().collect()
    };
    let phones = iphones(&status, &trusted);
    if phones.is_empty() {
        return Vec::new();
    }
    let fingerprint = match tls::identity(&app.paths) {
        Ok(identity) => identity.fingerprint,
        Err(error) => {
            tracing::warn!(%error, "certificate unreadable");
            return Vec::new();
        }
    };
    let name = crate::system::host().hostname;
    let offer = |phone: IpAddr| {
        let code = app.devices.offer(phone).ok()?;
        let link = pairing::link(address, &fingerprint, &code, &name);
        Some(PhoneOffer { address: SocketAddr::new(phone, PHONE_PORT).to_string(), link })
    };
    phones.into_iter().filter_map(offer).collect()
}

pub async fn watch(app: Weak<App>) {
    loop {
        let Some(current) = app.upgrade() else { return };
        let pace = current.phones.pace(&current.devices.list(None));
        // Au démarrage, l'adresse Tailscale n'est pas encore connue.
        let listening =
            !current.listening.lock().unwrap_or_else(PoisonError::into_inner).is_empty();
        if pace.is_some() {
            for offer in offers(&current).await {
                call(&current, offer).await;
            }
        }
        let phones = Arc::clone(&current.phones);
        // L'attente ne doit pas retenir l'agent qui s'arrête.
        drop(current);
        let wait = if listening { pace.unwrap_or(CALM_INTERVAL) } else { SEEK_INTERVAL };
        let _ = tokio::time::timeout(wait, phones.wake.notified()).await;
    }
}

async fn call(app: &App, offer: PhoneOffer) {
    let Ok(address) = offer.address.parse::<SocketAddr>() else { return };
    if !app.phones.is_due(address.ip()) {
        return;
    }
    let handed = tokio::task::spawn_blocking(move || pairing::hand_over(address, &offer.link));
    let Ok(result) = handed.await else { return };
    let kind = result.as_ref().err().map(std::io::Error::kind);
    // Refusé : le téléphone est là, Relay n'y attend rien. Le prochain appel peut aboutir.
    let silent = matches!(kind, Some(ErrorKind::TimedOut | ErrorKind::WouldBlock));
    app.phones.answered(address.ip(), !silent);
    if result.is_ok() {
        tracing::info!("this server was offered to an iPhone");
    }
}

#[derive(Debug, Deserialize)]
struct Status {
    #[serde(rename = "Self")]
    own: Option<Node>,
    #[serde(rename = "Peer")]
    peers: Option<HashMap<String, Node>>,
}

#[derive(Debug, Deserialize)]
struct Node {
    #[serde(rename = "UserID", default)]
    user: i64,
    #[serde(rename = "OS", default)]
    system: String,
    #[serde(rename = "Online", default)]
    online: bool,
    #[serde(rename = "Tags")]
    tags: Option<Vec<String>>,
    #[serde(rename = "TailscaleIPs")]
    ips: Option<Vec<IpAddr>>,
}

impl Node {
    fn has(&self, ip: IpAddr) -> bool {
        self.ips.as_ref().is_some_and(|ips| ips.contains(&ip))
    }

    /// Compte auquel appartient la machine. Une machine étiquetée n'appartient à personne.
    fn owner(&self) -> Option<i64> {
        (self.tags.as_ref().is_none_or(Vec::is_empty) && self.user != 0).then_some(self.user)
    }
}

/// iPhone en ligne du propriétaire : celui du serveur, ou des appareils déjà autorisés quand le serveur
/// porte une étiquette Tailscale. Un collègue du même réseau n'en fait jamais partie.
fn iphones(status: &[u8], trusted: &[IpAddr]) -> Vec<IpAddr> {
    let Ok(Status { own: Some(own), peers }) = serde_json::from_slice(status) else {
        return Vec::new();
    };
    let peers = peers.unwrap_or_default();
    let owners: HashSet<i64> = match own.owner() {
        Some(owner) => HashSet::from([owner]),
        None => peers
            .values()
            .filter(|peer| trusted.iter().any(|ip| peer.has(*ip)))
            .filter_map(Node::owner)
            .collect(),
    };
    let mut found: Vec<IpAddr> = peers
        .values()
        .filter(|peer| peer.online && peer.system == "iOS")
        .filter(|peer| peer.owner().is_some_and(|owner| owners.contains(&owner)))
        .filter_map(|peer| {
            // Le lien contient une adresse IPv4 : le téléphone reviendra par la sienne.
            peer.ips.iter().flatten().copied().find(|ip| ip.is_ipv4() && net::is_tailscale(*ip))
        })
        .collect();
    found.sort();
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAC: IpAddr = IpAddr::V4(std::net::Ipv4Addr::new(100, 64, 0, 2));

    fn network(own: &str) -> Vec<u8> {
        format!(
            r#"{{"Self":{own},"Peer":{{
            "a":{{"UserID":7,"OS":"macOS","Online":true,"TailscaleIPs":["100.64.0.2"]}},
            "b":{{"UserID":7,"OS":"iOS","Online":true,"TailscaleIPs":["fd7a:115c:a1e0::3","100.64.0.3"]}},
            "c":{{"UserID":7,"OS":"iOS","Online":false,"TailscaleIPs":["100.64.0.4"]}},
            "d":{{"UserID":8,"OS":"iOS","Online":true,"TailscaleIPs":["100.64.0.5"]}},
            "e":{{"UserID":7,"OS":"iOS","Online":true,"TailscaleIPs":["192.168.1.6"]}},
            "f":{{"UserID":9,"OS":"iOS","Online":true,"Tags":["tag:kiosk"],"TailscaleIPs":["100.64.0.7"]}},
            "g":{{"UserID":9,"OS":"linux","Online":true,"Tags":["tag:ci"],"TailscaleIPs":["100.64.0.8"]}}}}}}"#
        )
        .into_bytes()
    }

    fn phone() -> Vec<IpAddr> {
        vec![IpAddr::from([100, 64, 0, 3])]
    }

    #[test]
    fn only_the_owner_s_phones_are_called() {
        let status = network(r#"{"UserID":7,"OS":"linux","TailscaleIPs":["100.64.0.1"]}"#);
        assert_eq!(iphones(&status, &[]), phone());
    }

    #[test]
    fn a_tagged_server_belongs_to_its_authorized_devices() {
        let status = network(r#"{"UserID":9,"OS":"linux","Tags":["tag:ci"]}"#);
        // Reliée par un tunnel SSH seulement, l'app Mac n'a pas d'adresse Tailscale connue.
        assert!(iphones(&status, &[]).is_empty());
        assert_eq!(iphones(&status, &[MAC]), phone());
        // Une autre machine étiquetée ne désigne personne.
        assert!(iphones(&status, &[IpAddr::from([100, 64, 0, 8])]).is_empty());
    }

    #[test]
    fn an_unreadable_status_calls_nobody() {
        for status in ["", "{}", r#"{"Self":null,"Peer":null}"#, r#"{"Self":{"UserID":7}}"#] {
            assert!(iphones(status.as_bytes(), &[MAC]).is_empty(), "{status}");
        }
    }

    #[test]
    fn calls_are_rare_unless_the_user_asks() {
        let phones = Phones::default();
        let device = |created_at_ms| Device {
            id: "d".into(),
            name: "Mac".into(),
            created_at_ms,
            last_seen_ms: None,
            current: false,
        };
        assert_eq!(phones.pace(&[device(now_ms())]), Some(FRESH_INTERVAL));
        assert_eq!(phones.pace(&[device(0)]), Some(CALM_INTERVAL));
        let two = [device(0), device(now_ms())];
        assert_eq!(phones.pace(&two), None, "un second appareil est relié : plus d'appel");
        phones.seek();
        assert_eq!(phones.pace(&two), Some(SEEK_INTERVAL));
        phones.rest();
        assert_eq!(phones.pace(&two), None);
        let ip = phone()[0];
        phones.answered(ip, false);
        assert!(!phones.is_due(ip), "un téléphone muet attend plus longtemps");
        for _ in 0..12 {
            phones.answered(ip, false);
        }
        assert_eq!(phones.lock().silent[&ip].1, SILENT_INTERVAL);
        phones.seek();
        assert!(phones.is_due(ip), "une demande explicite repart de zéro");
    }

    #[test]
    fn a_revoked_or_local_address_says_nothing_about_the_owner() {
        let phones = Phones::default();
        phones.seen("tunnel", IpAddr::from([127, 0, 0, 1]));
        phones.seen("mac", MAC);
        assert_eq!(phones.lock().seen.len(), 1);
    }
}
