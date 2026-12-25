//! Liaison avec l'agent d'un serveur : Tailscale d'abord, tunnel SSH sinon, reprise automatique.

use std::net::SocketAddr;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use bytes::Bytes;
use futures_util::{SinkExt, StreamExt};
use http_body_util::{BodyExt, Full, LengthLimitError, Limited};
use hyper::client::conn::http1::{SendRequest, handshake};
use hyper::{Method, Request, StatusCode, header};
use hyper_util::rt::TokioIo;
use relay_protocol::system::Event;
use rustls::ClientConfig;
use rustls::pki_types::ServerName;
use serde::Serialize;
use serde_json::Value;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;
use tokio::sync::{Notify, watch};
use tokio_rustls::TlsConnector;
use tokio_rustls::client::TlsStream;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::{Error as WsError, Message};

use crate::failure::{Failure, Outcome};
use crate::keys;
use crate::network::is_tailscale;
use crate::secrets::ServerSecrets;
use crate::ssh::{Credential, Ssh};
use crate::store::Server;
use crate::tls;

const DIRECT_LIMIT: Duration = Duration::from_secs(4);
const REQUEST_LIMIT: Duration = Duration::from_secs(30);
/// Un commit attend les contrôles du projet, une copie sort tous ses fichiers.
const PATIENT_LIMIT: Duration = Duration::from_secs(330);
const UPLOAD_LIMIT: Duration = Duration::from_secs(600);
/// L'agent envoie un signe de vie toutes les 20 secondes.
const SILENCE_LIMIT: Duration = Duration::from_secs(45);
const TICK: Duration = Duration::from_secs(5);
const BACKOFF: [u64; 6] = [500, 1000, 2000, 4000, 8000, 15000];
const IDLE_CONNECTIONS: usize = 4;
/// Bien plus que la plus longue réponse utile : un serveur ne doit pas pouvoir remplir la mémoire.
const BODY_LIMIT: usize = 32 << 20;

pub trait Stream: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Stream for T {}

type Tls = TlsStream<Box<dyn Stream>>;
pub type Socket = WebSocketStream<Tls>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Via {
    Tailscale,
    Tunnel,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Status {
    Connecting,
    Online {
        via: Via,
    },
    /// La liaison sera retentée seule, sauf si `retrying` est faux.
    Offline {
        failure: Failure,
        retrying: bool,
    },
}

enum Route {
    Direct(SocketAddr),
    Tunnel(Arc<Ssh>, u16),
}

impl Route {
    fn via(&self) -> Via {
        match self {
            Self::Direct(_) => Via::Tailscale,
            Self::Tunnel(..) => Via::Tunnel,
        }
    }
}

pub struct Link {
    server: Server,
    secrets: ServerSecrets,
    tls: Arc<ClientConfig>,
    status: watch::Sender<Status>,
    route: Mutex<Option<Arc<Route>>>,
    idle: Mutex<Vec<SendRequest<Full<Bytes>>>>,
    poke: Notify,
}

pub type OnEvent = Arc<dyn Fn(Event) + Send + Sync>;

/// Arrête la liaison quand il est abandonné.
pub struct Guard(tokio::task::JoinHandle<()>);

impl Guard {
    pub fn spawn(work: impl Future<Output = ()> + Send + 'static) -> Self {
        Self(tokio::spawn(work))
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        self.0.abort();
    }
}

impl Link {
    pub fn new(server: Server, secrets: ServerSecrets) -> Outcome<Arc<Self>> {
        let agent = server.agent.as_ref().ok_or(Failure::new("agent_missing"))?;
        if secrets.token.is_none() {
            return Err(Failure::new("token_missing"));
        }
        Ok(Arc::new(Self {
            tls: tls::pinned(&agent.fingerprint)?,
            status: watch::Sender::new(Status::Connecting),
            route: Mutex::default(),
            idle: Mutex::default(),
            poke: Notify::new(),
            server,
            secrets,
        }))
    }

    /// Tient la liaison ouverte et transmet les changements signalés par l'agent.
    #[must_use]
    pub fn start(self: &Arc<Self>, on_event: OnEvent) -> Guard {
        let link = Arc::clone(self);
        Guard::spawn(async move { link.hold(on_event).await })
    }

    pub fn status(&self) -> watch::Receiver<Status> {
        self.status.subscribe()
    }

    /// Retente tout de suite : réseau revenu, Mac réveillé, ou demande de l'utilisateur.
    pub fn poke(&self) {
        self.poke.notify_one();
    }

    fn set(&self, status: Status) {
        self.status.send_if_modified(|current| {
            let changed = *current != status;
            *current = status;
            changed
        });
    }

    /// Empreinte du certificat exigée par cette liaison, vérifiée avec ses secrets.
    #[must_use]
    pub fn fingerprint(&self) -> &str {
        self.server.agent.as_ref().map_or("", |agent| &agent.fingerprint)
    }

    fn port(&self) -> u16 {
        self.server.agent.as_ref().map_or(relay_protocol::DEFAULT_PORT, |agent| agent.port)
    }

    async fn hold(&self, on_event: OnEvent) {
        let mut failures = 0;
        loop {
            let failure = match self.connect().await {
                Ok(socket) => {
                    failures = 0;
                    self.listen(socket, &on_event).await
                }
                Err(failure) => failure,
            };
            *self.route.lock().unwrap_or_else(PoisonError::into_inner) = None;
            self.idle.lock().unwrap_or_else(PoisonError::into_inner).clear();
            // Ces refus ne se règlent pas en insistant.
            let fatal = [
                "unauthorized",
                "certificate_changed",
                "host_key_changed",
                "key_refused",
                "tunnel_forbidden",
            ];
            let retrying = !fatal.contains(&&*failure.code);
            tracing::info!(%failure, retrying, "link lost");
            self.set(Status::Offline { failure, retrying });
            let wait = Duration::from_millis(BACKOFF[failures.min(BACKOFF.len() - 1)]);
            failures += 1;
            let pause = async {
                if retrying {
                    tokio::time::sleep(wait).await;
                } else {
                    std::future::pending::<()>().await;
                }
            };
            tokio::select! {
                () = pause => {}
                () = self.poke.notified() => failures = 0,
            }
        }
    }

    async fn connect(&self) -> Outcome<Socket> {
        if failures_visible(&self.status.borrow()) {
            self.set(Status::Connecting);
        }
        let route = Arc::new(self.find_route().await?);
        let via = route.via();
        *self.route.lock().unwrap_or_else(PoisonError::into_inner) = Some(route);
        let socket = self.socket("/v1/events").await?;
        self.set(Status::Online { via });
        Ok(socket)
    }

    async fn find_route(&self) -> Outcome<Route> {
        let port = self.port();
        let mut failure = None;
        for ip in self.server.tailscale.iter().filter(|ip| is_tailscale(**ip)) {
            let address = SocketAddr::new(*ip, port);
            match tokio::time::timeout(DIRECT_LIMIT, self.dial(address)).await {
                Ok(Ok(_)) => return Ok(Route::Direct(address)),
                // Mauvais certificat à la bonne adresse : le tunnel n'arrangerait rien.
                Ok(Err(error)) if error.code == "certificate_changed" => return Err(error),
                Ok(Err(error)) => failure = Some(error),
                Err(_) => failure = Some(Failure::new("unreachable")),
            }
        }
        let credential = match &self.secrets.ssh_key {
            Some(key) => Credential::Dedicated(Box::new(keys::parse(key, None)?)),
            None => Credential::Automatic,
        };
        let connecting =
            Ssh::connect(&self.server.target, &self.server.host_fingerprint, &credential);
        let ssh = connecting.await.map_err(|error| match failure {
            // Sans réseau du tout, la première cause est la plus parlante.
            Some(first) if error.code == "unreachable" => first,
            _ => error,
        })?;
        // L'agent répond-il vraiment derrière le tunnel ?
        let stream: Box<dyn Stream> = Box::new(ssh.tunnel(port).await?);
        self.secure(stream).await?;
        Ok(Route::Tunnel(Arc::new(ssh), port))
    }

    async fn dial(&self, address: SocketAddr) -> Outcome<Tls> {
        let stream = TcpStream::connect(address)
            .await
            .map_err(|error| Failure::with("unreachable", error))?;
        let _ = stream.set_nodelay(true);
        self.secure(Box::new(stream)).await
    }

    async fn secure(&self, stream: Box<dyn Stream>) -> Outcome<Tls> {
        let name = ServerName::try_from("relay-agent")
            .map_err(|error| Failure::with("tls_failed", error))?;
        let connector = TlsConnector::from(Arc::clone(&self.tls));
        let shaking = connector.connect(name, stream);
        match tokio::time::timeout(DIRECT_LIMIT * 2, shaking).await {
            Ok(Ok(stream)) => Ok(stream),
            Ok(Err(error)) if error.to_string().contains(tls::MISMATCH) => {
                Err(Failure::new("certificate_changed"))
            }
            Ok(Err(error)) => Err(Failure::with("agent_unreachable", error)),
            Err(_) => Err(Failure::new("unreachable")),
        }
    }

    async fn stream(&self) -> Outcome<Tls> {
        let route = self.route.lock().unwrap_or_else(PoisonError::into_inner).clone();
        match &*route.ok_or(Failure::new("offline"))? {
            Route::Direct(address) => {
                let dialing = tokio::time::timeout(DIRECT_LIMIT * 2, self.dial(*address));
                dialing.await.unwrap_or(Err(Failure::new("unreachable")))
            }
            Route::Tunnel(ssh, port) => self.secure(Box::new(ssh.tunnel(*port).await?)).await,
        }
    }

    fn bearer(&self) -> String {
        format!("Bearer {}", self.secrets.token.as_deref().unwrap_or_default())
    }

    /// Ouvre un WebSocket vers une route de l'agent.
    pub async fn socket(&self, path: &str) -> Outcome<Socket> {
        let mut request = format!("wss://relay-agent{path}")
            .into_client_request()
            .map_err(|error| Failure::with("invalid_request", error))?;
        let bearer = self.bearer().parse().map_err(|_| Failure::new("token_missing"))?;
        request.headers_mut().insert(header::AUTHORIZATION, bearer);
        let opening = tokio_tungstenite::client_async(request, self.stream().await?);
        match tokio::time::timeout(REQUEST_LIMIT, opening).await {
            Ok(Ok((socket, _))) => Ok(socket),
            Ok(Err(WsError::Http(response))) => {
                let body = response.body().as_deref().unwrap_or_default();
                Err(refusal(response.status(), body))
            }
            Ok(Err(error)) => Err(Failure::with("agent_unreachable", error)),
            Err(_) => Err(Failure::new("unreachable")),
        }
    }

    /// Suit les événements jusqu'à la perte de la liaison.
    async fn listen(&self, mut socket: Socket, on_event: &OnEvent) -> Failure {
        let mut last = SystemTime::now();
        let mut tick = SystemTime::now();
        loop {
            tokio::select! {
                message = socket.next() => {
                    last = SystemTime::now();
                    match message {
                        Some(Ok(Message::Text(text))) => match serde_json::from_str(&text) {
                            Ok(event) => on_event(event),
                            // Événement d'un agent plus récent.
                            Err(error) => tracing::debug!(%error, "unknown event"),
                        },
                        Some(Ok(Message::Close(_))) | None => return Failure::new("agent_unreachable"),
                        Some(Ok(_)) => {}
                        Some(Err(error)) => return Failure::with("agent_unreachable", error),
                    }
                }
                () = tokio::time::sleep(TICK) => {
                    let now = SystemTime::now();
                    let since = |then: SystemTime| now.duration_since(then).unwrap_or_default();
                    // Les délais de tokio s'arrêtent pendant la veille du Mac, pas l'heure murale.
                    let slept = since(tick) > TICK * 3;
                    tick = now;
                    if since(last) > SILENCE_LIMIT || (slept && !self.answers().await) {
                        return Failure::new("unreachable");
                    }
                }
                () = self.poke.notified() => {
                    if !self.answers().await {
                        return Failure::new("unreachable");
                    }
                }
            }
            if let Err(WsError::ConnectionClosed | WsError::AlreadyClosed) = socket.flush().await {
                return Failure::new("agent_unreachable");
            }
        }
    }

    async fn answers(&self) -> bool {
        self.idle.lock().unwrap_or_else(PoisonError::into_inner).clear();
        let health = self.request(Method::GET, "/v1/health", None);
        matches!(tokio::time::timeout(DIRECT_LIMIT, health).await, Ok(Ok(_)))
    }

    pub async fn request(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Outcome<Value> {
        let data = body.map(|body| Bytes::from(body.to_string())).unwrap_or_default();
        let place = path.split('?').next().unwrap_or(path);
        let slow = place == "/v1/sessions" || place.ends_with("/commit");
        let limit = if slow && method == Method::POST { PATIENT_LIMIT } else { REQUEST_LIMIT };
        self.send(method, path, "application/json", data, limit).await
    }

    pub async fn upload(&self, path: &str, data: Bytes) -> Outcome<Value> {
        self.send(Method::POST, path, "application/octet-stream", data, UPLOAD_LIMIT).await
    }

    async fn send(
        &self,
        method: Method,
        path: &str,
        kind: &str,
        data: Bytes,
        limit: Duration,
    ) -> Outcome<Value> {
        let request = || {
            Request::builder()
                .method(method.clone())
                .uri(path)
                .header(header::HOST, "relay-agent")
                .header(header::AUTHORIZATION, self.bearer())
                .header(header::CONTENT_TYPE, kind)
                .body(Full::new(data.clone()))
                .map_err(|error| Failure::with("invalid_request", error))
        };
        let work = async {
            // Une connexion gardée a pu mourir entre-temps. Seule une lecture est rejouée.
            if method == Method::GET
                && let Some(mut sender) = self.take_idle()
                && let Ok(response) = sender.send_request(request()?).await
            {
                return self.receive(sender, response).await;
            }
            let stream = TokioIo::new(self.stream().await?);
            let lost = |error: hyper::Error| Failure::with("agent_unreachable", error);
            let (mut sender, connection) = handshake(stream).await.map_err(lost)?;
            tokio::spawn(connection);
            let response = sender.send_request(request()?).await.map_err(lost)?;
            self.receive(sender, response).await
        };
        tokio::time::timeout(limit, work).await.unwrap_or(Err(Failure::new("unreachable")))
    }

    fn take_idle(&self) -> Option<SendRequest<Full<Bytes>>> {
        let mut idle = self.idle.lock().unwrap_or_else(PoisonError::into_inner);
        idle.retain(|sender| !sender.is_closed());
        let ready = idle.iter().position(SendRequest::is_ready)?;
        Some(idle.swap_remove(ready))
    }

    async fn receive(
        &self,
        sender: SendRequest<Full<Bytes>>,
        response: hyper::Response<hyper::body::Incoming>,
    ) -> Outcome<Value> {
        let status = response.status();
        let body = Limited::new(response.into_body(), BODY_LIMIT).collect().await;
        let body = body.map_err(|error| match error.downcast_ref::<LengthLimitError>() {
            Some(_) => Failure::new("response_too_large"),
            None => Failure::with("agent_unreachable", error),
        })?;
        let body = body.to_bytes();
        let mut idle = self.idle.lock().unwrap_or_else(PoisonError::into_inner);
        if idle.len() < IDLE_CONNECTIONS {
            idle.push(sender);
        }
        drop(idle);
        if !status.is_success() {
            return Err(refusal(status, &body));
        }
        if body.is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_slice(&body).map_err(|error| Failure::with("invalid_response", error))
    }
}

fn failures_visible(status: &Status) -> bool {
    // Pendant les essais automatiques, l'interface garde la cause affichée au lieu de clignoter.
    !matches!(status, Status::Offline { retrying: true, .. })
}

/// Erreur de l'API : son code est repris tel quel.
fn refusal(status: StatusCode, body: &[u8]) -> Failure {
    let parsed: Option<Value> = serde_json::from_slice(body).ok();
    let field = |name: &str| {
        let value = parsed.as_ref()?.get("error")?.get(name)?.as_str()?;
        Some(value.to_owned())
    };
    match field("code") {
        Some(code) => Failure { code: code.into(), detail: field("message") },
        None => Failure::with("agent_error", status),
    }
}
