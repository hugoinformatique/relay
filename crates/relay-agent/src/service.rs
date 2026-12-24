//! Service permanent sans root : systemd de l'utilisateur, ou processus détaché à défaut.

use std::path::PathBuf;
use std::time::Duration;

use relay_protocol::system::ServiceMode;
use tokio::process::Command;

use crate::paths::Paths;
use crate::run::{self, RunError};
use crate::tmux::server::Tmux;
use crate::util::write_atomic;

pub const AGENT_UNIT: &str = "relay-agent.service";
pub const TMUX_UNIT: &str = "relay-tmux.service";
const LIMIT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone)]
pub struct Service {
    pub mode: ServiceMode,
    paths: Paths,
}

/// Commande qui parle au systemd de l'utilisateur. Une connexion SSH sans session complète n'a pas
/// toujours `XDG_RUNTIME_DIR`, alors que le dossier existe.
fn user_command(program: &str) -> Command {
    let mut command = run::command(program);
    if std::env::var_os("XDG_RUNTIME_DIR").is_none() {
        let uid = rustix::process::getuid().as_raw();
        command.env("XDG_RUNTIME_DIR", format!("/run/user/{uid}"));
    }
    command
}

async fn systemctl(args: &[&str]) -> Result<String, String> {
    let mut command = user_command("systemctl");
    command.arg("--user").args(args);
    match run::capture(&mut command, LIMIT).await {
        Ok(output) if output.success => Ok(output.text()),
        Ok(output) => Err(format!("systemctl {}: {}", args.join(" "), output.stderr.trim())),
        Err(error) => Err(error.to_string()),
    }
}

/// systemd répond-il à cet utilisateur ?
pub async fn systemd_available() -> bool {
    systemctl(&["show-environment"]).await.is_ok()
}

/// L'utilisateur garde-t-il ses services après sa dernière déconnexion ?
pub async fn linger() -> Option<bool> {
    let user = rustix::process::getuid().as_raw().to_string();
    let mut command = run::command("loginctl");
    command.args(["show-user", &user, "--property=Linger", "--value"]);
    let output = run::capture(&mut command, LIMIT).await.ok()?;
    match output.text().trim() {
        "yes" => Some(true),
        "no" => Some(false),
        _ => None,
    }
}

/// Demande la persistance. Autorisé sans root par la règle polkit habituelle ; le résultat est relu,
/// car certaines distributions refusent.
pub async fn enable_linger() -> Option<bool> {
    let mut command = run::command("loginctl");
    command.args(["--no-ask-password", "enable-linger"]);
    if let Err(error) = run::capture(&mut command, LIMIT).await {
        tracing::warn!(%error, "loginctl is not usable");
    }
    linger().await
}

fn quote(argument: &str) -> String {
    let escaped = argument.replace('\\', r"\\").replace('"', "\\\"");
    format!("\"{}\"", escaped.replace('%', "%%").replace('$', "$$"))
}

fn agent_unit(paths: &Paths) -> String {
    format!(
        "\
[Unit]
Description=Relay agent
Wants={TMUX_UNIT}
After={TMUX_UNIT}
StartLimitIntervalSec=60
StartLimitBurst=10

[Service]
ExecStart={} run
Restart=always
RestartSec=1

[Install]
WantedBy=default.target
",
        quote(&paths.binary().to_string_lossy())
    )
}

/// tmux a sa propre unité : redémarrer l'agent n'atteint pas les terminaux. `OOMPolicy=continue`
/// évite qu'un programme tué faute de mémoire n'entraîne tous les autres terminaux.
fn tmux_unit(tmux: &Tmux, program: &str) -> String {
    let args: Vec<String> = tmux.foreground_args().iter().map(|argument| quote(argument)).collect();
    format!(
        "\
[Unit]
Description=Relay terminals

[Service]
ExecStart={} {}
Restart=on-failure
OOMPolicy=continue

[Install]
WantedBy=default.target
",
        quote(program),
        args.join(" ")
    )
}

impl Service {
    #[must_use]
    pub fn new(mode: ServiceMode, paths: Paths) -> Self {
        Self { mode, paths }
    }

    /// Écrit les unités si elles ont changé. Rend `true` si systemd a dû les relire.
    pub async fn write_units(&self, tmux: Option<&Tmux>) -> Result<bool, String> {
        let mut units = vec![(AGENT_UNIT, agent_unit(&self.paths))];
        if let Some(tmux) = tmux {
            let program = tmux.program().ok_or("tmux path is unknown")?;
            units.push((TMUX_UNIT, tmux_unit(tmux, &program)));
            tmux.write_config().map_err(|error| error.to_string())?;
        }
        let mut changed = false;
        for (name, content) in units {
            let path = self.paths.units().join(name);
            if std::fs::read_to_string(&path).is_ok_and(|current| current == content) {
                continue;
            }
            write_atomic(&path, content.as_bytes()).map_err(|error| error.to_string())?;
            changed = true;
        }
        if changed {
            systemctl(&["daemon-reload"]).await?;
        }
        Ok(changed)
    }

    pub async fn enable(&self, tmux: bool) -> Result<(), String> {
        let units: &[&str] =
            if tmux { &["enable", AGENT_UNIT, TMUX_UNIT] } else { &["enable", AGENT_UNIT] };
        systemctl(units).await.map(drop)
    }

    pub async fn start_tmux(&self, tmux: &Tmux) -> Result<(), String> {
        if self.mode == ServiceMode::Systemd {
            return systemctl(&["start", TMUX_UNIT]).await.map(drop);
        }
        tmux.start_detached().await.map_err(|error: RunError| error.to_string())
    }

    /// (Re)démarre l'agent avec le binaire désigné par le lien. Les terminaux ne sont pas concernés.
    pub async fn restart_agent(&self, running: Option<u32>) -> Result<(), String> {
        if self.mode == ServiceMode::Systemd {
            // Une version qui plante en boucle épuise les essais de systemd : le compteur repart.
            let _ = systemctl(&["reset-failed", AGENT_UNIT]).await;
            return systemctl(&["restart", AGENT_UNIT]).await.map(drop);
        }
        if let Some(pid) = running {
            stop_process(pid).await;
        }
        self.spawn_detached().map_err(|error| error.to_string())
    }

    fn spawn_detached(&self) -> std::io::Result<()> {
        let log = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.paths.state().join("agent.log"))?;
        // `setsid` détache l'agent du terminal SSH qui l'a lancé.
        let mut command = std::process::Command::new("setsid");
        command
            .arg("--fork")
            .arg(self.paths.binary())
            .args(["run", "--detached"])
            .current_dir(&self.paths.home)
            .stdin(std::process::Stdio::null())
            .stdout(log.try_clone()?)
            .stderr(log);
        let status = command.status()?;
        if status.success() { Ok(()) } else { Err(std::io::Error::other("setsid failed")) }
    }

    /// Lance un programme qui survivra à l'arrêt de l'agent.
    pub async fn spawn_apart(
        &self,
        program: &std::path::Path,
        args: &[&str],
    ) -> Result<(), String> {
        let mut command = if self.mode == ServiceMode::Systemd {
            let mut command = user_command("systemd-run");
            command.args(["--user", "--collect", "--quiet", "--"]).arg(program);
            command
        } else {
            let mut command = run::command("setsid");
            command.arg("--fork").arg(program);
            command
        };
        command.args(args).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        match command.status().await {
            Ok(status) if status.success() => Ok(()),
            Ok(status) => Err(format!("cannot start the supervisor: {status}")),
            Err(error) => Err(error.to_string()),
        }
    }

    pub async fn remove_units(&self) -> Vec<PathBuf> {
        let _ = systemctl(&["disable", "--now", AGENT_UNIT, TMUX_UNIT]).await;
        let mut removed = Vec::new();
        for name in [AGENT_UNIT, TMUX_UNIT] {
            let path = self.paths.units().join(name);
            if std::fs::remove_file(&path).is_ok() {
                removed.push(path);
            }
            // Dossier créé par `systemctl --user edit`, qui n'a plus de sens sans l'unité.
            let overrides = self.paths.units().join(format!("{name}.d"));
            if std::fs::remove_dir_all(&overrides).is_ok() {
                removed.push(overrides);
            }
        }
        let _ = systemctl(&["daemon-reload"]).await;
        let _ = systemctl(&["reset-failed", AGENT_UNIT, TMUX_UNIT]).await;
        removed
    }
}

/// Arrête aussitôt un processus qui ne répond plus à une demande d'arrêt.
pub fn kill(pid: u32) {
    if let Some(process) = i32::try_from(pid).ok().and_then(rustix::process::Pid::from_raw) {
        let _ = rustix::process::kill_process(process, rustix::process::Signal::KILL);
    }
}

/// Demande l'arrêt et attend. L'agent enregistre son état avant de sortir.
pub async fn stop_process(pid: u32) {
    let Some(process) = i32::try_from(pid).ok().and_then(rustix::process::Pid::from_raw) else {
        return;
    };
    for signal in [rustix::process::Signal::TERM, rustix::process::Signal::KILL] {
        if rustix::process::kill_process(process, signal).is_err() {
            return;
        }
        for _ in 0..50 {
            if rustix::process::test_kill_process(process).is_err() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_arguments_are_escaped() {
        assert_eq!(quote(r#"/home/a b/100%/$x/"q"\"#), r#""/home/a b/100%%/$$x/\"q\"\\""#);
        let unit = agent_unit(&Paths::at("/home/jean dupont"));
        assert!(unit.contains("ExecStart=\"/home/jean dupont/.local/bin/relay-agent\" run\n"));
    }
}
