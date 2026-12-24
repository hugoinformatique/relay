//! Relevé de l'état du serveur, en une seule commande qui ne modifie rien.

use std::collections::HashMap;
use std::net::IpAddr;
use std::time::Duration;

use serde::Serialize;

use crate::failure::{Failure, Outcome};
use crate::network::is_tailscale;
use crate::ssh::Ssh;

const SCRIPT: &str = r#"
v() { printf 'relay:%s=%s\n' "$1" "$2"; }
v os "$(uname -s)"; v arch "$(uname -m)"; v host "$(uname -n)"
v user "$(id -un)"; v uid "$(id -u)"; v home "$HOME"
v distro "$(. /etc/os-release 2>/dev/null; printf %s "$PRETTY_NAME")"
v memory_kb "$(awk '/^MemTotal/{print $2}' /proc/meminfo 2>/dev/null)"
v disk_kb "$(df -Pk "$HOME" 2>/dev/null | awk 'NR==2{print $4}')"
: "${XDG_RUNTIME_DIR:=/run/user/$(id -u)}"; export XDG_RUNTIME_DIR
systemctl --user show-environment >/dev/null 2>&1 && v systemd yes
v linger "$(loginctl show-user "$(id -u)" --property=Linger --value 2>/dev/null)"
v tmux "$(tmux -V 2>/dev/null)"; v git "$(git --version 2>/dev/null)"
id -nG 2>/dev/null | tr ' ' '\n' | grep -qxE 'sudo|wheel|admin' && v sudo yes
if command -v tailscale >/dev/null 2>&1; then
  v tailscale yes; v tailscale_ips "$(tailscale ip 2>/dev/null | tr '\n' ' ')"
fi
[ -x "$HOME/.local/bin/relay-agent" ] && v agent yes
v end yes
"#;

#[derive(Debug, Clone, Default, Serialize)]
pub struct Facts {
    pub arch: String,
    pub host: String,
    pub user: String,
    pub root: bool,
    pub home: String,
    pub distro: Option<String>,
    pub memory_mb: Option<u64>,
    pub disk_free_mb: Option<u64>,
    pub systemd: bool,
    pub linger: Option<bool>,
    pub tmux: Option<String>,
    pub git: Option<String>,
    /// Membre d'un groupe d'administration. Sert seulement à adapter les explications.
    pub sudo: bool,
    pub tailscale: bool,
    pub tailscale_ips: Vec<IpAddr>,
    /// Un agent Relay est déjà installé.
    pub agent: bool,
}

pub async fn read(ssh: &Ssh) -> Outcome<Facts> {
    let output = ssh.run(SCRIPT, &[], Duration::from_secs(20)).await?;
    let facts = parse(&String::from_utf8_lossy(&output.stdout))
        .ok_or_else(|| Failure::with("no_shell", output.stderr.trim()))?;
    Ok(facts)
}

/// `None` si le script n'est pas allé au bout : compte sans shell, par exemple.
fn parse(text: &str) -> Option<Facts> {
    // Le préfixe écarte ce que le profil de l'utilisateur affiche parfois à la connexion.
    let values: HashMap<&str, &str> = text
        .lines()
        .filter_map(|line| line.strip_prefix("relay:")?.split_once('='))
        .map(|(name, value)| (name, value.trim()))
        .filter(|(_, value)| !value.is_empty())
        .collect();
    values.get("end")?;
    let text = |name: &str| values.get(name).map(|value| (*value).to_owned());
    let yes = |name: &str| values.contains_key(name);
    let megabytes = |name: &str| values.get(name)?.parse::<u64>().ok().map(|size| size / 1024);
    Some(Facts {
        arch: if values.get("os") == Some(&"Linux") { text("arch")? } else { String::new() },
        host: text("host").unwrap_or_default(),
        user: text("user").unwrap_or_default(),
        root: values.get("uid") == Some(&"0"),
        home: text("home")?,
        distro: text("distro"),
        memory_mb: megabytes("memory_kb"),
        disk_free_mb: megabytes("disk_kb"),
        systemd: yes("systemd"),
        linger: values.get("linger").map(|value| *value == "yes"),
        tmux: text("tmux"),
        git: text("git"),
        sudo: yes("sudo"),
        tailscale: yes("tailscale"),
        tailscale_ips: values
            .get("tailscale_ips")
            .into_iter()
            .flat_map(|list| list.split_whitespace())
            .filter_map(|ip| ip.parse().ok())
            .filter(|ip| is_tailscale(*ip))
            .collect(),
        agent: yes("agent"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_and_missing_tools_are_tolerated() {
        let text = "Bienvenue !\nrelay:os=Linux\nrelay:arch=aarch64\nrelay:home=/home/a b\nrelay:uid=1000\n\
            relay:tmux=\nrelay:memory_kb=2048000\nrelay:tailscale=yes\nrelay:tailscale_ips=100.65.2.3 192.168.1.1 fd7a:115c:a1e0::1 \n\
            relay:linger=no\nrelay:end=yes\n";
        let facts = parse(text).unwrap();
        assert_eq!((facts.arch.as_str(), facts.home.as_str()), ("aarch64", "/home/a b"));
        assert_eq!((facts.tmux, facts.memory_mb, facts.disk_free_mb), (None, Some(2000), None));
        assert_eq!((facts.tailscale_ips.len(), facts.linger, facts.root), (2, Some(false), false));
        assert!(parse("This account is currently not available.").is_none());
    }

    #[test]
    fn the_script_runs_here() {
        let output = std::process::Command::new("sh").args(["-c", SCRIPT]).output().unwrap();
        let facts = parse(&String::from_utf8_lossy(&output.stdout)).unwrap();
        assert!(
            !facts.arch.is_empty() && facts.memory_mb.is_some() && facts.disk_free_mb.is_some()
        );
    }
}
