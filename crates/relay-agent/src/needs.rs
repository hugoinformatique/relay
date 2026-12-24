//! Ce qui manque au serveur et demande un administrateur. Relay montre une seule commande et ne la lance
//! jamais d'office : elle s'exécute dans un terminal, où l'utilisateur tape lui-même son mot de passe.

use std::path::PathBuf;
use std::time::Duration;

use relay_protocol::system::{Need, Needs, ServiceMode};
use rustix::fs::{Access, access};

use crate::run;

const LIMIT: Duration = Duration::from_secs(5);
/// Affiche la commande puis l'exécute telle quelle : ce qui est montré est ce qui est lancé.
/// `sudo -k` oublie ensuite le mot de passe : le shell qui reste ouvert ne doit pas en profiter.
const SHOW_AND_RUN: &str = r#"printf '\033[1m%s\033[0m\n\n' "$0"; /bin/sh -c "$0"; status=$?
sudo -k 2>/dev/null; exit "$status""#;

/// Programme trouvé dans `PATH`.
#[must_use]
pub fn installed(program: &str) -> bool {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut candidates = std::env::split_paths(&path).map(|folder| folder.join(program));
    candidates.any(|file: PathBuf| file.is_file() && access(&file, Access::EXEC_OK).is_ok())
}

pub async fn read(mode: ServiceMode, linger: Option<bool>) -> Needs {
    let mut missing = Vec::new();
    // Sans systemd, rien n'arrête l'agent à la déconnexion.
    if mode == ServiceMode::Systemd && linger != Some(true) {
        missing.push(Need::Linger);
    }
    if !installed("git") {
        missing.push(Need::Git);
    }
    if !installed("curl") {
        missing.push(Need::Curl);
    }
    if missing.is_empty() {
        return Needs { missing, command: None, can_run: false };
    }
    let root = rustix::process::getuid().is_root();
    let managers = ["apt-get", "dnf", "yum", "zypper", "pacman", "apk"];
    let manager = managers.into_iter().find(|name| installed(name));
    let command = command(&missing, manager, &user_name().await, root);
    Needs { can_run: command.is_some() && is_admin().await, missing, command }
}

/// L'utilisateur semble pouvoir obtenir les droits d'administrateur.
pub async fn is_admin() -> bool {
    if rustix::process::getuid().is_root() {
        return true;
    }
    let groups = identity("-nG").await;
    let admin = groups.split_whitespace().any(|name| matches!(name, "sudo" | "wheel" | "admin"));
    admin && installed("sudo")
}

/// Nom sans danger dans un shell.
pub async fn user_name() -> String {
    user(&identity("-un").await)
}

async fn identity(argument: &str) -> String {
    let mut command = run::command("id");
    let output = run::capture(command.arg(argument), LIMIT).await;
    output.map(|output| output.text().trim().to_owned()).unwrap_or_default()
}

/// Nom d'utilisateur, ou son numéro si le nom demanderait une protection dans un shell.
fn user(name: &str) -> String {
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'-');
    if !name.is_empty() && !name.starts_with('-') && name.bytes().all(plain) {
        name.to_owned()
    } else {
        rustix::process::getuid().as_raw().to_string()
    }
}

/// `None` si Relay ne connaît pas l'installateur de ce système et que rien d'autre n'est à régler.
fn command(missing: &[Need], manager: Option<&str>, user: &str, root: bool) -> Option<String> {
    let mut parts = Vec::new();
    // En premier : un dépôt de paquets en panne ne doit pas empêcher les sessions de survivre.
    if missing.contains(&Need::Linger) {
        parts.push(format!("loginctl enable-linger {user}"));
    }
    let packages: Vec<&str> = missing
        .iter()
        .filter_map(|need| match need {
            Need::Linger => None,
            Need::Git => Some("git"),
            Need::Curl => Some("curl"),
        })
        .collect();
    if let Some(manager) = manager.filter(|_| !packages.is_empty()) {
        let packages = packages.join(" ");
        match manager {
            "apt-get" => {
                parts.push("apt-get update".to_owned());
                // Une image minimale n'a pas toujours les certificats dont curl et Git ont besoin.
                parts.push(format!("apt-get install -y ca-certificates {packages}"));
            }
            "zypper" => parts.push(format!("zypper --non-interactive install {packages}")),
            "pacman" => parts.push(format!("pacman -S --needed --noconfirm {packages}")),
            "apk" => parts.push(format!("apk add {packages}")),
            other => parts.push(format!("{other} install -y {packages}")),
        }
    }
    let prefix = if root { "" } else { "sudo " };
    let parts: Vec<String> = parts.iter().map(|part| format!("{prefix}{part}")).collect();
    (!parts.is_empty()).then(|| parts.join(" && "))
}

/// Arguments de `/bin/sh` pour montrer puis lancer la commande.
#[must_use]
pub fn arguments(command: &str) -> Vec<String> {
    vec!["-c".to_owned(), SHOW_AND_RUN.to_owned(), command.to_owned()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_command_covers_everything_that_is_missing() {
        let all = [Need::Linger, Need::Git, Need::Curl];
        assert_eq!(
            command(&all, Some("apt-get"), "camille", false).as_deref(),
            Some(
                "sudo loginctl enable-linger camille && sudo apt-get update && \
                 sudo apt-get install -y ca-certificates git curl"
            )
        );
        assert_eq!(
            command(&[Need::Linger], Some("apt-get"), "camille", false).as_deref(),
            Some("sudo loginctl enable-linger camille")
        );
        assert_eq!(
            command(&[Need::Curl], Some("dnf"), "root", true).as_deref(),
            Some("dnf install -y curl")
        );
        // Installateur inconnu : la partie connue reste proposée, sinon rien.
        assert_eq!(
            command(&all, None, "camille", false).as_deref(),
            Some("sudo loginctl enable-linger camille")
        );
        assert_eq!(command(&[Need::Git], None, "camille", false), None);
    }

    #[test]
    fn an_unusual_name_is_never_written_in_the_command() {
        assert_eq!(user("jean.dupont"), "jean.dupont");
        let number = rustix::process::getuid().as_raw().to_string();
        for name in ["", "-all", "a b", "x;reboot", "$(reboot)"] {
            assert_eq!(user(name), number, "{name}");
        }
    }

    #[test]
    fn the_shown_command_is_the_one_that_runs() {
        let output = std::process::Command::new("/bin/sh")
            .args(arguments("printf '%s' \"a  b\" && echo fin"))
            .output()
            .unwrap();
        let shown = String::from_utf8_lossy(&output.stdout).into_owned();
        assert!(shown.contains("printf '%s' \"a  b\" && echo fin"), "{shown:?}");
        assert!(shown.ends_with("a  bfin\n"), "{shown:?}");
    }
}
