//! Installation et désinstallation, sans root et sans rien écrire hors du home.

use std::path::{Path, PathBuf};
use std::time::Duration;

use relay_protocol::system::{ServiceInfo, ServiceMode, TmuxInfo};
use serde::Serialize;

use crate::app::VERSION;
use crate::auth::Devices;
use crate::config::Config;
use crate::paths::Paths;
use crate::run;
use crate::service::{self, AGENT_UNIT, Service, TMUX_UNIT};
use crate::tls;
use crate::tmux::server::Tmux;
use crate::update::{activate, admin_state, store};
use crate::util::{create_private_dir, sha256_hex, write_atomic};

/// Commentaire des clés SSH déposées par l'app. La désinstallation les retire grâce à lui.
pub const KEY_COMMENT: &str = "relay-app:";
const CRON_MARK: &str = "# relay-agent";
const LIMIT: Duration = Duration::from_secs(10);
const START_LIMIT: Duration = Duration::from_secs(20);

/// Compte rendu lu par l'app. Le jeton n'apparaît qu'ici, sur la connexion SSH.
#[derive(Debug, Serialize)]
pub struct Installed {
    pub version: String,
    pub build_id: String,
    pub device_id: String,
    pub token: String,
    /// SHA-256 du certificat TLS, à exiger à chaque connexion.
    pub fingerprint: String,
    pub port: u16,
    pub listening: Vec<String>,
    pub service: ServiceInfo,
    pub tmux: TmuxInfo,
    /// Codes des limites rencontrées, expliquées par l'app et dans ROOT-LIMITS.md.
    pub warnings: Vec<&'static str>,
}

/// Étape d'installation, montrée à l'utilisateur avant toute exécution.
#[derive(Debug, Serialize)]
pub struct Step {
    pub id: &'static str,
    /// Ce qui sera exécuté ou écrit.
    pub action: String,
}

async fn mode(systemd: bool) -> ServiceMode {
    if systemd && service::systemd_available().await {
        ServiceMode::Systemd
    } else {
        ServiceMode::Detached
    }
}

/// Liste exacte de ce que fera `install` sur cette machine.
pub async fn plan(paths: &Paths, systemd: bool) -> Vec<Step> {
    let show = |path: PathBuf| path.to_string_lossy().into_owned();
    let mut steps = vec![
        Step { id: "binary", action: format!("cp relay-agent {}/", show(paths.versions())) },
        Step { id: "link", action: format!("ln -s … {}", show(paths.binary())) },
        Step { id: "identity", action: format!("write {}/{{cert,key}}.pem", show(paths.config())) },
    ];
    match mode(systemd).await {
        ServiceMode::Systemd => {
            let units = show(paths.units());
            steps.extend([
                Step { id: "units", action: format!("write {units}/{AGENT_UNIT}") },
                Step { id: "units", action: format!("write {units}/{TMUX_UNIT}") },
                Step { id: "reload", action: "systemctl --user daemon-reload".into() },
                Step {
                    id: "enable",
                    action: format!("systemctl --user enable {AGENT_UNIT} {TMUX_UNIT}"),
                },
                Step { id: "linger", action: "loginctl enable-linger".into() },
                Step { id: "start", action: format!("systemctl --user restart {AGENT_UNIT}") },
            ]);
        }
        ServiceMode::Detached => steps.extend([
            Step { id: "start", action: "setsid --fork relay-agent run --detached".into() },
            Step { id: "cron", action: "crontab: @reboot relay-agent run --detached".into() },
        ]),
    }
    let devices = show(paths.config().join("devices.json"));
    steps.push(Step { id: "device", action: format!("write {devices}") });
    steps
}

pub async fn install(paths: &Paths, device: &str, systemd: bool) -> Result<Installed, String> {
    let text = |error: std::io::Error| error.to_string();
    let mut warnings = Vec::new();
    for directory in [paths.config(), paths.state(), paths.versions()] {
        create_private_dir(&directory).map_err(text)?;
    }
    let binary = std::fs::read("/proc/self/exe").map_err(text)?;
    let digest = sha256_hex(&binary);
    let build_id = digest[..12].to_owned();
    let folder = store(paths, &binary, &digest).map_err(text)?;
    let running = admin_state(paths).await;
    let port = choose_port(paths, running.is_some()).map_err(text)?;
    activate(paths, &folder).map_err(text)?;
    let fingerprint = tls::identity(paths).map_err(text)?.fingerprint;

    let tmux = Tmux::locate(paths).await;
    if tmux.is_none() {
        warnings.push("tmux_missing");
    }
    let mode = mode(systemd).await;
    let service = Service::new(mode, paths.clone());
    let mut linger = None;
    match mode {
        ServiceMode::Systemd => {
            service.write_units(tmux.as_ref()).await?;
            service.enable(tmux.is_some()).await?;
            linger = service::enable_linger().await;
            if linger != Some(true) {
                warnings.push("linger_refused");
            }
        }
        ServiceMode::Detached => {
            warnings.push("no_systemd");
            if !edit_crontab(Some(&paths.binary())).await {
                warnings.push("no_restart_after_reboot");
            }
        }
    }
    service.restart_agent(running.map(|state| state.pid)).await?;
    let state = wait_for(paths, &build_id).await.ok_or("the agent did not start")?;
    let devices = Devices::load(paths).map_err(text)?;
    let credentials = devices.add(device).map_err(text)?;
    Ok(Installed {
        version: VERSION.to_owned(),
        build_id,
        device_id: credentials.device_id,
        token: credentials.token,
        fingerprint,
        port,
        listening: state.listening,
        service: ServiceInfo { mode, linger },
        tmux: TmuxInfo {
            version: tmux.as_ref().map(|tmux| tmux.version_text.clone()),
            bundled: tmux.as_ref().is_some_and(|tmux| tmux.bundled),
            running: state.tmux,
        },
        warnings,
    })
}

/// Port réglé, ou le premier libre à partir du port habituel lors d'une première installation.
fn choose_port(paths: &Paths, running: bool) -> std::io::Result<u16> {
    let config = Config::load(paths)?;
    let wanted = config.get().port;
    let free = |port: u16| std::net::TcpListener::bind(("127.0.0.1", port)).is_ok();
    if running || paths.config().join("config.json").exists() || free(wanted) {
        return Ok(wanted);
    }
    let port = (wanted + 1..wanted + 50)
        .find(|port| free(*port))
        .ok_or_else(|| std::io::Error::other("no free port"))?;
    config.update(|settings| settings.port = port)?;
    Ok(port)
}

async fn wait_for(paths: &Paths, build_id: &str) -> Option<crate::update::AdminState> {
    let deadline = tokio::time::Instant::now() + START_LIMIT;
    while tokio::time::Instant::now() < deadline {
        let state = admin_state(paths).await;
        let ready = state.filter(|state| state.build_id == build_id && !state.listening.is_empty());
        if ready.is_some() {
            return ready;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    None
}

/// Ajoute la ligne de Relay à la crontab de l'utilisateur, ou la retire. Le reste est conservé.
async fn edit_crontab(binary: Option<&Path>) -> bool {
    let listed = run::capture(run::command("crontab").arg("-l"), LIMIT).await;
    let Ok(listed) = listed else { return false };
    let current = listed.text();
    let next = crontab(&current, binary);
    if next == current {
        return true;
    }
    let mut child =
        match run::command("crontab").arg("-").stdin(std::process::Stdio::piped()).spawn() {
            Ok(child) => child,
            Err(_) => return false,
        };
    if let Some(mut stdin) = child.stdin.take() {
        use tokio::io::AsyncWriteExt;
        if stdin.write_all(next.as_bytes()).await.is_err() {
            return false;
        }
    }
    child.wait().await.is_ok_and(|status| status.success())
}

fn crontab(current: &str, binary: Option<&Path>) -> String {
    let kept = current.lines().filter(|line| !line.ends_with(CRON_MARK));
    let mut lines: Vec<String> = kept.map(str::to_owned).collect();
    if let Some(binary) = binary {
        // `%` a un sens particulier dans une crontab, et l'apostrophe dans le shell.
        let path = binary.to_string_lossy().replace('\'', r"'\''").replace('%', r"\%");
        lines.push(format!("@reboot '{path}' run --detached >/dev/null 2>&1 {CRON_MARK}"));
    }
    if lines.is_empty() { String::new() } else { lines.join("\n") + "\n" }
}

/// Retire Relay. Les projets, les CLI et leurs réglages ne sont pas touchés.
pub async fn uninstall(paths: &Paths, force: bool, keep_keys: bool) -> Result<Vec<String>, String> {
    let state = admin_state(paths).await;
    let open = state.as_ref().map_or(0, |state| state.sessions.len());
    if open > 0 && !force {
        return Err(format!("{open} terminal(s) still running; use --force to close them"));
    }
    let mut removed = Vec::new();
    let tmux = Tmux::locate(paths).await;
    if service::systemd_available().await && paths.units().join(AGENT_UNIT).exists() {
        let service = Service::new(ServiceMode::Systemd, paths.clone());
        removed.extend(service.remove_units().await);
    }
    if let Some(state) = admin_state(paths).await {
        service::stop_process(state.pid).await;
    }
    if let Some(tmux) = tmux {
        let _ = tmux.stop().await;
    }
    edit_crontab(None).await;
    for path in [paths.config(), paths.state(), paths.data()] {
        if path.exists() {
            std::fs::remove_dir_all(&path).map_err(|error| error.to_string())?;
            removed.push(path);
        }
    }
    if std::fs::remove_file(paths.binary()).is_ok() {
        removed.push(paths.binary());
    }
    // En dernier : un fichier de clés illisible n'empêche pas d'effacer le reste.
    let keys = paths.home.join(".ssh/authorized_keys");
    if !keep_keys && remove_keys(&keys).map_err(|error| error.to_string())? {
        removed.push(keys);
    }
    Ok(removed.iter().map(|path| path.to_string_lossy().into_owned()).collect())
}

/// Retire les seules clés déposées par Relay. Rend `true` si le fichier a changé.
fn remove_keys(path: &Path) -> std::io::Result<bool> {
    // Un lien symbolique est suivi : le remplacer casserait l'organisation de l'utilisateur.
    let Ok(path) = path.canonicalize() else { return Ok(false) };
    // En octets : un commentaire peut être écrit dans un ancien encodage.
    let current = std::fs::read(&path)?;
    let ours = |line: &&[u8]| {
        let line = String::from_utf8_lossy(line);
        let comment = line.split_whitespace().next_back().unwrap_or_default();
        !line.trim_start().starts_with('#') && comment.starts_with(KEY_COMMENT)
    };
    let lines = || current.split_inclusive(|byte| *byte == b'\n');
    if !lines().any(|line| ours(&line)) {
        return Ok(false);
    }
    write_atomic(&path, &lines().filter(|line| !ours(line)).collect::<Vec<_>>().concat())?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crontab_lines_are_added_once_and_removed_alone() {
        let mine = "0 3 * * * sauvegarde\n# note\n";
        let binary = Path::new("/home/jean d'arc/100%/relay-agent");
        let once = crontab(mine, Some(binary));
        assert!(once.starts_with(mine));
        assert!(once.contains(r"@reboot '/home/jean d'\''arc/100\%/relay-agent' run"));
        assert_eq!(crontab(&once, Some(binary)), once);
        assert_eq!(crontab(&once, None), mine);
        assert_eq!(crontab("", None), "");
    }

    #[test]
    fn only_relay_keys_are_removed() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("authorized_keys");
        assert!(!remove_keys(&path).unwrap());
        let others =
            "ssh-ed25519 AAAA moi@mac\n# relay-app:commentaire\ncommand=\"x\" ssh-rsa BBBB";
        std::fs::write(&path, format!("ssh-ed25519 CCCC relay-app:abc\n{others}")).unwrap();
        assert!(remove_keys(&path).unwrap());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), others);
        assert!(!remove_keys(&path).unwrap());
    }
}
