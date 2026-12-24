//! Installation de l'agent par SSH. Chaque commande est montrée avant d'être exécutée.

use std::path::PathBuf;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::facts::Facts;
use crate::failure::{Failure, Outcome};
use crate::ssh::{Ssh, quote};

const INCOMING: &str = "~/.local/share/relay/incoming";
const SEND: &str = "mkdir -p ~/.local/share/relay/incoming && \
    cat > ~/.local/share/relay/incoming/relay-agent && \
    chmod 700 ~/.local/share/relay/incoming/relay-agent";
const COMMAND_LIMIT: Duration = Duration::from_secs(60);
const SEND_LIMIT: Duration = Duration::from_secs(900);
/// Mémoire conseillée par Anthropic pour Claude Code.
const COMFORTABLE_MEMORY_MB: u64 = 3800;
const NEEDED_DISK_MB: u64 = 200;

/// Étape présentée à l'utilisateur, avec tout ce qu'elle exécute et écrit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Step {
    pub id: &'static str,
    /// Commandes tapées par Relay.
    pub commands: Vec<String>,
    /// Ce que l'installateur fait ensuite, dans l'ordre.
    pub details: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Plan {
    pub steps: Vec<Step>,
    pub size: u64,
    /// Points à signaler avant de commencer. Aucun n'empêche l'installation.
    pub notes: Vec<&'static str>,
}

/// Compte rendu de `relay-agent install`.
#[derive(Deserialize)]
pub struct Installed {
    pub device_id: String,
    pub token: String,
    pub fingerprint: String,
    pub port: u16,
    pub listening: Vec<String>,
    pub warnings: Vec<String>,
}

/// Binaires de l'agent livrés avec l'app, un par architecture.
#[derive(Debug, Clone)]
pub struct Agents(pub PathBuf);

impl Agents {
    pub fn read(&self, arch: &str) -> Outcome<Vec<u8>> {
        let name = match arch {
            "x86_64" | "amd64" => "x86_64",
            "aarch64" | "arm64" => "aarch64",
            _ => return Err(Failure::with("unsupported_system", arch)),
        };
        std::fs::read(self.0.join(name)).map_err(|error| Failure::with("agent_not_bundled", error))
    }
}

#[must_use]
pub fn build_id(binary: &[u8]) -> String {
    hex::encode(Sha256::digest(binary))[..12].to_owned()
}

fn install_command(device: &str) -> String {
    format!("{INCOMING}/relay-agent install --device {}", quote(device))
}

#[must_use]
pub fn plan(facts: &Facts, device: &str, size: u64) -> Plan {
    let home = |path: &str| format!("{}/{path}", facts.home);
    let mut details = vec![
        format!("cp relay-agent {}", home(".local/share/relay/versions/")),
        format!("ln -s … {}", home(".local/bin/relay-agent")),
        format!("write {}", home(".config/relay/{cert,key}.pem")),
    ];
    if facts.systemd {
        let units = home(".config/systemd/user");
        details.extend([
            format!("write {units}/relay-agent.service"),
            format!("write {units}/relay-tmux.service"),
            "systemctl --user daemon-reload".to_owned(),
            "systemctl --user enable relay-agent.service relay-tmux.service".to_owned(),
            "loginctl enable-linger".to_owned(),
            "systemctl --user restart relay-agent.service".to_owned(),
        ]);
    } else {
        details.extend([
            "setsid --fork relay-agent run --detached".to_owned(),
            "crontab: @reboot relay-agent run --detached".to_owned(),
        ]);
    }
    details.push(format!("write {}", home(".config/relay/devices.json")));

    let mut notes = Vec::new();
    if facts.root {
        notes.push("is_root");
    }
    if !facts.systemd {
        notes.push("no_systemd");
    }
    if facts.git.is_none() {
        notes.push("git_missing");
    }
    if facts.memory_mb.is_some_and(|memory| memory < COMFORTABLE_MEMORY_MB) {
        notes.push("low_memory");
    }
    if facts.disk_free_mb.is_some_and(|disk| disk < NEEDED_DISK_MB) {
        notes.push("low_disk");
    }
    if facts.agent {
        notes.push("already_installed");
    }
    let step = |id, commands, details| Step { id, commands, details };
    Plan {
        steps: vec![
            step("send", vec![SEND.to_owned()], Vec::new()),
            step("install", vec![install_command(device)], details),
            step("clean", vec![format!("rm -r {INCOMING}")], Vec::new()),
        ],
        size,
        notes,
    }
}

/// Envoie le binaire et vérifie qu'il est arrivé intact.
pub async fn send(ssh: &Ssh, binary: &[u8]) -> Outcome<()> {
    checked(ssh.run(SEND, binary, SEND_LIMIT).await?, "send_failed")?;
    let digest = format!("sha256sum < {INCOMING}/relay-agent");
    let digest = checked(ssh.run(&digest, &[], COMMAND_LIMIT).await?, "send_failed")?;
    if digest.split_whitespace().next() == Some(&*hex::encode(Sha256::digest(binary))) {
        Ok(())
    } else {
        Err(Failure::new("send_damaged"))
    }
}

pub async fn install(ssh: &Ssh, device: &str) -> Outcome<Installed> {
    let output = ssh.run(&install_command(device), &[], COMMAND_LIMIT).await?;
    let text = checked(output, "install_failed")?;
    serde_json::from_str(&text).map_err(|error| Failure::with("install_failed", error))
}

pub async fn clean(ssh: &Ssh) -> Outcome<()> {
    checked(ssh.run(&format!("rm -r {INCOMING}"), &[], COMMAND_LIMIT).await?, "clean_failed")
        .map(drop)
}

/// Défait une première installation qui a échoué. La clé dédiée reste, pour pouvoir réessayer.
pub async fn undo(ssh: &Ssh) -> Outcome<()> {
    let command = format!("{INCOMING}/relay-agent uninstall --force --keep-keys");
    checked(ssh.run(&command, &[], COMMAND_LIMIT).await?, "undo_failed").map(drop)
}

/// Retire l'agent et la clé dédiée. Les projets et les CLI restent.
pub async fn uninstall(ssh: &Ssh) -> Outcome<()> {
    let command = "~/.local/bin/relay-agent uninstall --force";
    checked(ssh.run(command, &[], COMMAND_LIMIT).await?, "uninstall_failed").map(drop)
}

const AUTHORIZE: &str = "set -e; umask 077; mkdir -p ~/.ssh; touch ~/.ssh/authorized_keys; \
    [ -z \"$(tail -c1 ~/.ssh/authorized_keys)\" ] || echo >> ~/.ssh/authorized_keys; \
    cat >> ~/.ssh/authorized_keys";

/// Autorise la clé dédiée.
pub async fn authorize(ssh: &Ssh, public: &str) -> Outcome<()> {
    let output = ssh.run(AUTHORIZE, format!("{public}\n").as_bytes(), COMMAND_LIMIT).await?;
    checked(output, "key_not_added").map(drop)
}

/// Le fichier appartient à l'utilisateur et contient peut-être ses autres accès. Il est donc remplacé
/// d'un bloc, seulement si la copie filtrée est complète, et traité en octets : `LC_ALL=C` garde les
/// lignes que la langue du serveur jugerait illisibles. Un lien symbolique est suivi, pas remplacé.
const WITHDRAW: &str = r#"
export LC_ALL=C; f="$HOME/.ssh/authorized_keys"; [ -e "$f" ] || exit 0
grep -q -- "$mark\$" "$f"; case $? in 0) ;; 1) exit 0 ;; *) exit 1 ;; esac
f=$(readlink -f -- "$f") && t=$(mktemp "$f.XXXXXX") || exit 1
trap 'rm -f -- "$t"' EXIT
cp -p -- "$f" "$t" && sed "/$mark\$/d" "$f" > "$t" && mv -f -- "$t" "$f"
"#;

/// Retire une clé dédiée, reconnue à son commentaire.
pub async fn withdraw(ssh: &Ssh, server_id: &str) -> Outcome<()> {
    let mark = quote(&format!(" {}{server_id}", crate::keys::COMMENT));
    let script = format!("mark={mark}{WITHDRAW}");
    checked(ssh.run(&script, &[], COMMAND_LIMIT).await?, "key_not_removed").map(drop)
}

fn checked(output: crate::ssh::Output, code: &'static str) -> Outcome<String> {
    if output.success {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(Failure::with(code, output.stderr.trim()))
    }
}
