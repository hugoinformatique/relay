//! Adresses d'écoute : la machine elle-même et Tailscale, rien d'autre.

use std::net::{IpAddr, Ipv4Addr};
use std::time::Duration;

use serde::Deserialize;

use crate::run;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Status {
    backend_state: String,
    #[serde(rename = "TUN")]
    tun: Option<bool>,
    #[serde(rename = "Self")]
    own: Option<Own>,
}

#[derive(Debug, Deserialize)]
struct Own {
    #[serde(rename = "TailscaleIPs")]
    ips: Option<Vec<IpAddr>>,
}

/// Adresses Tailscale de cette machine, d'après Tailscale lui-même.
pub async fn tailscale_ips() -> Vec<IpAddr> {
    let status = tailscale(&["status", "--json", "--peers=false"]).await;
    status.map(|status| parse_status(&status)).unwrap_or_default()
}

/// Réponse de l'outil `tailscale`, s'il est installé et répond.
pub async fn tailscale(args: &[&str]) -> Option<Vec<u8>> {
    for program in ["tailscale", "/usr/bin/tailscale", "/usr/local/bin/tailscale"] {
        let mut command = run::command(program);
        command.args(args);
        if let Ok(output) = run::capture(&mut command, Duration::from_secs(5)).await {
            return Some(output.stdout);
        }
    }
    None
}

fn parse_status(json: &[u8]) -> Vec<IpAddr> {
    let Ok(status) = serde_json::from_slice::<Status>(json) else { return Vec::new() };
    // En mode userspace, l'adresse n'existe sur aucune interface : Tailscale livre lui-même les
    // connexions en local.
    if status.backend_state != "Running" || status.tun == Some(false) {
        return Vec::new();
    }
    let ips = status.own.and_then(|own| own.ips).unwrap_or_default();
    ips.into_iter().filter(|ip| is_tailscale(*ip)).collect()
}

/// Plages réservées à Tailscale. Vérifiées en plus de sa réponse, jamais à sa place.
#[must_use]
pub fn is_tailscale(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => ip.octets()[0] == 100 && (64..128).contains(&ip.octets()[1]),
        IpAddr::V6(ip) => ip.segments()[..3] == [0xfd7a, 0x115c, 0xa1e0],
    }
}

/// Dernier contrôle avant d'ouvrir un port. Une adresse publique, privée ou générique est refusée,
/// quelle que soit la façon dont elle est arrivée ici.
pub fn check(ip: IpAddr) -> Result<(), Forbidden> {
    if ip == IpAddr::V4(Ipv4Addr::LOCALHOST) || is_tailscale(ip) {
        Ok(())
    } else {
        Err(Forbidden(ip))
    }
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("refusing to listen on {0}: only 127.0.0.1 and Tailscale addresses are allowed")]
pub struct Forbidden(pub IpAddr);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_local_and_tailscale_addresses_may_listen() {
        for allowed in ["127.0.0.1", "100.64.0.1", "100.127.255.254", "fd7a:115c:a1e0::1"] {
            assert_eq!(check(allowed.parse().unwrap()), Ok(()), "{allowed}");
        }
        for refused in [
            "0.0.0.0",
            "::",
            "::1",
            "::ffff:127.0.0.1",
            "127.0.0.2",
            "192.168.1.10",
            "10.0.0.1",
            "8.8.8.8",
            "100.63.0.1",
            "100.128.0.1",
            "2a01:4f8::1",
            "fd00::1",
        ] {
            assert!(check(refused.parse().unwrap()).is_err(), "{refused}");
        }
    }

    #[test]
    fn tailscale_status() {
        let json = |state: &str, tun: bool| {
            format!(
                r#"{{"BackendState":"{state}","TUN":{tun},"Self":{{"TailscaleIPs":["100.64.1.2","8.8.8.8","fd7a:115c:a1e0::5"]}}}}"#
            )
        };
        assert_eq!(
            parse_status(json("Running", true).as_bytes()),
            ["100.64.1.2".parse::<IpAddr>().unwrap(), "fd7a:115c:a1e0::5".parse().unwrap()]
        );
        assert!(parse_status(json("Stopped", true).as_bytes()).is_empty());
        assert!(parse_status(json("Running", false).as_bytes()).is_empty());
        assert!(parse_status(br#"{"BackendState":"NeedsLogin","Self":null}"#).is_empty());
        assert!(parse_status(b"pas du json").is_empty());
    }
}
