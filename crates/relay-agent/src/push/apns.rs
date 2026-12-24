//! Envoi à Apple : HTTP/2, jeton signé ES256. Rien n'est lu en retour, hormis la raison d'un refus.

use std::sync::Arc;
use std::time::{Duration, Instant};

use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use bytes::Bytes;
use http_body_util::{BodyExt, Full, Limited};
use hyper::client::conn::http2::SendRequest;
use hyper::{Method, Request, StatusCode};
use hyper_util::rt::{TokioExecutor, TokioIo, TokioTimer};
use relay_protocol::push::{PushEnvironment, PushKey};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{PrivatePkcs8KeyDer, ServerName};
use rustls::{ClientConfig, RootCertStore};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;

use crate::util::now_ms;

const LIMIT: Duration = Duration::from_secs(20);
/// Apple refuse un jeton de plus d'une heure, et qu'on en change plus d'une fois par vingt minutes.
const TOKEN_KEPT: Duration = Duration::from_secs(45 * 60);
const REASON_LIMIT: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Alert,
    Activity,
    /// Réveille l'app sans rien montrer.
    Background,
}

pub struct Message {
    pub environment: PushEnvironment,
    pub bundle: String,
    pub token: String,
    pub kind: Kind,
    /// 10 : tout de suite. 5 : quand le téléphone y est disposé.
    pub priority: u8,
    /// Au-delà, Apple renonce à livrer.
    pub expires_at_ms: i64,
    /// Une notification de même nom remplace la précédente.
    pub collapse: Option<String>,
    pub body: Value,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// Apple n'a pas répondu.
    Unreachable,
    /// Le jeton ne vaut plus rien : app supprimée, activité finie, mauvais environnement.
    Gone(String),
    Refused(String),
}

impl Refusal {
    #[must_use]
    pub fn reason(&self) -> &str {
        match self {
            Self::Unreachable => "unreachable",
            Self::Gone(reason) | Self::Refused(reason) => reason,
        }
    }
}

/// Clé prête à signer.
pub struct Signer {
    pair: EcdsaKeyPair,
    key_id: String,
    team_id: String,
    token: Option<(String, Instant)>,
}

impl Signer {
    /// `None` si ce n'est pas une clé APNs : dix caractères, courbe P-256.
    #[must_use]
    pub fn new(key: &PushKey) -> Option<Self> {
        let identifier =
            |text: &str| text.len() == 10 && text.bytes().all(|byte| byte.is_ascii_alphanumeric());
        if !identifier(&key.key_id) || !identifier(&key.team_id) {
            return None;
        }
        let der = PrivatePkcs8KeyDer::from_pem_slice(key.pem.as_bytes()).ok()?;
        let algorithm = &ECDSA_P256_SHA256_FIXED_SIGNING;
        let pair = EcdsaKeyPair::from_pkcs8(algorithm, der.secret_pkcs8_der()).ok()?;
        Some(Self { pair, key_id: key.key_id.clone(), team_id: key.team_id.clone(), token: None })
    }

    fn token(&mut self) -> Option<String> {
        if let Some((token, made)) = &self.token
            && made.elapsed() < TOKEN_KEPT
        {
            return Some(token.clone());
        }
        let part = |value: Value| URL_SAFE_NO_PAD.encode(value.to_string());
        let head = part(json!({ "alg": "ES256", "kid": self.key_id }));
        let claims = part(json!({ "iss": self.team_id, "iat": now_ms() / 1000 }));
        let text = format!("{head}.{claims}");
        let signature = self.pair.sign(&SystemRandom::new(), text.as_bytes()).ok()?;
        let token = format!("{text}.{}", URL_SAFE_NO_PAD.encode(signature.as_ref()));
        self.token = Some((token.clone(), Instant::now()));
        Some(token)
    }
}

/// Où joindre Apple. Les essais visent un faux serveur local.
#[derive(Clone)]
struct Endpoint {
    host: String,
    port: u16,
    address: Option<std::net::SocketAddr>,
}

type Link = SendRequest<Full<Bytes>>;

pub struct Apns {
    sandbox: Endpoint,
    production: Endpoint,
    tls: TlsConnector,
    signer: tokio::sync::Mutex<Option<Signer>>,
    links: tokio::sync::Mutex<[Option<Link>; 2]>,
}

impl Apns {
    #[must_use]
    pub fn new(signer: Option<Signer>) -> Option<Self> {
        let mut roots = RootCertStore::empty();
        roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        let at = |host: &str| Endpoint { host: host.to_owned(), port: 443, address: None };
        Self::to(at("api.sandbox.push.apple.com"), at("api.push.apple.com"), roots, signer)
    }

    fn to(
        sandbox: Endpoint,
        production: Endpoint,
        roots: RootCertStore,
        signer: Option<Signer>,
    ) -> Option<Self> {
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let mut config = ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .ok()?
            .with_root_certificates(roots)
            .with_no_client_auth();
        config.alpn_protocols = vec![b"h2".to_vec()];
        Some(Self {
            sandbox,
            production,
            tls: TlsConnector::from(Arc::new(config)),
            signer: tokio::sync::Mutex::new(signer),
            links: tokio::sync::Mutex::default(),
        })
    }

    pub async fn set_signer(&self, signer: Option<Signer>) {
        *self.signer.lock().await = signer;
    }

    pub async fn ready(&self) -> bool {
        self.signer.lock().await.is_some()
    }

    async fn connect(&self, to: &Endpoint) -> std::io::Result<Link> {
        let stream = match to.address {
            Some(address) => TcpStream::connect(address).await?,
            None => TcpStream::connect((to.host.as_str(), to.port)).await?,
        };
        stream.set_nodelay(true)?;
        let name = ServerName::try_from(to.host.clone()).map_err(std::io::Error::other)?;
        let stream = self.tls.connect(name, stream).await?;
        let (link, connection) = hyper::client::conn::http2::Builder::new(TokioExecutor::new())
            .timer(TokioTimer::new())
            // Une liaison coupée sans un mot se découvre avant le prochain envoi pressé.
            .keep_alive_interval(Duration::from_secs(60))
            .keep_alive_timeout(Duration::from_secs(15))
            .handshake(TokioIo::new(stream))
            .await
            .map_err(std::io::Error::other)?;
        tokio::spawn(async move {
            if let Err(error) = connection.await {
                tracing::debug!(%error, "connection to Apple closed");
            }
        });
        Ok(link)
    }

    async fn link(&self, environment: PushEnvironment, fresh: bool) -> std::io::Result<Link> {
        let (slot, endpoint) = match environment {
            PushEnvironment::Sandbox => (0, &self.sandbox),
            PushEnvironment::Production => (1, &self.production),
        };
        let mut links = self.links.lock().await;
        if let Some(link) = links[slot].as_ref().filter(|link| !fresh && !link.is_closed()) {
            return Ok(link.clone());
        }
        let link = self.connect(endpoint).await?;
        links[slot] = Some(link.clone());
        Ok(link)
    }

    /// Envoie, une seconde fois sur une liaison neuve si la première s'est révélée morte.
    pub async fn send(&self, message: &Message) -> Result<(), Refusal> {
        let mut last = Refusal::Unreachable;
        for fresh in [false, true] {
            let sent = tokio::time::timeout(LIMIT, self.attempt(message, fresh));
            match sent.await.unwrap_or(Err(Refusal::Unreachable)) {
                Err(Refusal::Unreachable) => {}
                Err(Refusal::Refused(reason)) if reason == "ExpiredProviderToken" && !fresh => {
                    if let Some(signer) = self.signer.lock().await.as_mut() {
                        signer.token = None;
                    }
                    last = Refusal::Refused(reason);
                }
                done => return done,
            }
        }
        Err(last)
    }

    async fn attempt(&self, message: &Message, fresh: bool) -> Result<(), Refusal> {
        let token = self.signer.lock().await.as_mut().and_then(Signer::token);
        let token = token.ok_or_else(|| Refusal::Refused("NoKey".to_owned()))?;
        let host = match message.environment {
            PushEnvironment::Sandbox => &self.sandbox.host,
            PushEnvironment::Production => &self.production.host,
        };
        let (kind, topic) = match message.kind {
            Kind::Alert => ("alert", message.bundle.clone()),
            Kind::Background => ("background", message.bundle.clone()),
            Kind::Activity => {
                ("liveactivity", format!("{}.push-type.liveactivity", message.bundle))
            }
        };
        let mut request = Request::builder()
            .method(Method::POST)
            .uri(format!("https://{host}/3/device/{}", message.token))
            .header("authorization", format!("bearer {token}"))
            .header("apns-push-type", kind)
            .header("apns-topic", topic)
            .header("apns-priority", message.priority.to_string())
            .header("apns-expiration", (message.expires_at_ms / 1000).to_string());
        if let Some(collapse) = &message.collapse {
            request = request.header("apns-collapse-id", collapse);
        }
        let request = request
            .body(Full::new(Bytes::from(message.body.to_string())))
            .map_err(|_| Refusal::Refused("BadRequest".to_owned()))?;
        let unreachable = |error: &dyn std::fmt::Display| {
            tracing::debug!(%error, "Apple is unreachable");
            Refusal::Unreachable
        };
        let mut link =
            self.link(message.environment, fresh).await.map_err(|error| unreachable(&error))?;
        link.ready().await.map_err(|error| unreachable(&error))?;
        let response = link.send_request(request).await.map_err(|error| unreachable(&error))?;
        let status = response.status();
        if status == StatusCode::OK {
            return Ok(());
        }
        let body = Limited::new(response.into_body(), REASON_LIMIT).collect().await;
        let body = body.map(http_body_util::Collected::to_bytes).unwrap_or_default();
        Err(refusal(status, &body))
    }
}

fn refusal(status: StatusCode, body: &[u8]) -> Refusal {
    #[derive(Deserialize)]
    struct Body {
        reason: String,
    }
    let reason = serde_json::from_slice::<Body>(body).map(|body| body.reason);
    // La raison vient d'Apple, mais elle est montrée et journalisée : elle reste un simple mot.
    let word =
        |text: &String| text.len() < 64 && text.bytes().all(|byte| byte.is_ascii_alphanumeric());
    let reason = reason.ok().filter(word).unwrap_or_else(|| status.as_u16().to_string());
    let gone = ["BadDeviceToken", "DeviceTokenNotForTopic", "ExpiredToken", "Unregistered"];
    if status == StatusCode::GONE || gone.contains(&reason.as_str()) {
        Refusal::Gone(reason)
    } else {
        Refusal::Refused(reason)
    }
}

#[cfg(test)]
pub mod fake {
    //! Faux serveur d'Apple : vrai TLS, vrai HTTP/2.

    use super::*;
    use hyper::service::service_fn;
    use std::sync::Mutex;
    use tokio::net::TcpListener;
    use tokio_rustls::TlsAcceptor;

    #[derive(Debug, Clone)]
    pub struct Received {
        pub path: String,
        pub headers: hyper::HeaderMap,
        pub body: Value,
    }

    #[derive(Default)]
    pub struct Apple {
        pub received: Mutex<Vec<Received>>,
        /// Refus à donner, du premier au dernier. Ensuite, tout est accepté.
        pub answers: Mutex<Vec<(u16, &'static str)>>,
    }

    /// Clé de test, créée à chaque passage : aucune clé privée dans le dépôt.
    static PEM: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
        let kind = &rcgen::PKCS_ECDSA_P256_SHA256;
        rcgen::KeyPair::generate_for(kind).unwrap().serialize_pem()
    });

    pub fn key() -> PushKey {
        PushKey { key_id: "ABC123DEFG".into(), team_id: "DEF123GHIJ".into(), pem: PEM.clone() }
    }

    pub async fn start(apple: Arc<Apple>) -> Apns {
        let pair = rcgen::KeyPair::generate().unwrap();
        let params = rcgen::CertificateParams::new(vec!["apple.test".to_owned()]).unwrap();
        let certificate = params.self_signed(&pair).unwrap();
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let mut config = rustls::ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(
                vec![certificate.der().clone()],
                PrivatePkcs8KeyDer::from(pair.serialize_der()).into(),
            )
            .unwrap();
        config.alpn_protocols = vec![b"h2".to_vec()];
        let mut roots = RootCertStore::empty();
        roots.add(certificate.der().clone()).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let acceptor = TlsAcceptor::from(Arc::new(config));
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let (apple, acceptor) = (Arc::clone(&apple), acceptor.clone());
                tokio::spawn(async move {
                    let stream = acceptor.accept(stream).await.unwrap();
                    let service = service_fn(move |request: Request<hyper::body::Incoming>| {
                        let apple = Arc::clone(&apple);
                        async move {
                            let (head, body) = request.into_parts();
                            let body = body.collect().await.unwrap().to_bytes();
                            apple.received.lock().unwrap().push(Received {
                                path: head.uri.path().to_owned(),
                                headers: head.headers,
                                body: serde_json::from_slice(&body).unwrap(),
                            });
                            let answer = {
                                let mut answers = apple.answers.lock().unwrap();
                                (!answers.is_empty()).then(|| answers.remove(0))
                            };
                            let (status, reason) = answer.unwrap_or((200, ""));
                            let body = if status == 200 {
                                String::new()
                            } else {
                                json!({ "reason": reason }).to_string()
                            };
                            let response = hyper::Response::builder().status(status);
                            response.body(Full::new(Bytes::from(body)))
                        }
                    });
                    let _ = hyper::server::conn::http2::Builder::new(TokioExecutor::new())
                        .serve_connection(TokioIo::new(stream), service)
                        .await;
                });
            }
        });
        let endpoint = Endpoint { host: "apple.test".into(), port: 443, address: Some(address) };
        Apns::to(endpoint.clone(), endpoint, roots, Signer::new(&key())).unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::fake::{Apple, key, start};
    use super::*;
    use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED, KeyPair, UnparsedPublicKey};

    fn message(kind: Kind) -> Message {
        Message {
            environment: PushEnvironment::Production,
            bundle: "app.test".into(),
            token: "abcd".into(),
            kind,
            priority: 10,
            expires_at_ms: 5_000,
            collapse: Some("ask".into()),
            body: json!({ "aps": {} }),
        }
    }

    #[tokio::test]
    async fn a_message_is_signed_addressed_and_sent_over_one_connection() {
        let apple = Arc::new(Apple::default());
        let apns = start(Arc::clone(&apple)).await;
        apns.send(&message(Kind::Activity)).await.unwrap();
        apns.send(&message(Kind::Alert)).await.unwrap();
        let received = apple.received.lock().unwrap().clone();
        assert_eq!(received[0].path, "/3/device/abcd");
        let header = |index: usize, name: &str| {
            received[index].headers.get(name).unwrap().to_str().unwrap().to_owned()
        };
        assert_eq!(header(0, "apns-topic"), "app.test.push-type.liveactivity");
        assert_eq!(header(1, "apns-topic"), "app.test");
        assert_eq!(header(0, "apns-expiration"), "5");
        let token = header(0, "authorization");
        assert_eq!(token, header(1, "authorization"));
        let token = token.strip_prefix("bearer ").unwrap();
        let (text, signature) = token.rsplit_once('.').unwrap();
        let signature = URL_SAFE_NO_PAD.decode(signature).unwrap();
        let signer = Signer::new(&key()).unwrap();
        UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, signer.pair.public_key().as_ref())
            .verify(text.as_bytes(), &signature)
            .unwrap();
        let head = URL_SAFE_NO_PAD.decode(text.split('.').next().unwrap()).unwrap();
        let head: Value = serde_json::from_slice(&head).unwrap();
        assert_eq!(head, json!({ "alg": "ES256", "kid": "ABC123DEFG" }));
    }

    #[tokio::test]
    async fn refusals_are_told_apart() {
        let apple = Arc::new(Apple::default());
        let apns = start(Arc::clone(&apple)).await;
        *apple.answers.lock().unwrap() = vec![
            (410, "Unregistered"),
            (403, "InvalidProviderToken"),
            (403, "ExpiredProviderToken"),
        ];
        let sent = apns.send(&message(Kind::Alert)).await;
        assert_eq!(sent, Err(Refusal::Gone("Unregistered".into())));
        let sent = apns.send(&message(Kind::Alert)).await;
        assert_eq!(sent, Err(Refusal::Refused("InvalidProviderToken".into())));
        // Un jeton périmé est refait, et l'envoi repart.
        assert_eq!(apns.send(&message(Kind::Alert)).await, Ok(()));
        assert_eq!(apple.received.lock().unwrap().len(), 4);
    }

    #[test]
    fn only_a_real_key_is_accepted() {
        let with = |key_id: &str, pem: &str| {
            Signer::new(&PushKey { key_id: key_id.into(), pem: pem.into(), ..key() })
        };
        assert!(with("ABC123DEFG", &key().pem).is_some());
        assert!(with("ABC", &key().pem).is_none());
        assert!(with("ABC123DEF/", &key().pem).is_none());
        assert!(with("ABC123DEFG", "rien").is_none());
        assert!(!format!("{:?}", key()).contains("PRIVATE"));
    }

    #[test]
    fn a_strange_reason_is_not_repeated() {
        let read = |body: &[u8]| refusal(StatusCode::BAD_REQUEST, body);
        assert_eq!(read(b"{\"reason\":\"<b>x</b>\"}"), Refusal::Refused("400".into()));
        assert_eq!(read(b"rien"), Refusal::Refused("400".into()));
    }
}
