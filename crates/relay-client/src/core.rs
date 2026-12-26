//! Point d'entrée unique de l'interface : des commandes nommées, des événements et des terminaux.
//! L'interface n'y reçoit jamais ni jeton, ni clé, ni mot de passe.

use std::collections::HashMap;
use std::net::IpAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use bytes::Bytes;
use hyper::Method;
use relay_protocol::pairing;
use relay_protocol::system::{
    Event, Health, PairingCode, PhoneOffer, Topic, UpdatePhase, UpdateStatus,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::sync::Notify;

use crate::appearance::Appearance;
use crate::facts::{self, Facts};
use crate::failure::{Failure, Outcome};
use crate::forward::{Dial, Forwards};
use crate::install::{self, Agents};
use crate::link::{Guard, Link, Status, Via};
use crate::network;
use crate::offers;
use crate::phone::{self, PhonePairing};
use crate::pulse::{Pulse, Watcher};
use crate::secrets::{self, Secrets, ServerSecrets};
use crate::services;
use crate::ssh::{self, Accepted, Credential, Ssh, Target};
use crate::store::{AgentIdentity, Server, Step, Store};
use crate::terminal::{Sink, Terminal};
use crate::web::{Cache, Web};
use crate::{keys, preference, verify};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const APPEARANCE: &str = "appearance.json";
const AUTO_UPDATE: &str = "auto-update.json";
/// Dernière version dont les nouveautés ont été montrées.
const SEEN_VERSION: &str = "seen-version.json";
/// Des changements rapprochés ne valent qu'une lecture.
const PULSE_PAUSE: Duration = Duration::from_millis(250);
/// Fenêtre sous les yeux, une fin de travail ne s'annonce qu'un instant.
const PULSE_SHOWN: Duration = Duration::from_secs(6);
const FIRST_CONTACT: Duration = Duration::from_secs(25);
const UPDATE_LIMIT: Duration = Duration::from_secs(120);

pub type Emit = Arc<dyn Fn(Value) + Send + Sync>;

/// Ce que fournit le système hôte.
pub struct Host {
    /// Dossier des réglages de l'app.
    pub data: PathBuf,
    pub agents: Agents,
    pub secrets: Arc<dyn Secrets>,
    /// Nom sous lequel cet appareil apparaît sur le serveur.
    pub device: String,
    pub emit: Emit,
    /// Où lire les prix des hébergeurs et l'état des fournisseurs d'IA.
    pub web: Web,
    /// Applique l'apparence à la fenêtre : au démarrage, puis à chaque changement.
    pub appear: Arc<dyn Fn(Appearance) + Send + Sync>,
    /// Montre ce que font les agents, à chaque changement.
    pub pulse: Arc<dyn Fn(Pulse) + Send + Sync>,
}

/// Ce que font les agents, et ce qui en a été montré.
#[derive(Default)]
struct Beat {
    watcher: Watcher,
    shown: Pulse,
    /// L'utilisateur regarde l'app.
    present: bool,
}

struct Connection {
    link: Arc<Link>,
    _guard: Guard,
    _relay: Guard,
    _pulse: Guard,
}

pub struct Core {
    host: Host,
    store: Store,
    connections: Mutex<HashMap<String, Connection>>,
    beat: Mutex<Beat>,
    /// Connexions SSH gardées pendant la configuration.
    setups: tokio::sync::Mutex<HashMap<String, Arc<Ssh>>>,
    terminals: Mutex<HashMap<u64, Terminal>>,
    next_terminal: AtomicU64,
    /// Pages publiques déjà lues.
    pages: Cache,
    /// Apps du serveur ouvertes dans le navigateur.
    forwards: Forwards,
}

#[derive(Deserialize)]
struct ById {
    server: String,
}

#[derive(Deserialize)]
struct Login {
    target: Target,
    fingerprint: String,
    credential: Credential,
}

#[derive(Serialize)]
struct LoggedIn {
    server: Server,
    facts: Facts,
}

#[derive(Deserialize)]
struct Call {
    server: String,
    method: String,
    path: String,
    body: Option<Value>,
}

#[derive(Deserialize)]
struct Recording {
    server: String,
    /// WAV, en base64.
    data: String,
}

#[derive(Deserialize)]
struct Picture {
    server: String,
    session: String,
    /// En base64 : le passage de l'interface au cœur se fait en JSON.
    data: String,
}

#[derive(Deserialize)]
struct OpenPort {
    server: String,
    host: IpAddr,
    port: u16,
}

#[derive(Deserialize)]
struct Confirm {
    server: String,
    token: String,
}

#[derive(Deserialize)]
struct Rename {
    server: String,
    name: String,
}

#[derive(Deserialize)]
struct SetStep {
    server: String,
    step: Step,
}

#[derive(Deserialize)]
struct Appear {
    appearance: Appearance,
}

#[derive(Deserialize)]
struct AutoUpdate {
    enabled: bool,
}

#[derive(Deserialize)]
struct Seen {
    version: String,
}

#[derive(Deserialize)]
struct Wanted {
    ram_gb: u32,
}

#[derive(Deserialize)]
struct Followed {
    /// Outils dont on veut l'état.
    ids: Vec<String>,
    /// Relire les pages maintenant.
    #[serde(default)]
    fresh: bool,
}

#[derive(Deserialize)]
struct Forget {
    server: String,
    uninstall: bool,
}

fn args<T: DeserializeOwned>(value: Value) -> Outcome<T> {
    serde_json::from_value(value).map_err(|error| Failure::with("invalid_request", error))
}

fn reply(value: impl Serialize) -> Outcome<Value> {
    serde_json::to_value(value).map_err(|error| Failure::with("invalid_response", error))
}

impl Core {
    pub fn new(host: Host) -> Outcome<Arc<Self>> {
        (host.appear)(preference::load(&host.data.join(APPEARANCE)));
        Ok(Arc::new(Self {
            store: Store::load(host.data.join("servers.json"))?,
            host,
            connections: Mutex::default(),
            beat: Mutex::default(),
            setups: tokio::sync::Mutex::default(),
            terminals: Mutex::default(),
            next_terminal: AtomicU64::new(1),
            pages: Cache::default(),
            forwards: Forwards::default(),
        }))
    }

    /// Exécute une commande de l'interface.
    pub async fn dispatch(self: &Arc<Self>, name: &str, value: Value) -> Outcome<Value> {
        match name {
            "state" => reply(json!({
                "servers": self.store.list(),
                "version": VERSION,
                "device": self.host.device,
                "appearance": preference::load::<Appearance>(&self.host.data.join(APPEARANCE)),
                "auto_update": preference::load::<bool>(&self.host.data.join(AUTO_UPDATE)),
                "seen_version": preference::load::<Option<String>>(&self.host.data.join(SEEN_VERSION)),
            })),
            "appearance" => {
                let Appear { appearance } = args(value)?;
                preference::save(&self.host.data.join(APPEARANCE), &appearance)?;
                (self.host.appear)(appearance);
                Ok(Value::Null)
            }
            "auto_update" => {
                let AutoUpdate { enabled } = args(value)?;
                preference::save(&self.host.data.join(AUTO_UPDATE), &enabled)?;
                Ok(Value::Null)
            }
            "news_seen" => {
                let Seen { version } = args(value)?;
                preference::save(&self.host.data.join(SEEN_VERSION), &version)?;
                Ok(Value::Null)
            }
            // La barre de menus demande ce qui a fini depuis la dernière visite, puis dit l'avoir vu.
            "pulse" => reply(self.beat(|beat| beat.watcher.pulse())),
            "seen" => {
                self.beat(|beat| beat.watcher.seen());
                Ok(Value::Null)
            }
            "offers" => {
                let Wanted { ram_gb } = args(value)?;
                reply(offers::read(&self.host.web, &self.pages, ram_gb).await?)
            }
            "services" => {
                let Followed { ids, fresh } = args(value)?;
                reply(services::read(&self.host.web, &self.pages, &ids, fresh).await?)
            }
            "ssh_probe" => reply(ssh::probe(&args(value)?).await?),
            "ssh_login" => reply(self.login(args(value)?).await?),
            "facts" => reply(facts::read(&*self.ssh(&args::<ById>(value)?.server).await?).await?),
            "network_check" => reply(self.network(&args::<ById>(value)?.server).await?),
            "install_plan" => reply(self.plan(&args::<ById>(value)?.server).await?),
            "install_run" => reply(self.install(&args::<ById>(value)?.server).await?),
            "verify_run" => reply(self.verify(&args::<ById>(value)?.server).await?),
            "setup_step" => {
                let SetStep { server, step } = args(value)?;
                reply(self.store.update(&server, |server| server.step = step)?)
            }
            "server_rename" => {
                let Rename { server, name } = args(value)?;
                let name: String = name.trim().chars().take(60).collect();
                if name.is_empty() {
                    return Err(Failure::new("invalid_name"));
                }
                reply(self.store.update(&server, |server| server.name = name)?)
            }
            "server_forget" => {
                let Forget { server, uninstall } = args(value)?;
                self.forget(&server, uninstall).await?;
                Ok(Value::Null)
            }
            "connect" => {
                let server = args::<ById>(value)?.server;
                let link = self.connect(&server).await.inspect_err(|failure| {
                    // Trousseau refusé, identité changée : aucune liaison ne le dira à l'interface.
                    let status = Status::Offline { failure: failure.clone(), retrying: false };
                    (self.host.emit)(json!({ "type": "link", "server": server, "status": status }));
                })?;
                reply(link.status().borrow().clone())
            }
            "poke" => {
                for connection in self.lock().values() {
                    connection.link.poke();
                }
                Ok(Value::Null)
            }
            "api" => {
                let Call { server, method, path, body } = args(value)?;
                let method = Method::from_bytes(method.as_bytes())
                    .map_err(|error| Failure::with("invalid_request", error))?;
                if !open_to_interface(&path) {
                    return Err(Failure::new("invalid_request"));
                }
                self.link(&server)?.request(method, &path, body.as_ref()).await
            }
            "image_send" => {
                let Picture { server, session, data } = args(value)?;
                let image =
                    BASE64.decode(data).map_err(|error| Failure::with("invalid_image", error))?;
                let plain = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-';
                if session.is_empty() || !session.bytes().all(plain) {
                    return Err(Failure::new("invalid_request"));
                }
                let path = format!("/v1/sessions/{session}/images");
                self.link(&server)?.upload(&path, image.into()).await
            }
            "voice_send" => {
                let Recording { server, data } = args(value)?;
                let audio =
                    BASE64.decode(data).map_err(|error| Failure::with("invalid_audio", error))?;
                self.link(&server)?.upload("/v1/voice/transcript", audio.into()).await
            }
            "greet_phones" => reply(self.greet_phones(&args::<ById>(value)?.server).await?),
            "pair_phone" => reply(self.pair_phone(&args::<ById>(value)?.server).await?),
            "port_open" => {
                let OpenPort { server, host, port } = args(value)?;
                let local = self.forwards.open(&server, host, port, self.dial(&server)).await?;
                reply(json!({ "url": format!("http://localhost:{local}") }))
            }
            "security_confirm" => {
                let Confirm { server, token } = args(value)?;
                self.confirm_security(&server, &token).await?;
                Ok(Value::Null)
            }
            "agent_version" => reply(self.agent_version(&args::<ById>(value)?.server).await?),
            "agent_update" => reply(self.agent_update(&args::<ById>(value)?.server).await?),
            _ => Err(Failure::with("unknown_command", name)),
        }
    }

    // --- Secrets : appels bloquants, faits hors des tâches réseau.

    async fn blocking<T: Send + 'static>(
        &self,
        work: impl FnOnce(&dyn Secrets) -> Outcome<T> + Send + 'static,
    ) -> Outcome<T> {
        let store = Arc::clone(&self.host.secrets);
        let done = tokio::task::spawn_blocking(move || work(&*store)).await;
        done.unwrap_or_else(|error| Err(Failure::with("secrets_failed", error)))
    }

    async fn secrets(&self, id: &str) -> Outcome<ServerSecrets> {
        let id = id.to_owned();
        self.blocking(move |store| secrets::load(store, &id)).await
    }

    /// Secrets du serveur, une fois vérifié qu'ils lui sont bien destinés.
    async fn secrets_for(&self, server: &Server) -> Outcome<ServerSecrets> {
        let secrets = self.secrets(&server.id).await?;
        secrets.check(server)?;
        Ok(secrets)
    }

    async fn save_secrets(&self, id: &str, value: ServerSecrets) -> Outcome<()> {
        let id = id.to_owned();
        self.blocking(move |store| secrets::save(store, &id, &value)).await
    }

    // --- Configuration d'un serveur

    async fn login(&self, request: Login) -> Outcome<LoggedIn> {
        let Login { target, fingerprint, credential } = request;
        let ssh = Ssh::connect(&target, &fingerprint, &credential).await?;
        let facts = facts::read(&ssh).await?;
        if facts.arch.is_empty() {
            return Err(Failure::new("unsupported_system"));
        }
        let known = self.store.list().into_iter().find(|server| server.target == target);
        let id = match &known {
            Some(server) => server.id.clone(),
            None => {
                let mut bytes = [0_u8; 6];
                getrandom::fill(&mut bytes).map_err(|error| Failure::with("key_failed", error))?;
                hex::encode(bytes)
            }
        };
        let mut secrets = self.secrets(&id).await?;
        let accepted = ssh.accepted;
        let ssh = if accepted == Accepted::Open {
            ssh
        } else {
            let (key, ssh) = self.dedicate(&ssh, &target, &fingerprint, &id).await?;
            secrets.ssh_key = Some(key);
            ssh
        };
        secrets.host = Some(fingerprint.clone());
        self.save_secrets(&id, secrets).await?;
        let server = Server {
            name: known.as_ref().map_or_else(|| facts.host.clone(), |server| server.name.clone()),
            step: known.as_ref().map_or(Step::Network, |server| server.step),
            agent: known.and_then(|server| server.agent),
            tailscale: facts.tailscale_ips.clone(),
            host_fingerprint: fingerprint,
            accepted,
            target,
            id,
        };
        self.store.put(server.clone())?;
        self.setups.lock().await.insert(server.id.clone(), Arc::new(ssh));
        Ok(LoggedIn { server, facts })
    }

    /// Dépose une clé propre à Relay et vérifie qu'elle suffit. Le mot de passe ne sert plus ensuite.
    async fn dedicate(
        &self,
        ssh: &Ssh,
        target: &Target,
        fingerprint: &str,
        id: &str,
    ) -> Outcome<(String, Ssh)> {
        let key = keys::generate(id)?;
        install::withdraw(ssh, id).await?;
        install::authorize(ssh, &key.public).await?;
        let credential = Credential::Dedicated(Box::new(keys::parse(&key.private, None)?));
        match Ssh::connect(target, fingerprint, &credential).await {
            Ok(dedicated) => Ok((key.private.to_string(), dedicated)),
            Err(failure) => {
                // Une clé refusée n'a rien à faire dans `authorized_keys`.
                let _ = install::withdraw(ssh, id).await;
                Err(if failure.code == "key_refused" {
                    Failure::new("dedicated_key_refused")
                } else {
                    failure
                })
            }
        }
    }

    /// Connexion SSH au serveur, rouverte si besoin avec la clé dédiée.
    async fn ssh(&self, id: &str) -> Outcome<Arc<Ssh>> {
        let mut setups = self.setups.lock().await;
        if let Some(ssh) = setups.get(id).filter(|ssh| !ssh.is_closed()) {
            return Ok(Arc::clone(ssh));
        }
        let ssh = Arc::new(self.fresh_ssh(id).await?);
        setups.insert(id.to_owned(), Arc::clone(&ssh));
        Ok(ssh)
    }

    async fn fresh_ssh(&self, id: &str) -> Outcome<Ssh> {
        let server = self.store.get(id)?;
        let secrets = self.secrets_for(&server).await?;
        let credential = match &secrets.ssh_key {
            Some(key) => Credential::Dedicated(Box::new(keys::parse(key, None)?)),
            None => Credential::Automatic,
        };
        Ssh::connect(&server.target, &server.host_fingerprint, &credential).await
    }

    /// Prouve au serveur qu'une nouvelle connexion aboutit avec ses nouveaux réglages. Une connexion déjà
    /// ouverte ne prouverait rien : elle survit à un pare-feu qui bloquerait les suivantes.
    async fn confirm_security(&self, id: &str, token: &str) -> Outcome<()> {
        if token.is_empty() || !token.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(Failure::new("invalid_request"));
        }
        let ssh = self.fresh_ssh(id).await?;
        let script = format!("umask 077; : > \"$HOME/.local/state/relay/secure-{token}\"");
        let output = ssh.run(&script, &[], Duration::from_secs(20)).await;
        ssh.close().await;
        let output = output?;
        if output.success { Ok(()) } else { Err(Failure::with("no_shell", output.stderr.trim())) }
    }

    fn dial(self: &Arc<Self>, id: &str) -> Dial {
        let (core, id) = (Arc::downgrade(self), id.to_owned());
        Arc::new(move || {
            let (core, id) = (core.clone(), id.clone());
            Box::pin(async move {
                let core = core.upgrade().ok_or(Failure::new("offline"))?;
                core.ssh(&id).await
            })
        })
    }

    async fn network(&self, id: &str) -> Outcome<network::Network> {
        let facts = facts::read(&*self.ssh(id).await?).await?;
        let ips = facts.tailscale_ips.clone();
        let server = self.store.update(id, |server| server.tailscale = ips.clone())?;
        Ok(network::check(facts.tailscale, &ips, server.target.port).await)
    }

    async fn plan(&self, id: &str) -> Outcome<install::Plan> {
        let facts = facts::read(&*self.ssh(id).await?).await?;
        let size = self.host.agents.read(&facts.arch)?.len() as u64;
        Ok(install::plan(&facts, &self.host.device, size))
    }

    fn progress(&self, server: &str, step: &str, state: &str) {
        (self.host.emit)(json!({
            "type": "setup", "server": server, "step": step, "state": state,
        }));
    }

    /// Rend les avertissements de l'installateur.
    async fn install(self: &Arc<Self>, id: &str) -> Outcome<Vec<String>> {
        let ssh = self.ssh(id).await?;
        let facts = facts::read(&ssh).await?;
        let binary = self.host.agents.read(&facts.arch)?;
        self.progress(id, "send", "running");
        install::send(&ssh, &binary).await?;
        self.progress(id, "send", "done");

        self.progress(id, "install", "running");
        let installed = match install::install(&ssh, &self.host.device).await {
            Ok(installed) => installed,
            Err(failure) => {
                if !facts.agent && install::undo(&ssh).await.is_ok() {
                    self.progress(id, "install", "undone");
                }
                return Err(failure);
            }
        };
        self.progress(id, "install", "done");
        self.progress(id, "clean", "running");
        let _ = install::clean(&ssh).await;
        self.progress(id, "clean", "done");

        self.progress(id, "check", "running");
        let mut secrets = self.secrets(id).await?;
        secrets.token = Some(installed.token);
        secrets.certificate = Some(installed.fingerprint.clone());
        self.save_secrets(id, secrets).await?;
        let addresses: Vec<std::net::SocketAddr> =
            installed.listening.iter().filter_map(|address| address.parse().ok()).collect();
        let previous = self.store.get(id)?.agent;
        let device_id = installed.device_id.clone();
        self.store.update(id, |server| {
            let remote = addresses.iter().map(std::net::SocketAddr::ip);
            server.tailscale = remote.filter(|ip| network::is_tailscale(*ip)).collect();
            server.agent = Some(AgentIdentity {
                port: installed.port,
                fingerprint: installed.fingerprint,
                device_id: installed.device_id,
            });
        })?;
        self.lock().remove(id);
        let link = self.connect(id).await?;
        self.first_contact(&link).await?;
        if let Some(previous) = previous.filter(|previous| previous.device_id != device_id) {
            // Une réinstallation depuis ce même Mac laisse sinon un ancien jeton valable.
            let path = format!("/v1/devices/{}", previous.device_id);
            let _ = link.request(Method::DELETE, &path, None).await;
        }
        self.progress(id, "check", "done");
        Ok(installed.warnings)
    }

    async fn first_contact(&self, link: &Link) -> Outcome<Via> {
        let mut status = link.status();
        let reached = status.wait_for(|status| match status {
            Status::Online { .. } => true,
            Status::Offline { retrying, .. } => !retrying,
            Status::Connecting => false,
        });
        let last = tokio::time::timeout(FIRST_CONTACT, reached).await;
        let last = match last {
            Ok(Ok(status)) => status.clone(),
            _ => link.status().borrow().clone(),
        };
        match last {
            Status::Online { via } => Ok(via),
            Status::Offline { failure, .. } => Err(failure),
            Status::Connecting => Err(Failure::new("agent_unreachable")),
        }
    }

    async fn verify(self: &Arc<Self>, id: &str) -> Outcome<Via> {
        let link = self.connect(id).await?;
        let via = self.first_contact(&link).await?;
        verify::run(&link, |step| self.progress(id, step, "done")).await?;
        self.store.update(id, |server| server.step = Step::Done)?;
        if let Some(ssh) = self.setups.lock().await.remove(id) {
            ssh.close().await;
        }
        Ok(via)
    }

    async fn forget(&self, id: &str, uninstall: bool) -> Outcome<()> {
        if uninstall {
            let ssh = self.ssh(id).await?;
            if facts::read(&ssh).await?.agent {
                install::uninstall(&ssh).await?;
            }
            install::withdraw(&ssh, id).await?;
        }
        self.lock().remove(id);
        self.forwards.close(id);
        self.beat(|beat| beat.watcher.forget(id));
        self.setups.lock().await.remove(id);
        let name = id.to_owned();
        self.blocking(move |store| secrets::forget(store, &name)).await?;
        self.store.remove(id)
    }

    // --- Liaison

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, Connection>> {
        self.connections.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn link(&self, id: &str) -> Outcome<Arc<Link>> {
        let connections = self.lock();
        let connection = connections.get(id).ok_or(Failure::new("offline"))?;
        Ok(Arc::clone(&connection.link))
    }

    /// Ouvre la liaison avec un serveur, ou rend celle qui existe.
    pub async fn connect(self: &Arc<Self>, id: &str) -> Outcome<Arc<Link>> {
        if let Ok(link) = self.link(id) {
            // Une fenêtre rouverte n'a pas vu passer l'état actuel.
            let current = link.status().borrow().clone();
            (self.host.emit)(json!({ "type": "link", "server": id, "status": current }));
            return Ok(link);
        }
        let server = self.store.get(id)?;
        let secrets = self.secrets_for(&server).await?;
        let link = Link::new(server, secrets)?;
        let (emit, server) = (Arc::clone(&self.host.emit), id.to_owned());
        let sessions = Arc::new(Notify::new());
        let changed = Arc::clone(&sessions);
        let guard = link.start(Arc::new(move |event| {
            if matches!(&event, Event::Resync | Event::Changed { topic: Topic::Sessions, .. }) {
                changed.notify_one();
            }
            emit(json!({ "type": "agent", "server": server, "event": event }));
        }));
        let (emit, server) = (Arc::clone(&self.host.emit), id.to_owned());
        let mut status = link.status();
        let relay = Guard::spawn(async move {
            loop {
                let current = status.borrow_and_update().clone();
                emit(json!({ "type": "link", "server": server, "status": current }));
                if status.changed().await.is_err() {
                    return;
                }
            }
        });
        let pulse = Guard::spawn(Self::follow(
            Arc::downgrade(self),
            id.to_owned(),
            Arc::clone(&link),
            sessions,
        ));
        let connection =
            Connection { link: Arc::clone(&link), _guard: guard, _relay: relay, _pulse: pulse };
        // Deux demandes simultanées : la première liaison l'emporte.
        let mut connections = self.lock();
        let kept = connections.entry(id.to_owned()).or_insert(connection);
        Ok(Arc::clone(&kept.link))
    }

    // --- Activité des agents

    /// Change ce qui est connu, puis montre le résultat s'il diffère.
    fn beat<T>(&self, change: impl FnOnce(&mut Beat) -> T) -> T {
        let mut beat = self.beat.lock().unwrap_or_else(PoisonError::into_inner);
        let result = change(&mut beat);
        let pulse = beat.watcher.pulse();
        if pulse != beat.shown {
            beat.shown = pulse.clone();
            drop(beat);
            (self.host.pulse)(pulse);
        }
        result
    }

    /// Tient à jour l'activité d'un serveur tant que sa liaison existe.
    async fn follow(core: Weak<Self>, server: String, link: Arc<Link>, sessions: Arc<Notify>) {
        let mut status = link.status();
        loop {
            let online = matches!(&*status.borrow_and_update(), Status::Online { .. });
            let list = if online {
                link.request(Method::GET, "/v1/sessions", None).await.ok()
            } else {
                None
            };
            let Some(core) = core.upgrade() else { return };
            match list.and_then(|list| serde_json::from_value(list).ok()) {
                Some(list) => {
                    let brief = core.beat(|beat| beat.watcher.read(&server, list) && beat.present);
                    if brief {
                        let core = Arc::downgrade(&core);
                        tokio::spawn(async move {
                            tokio::time::sleep(PULSE_SHOWN).await;
                            if let Some(core) = core.upgrade() {
                                core.beat(|beat| {
                                    if beat.present {
                                        beat.watcher.seen();
                                    }
                                });
                            }
                        });
                    }
                }
                None if !online => core.beat(|beat| beat.watcher.lose(&server)),
                None => {}
            }
            drop(core);
            tokio::select! {
                () = sessions.notified() => {}
                changed = status.changed() => if changed.is_err() { return },
            }
            tokio::time::sleep(PULSE_PAUSE).await;
        }
    }

    /// La fenêtre passe au premier plan, ou le quitte.
    pub fn attend(&self, present: bool) {
        self.beat(|beat| {
            beat.present = present;
            if present {
                beat.watcher.seen();
            }
        });
    }

    // --- Mise à jour de l'agent

    async fn agent_version(&self, id: &str) -> Outcome<Value> {
        let health = self.link(id)?.request(Method::GET, "/v1/health", None).await?;
        let binary = self.host.agents.read(health["host"]["arch"].as_str().unwrap_or_default());
        let bundled = binary.as_deref().map(install::build_id).ok();
        let installed = health["version"].as_str().unwrap_or_default();
        let different = bundled.is_some() && bundled.as_deref() != health["build_id"].as_str();
        Ok(json!({
            "installed": installed,
            "bundled": VERSION,
            // Un autre Mac a pu installer une version plus récente : on ne revient pas en arrière.
            "update_available": different && !older(VERSION, installed),
        }))
    }

    async fn agent_update(&self, id: &str) -> Outcome<UpdateStatus> {
        let link = self.link(id)?;
        let health = link.request(Method::GET, "/v1/health", None).await?;
        let arch = health["host"]["arch"].as_str().unwrap_or_default();
        let binary = self.host.agents.read(arch)?;
        let digest = hex::encode(Sha256::digest(&binary));
        link.upload(&format!("/v1/agent/update?sha256={digest}"), Bytes::from(binary)).await?;
        let waiting = async {
            loop {
                tokio::time::sleep(Duration::from_secs(1)).await;
                let status = link.request(Method::GET, "/v1/agent/update", None).await;
                let status = status.ok().and_then(|status| serde_json::from_value(status).ok());
                let done = |status: &UpdateStatus| status.phase != UpdatePhase::Restarting;
                if let Some(status) = status.filter(done) {
                    return status;
                }
                link.poke();
            }
        };
        let finished = tokio::time::timeout(UPDATE_LIMIT, waiting).await;
        finished.map_err(|_| Failure::new("update_timeout"))
    }

    // --- Appairage d'un iPhone

    async fn pair_phone(&self, id: &str) -> Outcome<PhonePairing> {
        let link = self.link(id)?;
        let health = link.request(Method::GET, "/v1/health", None).await?;
        let health: Health = args(health)?;
        // Avant de demander un code : il serait perdu sans adresse à lui donner.
        let address = pairing::reachable(&health.listening);
        let address = address.ok_or(Failure::new("phone_needs_tailscale"))?;
        let opened = link.request(Method::POST, "/v1/pairing", None).await?;
        let PairingCode { code, expires_at_ms } = args(opened)?;
        let url = pairing::link(address, link.fingerprint(), &code, &health.host.hostname);
        // Seul secret que l'interface reçoit : un code à usage unique, montré exprès à l'utilisateur.
        Ok(PhonePairing { qr: phone::draw(&url)?, link: url, code, expires_at_ms })
    }

    /// Propose le serveur aux iPhone qui cherchent le leur. L'agent les appelle lui-même, mais un
    /// réseau Tailscale peut interdire à un serveur de joindre les appareils personnels, pas à ce Mac.
    /// Rend le nombre de téléphones prévenus, sans leurs liens.
    async fn greet_phones(&self, id: &str) -> Outcome<usize> {
        let offers = self.link(id)?.request(Method::GET, "/v1/pairing/phones", None).await?;
        let calls = args::<Vec<PhoneOffer>>(offers)?.into_iter().map(|offer| {
            tokio::task::spawn_blocking(move || {
                let address = offer.address.parse().ok()?;
                pairing::hand_over(address, &offer.link).ok()
            })
        });
        let mut greeted = 0;
        for call in calls.collect::<Vec<_>>() {
            greeted += usize::from(matches!(call.await, Ok(Some(()))));
        }
        Ok(greeted)
    }

    // --- Terminaux

    pub async fn terminal_open(
        self: &Arc<Self>,
        server: &str,
        session: String,
        cols: u16,
        rows: u16,
        sink: Sink,
    ) -> Outcome<u64> {
        let link = self.connect(server).await?;
        let handle = self.next_terminal.fetch_add(1, Ordering::Relaxed);
        let terminal = Terminal::open(link, session, cols, rows, sink);
        self.terminals.lock().unwrap_or_else(PoisonError::into_inner).insert(handle, terminal);
        Ok(handle)
    }

    pub fn terminal(&self, handle: u64, action: impl FnOnce(&Terminal)) {
        let terminals = self.terminals.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(terminal) = terminals.get(&handle) {
            action(terminal);
        }
    }

    pub fn terminal_close(&self, handle: u64) {
        self.terminals.lock().unwrap_or_else(PoisonError::into_inner).remove(&handle);
    }
}

/// Routes que l'interface peut appeler. L'appairage et la mise à jour de l'agent n'en font pas
/// partie : le premier rendrait un jeton, la seconde passe par `agent_update`.
fn open_to_interface(path: &str) -> bool {
    let family = path.strip_prefix("/v1/").and_then(|rest| rest.split(['/', '?']).next());
    let open = [
        "accounts",
        "advice",
        "assistants",
        "config",
        "conversations",
        "devices",
        "digest",
        "folders",
        "github",
        "health",
        "issues",
        "jobs",
        "library",
        "needs",
        "ports",
        "projects",
        "prompts",
        "pulls",
        "roots",
        "routines",
        "search",
        "security",
        "sessions",
        "tools",
        "usage",
        "voice",
    ];
    family.is_some_and(|family| open.contains(&family))
}

/// `left` est-elle une version strictement plus ancienne que `right` ?
fn older(left: &str, right: &str) -> bool {
    let parts = |version: &str| -> Vec<u64> {
        version.split(['.', '-', '+']).take(3).map(|part| part.parse().unwrap_or(0)).collect()
    };
    parts(left) < parts(right)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Une route oubliée ici échoue sans bruit dans l'app : chacune doit être ouverte ou fermée exprès.
    #[test]
    fn every_route_of_the_contract_is_open_or_closed_on_purpose() {
        let contract: Value =
            serde_json::from_str(include_str!("../../../api/openapi.json")).unwrap();
        let closed = ["/v1/agent", "/v1/events", "/v1/live", "/v1/pairing", "/v1/push"];
        for path in contract["paths"].as_object().unwrap().keys() {
            let kept = closed.iter().any(|closed| path.starts_with(closed));
            assert!(open_to_interface(path) != kept, "{path}");
        }
    }

    #[test]
    fn the_interface_cannot_obtain_a_token() {
        assert!(open_to_interface("/v1/sessions/x?y=1") && open_to_interface("/v1/usage?days=7"));
        assert!(open_to_interface("/v1/needs/terminal"));
        for path in ["/v1/pairing", "/v1/pairing/claim", "/v1/agent/update", "/v1/", "/v1//pairing"]
        {
            assert!(!open_to_interface(path), "{path}");
        }
    }

    #[test]
    fn versions_compare_by_number() {
        assert!(older("0.9.0", "0.10.0") && older("1.2.3", "2.0.0"));
        assert!(!older("0.10.0", "0.9.9") && !older("1.0.0", "1.0.0"));
    }
}
