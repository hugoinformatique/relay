//! Protection du serveur : ce qui s'en voit sans administrateur, et le script qui applique les réglages
//! choisis. Relay ne le lance jamais d'office : il s'exécute dans un terminal, où l'utilisateur tape
//! lui-même son mot de passe.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::Read;
use std::net::IpAddr;
use std::path::PathBuf;
use std::time::Duration;

use relay_protocol::security::{
    Guard, KeepPort, Measure, Obstacle, PublicPort, Secure, Security, SecurityPhase, SecurityRun,
    Transport,
};
use rustix::fs::OFlags;

use crate::needs::{self, installed};
use crate::net::is_tailscale;
use crate::paths::Paths;
use crate::util::{open_regular, random_hex, sha256_hex, write_atomic};
use crate::{run, sockets};

/// Montré dans l'app, puis exécuté tel quel.
const SCRIPT: &str = include_str!("security/apply.sh");
const LIMIT: Duration = Duration::from_secs(5);
pub const MAX_PORTS: usize = 64;
/// Premiers arguments : le script et son empreinte. Il est lu une seule fois, puis comparé à ce que l'app
/// a montré : le changer sur le disque est sans effet. `sudo -k` ne garde pas le mot de passe en mémoire
/// pour le shell qui reste ouvert ensuite, où un autre programme pourrait s'en servir.
const LAUNCH: &str = r#"script=$(cat "$0")
if [ "$(printf %s "$script" | sha256sum | cut -c1-64)" != "$1" ]; then
  echo "Le script n'est plus celui que Relay a montré : rien n'a été lancé."
  exit 1
fi
shift
[ "$(id -u)" = 0 ] || exec sudo -k /bin/sh -c "$script" relay-secure "$@"
exec /bin/sh -c "$script" relay-secure "$@""#;
/// Au-delà, le noyau y place les prises des clients.
const EPHEMERAL: u16 = 32768;
/// DHCP, heure, découverte du réseau local, Tailscale : rien à laisser ouvert pour l'utilisateur.
const QUIET_UDP: [u16; 6] = [68, 123, 546, 631, 5353, 41641];

/// Fichier du système. Dans un autre dossier pour les essais seulement.
fn system(path: &str) -> PathBuf {
    let mut place = std::env::var_os("RELAY_SYSTEM").unwrap_or_default();
    place.push(path);
    PathBuf::from(place)
}

fn text(path: &str) -> Option<String> {
    let file = open_regular(&system(path), OFlags::empty()).ok()??;
    let mut text = String::new();
    file.take(256 * 1024).read_to_string(&mut text).ok()?;
    Some(text)
}

pub async fn read() -> Security {
    let (units, updates, admin) = tokio::join!(services(), updates(), needs::is_admin());
    let supported = installed("apt-get") && system("/run/systemd/system").is_dir();
    let keys_only = system("/etc/ssh/sshd_config.d/00-relay.conf").exists();
    Security {
        ssh: if keys_only { on("Relay") } else { Guard::default() },
        firewall: firewall(&Ufw::read(), &units),
        bans: bans(&units, &jails()),
        updates: if updates && units.contains(DAILY) {
            on("unattended-upgrades")
        } else {
            automatic(&units)
        },
        ports: tokio::task::spawn_blocking(ports).await.unwrap_or_default(),
        docker: system("/run/docker.sock").exists(),
        reboot_required: system("/run/reboot-required").exists(),
        obstacle: match (supported, admin) {
            (false, _) => Some(Obstacle::System),
            (true, false) => Some(Obstacle::Admin),
            (true, true) => None,
        },
        script: SCRIPT.to_owned(),
        run: last_run(),
    }
}

/// Arguments de `/bin/sh` pour appliquer ces réglages dans un terminal.
pub async fn arguments(paths: &Paths, request: &Secure) -> std::io::Result<Vec<String>> {
    let folder = paths.state();
    for old in std::fs::read_dir(&folder)?.flatten() {
        if old.file_name().to_string_lossy().starts_with("secure-") {
            let _ = std::fs::remove_file(old.path());
        }
    }
    let script = folder.join("secure.sh");
    write_atomic(&script, SCRIPT.as_bytes())?;
    let token = random_hex(16)?;
    let confirmation = folder.join(format!("secure-{token}"));
    let list = |items: Vec<String>| items.join(",");
    Ok(vec![
        "-c".to_owned(),
        LAUNCH.to_owned(),
        script.to_string_lossy().into_owned(),
        // `$(…)` retire les fins de ligne.
        sha256_hex(SCRIPT.trim_end_matches('\n').as_bytes()),
        needs::user_name().await,
        token,
        confirmation.to_string_lossy().into_owned(),
        list(request.measures.iter().map(|measure| word(*measure).to_owned()).collect()),
        list(request.keep.iter().map(rule).collect()),
    ])
}

fn word(measure: Measure) -> &'static str {
    match measure {
        Measure::Ssh => "ssh",
        Measure::Firewall => "firewall",
        Measure::Bans => "bans",
        Measure::Updates => "updates",
    }
}

fn rule(KeepPort { port, transport }: &KeepPort) -> String {
    format!("{port}/{}", if *transport == Transport::Tcp { "tcp" } else { "udp" })
}

// --- État

fn on(by: &str) -> Guard {
    Guard { active: Some(true), by: Some(by.to_owned()) }
}

const OFF: Guard = Guard { active: Some(false), by: None };

/// Déclenche les mises à jour de Debian et d'Ubuntu.
const DAILY: &str = "apt-daily-upgrade.timer";

const UNITS: [&str; 10] = [
    DAILY,
    "firewalld.service",
    "nftables.service",
    "netfilter-persistent.service",
    "fail2ban.service",
    "crowdsec.service",
    "sshguard.service",
    "dnf-automatic.timer",
    "dnf-automatic-install.timer",
    "dnf5-automatic.timer",
];

/// Services en marche, parmi ceux qui protègent un serveur.
async fn services() -> BTreeSet<&'static str> {
    let mut command = run::command("systemctl");
    let output = run::capture(command.arg("is-active").args(UNITS), LIMIT).await;
    let states = output.map(|output| output.text()).unwrap_or_default();
    // Une ligne par unité, dans l'ordre demandé.
    let active = UNITS.into_iter().zip(states.lines()).filter(|(_, state)| *state == "active");
    active.map(|(unit, _)| unit).collect()
}

#[derive(Default)]
struct Ufw {
    enabled: bool,
    /// Il refuse ce qui n'est pas permis, en IPv4 comme en IPv6.
    closed: bool,
}

impl Ufw {
    fn read() -> Self {
        let read = |path| text(path).unwrap_or_default();
        // Une adresse IPv6 joignable de partout. Sur la quatrième colonne, la portée.
        let ipv6 = read("/proc/net/if_inet6");
        let ipv6 = ipv6.lines().any(|line| line.split_whitespace().nth(3) == Some("00"));
        Self::parse(&read("/etc/ufw/ufw.conf"), &read("/etc/default/ufw"), ipv6)
    }

    fn parse(state: &str, defaults: &str, ipv6: bool) -> Self {
        let value = |text: &str, name: &str| {
            let line = text
                .lines()
                .rev()
                .find_map(|line| line.trim().strip_prefix(name)?.strip_prefix('='));
            line.map(|value| value.trim_matches(['"', ' ']).to_lowercase())
        };
        let policy = value(defaults, "DEFAULT_INPUT_POLICY");
        Self {
            enabled: value(state, "ENABLED").as_deref() == Some("yes"),
            closed: matches!(policy.as_deref(), Some("drop" | "reject"))
                && (!ipv6 || value(defaults, "IPV6").as_deref() == Some("yes")),
        }
    }
}

fn unread(by: &str) -> Guard {
    Guard { active: None, by: Some(by.to_owned()) }
}

fn firewall(ufw: &Ufw, units: &BTreeSet<&str>) -> Guard {
    if ufw.enabled {
        return if ufw.closed { on("ufw") } else { unread("ufw") };
    }
    if units.contains("firewalld.service") {
        return on("firewalld");
    }
    // Ces services chargent des règles que seul un administrateur peut lire.
    let others = [("nftables.service", "nftables"), ("netfilter-persistent.service", "iptables")];
    let other = others.into_iter().find(|(unit, _)| units.contains(unit));
    other.map_or(OFF, |(_, name)| unread(name))
}

/// Réglages de fail2ban, dans l'ordre où il les lit.
fn jails() -> Vec<String> {
    let folder = system("/etc/fail2ban/jail.d");
    let names = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let mut names: Vec<String> =
        names.filter_map(|file| file.file_name().into_string().ok()).collect();
    names.sort();
    let of = |end: &str| {
        let names = names.iter().filter(|name| name.ends_with(end));
        names.map(|name| format!("/etc/fail2ban/jail.d/{name}")).collect::<Vec<_>>()
    };
    let main = |name: &str| vec![format!("/etc/fail2ban/{name}")];
    let files = [main("jail.conf"), of(".conf"), main("jail.local"), of(".local")].concat();
    files.iter().filter_map(|file| text(file)).collect()
}

/// La surveillance de SSH est-elle demandée ? Installé seul, fail2ban ne surveille rien sur certains systèmes.
fn watches_ssh(files: &[String]) -> bool {
    let (mut general, mut ssh) = (false, None);
    for file in files {
        let mut section = "";
        for line in file.lines().map(str::trim) {
            if line.starts_with('[') {
                section = line;
            } else if let Some((name, value)) = line.split_once('=')
                && name.trim() == "enabled"
            {
                let value = value.trim() == "true";
                match section {
                    "[DEFAULT]" => general = value,
                    "[sshd]" => ssh = Some(value),
                    _ => {}
                }
            }
        }
    }
    ssh.unwrap_or(general)
}

fn bans(units: &BTreeSet<&str>, jails: &[String]) -> Guard {
    if units.contains("fail2ban.service") {
        return if watches_ssh(jails) { on("fail2ban") } else { unread("fail2ban") };
    }
    let others = ["crowdsec", "sshguard"];
    let other = others.into_iter().find(|name| units.contains(&*format!("{name}.service")));
    other.map_or(OFF, on)
}

async fn updates() -> bool {
    if !installed("unattended-upgrade") {
        return false;
    }
    let mut command = run::command("apt-config");
    let output = run::capture(command.args(["dump", "APT::Periodic::Unattended-Upgrade"]), LIMIT);
    output.await.is_ok_and(|output| {
        let text = output.text();
        text.split('"').nth(1).is_some_and(|days| !matches!(days, "0" | ""))
    })
}

fn automatic(units: &BTreeSet<&str>) -> Guard {
    let found = units.iter().any(|unit| unit.starts_with("dnf"));
    if found { on("dnf-automatic") } else { OFF }
}

fn last_run() -> Option<SecurityRun> {
    let run = text("/run/relay-secure/state")?;
    let notes = text("/run/relay-secure/notes").unwrap_or_default();
    parse_run(&run, &notes)
}

fn parse_run(state: &str, notes: &str) -> Option<SecurityRun> {
    let values: HashMap<&str, &str> =
        state.lines().filter_map(|line| line.split_once('=')).collect();
    let phase = match *values.get("state")? {
        "applying" => SecurityPhase::Applying,
        "confirm" => SecurityPhase::Confirm,
        "done" => SecurityPhase::Done,
        "undone" => SecurityPhase::Undone,
        "cancelled" => SecurityPhase::Cancelled,
        _ => SecurityPhase::Failed,
    };
    Some(SecurityRun {
        token: (*values.get("token")?).to_owned(),
        phase,
        notes: notes.lines().map(ToOwned::to_owned).collect(),
    })
}

// --- Ports

fn ports() -> Vec<PublicPort> {
    let ssh = ssh_ports();
    let mut found: BTreeMap<(u16, Transport), Option<String>> = BTreeMap::new();
    for transport in [Transport::Tcp, Transport::Udp] {
        let mut listeners = sockets::listening(transport, system);
        listeners.retain(|listener| is_public(listener.ip) && is_service(listener.port, transport));
        found.extend(listeners.iter().map(|listener| ((listener.port, transport), None)));
        for (process, held) in sockets::holders(&listeners) {
            let program = sockets::program(&process);
            found.extend(held.iter().map(|held| ((held.port, transport), program.clone())));
        }
    }
    let port = |((port, transport), program)| PublicPort {
        port,
        transport,
        service: service(port, transport).map(ToOwned::to_owned),
        program,
        ssh: transport == Transport::Tcp && ssh.contains(&port),
    };
    found.into_iter().map(port).collect()
}

fn is_public(ip: IpAddr) -> bool {
    !ip.is_loopback() && !is_tailscale(ip)
}

fn is_service(port: u16, transport: Transport) -> bool {
    // Au-delà d'EPHEMERAL, une prise UDP est le plus souvent une question posée ailleurs.
    transport == Transport::Tcp
        || service(port, transport).is_some()
        || port < EPHEMERAL && !QUIET_UDP.contains(&port)
}

/// Ports de SSH, d'après la partie lisible de sa configuration.
fn ssh_ports() -> BTreeSet<u16> {
    let mut files = vec!["/etc/ssh/sshd_config".to_owned()];
    let folder =
        std::fs::read_dir(system("/etc/ssh/sshd_config.d")).into_iter().flatten().flatten();
    files.extend(
        folder.filter_map(|file| {
            Some(format!("/etc/ssh/sshd_config.d/{}", file.file_name().to_str()?))
        }),
    );
    let text: Vec<String> = files.iter().filter_map(|file| text(file)).collect();
    let ports: BTreeSet<u16> = text.iter().flat_map(|text| configured_ports(text)).collect();
    if ports.is_empty() { BTreeSet::from([22]) } else { ports }
}

fn configured_ports(text: &str) -> Vec<u16> {
    let port = |line: &str| {
        let mut words = line.split_whitespace();
        words.next().filter(|word| word.eq_ignore_ascii_case("port"))?;
        words.next()?.parse().ok()
    };
    text.lines().filter_map(port).collect()
}

fn service(port: u16, transport: Transport) -> Option<&'static str> {
    Some(match (port, transport) {
        (22, Transport::Tcp) => "SSH",
        (25 | 465 | 587, Transport::Tcp) => "SMTP",
        (143 | 993, Transport::Tcp) => "IMAP",
        (53, _) => "DNS",
        (80, Transport::Tcp) => "HTTP",
        (443, _) => "HTTPS",
        (2375 | 2376, Transport::Tcp) => "Docker",
        (3306, Transport::Tcp) => "MySQL",
        (5432, Transport::Tcp) => "PostgreSQL",
        (6379, Transport::Tcp) => "Redis",
        (9200, Transport::Tcp) => "Elasticsearch",
        (11211, _) => "Memcached",
        (27017, Transport::Tcp) => "MongoDB",
        (51820, Transport::Udp) => "WireGuard",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_protection_is_announced_only_when_it_works() {
        let units = |names: &[&'static str]| names.iter().copied().collect::<BTreeSet<_>>();
        let none = units(&[]);
        let ufw =
            |state: &str, defaults: &str, ipv6| firewall(&Ufw::parse(state, defaults, ipv6), &none);
        let (enabled, closed) =
            ("# ufw\nENABLED=yes\nLOGLEVEL=low\n", "IPV6=yes\nDEFAULT_INPUT_POLICY=\"DROP\"\n");
        assert_eq!(ufw(enabled, closed, true), on("ufw"));
        assert_eq!(ufw("ENABLED=no\n", closed, true), OFF);
        // En service, mais il laisse tout entrer, ou tout l'IPv6.
        assert_eq!(ufw(enabled, "DEFAULT_INPUT_POLICY=\"ACCEPT\"\n", false), unread("ufw"));
        let old = "IPV6=no\nDEFAULT_INPUT_POLICY=\"DROP\"\n";
        assert_eq!((ufw(enabled, old, true), ufw(enabled, old, false)), (unread("ufw"), on("ufw")));

        let off = Ufw::default();
        assert_eq!(firewall(&off, &units(&["firewalld.service"])), on("firewalld"));
        assert_eq!(firewall(&off, &units(&["nftables.service"])), unread("nftables"));

        let running = units(&["fail2ban.service"]);
        let file = |text: &str| text.to_owned();
        let (stock, debian) = (
            file("[DEFAULT]\nenabled = false\n[sshd]\nport = ssh\n"),
            file("[sshd]\nenabled = true\n"),
        );
        assert_eq!(bans(&running, &[stock.clone(), debian.clone()]), on("fail2ban"));
        assert_eq!(bans(&running, std::slice::from_ref(&stock)), unread("fail2ban"));
        assert_eq!(
            bans(&running, &[stock, debian, file("[sshd]\nenabled = false\n")]),
            unread("fail2ban")
        );
        assert_eq!(bans(&units(&["crowdsec.service"]), &[]), on("crowdsec"));
        assert_eq!(bans(&none, &[]), OFF);
    }

    /// Un autre programme de l'utilisateur ne peut pas faire exécuter autre chose que le script montré.
    #[test]
    fn a_script_changed_on_the_disk_is_not_run() {
        let folder = tempfile::tempdir().unwrap();
        let script = folder.path().join("secure.sh");
        let run = |text: &str| {
            std::fs::write(&script, text).unwrap();
            let sudo = folder.path().join("sudo");
            std::fs::write(&sudo, "#!/bin/sh\n[ \"$1\" = -k ] && shift\nexec \"$@\"\n").unwrap();
            let mut mode = std::fs::metadata(&sudo).unwrap().permissions();
            std::os::unix::fs::PermissionsExt::set_mode(&mut mode, 0o700);
            std::fs::set_permissions(&sudo, mode).unwrap();
            let path = format!("{}:/usr/bin:/bin", folder.path().display());
            let output = std::process::Command::new("/bin/sh")
                .env("PATH", path)
                .args(["-c", LAUNCH])
                .arg(&script)
                .args([&sha256_hex(b"echo \"montre $1\""), "camille"])
                .output()
                .unwrap();
            String::from_utf8(output.stdout).unwrap()
        };
        assert_eq!(run("echo \"montre $1\"\n"), "montre camille\n");
        assert!(run("echo \"autre $1\"\n").contains("rien n'a été lancé"));
    }

    #[test]
    fn the_last_run_is_read_back() {
        let run = parse_run("token=ab12\nstate=confirm\n", "firewall_kept\nssh_kept\n").unwrap();
        assert_eq!((run.token.as_str(), run.phase), ("ab12", SecurityPhase::Confirm));
        assert_eq!(run.notes, ["firewall_kept", "ssh_kept"]);
        assert_eq!(parse_run("", ""), None);
        assert_eq!(
            parse_run("token=ab12\nstate=inconnu\n", "").unwrap().phase,
            SecurityPhase::Failed
        );
    }

    #[test]
    fn only_ports_seen_from_outside_are_listed() {
        for (ip, public) in [
            ("0.0.0.0", true),
            ("::", true),
            ("192.0.2.4", true),
            ("127.0.0.1", false),
            ("::1", false),
            ("100.65.2.3", false),
        ] {
            assert_eq!(is_public(ip.parse().unwrap()), public, "{ip}");
        }
        assert!(is_service(51820, Transport::Udp));
        assert!(!is_service(68, Transport::Udp));
        assert!(!is_service(45000, Transport::Udp));
        assert!(is_service(45000, Transport::Tcp));
        assert_eq!(
            configured_ports("#Port 22\nPort 2222\n  port 2200 # maison\nPortail 1"),
            [2222, 2200]
        );
    }

    /// Le script part dans un argument : ni erreur de syntaxe, ni outil absent de `sh`.
    #[test]
    fn the_script_is_plain_shell() {
        let mut command = std::process::Command::new("sh");
        assert!(command.args(["-n", "-c", SCRIPT]).status().unwrap().success());
        assert!(SCRIPT.len() < 64 * 1024);
    }
}
