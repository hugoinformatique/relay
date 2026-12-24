//! Ports ouverts sur la machine, lus dans `/proc`. Le programme n'est connu que pour l'utilisateur de
//! l'agent.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use relay_protocol::security::Transport;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Listener {
    /// Une adresse IPv4 écoutée par une prise IPv6 est rendue en IPv4.
    pub ip: IpAddr,
    pub port: u16,
    pub user: u32,
    pub inode: u64,
}

/// Prises en écoute. `place` dit où lire chaque tableau du noyau.
#[must_use]
pub fn listening(transport: Transport, place: impl Fn(&str) -> PathBuf) -> Vec<Listener> {
    let tables = match transport {
        Transport::Tcp => ["/proc/net/tcp", "/proc/net/tcp6"],
        Transport::Udp => ["/proc/net/udp", "/proc/net/udp6"],
    };
    let mut found = Vec::new();
    for table in tables {
        let table = std::fs::read_to_string(place(table)).unwrap_or_default();
        found.extend(table.lines().filter_map(|line| parse(line, transport)));
    }
    found
}

/// Processus de l'utilisateur, avec les prises de cette liste qu'il tient ouvertes.
#[must_use]
pub fn holders(listeners: &[Listener]) -> Vec<(PathBuf, Vec<Listener>)> {
    let user = rustix::process::getuid().as_raw();
    let known: HashMap<u64, Listener> =
        listeners.iter().map(|listener| (listener.inode, *listener)).collect();
    let entries = std::fs::read_dir("/proc").into_iter().flatten().flatten();
    entries
        .filter(|entry| entry.file_name().to_str().is_some_and(|name| name.parse::<u32>().is_ok()))
        .filter(|entry| entry.metadata().is_ok_and(|data| data.uid() == user))
        .filter_map(|entry| {
            let files = std::fs::read_dir(entry.path().join("fd")).ok()?.flatten();
            let held = files.filter_map(|file| {
                known.get(&socket(&std::fs::read_link(file.path()).ok()?)?).copied()
            });
            let held: Vec<Listener> = held.collect();
            (!held.is_empty()).then(|| (entry.path(), held))
        })
        .collect()
}

/// Nom du programme d'un processus.
#[must_use]
pub fn program(process: &Path) -> Option<String> {
    let name = std::fs::read_to_string(process.join("comm")).ok()?;
    let name = match name.trim_end() {
        // Node nomme ainsi son fil principal.
        "MainThread" => "node",
        name => name.strip_suffix("-MainThread").unwrap_or(name),
    };
    Some(name.to_owned())
}

/// `socket:[12345]`.
fn socket(link: &Path) -> Option<u64> {
    link.to_str()?.strip_prefix("socket:[")?.strip_suffix(']')?.parse().ok()
}

fn parse(line: &str, transport: Transport) -> Option<Listener> {
    // Une prise UDP n'écoute pas à proprement parler : elle n'est reliée à personne.
    let waiting = match transport {
        Transport::Tcp => "0A",
        Transport::Udp => "07",
    };
    let fields: Vec<&str> = line.split_whitespace().collect();
    let [_, local, _, state, _, _, _, user, _, inode, ..] = fields[..] else { return None };
    if state != waiting {
        return None;
    }
    let (address, port) = local.split_once(':')?;
    Some(Listener {
        ip: ip(address)?,
        port: u16::from_str_radix(port, 16).ok()?,
        user: user.parse().ok()?,
        inode: inode.parse().ok()?,
    })
}

/// Le noyau écrit chaque mot de 32 bits dans l'ordre de la machine.
fn ip(text: &str) -> Option<IpAddr> {
    let word = |text: &str| Some(u32::from_str_radix(text, 16).ok()?.to_ne_bytes());
    match text.len() {
        8 => Some(Ipv4Addr::from(word(text)?).into()),
        32 => {
            let mut bytes = [0; 16];
            for (index, part) in bytes.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                *part = word(text.get(index * 8..index * 8 + 8)?)?;
            }
            let address = Ipv6Addr::from(bytes);
            Some(address.to_ipv4_mapped().map_or(address.into(), IpAddr::from))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listeners_are_read_as_linux_writes_them() {
        let read = |local: &str, state: &str, transport| {
            let line = format!(
                "   0: {local} 00000000:0000 {state} 00000000:00000000 00:00000000 00000000  1000        0 4242 1 0000000000000000 100 0 0 10 0"
            );
            parse(&line, transport).map(|found| (found.ip.to_string(), found.port))
        };
        let tcp = |local: &str| read(local, "0A", Transport::Tcp);
        let seen = |ip: &str, port| Some((ip.to_owned(), port));
        // x86_64 et aarch64, tous deux petit-boutistes.
        assert_eq!(tcp("0100007F:0BB8"), seen("127.0.0.1", 3000));
        assert_eq!(tcp("00000000:1435"), seen("0.0.0.0", 5173));
        assert_eq!(tcp("00000000000000000000000001000000:1435"), seen("::1", 5173));
        assert_eq!(tcp("00000000000000000000000000000000:0016"), seen("::", 22));
        assert_eq!(tcp("0000000000000000FFFF00000100007F:0BB8"), seen("127.0.0.1", 3000));
        assert_eq!(read("00000000:CA6C", "07", Transport::Udp), seen("0.0.0.0", 51820));
        // Connexion établie, en-tête du tableau.
        assert_eq!(read("0100007F:0BB8", "01", Transport::Tcp), None);
        assert_eq!(read("0100007F:0035", "01", Transport::Udp), None);
        assert_eq!(parse("  sl  local_address rem_address   st tx_queue", Transport::Tcp), None);
    }
}
