//! Connexion SSH : identité du serveur, authentification, commandes et tunnel.

use std::net::{IpAddr, Ipv4Addr};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use russh::client::{self, AuthResult, Handle, KeyboardInteractiveAuthResponse, Msg};
use russh::keys::agent::AgentIdentity;
use russh::keys::agent::client::AgentClient;
use russh::keys::known_hosts::known_host_keys;
use russh::keys::{
    Algorithm, HashAlg, PrivateKey, PrivateKeyWithHashAlg, PublicKey, PublicKeyOrCertificate,
};
use russh::{ChannelMsg, ChannelStream, MethodKind, MethodSet, Preferred};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::failure::{Failure, Outcome};
use crate::keys;

const CONNECT_LIMIT: Duration = Duration::from_secs(12);
const AUTH_LIMIT: Duration = Duration::from_secs(40);
/// Aucune commande de Relay n'écrit autant.
const OUTPUT_LIMIT: usize = 4 << 20;
const DEFAULT_KEYS: [&str; 3] = ["id_ed25519", "id_ecdsa", "id_rsa"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target {
    pub host: String,
    pub port: u16,
    pub user: String,
}

/// Moyen de se connecter. Rien de tout cela n'est enregistré, sauf la clé dédiée.
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Credential {
    /// Sans mot de passe ni clé (Tailscale SSH), puis les clés déjà présentes sur le Mac.
    Automatic,
    Password {
        password: Zeroizing<String>,
    },
    KeyFile {
        path: PathBuf,
        passphrase: Option<Zeroizing<String>>,
    },
    #[serde(skip)]
    Dedicated(Box<PrivateKey>),
}

/// Manière dont la connexion a été acceptée.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Accepted {
    /// Le réseau a déjà identifié l'utilisateur (Tailscale SSH).
    Open,
    Password,
    Key,
}

#[derive(Debug, Serialize)]
pub struct Probe {
    /// `SHA256:…`, comme l'affiche `ssh`.
    pub fingerprint: String,
    pub algorithm: String,
    /// Déjà présent, avec la même clé, dans `~/.ssh/known_hosts`.
    pub known: bool,
    pub password: bool,
    pub key: bool,
    pub open: bool,
}

#[derive(Default)]
struct Seen {
    key: Option<PublicKey>,
    banner: Option<String>,
}

struct Handler {
    /// Empreinte exigée. Sans elle, rien de secret n'est envoyé ensuite.
    expected: Option<String>,
    seen: Arc<Mutex<Seen>>,
}

impl client::Handler for Handler {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        server_public_key: &PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        let PublicKeyOrCertificate::PublicKey { key, .. } = server_public_key else {
            return Ok(false);
        };
        let accepted = self.expected.as_ref().is_none_or(|expected| *expected == print(key));
        self.seen.lock().unwrap_or_else(PoisonError::into_inner).key = Some(key.clone());
        Ok(accepted)
    }

    async fn auth_banner(
        &mut self,
        banner: &str,
        _session: &mut client::Session,
    ) -> Result<(), Self::Error> {
        self.seen.lock().unwrap_or_else(PoisonError::into_inner).banner = Some(banner.to_owned());
        Ok(())
    }
}

fn print(key: &PublicKey) -> String {
    key.fingerprint(HashAlg::Sha256).to_string()
}

pub struct Output {
    pub success: bool,
    pub stdout: Vec<u8>,
    pub stderr: String,
}

pub struct Ssh {
    handle: Handle<Handler>,
    pub accepted: Accepted,
}

fn network(error: &russh::Error) -> Failure {
    let russh::Error::IO(error) = error else { return Failure::with("ssh_failed", error) };
    let code = match error.kind() {
        std::io::ErrorKind::ConnectionRefused => "connection_refused",
        std::io::ErrorKind::TimedOut => "unreachable",
        std::io::ErrorKind::NotFound | std::io::ErrorKind::InvalidInput => "unknown_host",
        _ if error.to_string().contains("lookup") => "unknown_host",
        _ => "unreachable",
    };
    Failure::with(code, error)
}

/// Deux algorithmes pour une même clé : RSA se décline selon l'empreinte utilisée.
fn same_kind(left: &Algorithm, right: &Algorithm) -> bool {
    left == right || matches!((left, right), (Algorithm::Rsa { .. }, Algorithm::Rsa { .. }))
}

/// Ordre dans lequel demander l'identité du serveur : `first` d'abord, jamais `without`.
fn preference(first: &[PublicKey], without: &[Algorithm]) -> Preferred {
    let mut key = Preferred::DEFAULT.key.to_vec();
    key.retain(|algorithm| !without.iter().any(|other| same_kind(other, algorithm)));
    key.sort_by_key(|algorithm| {
        !first.iter().any(|known| same_kind(&known.algorithm(), algorithm))
    });
    Preferred { key: key.into(), ..Preferred::DEFAULT }
}

async fn open(
    target: &Target,
    expected: Option<String>,
    preferred: Preferred,
    seen: &Arc<Mutex<Seen>>,
) -> Outcome<Handle<Handler>> {
    let config = client::Config {
        keepalive_interval: Some(Duration::from_secs(15)),
        keepalive_max: 3,
        nodelay: true,
        preferred,
        ..Default::default()
    };
    let handler = Handler { expected, seen: Arc::clone(seen) };
    let address = (target.host.as_str(), target.port);
    let connecting = client::connect(Arc::new(config), address, handler);
    match tokio::time::timeout(CONNECT_LIMIT, connecting).await {
        Ok(Ok(handle)) => Ok(handle),
        Ok(Err(russh::Error::UnknownKey)) => Err(Failure::new("host_key_changed")),
        Ok(Err(error)) => Err(network(&error)),
        Err(_) => Err(Failure::new("unreachable")),
    }
}

/// Ouvre une connexion vers le serveur dont l'empreinte est connue. Un serveur a souvent plusieurs
/// identités : si celle qu'il présente n'est pas la bonne, les autres algorithmes sont demandés.
async fn open_expected(
    target: &Target,
    fingerprint: &str,
    seen: &Arc<Mutex<Seen>>,
) -> Outcome<Handle<Handler>> {
    let mut refused: Vec<Algorithm> = Vec::new();
    loop {
        let preferred = preference(&[], &refused);
        let failure = match open(target, Some(fingerprint.to_owned()), preferred, seen).await {
            Ok(handle) => return Ok(handle),
            Err(failure) => failure,
        };
        let shown = seen.lock().unwrap_or_else(PoisonError::into_inner).key.take();
        match shown.map(|key| key.algorithm()) {
            Some(algorithm) if failure.code == "host_key_changed" && refused.len() < 3 => {
                refused.push(algorithm);
            }
            // Plus rien à proposer après un premier refus.
            _ if !refused.is_empty() && failure.code == "ssh_failed" => {
                return Err(Failure::new("host_key_changed"));
            }
            _ => return Err(failure),
        }
    }
}

/// Compare l'identité présentée à celles que `ssh` a enregistrées sur ce Mac pour ce serveur.
/// Une clé d'un autre type compte comme un changement : c'est ainsi qu'un intrus éviterait l'alerte.
fn recognise(recorded: &[PublicKey], key: &PublicKey) -> Outcome<bool> {
    if recorded.iter().any(|known| known.key_data() == key.key_data()) {
        Ok(true)
    } else if recorded.is_empty() {
        Ok(false)
    } else {
        Err(Failure::new("known_host_changed"))
    }
}

/// Relève l'identité du serveur et les authentifications qu'il propose, sans envoyer de secret.
pub async fn probe(target: &Target) -> Outcome<Probe> {
    let recorded = known_host_keys(&target.host, target.port).unwrap_or_default();
    let recorded: Vec<PublicKey> = recorded.into_iter().map(|(_, key)| key).collect();
    probe_known(target, &recorded).await
}

/// `recorded` : identités déjà enregistrées pour ce serveur.
pub async fn probe_known(target: &Target, recorded: &[PublicKey]) -> Outcome<Probe> {
    let seen = Arc::default();
    let mut handle = open(target, None, preference(recorded, &[]), &seen).await?;
    let none = tokio::time::timeout(CONNECT_LIMIT, handle.authenticate_none(&target.user));
    let (open, methods) = match none.await {
        Ok(Ok(AuthResult::Success)) => (true, MethodSet::empty()),
        Ok(Ok(AuthResult::Failure { remaining_methods, .. })) => (false, remaining_methods),
        Ok(Err(error)) => return Err(network(&error)),
        Err(_) => return Err(Failure::new("unreachable")),
    };
    let _ = handle.disconnect(russh::Disconnect::ByApplication, "", "").await;
    let key = seen.lock().unwrap_or_else(PoisonError::into_inner).key.take();
    let key = key.ok_or(Failure::new("ssh_failed"))?;
    let known = recognise(recorded, &key)?;
    let offers = |kind| methods.contains(&kind);
    Ok(Probe {
        fingerprint: print(&key),
        algorithm: key.algorithm().to_string(),
        known,
        password: offers(MethodKind::Password) || offers(MethodKind::KeyboardInteractive),
        key: offers(MethodKind::PublicKey),
        open,
    })
}

impl Ssh {
    /// Se connecte à un serveur dont l'empreinte a été acceptée.
    pub async fn connect(
        target: &Target,
        fingerprint: &str,
        credential: &Credential,
    ) -> Outcome<Self> {
        let seen = Arc::default();
        let mut handle = open_expected(target, fingerprint, &seen).await?;
        let login = login(&mut handle, &target.user, credential);
        let result = tokio::time::timeout(AUTH_LIMIT, login).await;
        let accepted = result.unwrap_or_else(|_| {
            // Tailscale SSH peut attendre une validation dans le navigateur et l'annonce ainsi.
            let banner = seen.lock().unwrap_or_else(PoisonError::into_inner).banner.take();
            Err(Failure { code: "auth_timeout".into(), detail: banner })
        })?;
        Ok(Self { handle, accepted })
    }

    #[must_use]
    pub fn is_closed(&self) -> bool {
        self.handle.is_closed()
    }

    /// Exécute un script avec `sh`, quel que soit le shell de l'utilisateur.
    pub async fn run(&self, script: &str, input: &[u8], limit: Duration) -> Outcome<Output> {
        let command = format!("sh -c {}", quote(script));
        let work = async {
            let mut channel = self.handle.channel_open_session().await?;
            channel.exec(true, command).await?;
            let writer = channel.make_writer();
            let feed = async move {
                use tokio::io::AsyncWriteExt;
                let mut writer = Box::pin(writer);
                // Un programme peut finir sans tout lire : son code de retour fait foi.
                let _ = writer.write_all(input).await;
                let _ = writer.shutdown().await;
            };
            let read = async {
                let mut output =
                    Output { success: false, stdout: Vec::new(), stderr: String::new() };
                while let Some(message) = channel.wait().await {
                    if output.stdout.len() + output.stderr.len() > OUTPUT_LIMIT {
                        return None;
                    }
                    match message {
                        ChannelMsg::Data { data } => output.stdout.extend_from_slice(&data),
                        ChannelMsg::ExtendedData { data, .. } => {
                            output.stderr.push_str(&String::from_utf8_lossy(&data));
                        }
                        ChannelMsg::ExitStatus { exit_status } => output.success = exit_status == 0,
                        _ => {}
                    }
                }
                Some(output)
            };
            let ((), output) = tokio::join!(feed, read);
            Ok::<_, russh::Error>(output)
        };
        match tokio::time::timeout(limit, work).await {
            Ok(Ok(output)) => output.ok_or(Failure::new("response_too_large")),
            Ok(Err(error)) => Err(Failure::with("ssh_interrupted", error)),
            Err(_) => Err(Failure::new("command_timeout")),
        }
    }

    /// Connexion à un port du serveur, à travers SSH. Aucun port n'est ouvert sur le Mac.
    pub async fn tunnel(&self, port: u16) -> Outcome<ChannelStream<Msg>> {
        self.tunnel_to(IpAddr::V4(Ipv4Addr::LOCALHOST), port).await
    }

    /// Comme [`Self::tunnel`], vers l'adresse où le serveur écoute lui-même.
    pub async fn tunnel_to(&self, host: IpAddr, port: u16) -> Outcome<ChannelStream<Msg>> {
        let host = host.to_string();
        let opening = self.handle.channel_open_direct_tcpip(host, u32::from(port), "127.0.0.1", 0);
        match tokio::time::timeout(CONNECT_LIMIT, opening).await {
            Ok(Ok(channel)) => Ok(channel.into_stream()),
            Ok(Err(russh::Error::ChannelOpenFailure(reason))) => {
                let code = match reason {
                    russh::ChannelOpenFailure::AdministrativelyProhibited => "tunnel_forbidden",
                    _ => "agent_unreachable",
                };
                Err(Failure::new(code))
            }
            Ok(Err(error)) => Err(Failure::with("ssh_interrupted", error)),
            Err(_) => Err(Failure::new("unreachable")),
        }
    }

    pub async fn close(&self) {
        let _ = self.handle.disconnect(russh::Disconnect::ByApplication, "", "").await;
    }
}

/// Entoure un texte d'apostrophes : aucun shell n'y interprète plus rien.
#[must_use]
pub fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

async fn login(
    handle: &mut Handle<Handler>,
    user: &str,
    credential: &Credential,
) -> Outcome<Accepted> {
    let methods = match handle.authenticate_none(user).await.map_err(|error| network(&error))? {
        AuthResult::Success => return Ok(Accepted::Open),
        AuthResult::Failure { remaining_methods, .. } => remaining_methods,
    };
    let offers = |kind| methods.contains(&kind);
    match credential {
        Credential::Password { password } => {
            if !offers(MethodKind::Password) && !offers(MethodKind::KeyboardInteractive) {
                return Err(Failure::new("password_disabled"));
            }
            password_login(handle, user, password, offers(MethodKind::Password)).await
        }
        Credential::KeyFile { path, passphrase } => {
            let key = read_key(path, passphrase.as_ref().map(|text| text.as_str()))?;
            key_login(handle, user, key).await
        }
        Credential::Dedicated(key) => key_login(handle, user, (**key).clone()).await,
        Credential::Automatic => automatic_login(handle, user).await,
    }
}

fn read_key(path: &Path, passphrase: Option<&str>) -> Outcome<PrivateKey> {
    let text = std::fs::read_to_string(path).map(Zeroizing::new);
    keys::parse(&text.map_err(|error| Failure::with("key_unreadable", error))?, passphrase)
}

async fn key_login(handle: &mut Handle<Handler>, user: &str, key: PrivateKey) -> Outcome<Accepted> {
    let failed = |error| network(&error);
    let hash = if key.algorithm().is_rsa() {
        handle.best_supported_rsa_hash().await.map_err(failed)?.flatten()
    } else {
        None
    };
    let key = PrivateKeyWithHashAlg::new(Arc::new(key), hash);
    let accepted = handle.authenticate_publickey(user, key).await.map_err(failed)?.success();
    if accepted { Ok(Accepted::Key) } else { Err(Failure::new("key_refused")) }
}

async fn password_login(
    handle: &mut Handle<Handler>,
    user: &str,
    password: &str,
    direct: bool,
) -> Outcome<Accepted> {
    let failed = |error| network(&error);
    if direct && handle.authenticate_password(user, password).await.map_err(failed)?.success() {
        return Ok(Accepted::Password);
    }
    // PAM pose la question lui-même : une seule réponse, puis on s'arrête (pas de second facteur).
    let start = handle.authenticate_keyboard_interactive_start(user, None).await;
    let mut reply = start.map_err(failed)?;
    for _ in 0..3 {
        match reply {
            KeyboardInteractiveAuthResponse::Success => return Ok(Accepted::Password),
            KeyboardInteractiveAuthResponse::Failure { .. } => break,
            KeyboardInteractiveAuthResponse::InfoRequest { prompts, .. } => {
                if prompts.len() > 1 || prompts.iter().any(|prompt| prompt.echo) {
                    return Err(Failure::new("second_factor"));
                }
                let answers = prompts.iter().map(|_| password.to_owned()).collect();
                let next = handle.authenticate_keyboard_interactive_respond(answers).await;
                reply = next.map_err(failed)?;
            }
        }
    }
    Err(Failure::new("password_refused"))
}

/// Essaie l'agent SSH puis les clés habituelles, sans jamais demander de phrase secrète.
async fn automatic_login(handle: &mut Handle<Handler>, user: &str) -> Outcome<Accepted> {
    let refused = || Failure::new("key_refused");
    if let Ok(mut agent) = AgentClient::connect_env().await {
        let identities = agent.request_identities().await.unwrap_or_default();
        // Les serveurs coupent après quelques essais.
        for identity in identities.into_iter().take(4) {
            let AgentIdentity::PublicKey { key, .. } = identity else { continue };
            let hash = if key.algorithm().is_rsa() { Some(HashAlg::Sha512) } else { None };
            let result = handle.authenticate_publickey_with(user, key, hash, &mut agent).await;
            if result.is_ok_and(|result| result.success()) {
                return Ok(Accepted::Key);
            }
            if handle.is_closed() {
                return Err(refused());
            }
        }
    }
    let Some(home) = std::env::home_dir() else { return Err(refused()) };
    for name in DEFAULT_KEYS {
        let Ok(key) = read_key(&home.join(".ssh").join(name), None) else { continue };
        if let Ok(accepted) = key_login(handle, user, key).await {
            return Ok(accepted);
        }
        if handle.is_closed() {
            break;
        }
    }
    Err(refused())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoting_leaves_nothing_to_the_shell() {
        let text = "a'b \"$HOME\" `id` \\ \n#";
        let output = std::process::Command::new("sh")
            .args(["-c", &format!("printf %s {}", quote(text))])
            .output()
            .unwrap();
        assert_eq!(String::from_utf8(output.stdout).unwrap(), text);
    }

    fn public(seed: u8) -> PublicKey {
        let pair = russh::keys::ssh_key::private::Ed25519Keypair::from_seed(&[seed; 32]);
        PublicKey::from(russh::keys::ssh_key::public::KeyData::from(pair.public))
    }

    #[test]
    fn a_known_server_showing_another_identity_is_refused() {
        assert_eq!(recognise(&[], &public(1)), Ok(false));
        assert_eq!(recognise(&[public(2), public(1)], &public(1)), Ok(true));
        let refused = recognise(&[public(2)], &public(1)).unwrap_err();
        assert_eq!(refused.code, "known_host_changed");
    }

    #[test]
    fn recorded_algorithms_are_asked_first() {
        let first = |preferred: &Preferred| preferred.key[0].clone();
        assert!(first(&preference(&[public(1)], &[])) == Algorithm::Ed25519);
        let rest = preference(&[public(1)], &[Algorithm::Ed25519]);
        assert!(!rest.key.is_empty() && !rest.key.contains(&Algorithm::Ed25519));
        let rsa = Algorithm::Rsa { hash: None };
        assert!(
            !preference(&[], std::slice::from_ref(&rsa)).key.iter().any(|key| same_kind(key, &rsa))
        );
    }
}
