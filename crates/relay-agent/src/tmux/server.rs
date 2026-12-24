//! Le serveur tmux de Relay : binaire, configuration et commandes ponctuelles.

use std::path::PathBuf;
use std::time::Duration;

use tokio::process::Command;

use crate::paths::Paths;
use crate::run::{self, RunError};
use crate::util::{write_atomic, write_executable};

/// `refresh-client -C`, les abonnements et `new-session -e` demandent tmux 3.2.
const MINIMUM: (u32, u32) = (3, 2);
const LIMIT: Duration = Duration::from_secs(10);

const CONFIG: &str = "\
# Écrit par Relay à chaque démarrage. Les réglages personnels vont dans ~/.tmux.conf, que ce serveur
# ne lit pas.
set -g exit-empty off
set -g destroy-unattached off
set -g history-limit 50000
set -g status off
set -g mouse off
set -g escape-time 0
set -g focus-events on
set -g set-clipboard off
set -g window-size latest
set -g default-terminal tmux-256color
set-environment -g COLORTERM truecolor
set-environment -g TERM_PROGRAM Relay
setw -g automatic-rename off
setw -g allow-rename off
setw -g remain-on-exit off
";

/// tmux statique embarqué dans l'agent. Absent d'une compilation faite sans `build-tmux.sh`.
#[cfg(bundled_tmux)]
pub const BUNDLED: Option<&[u8]> = Some(include_bytes!(env!("BUNDLED_TMUX")));
#[cfg(not(bundled_tmux))]
pub const BUNDLED: Option<&[u8]> = None;

#[derive(Debug, Clone)]
pub struct Tmux {
    binary: PathBuf,
    pub bundled: bool,
    pub version: (u32, u32),
    pub version_text: String,
    socket: PathBuf,
    config: PathBuf,
}

/// Session vue par tmux.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Live {
    pub name: String,
    pub cols: u16,
    pub rows: u16,
}

pub struct NewSession<'a> {
    pub name: &'a str,
    pub cwd: &'a std::path::Path,
    pub cols: u16,
    pub rows: u16,
    pub env: &'a [(String, String)],
    pub command: &'a [String],
}

impl Tmux {
    /// Prend le tmux embarqué, sinon celui du système. L'ordre compte : le serveur 3.5a de Debian 13
    /// plante parfois quand une session se ferme, et emporte toutes les autres.
    pub async fn locate(paths: &Paths) -> Option<Self> {
        for (binary, bundled) in [(paths.bundled_tmux(), true), (PathBuf::from("tmux"), false)] {
            if bundled && let Err(error) = Self::unpack(paths).await {
                tracing::error!(%error, "the bundled tmux could not be written");
            }
            let mut command = run::command(&binary);
            command.arg("-V");
            let mut output = run::capture(&mut command, LIMIT).await;
            // Juste écrit, le binaire reste « occupé » tant qu'un processus lancé ailleurs pendant
            // l'écriture n'a pas démarré son programme.
            for _ in 0..20 {
                if !matches!(&output, Err(RunError::Io { source, .. })
                    if source.kind() == std::io::ErrorKind::ExecutableFileBusy)
                {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                output = run::capture(&mut command, LIMIT).await;
            }
            let Ok(output) = output else { continue };
            let text = output.text().trim().trim_start_matches("tmux ").to_owned();
            if let Some(version) = parse_version(&text).filter(|version| *version >= MINIMUM) {
                return Some(Self {
                    bundled,
                    version,
                    version_text: text,
                    ..Self::at(binary, paths)
                });
            }
        }
        None
    }

    fn at(binary: PathBuf, paths: &Paths) -> Self {
        Self {
            binary,
            bundled: false,
            version: (0, 0),
            version_text: String::new(),
            socket: paths.tmux_socket(),
            config: paths.config().join("tmux.conf"),
        }
    }

    /// Dépose le tmux embarqué. Deux versions de tmux ne se comprennent pas toujours : celle dont des
    /// sessions dépendent reste en place, et sera remplacée à un démarrage où il n'y en a plus.
    async fn unpack(paths: &Paths) -> std::io::Result<()> {
        let Some(binary) = BUNDLED else { return Ok(()) };
        let target = paths.bundled_tmux();
        match std::fs::read(&target) {
            Ok(current) if current == binary => return Ok(()),
            Ok(_) if !Self::at(target.clone(), paths).retire().await => {
                tracing::info!("tmux will be updated once every session is closed");
                return Ok(());
            }
            _ => {}
        }
        write_executable(&target, binary)
    }

    /// Arrête le serveur s'il n'a aucune session. Rend `true` s'il n'y a plus de serveur.
    async fn retire(&self) -> bool {
        // Décidé par tmux lui-même : aucune session ne peut s'ouvrir entre la question et l'arrêt.
        let empty = "#{==:#{server_sessions},0}";
        let _ = self.call(&["if-shell", "-F", empty, "kill-server"]).await;
        self.is_gone().await
    }

    pub fn write_config(&self) -> std::io::Result<()> {
        write_atomic(&self.config, CONFIG.as_bytes())
    }

    /// Ligne de commande du serveur au premier plan, pour l'unité systemd.
    #[must_use]
    pub fn foreground_args(&self) -> Vec<String> {
        let path = |path: &PathBuf| path.to_string_lossy().into_owned();
        ["-D".into(), "-S".into(), path(&self.socket), "-f".into(), path(&self.config)].into()
    }

    /// Chemin complet du binaire : systemd ne cherche pas dans le `PATH` de l'utilisateur.
    pub fn program(&self) -> Option<String> {
        if self.binary.is_absolute() {
            return Some(self.binary.to_string_lossy().into_owned());
        }
        let path = std::env::var_os("PATH")?;
        std::env::split_paths(&path)
            .map(|directory| directory.join(&self.binary))
            .find(|candidate| candidate.is_absolute() && candidate.is_file())
            .map(|candidate| candidate.to_string_lossy().into_owned())
    }

    /// Commande adressée au serveur de Relay, jamais à celui de l'utilisateur.
    #[must_use]
    pub fn command(&self) -> Command {
        let mut command = run::command(&self.binary);
        command.arg("-S").arg(&self.socket).arg("-f").arg(&self.config);
        // Lancé depuis un tmux, l'agent ne doit pas être pris pour un client de celui-ci.
        command.env_remove("TMUX").env_remove("TMUX_PANE");
        run::forget_ai_session(&mut command);
        command
    }

    async fn call(&self, args: &[&str]) -> Result<String, RunError> {
        let output = run::capture(self.command().args(args), LIMIT).await?;
        if output.success {
            Ok(output.text())
        } else {
            let source = std::io::Error::other(output.stderr.trim().to_owned());
            Err(RunError::Io { program: "tmux".into(), source })
        }
    }

    /// Démarre le serveur comme processus détaché. Sous systemd, son unité s'en charge.
    pub async fn start_detached(&self) -> Result<(), RunError> {
        self.call(&["start-server"]).await.map(drop)
    }

    /// Identité du serveur en marche. Elle change s'il a été relancé, donc si tout a été perdu.
    pub async fn identity(&self) -> Option<String> {
        let text = self.call(&["display-message", "-p", "#{pid}:#{start_time}"]).await.ok()?;
        let text = text.trim();
        (text.len() > 1).then(|| text.to_owned())
    }

    /// Processus d'un serveur qui n'en finit pas de s'arrêter. Il a déjà fermé ses sessions, mais attend
    /// qu'un lecteur mort lise la suite : il accepte chaque demande puis la coupe, sans fin.
    pub async fn stuck(&self) -> Option<u32> {
        let Err(RunError::Io { source, .. }) = self.call(&["display-message", "-p", ""]).await
        else {
            return None;
        };
        if !source.to_string().contains("server exited unexpectedly") {
            return None;
        }
        let server = tokio::net::UnixStream::connect(&self.socket).await.ok()?.peer_cred().ok()?;
        server.pid().and_then(|pid| u32::try_from(pid).ok())
    }

    /// Vrai seulement si tmux répond qu'il n'y a plus de serveur. Une machine surchargée, où la
    /// commande expire ou ne démarre pas, ne prouve pas que les programmes sont perdus.
    pub async fn is_gone(&self) -> bool {
        match self.call(&["display-message", "-p", "#{pid}"]).await {
            Ok(text) => text.trim().is_empty(),
            Err(RunError::Io { source, .. }) => source.kind() == std::io::ErrorKind::Other,
            Err(_) => false,
        }
    }

    pub async fn sessions(&self) -> Result<Vec<Live>, RunError> {
        let format = "#{session_name} #{window_width} #{window_height}";
        match self.call(&["list-sessions", "-F", format]).await {
            Ok(text) => Ok(text.lines().filter_map(parse_live).collect()),
            // Un serveur sans session répond par une erreur.
            Err(_) if self.identity().await.is_some() => Ok(Vec::new()),
            Err(error) => Err(error),
        }
    }

    /// Processus de départ de chaque session.
    pub async fn processes(&self) -> Vec<(String, u32)> {
        let format = "#{pane_pid} #{session_name}";
        let text = self.call(&["list-panes", "-a", "-F", format]).await.unwrap_or_default();
        let parse = |line: &str| {
            let (pid, name) = line.split_once(' ')?;
            Some((name.to_owned(), pid.parse().ok()?))
        };
        text.lines().filter_map(parse).collect()
    }

    /// Vrai seulement si tmux répond que la session n'existe pas.
    pub async fn lacks(&self, name: &str) -> bool {
        let answer = self.call(&["has-session", "-t", &format!("={name}")]).await;
        matches!(answer, Err(RunError::Io { source, .. }) if source.kind() == std::io::ErrorKind::Other)
    }

    pub async fn create(&self, session: &NewSession<'_>) -> Result<(), RunError> {
        let mut command = self.command();
        // tmux interprète les formats dans `-c` : un dossier nommé `#(commande)` l'exécuterait. Il
        // reprend tel quel, en revanche, le dossier courant de celui qui l'appelle.
        command.current_dir(session.cwd).args(["new-session", "-d", "-s", session.name]);
        command.args(["-x", &session.cols.to_string(), "-y", &session.rows.to_string()]);
        for (name, value) in session.env {
            command.arg("-e").arg(format!("{name}={value}"));
        }
        command.arg("--").args(session.command);
        let output = run::capture(&mut command, LIMIT).await?;
        if output.success {
            return Ok(());
        }
        let source = std::io::Error::other(output.stderr.trim().to_owned());
        Err(RunError::Io { program: "tmux".into(), source })
    }

    pub async fn kill(&self, name: &str) -> Result<(), RunError> {
        self.call(&["kill-session", "-t", &format!("={name}")]).await.map(drop)
    }

    pub async fn stop(&self) -> Result<(), RunError> {
        self.call(&["kill-server"]).await.map(drop)
    }
}

fn parse_live(line: &str) -> Option<Live> {
    let mut fields = line.rsplitn(3, ' ');
    let rows = fields.next()?.parse().ok()?;
    let cols = fields.next()?.parse().ok()?;
    Some(Live { name: fields.next()?.to_owned(), cols, rows })
}

/// `3.5a`, `next-3.6`, `3.2-rc3` : seuls comptent les deux premiers nombres.
fn parse_version(text: &str) -> Option<(u32, u32)> {
    let start = text.find(|character: char| character.is_ascii_digit())?;
    let mut numbers = text[start..].split(|character: char| !character.is_ascii_digit());
    Some((numbers.next()?.parse().ok()?, numbers.next()?.parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert_eq!(parse_version("3.5a"), Some((3, 5)));
        assert_eq!(parse_version("next-3.6"), Some((3, 6)));
        assert_eq!(parse_version("3.2-rc3"), Some((3, 2)));
        assert_eq!(parse_version("master"), None);
        assert!((3, 10) > MINIMUM && (3, 1) < MINIMUM);
    }

    #[test]
    fn live_sessions() {
        let live = Live { name: "r-1".into(), cols: 80, rows: 24 };
        assert_eq!(parse_live("r-1 80 24"), Some(live));
        assert_eq!(parse_live("r-1 80"), None);
    }
}
