//! Écoute réseau : TLS sur la machine et sur Tailscale, socket d'administration locale.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::os::unix::fs::PermissionsExt;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use hyper::Request;
use hyper::body::Incoming;
use hyper::service::service_fn;
use hyper_util::rt::{TokioIo, TokioTimer};
use tokio::net::{TcpListener, TcpStream, UnixListener};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio::task::JoinHandle;
use tokio_rustls::TlsAcceptor;
use tower::ServiceExt;

use crate::app::App;
use crate::config::Settings;
use crate::http::Peer;
use crate::net;

const HANDSHAKE_LIMIT: Duration = Duration::from_secs(10);
const MAX_CONNECTIONS: usize = 256;
const MAX_PER_PEER: usize = 64;
const TAILSCALE_INTERVAL: Duration = Duration::from_secs(15);

/// Ouvre un port après un dernier contrôle de l'adresse.
async fn bind(ip: IpAddr, port: u16) -> std::io::Result<TcpListener> {
    net::check(ip).map_err(std::io::Error::other)?;
    TcpListener::bind(SocketAddr::new(ip, port)).await
}

/// Connexions d'une même écoute. Chaque adresse d'écoute a les siennes : saturer celle de Tailscale
/// laisse le tunnel SSH disponible.
struct Slots {
    total: Arc<Semaphore>,
    peers: Mutex<HashMap<IpAddr, usize>>,
}

struct Slot {
    slots: Arc<Slots>,
    peer: IpAddr,
    _permit: OwnedSemaphorePermit,
}

impl Slots {
    fn new() -> Arc<Self> {
        let total = Arc::new(Semaphore::new(MAX_CONNECTIONS));
        Arc::new(Self { total, peers: Mutex::default() })
    }

    /// `None` si ce client a déjà trop de connexions. Un tunnel SSH les fait toutes venir de la machine.
    fn take(self: &Arc<Self>, peer: IpAddr, permit: OwnedSemaphorePermit) -> Option<Slot> {
        let mut peers = self.peers.lock().unwrap_or_else(PoisonError::into_inner);
        let count = peers.entry(peer).or_default();
        if *count >= MAX_PER_PEER && !peer.is_loopback() {
            return None;
        }
        *count += 1;
        Some(Slot { slots: Arc::clone(self), peer, _permit: permit })
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        let mut peers = self.slots.peers.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(count) = peers.get_mut(&self.peer) {
            *count -= 1;
            if *count == 0 {
                peers.remove(&self.peer);
            }
        }
    }
}

fn spawn(listener: TcpListener, acceptor: TlsAcceptor, router: Router) -> JoinHandle<()> {
    let slots = Slots::new();
    tokio::spawn(async move {
        loop {
            let Ok(permit) = Arc::clone(&slots.total).acquire_owned().await else { return };
            let (stream, peer) = match listener.accept().await {
                Ok((stream, address)) => (stream, address.ip().to_canonical()),
                Err(error) => {
                    // Plus de descripteurs libres, par exemple : insister aussitôt n'aide pas.
                    tracing::warn!(%error, "accept failed");
                    tokio::time::sleep(Duration::from_millis(200)).await;
                    continue;
                }
            };
            let Some(slot) = slots.take(peer, permit) else { continue };
            tokio::spawn(serve(stream, peer, acceptor.clone(), router.clone(), slot));
        }
    })
}

async fn serve(
    stream: TcpStream,
    peer: IpAddr,
    acceptor: TlsAcceptor,
    router: Router,
    _slot: Slot,
) {
    let _ = stream.set_nodelay(true);
    let handshake = tokio::time::timeout(HANDSHAKE_LIMIT, acceptor.accept(stream));
    let Ok(Ok(stream)) = handshake.await else { return };
    let service = service_fn(move |request: Request<Incoming>| {
        let mut request = request.map(Body::new);
        request.extensions_mut().insert(Peer(peer));
        router.clone().oneshot(request)
    });
    let connection = hyper::server::conn::http1::Builder::new()
        .timer(TokioTimer::new())
        .header_read_timeout(HANDSHAKE_LIMIT)
        .serve_connection(TokioIo::new(stream), service)
        .with_upgrades();
    if let Err(error) = connection.await {
        tracing::debug!(%error, "connection closed");
    }
}

/// Écoute jusqu'à la fin du programme. L'échec sur `127.0.0.1` est fatal ; Tailscale peut arriver
/// plus tard, disparaître et changer d'adresse.
pub async fn run(app: Arc<App>, acceptor: TlsAcceptor, router: Router) -> std::io::Result<()> {
    let Settings { port, tailscale, .. } = app.config.get();
    let local = IpAddr::V4(Ipv4Addr::LOCALHOST);
    let listener = bind(local, port).await?;
    let port = listener.local_addr()?.port();
    let local_address = SocketAddr::new(local, port).to_string();
    let mut listeners: HashMap<IpAddr, JoinHandle<()>> = HashMap::new();
    let _local = spawn(listener, acceptor.clone(), router.clone());
    loop {
        let current = if tailscale { net::tailscale_ips().await } else { Vec::new() };
        listeners.retain(|ip, task| {
            let kept = current.contains(ip) && !task.is_finished();
            if !kept {
                task.abort();
            }
            kept
        });
        for ip in current {
            if listeners.contains_key(&ip) {
                continue;
            }
            match bind(ip, port).await {
                Ok(listener) => {
                    let task = spawn(listener, acceptor.clone(), router.clone());
                    listeners.insert(ip, task);
                }
                Err(error) => tracing::warn!(%error, %ip, "cannot listen on this address yet"),
            }
        }
        let mut addresses = vec![local_address.clone()];
        let mut remote: Vec<_> =
            listeners.keys().map(|ip| SocketAddr::new(*ip, port).to_string()).collect();
        remote.sort();
        addresses.extend(remote);
        *app.listening.lock().unwrap_or_else(PoisonError::into_inner) = addresses;
        tokio::time::sleep(TAILSCALE_INTERVAL).await;
    }
}

/// Socket réservée à l'utilisateur : le système de fichiers fait office d'authentification.
pub fn admin(app: &App, router: Router) -> std::io::Result<()> {
    let path = app.paths.admin_socket();
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(&path)?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    tokio::spawn(async move {
        if let Err(error) = axum::serve(listener, router).await {
            tracing::error!(%error, "admin socket stopped");
        }
    });
    Ok(())
}
