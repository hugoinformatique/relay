//! Une app en développement sur le serveur, ouverte dans le navigateur du Mac : un port local, relié au
//! sien par SSH. Il n'écoute que sur ce Mac, et seulement après un clic. Rien n'est exposé sur Internet.

use std::collections::HashMap;
use std::io::ErrorKind;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use futures_util::future::{BoxFuture, join_all};
use russh::ChannelStream;
use russh::client::Msg;
use tokio::io::copy_bidirectional;
use tokio::net::{TcpListener, TcpStream};
use tokio::time::{Instant, timeout};

use crate::failure::{Failure, Outcome};
use crate::link::Guard;
use crate::ssh::Ssh;

const LOCAL: [IpAddr; 2] = [IpAddr::V4(Ipv4Addr::LOCALHOST), IpAddr::V6(Ipv6Addr::LOCALHOST)];
/// Sans une seule connexion pendant ce temps, le port du Mac est rendu.
const IDLE: Duration = Duration::from_secs(60 * 60);
/// L'app s'est arrêtée sur le serveur : le temps d'un redémarrage, puis le port est rendu.
const GONE: Duration = Duration::from_secs(2 * 60);
const ROUND: Duration = Duration::from_secs(10);

/// Rend la connexion SSH du serveur, rouverte si besoin.
pub type Dial = Arc<dyn Fn() -> BoxFuture<'static, Outcome<Arc<Ssh>>> + Send + Sync>;

/// Serveur, puis port de l'app sur ce serveur.
type Key = (String, u16);

#[derive(Default)]
pub struct Forwards {
    list: Mutex<HashMap<Key, Forward>>,
    /// Deux clics rapprochés donnent la même adresse.
    opening: tokio::sync::Mutex<()>,
}

struct Forward {
    local: u16,
    host: IpAddr,
    state: Arc<State>,
    _listening: Guard,
}

struct State {
    open: AtomicUsize,
    seen: Mutex<Seen>,
}

#[derive(Clone, Copy)]
struct Seen {
    /// Dernière connexion aboutie ou terminée.
    served: Instant,
    /// Premier refus de l'app depuis.
    refused: Option<Instant>,
}

impl State {
    fn new() -> Self {
        let seen = Seen { served: Instant::now(), refused: None };
        Self { open: AtomicUsize::new(0), seen: Mutex::new(seen) }
    }

    fn served(&self) {
        *self.seen() = Seen { served: Instant::now(), refused: None };
    }

    fn refused(&self) {
        self.seen().refused.get_or_insert_with(Instant::now);
    }

    /// Plus personne ne s'en sert : le port du Mac est à rendre.
    fn over(&self, now: Instant) -> bool {
        let Seen { served, refused } = *self.seen();
        let gone = refused.is_some_and(|since| now.duration_since(since) > GONE);
        self.open.load(Ordering::Relaxed) == 0 && (gone || now.duration_since(served) > IDLE)
    }

    fn seen(&self) -> MutexGuard<'_, Seen> {
        self.seen.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Forwards {
    /// Relie un port du Mac à l'app, et rend son numéro : le même que sur le serveur s'il est libre, pour
    /// que les adresses écrites dans l'app restent justes.
    pub async fn open(&self, server: &str, host: IpAddr, port: u16, dial: Dial) -> Outcome<u16> {
        if !host.is_loopback() || port == 0 {
            return Err(Failure::new("invalid_request"));
        }
        // L'app répond-elle, et le serveur accepte-t-il ce passage ? Mieux vaut le dire ici que dans une
        // page blanche.
        drop(reach(&dial, host, port).await?);
        let key = (server.to_owned(), port);
        let _opening = self.opening.lock().await;
        if let Some(local) = self.existing(&key, host) {
            return Ok(local);
        }
        let (listeners, local) = listen(port).await?;
        let state = Arc::new(State::new());
        let accepting = {
            let state = Arc::clone(&state);
            async move {
                let doors = listeners.iter().map(|door| serve(door, host, port, &state, &dial));
                let closing = async {
                    while !state.over(Instant::now()) {
                        tokio::time::sleep(ROUND).await;
                    }
                };
                tokio::select! {
                    _ = join_all(doors) => {},
                    () = closing => {},
                }
            }
        };
        let forward = Forward { local, host, state, _listening: Guard::spawn(accepting) };
        self.lock().insert(key, forward);
        Ok(local)
    }

    fn existing(&self, key: &Key, host: IpAddr) -> Option<u16> {
        let mut forwards = self.lock();
        let now = Instant::now();
        // Relancée sur une autre adresse, l'app reprend le même port du Mac.
        forwards.retain(|kept, forward| {
            !forward.state.over(now) && (kept != key || forward.host == host)
        });
        let forward = forwards.get(key)?;
        forward.state.served();
        Some(forward.local)
    }

    /// Rend les ports ouverts pour ce serveur.
    pub fn close(&self, server: &str) {
        self.lock().retain(|(owner, _), _| owner != server);
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<Key, Forward>> {
        self.list.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// L'app, à travers SSH. Une connexion coupée pendant la veille du Mac est refaite une fois.
async fn reach(dial: &Dial, host: IpAddr, port: u16) -> Outcome<ChannelStream<Msg>> {
    let ssh = dial().await?;
    let failure = match ssh.tunnel_to(host, port).await {
        Ok(stream) => return Ok(stream),
        Err(failure) => failure,
    };
    let failure = match failure.code.as_ref() {
        "ssh_interrupted" | "unreachable" => {
            ssh.close().await;
            match dial().await?.tunnel_to(host, port).await {
                Ok(stream) => return Ok(stream),
                Err(failure) => failure,
            }
        }
        _ => failure,
    };
    Err(if failure.code == "agent_unreachable" { Failure::new("app_unreachable") } else { failure })
}

async fn serve(door: &TcpListener, host: IpAddr, port: u16, state: &Arc<State>, dial: &Dial) {
    loop {
        let Ok((browser, _)) = door.accept().await else {
            tokio::time::sleep(Duration::from_millis(200)).await;
            continue;
        };
        tokio::spawn(carry(browser, host, port, Arc::clone(state), Arc::clone(dial)));
    }
}

/// Une connexion du navigateur, du début à la fin.
async fn carry(mut browser: TcpStream, host: IpAddr, port: u16, state: Arc<State>, dial: Dial) {
    state.open.fetch_add(1, Ordering::Relaxed);
    if let Ok(mut app) = reach(&dial, host, port).await {
        state.served();
        let _ = copy_bidirectional(&mut browser, &mut app).await;
        state.served();
    } else {
        state.refused();
    }
    state.open.fetch_sub(1, Ordering::Relaxed);
}

/// Écoute sur ce port si rien ne l'occupe sur le Mac, sinon sur un port libre. `localhost` désigne les
/// deux adresses : les deux sont prises, ou le navigateur pourrait tomber sur une autre app.
async fn listen(port: u16) -> Outcome<(Vec<TcpListener>, u16)> {
    if !taken(port).await
        && let Some(bound) = bind(port).await
    {
        return Ok(bound);
    }
    for _ in 0..8 {
        if let Some(bound) = bind(0).await {
            return Ok(bound);
        }
    }
    Err(Failure::new("local_port_unavailable"))
}

/// macOS laisse écouter sur `127.0.0.1` un port déjà ouvert sur toutes les adresses, et détourne alors
/// l'app de l'utilisateur : seule une connexion dit s'il est pris.
async fn taken(port: u16) -> bool {
    let answers = LOCAL.map(|host| async move {
        let connecting = TcpStream::connect(SocketAddr::new(host, port));
        matches!(timeout(Duration::from_millis(300), connecting).await, Ok(Ok(_)))
    });
    join_all(answers).await.contains(&true)
}

async fn bind(port: u16) -> Option<(Vec<TcpListener>, u16)> {
    let [four, six] = LOCAL;
    let four = TcpListener::bind(SocketAddr::new(four, port)).await.ok()?;
    let port = four.local_addr().ok()?.port();
    match TcpListener::bind(SocketAddr::new(six, port)).await {
        Ok(six) => Some((vec![four, six], port)),
        Err(error) if error.kind() == ErrorKind::AddrInUse => None,
        // Un Mac sans IPv6.
        Err(_) => Some((vec![four], port)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_port_of_the_mac_is_never_taken_from_another_app() {
        let (listeners, port) = listen(0).await.unwrap();
        assert!(taken(port).await);
        let (_others, other) = listen(port).await.unwrap();
        assert_ne!(other, port);
        drop(listeners);
        assert_eq!(listen(port).await.unwrap().1, port);
    }

    #[test]
    fn an_unused_port_is_given_back() {
        let state = State::new();
        let now = Instant::now();
        assert!(!state.over(now + IDLE / 2));
        assert!(state.over(now + IDLE + ROUND));
        // Un redémarrage de l'app ne coupe rien, un arrêt durable rend le port.
        state.refused();
        assert!(!state.over(now + GONE / 2));
        assert!(state.over(now + GONE + ROUND));
        state.served();
        assert!(!state.over(now + GONE + ROUND));
        // Une page encore ouverte garde le sien.
        state.open.store(1, Ordering::Relaxed);
        assert!(!state.over(now + IDLE + ROUND));
    }

    #[tokio::test]
    async fn only_the_server_itself_can_be_reached() {
        let dial: Dial = Arc::new(|| Box::pin(async { Err(Failure::new("offline")) }));
        let forwards = Forwards::default();
        for (host, code) in [
            ("192.0.2.10", "invalid_request"),
            ("0.0.0.0", "invalid_request"),
            ("100.64.0.1", "invalid_request"),
            ("::1", "offline"),
        ] {
            let opened = forwards.open("s", host.parse().unwrap(), 3000, Arc::clone(&dial)).await;
            assert_eq!(opened.unwrap_err().code, code, "{host}");
        }
    }
}
