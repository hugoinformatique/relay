//! VPS simulé : un vrai serveur SSH, un vrai shell et le vrai agent, dans un home jetable.
//! Sert aux tests et au pont de développement, jamais à l'app livrée.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::borrow::Cow;
use std::collections::HashMap;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use relay_client::install::Agents;
use relay_client::ssh::Target;
use russh::keys::key::safe_rng;
use russh::keys::ssh_key::private::{Ed25519Keypair, KeypairData};
use russh::keys::{Algorithm, EcdsaCurve, PrivateKey, PublicKey};
use russh::server::{
    self, Auth, ChannelOpenHandle, Msg, PublicKeyOffer, Response, Session, VerifiedPublicKey,
};
use russh::{Channel, ChannelId, MethodKind, MethodSet};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// Comportement du serveur, modifiable en cours de test.
#[derive(Clone)]
pub struct Rules {
    /// `None` : mots de passe désactivés.
    pub password: Option<String>,
    /// Par la méthode `password`, ou seulement par question (PAM).
    pub ask: bool,
    pub keys: bool,
    pub open: bool,
    pub tunnel: bool,
}

pub struct Vps {
    pub home: PathBuf,
    pub port: u16,
    pub agent_port: u16,
    pub rules: Arc<Mutex<Rules>>,
    /// Seconde identité du serveur, d'un autre type que la première.
    pub other_identity: PublicKey,
    dir: Option<tempfile::TempDir>,
    task: tokio::task::JoinHandle<()>,
}

pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

/// Agents à installer : la compilation de développement si elle existe, sinon la version livrée.
pub fn agents(directory: &Path) -> Agents {
    let debug = root().join("target/debug/relay-agent");
    let released = root().join("dist/agent").join(std::env::consts::ARCH);
    let source = [debug, released].into_iter().find(|path| path.exists());
    let source = source.expect("lancer d'abord : cargo build -p relay-agent");
    std::fs::create_dir_all(directory).unwrap();
    let _ = std::fs::remove_file(directory.join(std::env::consts::ARCH));
    std::os::unix::fs::symlink(source, directory.join(std::env::consts::ARCH)).unwrap();
    Agents(directory.to_path_buf())
}

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

impl Vps {
    pub async fn start() -> Self {
        let dir = tempfile::Builder::new().prefix("vps").tempdir().unwrap();
        let home = dir.path().canonicalize().unwrap();
        Self::start_in(home, Some(dir), 7).await
    }

    /// `seed` fixe l'identité du serveur.
    pub async fn start_in(home: PathBuf, dir: Option<tempfile::TempDir>, seed: u8) -> Self {
        let agent_port = free_port();
        let config = home.join(".config/relay/config.json");
        if !config.exists() {
            std::fs::create_dir_all(config.parent().unwrap()).unwrap();
            let text = format!(r#"{{"port":{agent_port},"tailscale":false}}"#);
            std::fs::write(&config, text).unwrap();
        }
        for (name, body) in [
            // Ni systemd ni crontab de la vraie machine.
            ("systemctl", "exit 1"),
            ("loginctl", "exit 1"),
            ("tailscale", "exit 1"),
            (
                "crontab",
                r#"f="$HOME/.crontab"; if [ "$1" = -l ]; then cat "$f" 2>/dev/null; else cat > "$f"; fi"#,
            ),
        ] {
            script(&home, name, body);
        }
        let rules = Rules {
            password: Some("secret".into()),
            ask: false,
            keys: true,
            open: false,
            tunnel: true,
        };
        let rules = Arc::new(Mutex::new(rules));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let key = KeypairData::Ed25519(Ed25519Keypair::from_seed(&[seed; 32]));
        let curve = Algorithm::Ecdsa { curve: EcdsaCurve::NistP256 };
        let other = PrivateKey::random(&mut safe_rng(), curve).unwrap();
        let other_identity = other.public_key().clone();
        let config = Arc::new(server::Config {
            keys: vec![PrivateKey::new(key, "vps").unwrap(), other],
            auth_rejection_time: Duration::from_millis(50),
            auth_rejection_time_initial: Some(Duration::ZERO),
            nodelay: true,
            ..Default::default()
        });
        let (shared, place) = (Arc::clone(&rules), home.clone());
        let task = tokio::spawn(async move {
            loop {
                let Ok((stream, _)) = listener.accept().await else { return };
                let handler = Handler {
                    home: place.clone(),
                    rules: Arc::clone(&shared),
                    channels: HashMap::new(),
                };
                let config = Arc::clone(&config);
                tokio::spawn(async move {
                    if let Ok(session) = server::run_stream(config, stream, handler).await {
                        let _ = session.await;
                    }
                });
            }
        });
        Self { home, port, agent_port, rules, other_identity, dir, task }
    }

    pub fn target(&self) -> Target {
        Target { host: "127.0.0.1".into(), port: self.port, user: "demo".into() }
    }

    pub fn change(&self, change: impl FnOnce(&mut Rules)) {
        change(&mut self.rules.lock().unwrap());
    }

    pub fn script(&self, name: &str, body: &str) {
        script(&self.home, name, body);
    }

    pub fn command(&self, program: impl AsRef<Path>) -> std::process::Command {
        let mut command = std::process::Command::new(program.as_ref());
        environment(&mut command, &self.home);
        command
    }

    /// Script qui exécute une commande reçue par un autre serveur SSH dans ce même environnement.
    pub fn enclosure(&self) -> String {
        let command = self.command("sh");
        let set = |(name, value): (&std::ffi::OsStr, Option<&std::ffi::OsStr>)| {
            Some(format!("{}='{}'", name.to_str()?, value?.to_str()?))
        };
        let environment: Vec<String> = command.get_envs().filter_map(set).collect();
        let inside = r#"sh -c "${SSH_ORIGINAL_COMMAND:-exit}""#;
        format!(
            "cd '{}' && exec env -i {} \"SSH_CONNECTION=$SSH_CONNECTION\" {inside}",
            self.home.display(),
            environment.join(" ")
        )
    }

    pub fn agent_running(&self) -> bool {
        let agent = self.home.join(".local/bin/relay-agent");
        let mut command = self.command(agent);
        command.arg("status").stdout(Stdio::null()).stderr(Stdio::null());
        command.status().is_ok_and(|status| status.success())
    }

    /// Arrêt brutal de l'agent, comme un plantage.
    pub fn kill_agent(&self) {
        let pattern = format!("{}/.local/bin/relay-agent run", self.home.display());
        let _ = self.command("pkill").args(["-9", "-f", &pattern]).status();
    }

    pub fn start_agent(&self) {
        let agent = self.home.join(".local/bin/relay-agent");
        let mut command = self.command("setsid");
        command.arg("--fork").arg(agent).args(["run", "--detached"]);
        command.stdout(Stdio::null()).stderr(Stdio::null());
        assert!(command.status().unwrap().success());
    }

    pub fn cleanup(&self) {
        let socket = self.home.join(".local/state/relay/tmux.sock");
        let _ = self.command("pkill").args(["-f", &format!("{}/", self.home.display())]).status();
        if socket.exists() {
            let mut command = self.command("tmux");
            command.arg("-S").arg(socket).arg("kill-server").stderr(Stdio::null());
            let _ = command.status();
        }
    }
}

impl Drop for Vps {
    fn drop(&mut self) {
        self.task.abort();
        self.cleanup();
    }
}

fn script(home: &Path, name: &str, body: &str) {
    let path = home.join(".outils").join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn environment(command: &mut std::process::Command, home: &Path) {
    // Avec `bare.sh`, le serveur n'a que ses propres programmes.
    let system = home.join(".systeme");
    let system = if system.exists() {
        system.display().to_string()
    } else {
        "/usr/local/bin:/usr/bin:/bin".to_owned()
    };
    command
        .env_clear()
        .env("HOME", home)
        .env("SHELL", "/bin/bash")
        .env("PATH", format!("{}:{system}", home.join(".outils").display()))
        .env("LANG", "C.UTF-8")
        // Le pare-feu, les ports et les services de la vraie machine ne se voient pas d'ici.
        .env("RELAY_SYSTEM", home.join(".machine"))
        // Les banques de skills se lisent sur le disque : aucun parcours ne dépend de GitHub.
        .env("RELAY_SKILLS_BASE", format!("file://{}", home.join(".banques").display()))
        .current_dir(home)
        .stdin(Stdio::null());
}

struct Handler {
    home: PathBuf,
    rules: Arc<Mutex<Rules>>,
    channels: HashMap<ChannelId, Channel<Msg>>,
}

impl Handler {
    fn rules(&self) -> Rules {
        let mut rules = self.rules.lock().unwrap().clone();
        // Écrit par le script de sécurisation, face aux faux outils de `admin.sh`.
        if self.home.join(".machine/etc/ssh/sshd_config.d/00-relay.conf").exists() {
            rules.password = None;
        }
        rules
    }

    fn reject(&self) -> Auth {
        let rules = self.rules();
        let mut methods = MethodSet::empty();
        if rules.password.is_some() {
            methods.push(if rules.ask {
                MethodKind::KeyboardInteractive
            } else {
                MethodKind::Password
            });
        }
        if rules.keys {
            methods.push(MethodKind::PublicKey);
        }
        Auth::Reject { proceed_with_methods: Some(methods), partial_success: false }
    }

    fn known(&self, key: &PublicKey) -> bool {
        // En octets, comme sshd : une ligne mal encodée n'invalide pas les autres.
        let file = std::fs::read(self.home.join(".ssh/authorized_keys")).unwrap_or_default();
        self.rules().keys
            && String::from_utf8_lossy(&file).lines().any(|line| {
                PublicKey::from_openssh(line).is_ok_and(|known| known.key_data() == key.key_data())
            })
    }
}

impl server::Handler for Handler {
    type Error = russh::Error;

    async fn auth_none(&mut self, _user: &str) -> Result<Auth, Self::Error> {
        Ok(if self.rules().open { Auth::Accept } else { self.reject() })
    }

    async fn auth_password(&mut self, _user: &str, password: &str) -> Result<Auth, Self::Error> {
        let rules = self.rules();
        let accepted = !rules.ask && rules.password.as_deref() == Some(password);
        Ok(if accepted { Auth::Accept } else { self.reject() })
    }

    async fn auth_keyboard_interactive<'a>(
        &mut self,
        _user: &str,
        _submethods: &str,
        response: Option<Response<'a>>,
    ) -> Result<Auth, Self::Error> {
        let rules = self.rules();
        if !rules.ask {
            return Ok(self.reject());
        }
        let Some(mut response) = response else {
            return Ok(Auth::Partial {
                name: Cow::Borrowed(""),
                instructions: Cow::Borrowed(""),
                prompts: Cow::Owned(vec![(Cow::Borrowed("Password: "), false)]),
            });
        };
        let given = response.next().map(|given| given.to_vec()).unwrap_or_default();
        let accepted = rules.password.is_some_and(|password| password.as_bytes() == given);
        Ok(if accepted { Auth::Accept } else { self.reject() })
    }

    async fn auth_publickey_offered(
        &mut self,
        _user: &str,
        offer: PublicKeyOffer<'_>,
    ) -> Result<Auth, Self::Error> {
        Ok(if self.known(offer.public_key) { Auth::Accept } else { self.reject() })
    }

    async fn auth_publickey(
        &mut self,
        _user: &str,
        key: VerifiedPublicKey<'_>,
    ) -> Result<Auth, Self::Error> {
        Ok(if self.known(key.public_key) { Auth::Accept } else { self.reject() })
    }

    async fn channel_open_session(
        &mut self,
        channel: Channel<Msg>,
        reply: ChannelOpenHandle,
        _session: &mut Session,
    ) -> Result<(), Self::Error> {
        self.channels.insert(channel.id(), channel);
        reply.accept().await;
        Ok(())
    }

    async fn channel_open_direct_tcpip(
        &mut self,
        channel: Channel<Msg>,
        host: &str,
        port: u32,
        _from: &str,
        _from_port: u32,
        reply: ChannelOpenHandle,
        _session: &mut Session,
    ) -> Result<(), Self::Error> {
        if !self.rules().tunnel {
            reply.reject(russh::ChannelOpenFailure::AdministrativelyProhibited).await;
            return Ok(());
        }
        let port = u16::try_from(port).unwrap_or_default();
        match tokio::net::TcpStream::connect((host, port)).await {
            Ok(mut stream) => {
                reply.accept().await;
                tokio::spawn(async move {
                    let mut channel = channel.into_stream();
                    let _ = tokio::io::copy_bidirectional(&mut channel, &mut stream).await;
                });
            }
            Err(_) => reply.reject(russh::ChannelOpenFailure::ConnectFailed).await,
        }
        Ok(())
    }

    async fn exec_request(
        &mut self,
        id: ChannelId,
        data: &[u8],
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        let Some(channel) = self.channels.remove(&id) else { return Ok(()) };
        let mut command = std::process::Command::new("/bin/bash");
        environment(&mut command, &self.home);
        command.arg("-c").arg(String::from_utf8_lossy(data).into_owned());
        let mut command = tokio::process::Command::from(command);
        command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = command.spawn().unwrap();
        session.channel_success(id)?;
        let handle = session.handle();
        tokio::spawn(async move {
            let (mut stdin, mut stdout, mut stderr) = (
                child.stdin.take().unwrap(),
                child.stdout.take().unwrap(),
                child.stderr.take().unwrap(),
            );
            let (mut input, mut output) = tokio::io::split(channel.into_stream());
            let feed = tokio::spawn(async move {
                let _ = tokio::io::copy(&mut input, &mut stdin).await;
                let _ = stdin.shutdown().await;
            });
            let mut errors = String::new();
            let _ = tokio::join!(
                tokio::io::copy(&mut stdout, &mut output),
                stderr.read_to_string(&mut errors)
            );
            let status = child.wait().await.unwrap();
            if !errors.is_empty() {
                let _ = handle.extended_data(id, 1, errors.into_bytes()).await;
            }
            let code = u32::try_from(status.code().unwrap_or(255)).unwrap_or(255);
            let _ = handle.exit_status_request(id, code).await;
            let _ = handle.eof(id).await;
            let _ = handle.close(id).await;
            feed.abort();
        });
        Ok(())
    }
}
