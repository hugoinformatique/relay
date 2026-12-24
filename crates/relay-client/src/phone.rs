//! Appairage d'un iPhone : le lien que son app lit dans un QR code, et le dessin de ce code.

use std::fmt::Write as _;
use std::net::SocketAddr;

use qrcodegen::{QrCode, QrCodeEcc};
use serde::Serialize;

use crate::failure::{Failure, Outcome};

/// Ce que l'interface montre. Sans `Debug` : le lien ne doit finir dans aucun journal.
#[derive(Serialize)]
pub struct PhonePairing {
    pub link: String,
    pub qr: Qr,
    pub code: String,
    pub expires_at_ms: i64,
}

#[derive(Serialize)]
pub struct Qr {
    /// Côté en modules, sans la marge claire.
    pub size: i32,
    /// Chemin SVG des modules sombres, un rectangle par suite de modules d'une ligne.
    pub path: String,
}

/// Première adresse de l'agent qu'un téléphone peut joindre : IPv4, hors de la machine elle-même.
pub fn reachable(listening: &[String]) -> Outcome<SocketAddr> {
    listening
        .iter()
        .filter_map(|address| address.parse::<SocketAddr>().ok())
        .find(|address| address.is_ipv4() && !address.ip().is_loopback())
        .ok_or(Failure::new("phone_needs_tailscale"))
}

/// Contrat lu par l'app iPhone.
#[must_use]
pub fn link(address: SocketAddr, fingerprint: &str, code: &str, name: &str) -> String {
    let (host, port) = (address.ip(), address.port());
    let name = encoded(name);
    format!("relay://pair?v=1&host={host}&port={port}&fp={fingerprint}&code={code}&name={name}")
}

fn encoded(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

pub fn draw(text: &str) -> Outcome<Qr> {
    // Sans le texte dans le détail : il contient le code.
    let code = QrCode::encode_text(text, QrCodeEcc::Medium)
        .map_err(|_| Failure::new("invalid_response"))?;
    let size = code.size();
    let mut path = String::new();
    for y in 0..size {
        let mut x = 0;
        while x < size {
            let start = x;
            while x < size && code.get_module(x, y) {
                x += 1;
            }
            if x > start {
                let width = x - start;
                let _ = write!(path, "M{start},{y}h{width}v1h-{width}z");
            }
            x += 1;
        }
    }
    Ok(Qr { size, path })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listening(addresses: &[&str]) -> Vec<String> {
        addresses.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn the_first_ipv4_outside_the_machine_is_chosen() {
        let addresses = listening(&[
            "127.0.0.1:7410",
            "[fd7a:115c:a1e0::1]:7410",
            "100.101.102.103:7411",
            "100.64.0.9:7410",
        ]);
        assert_eq!(reachable(&addresses).unwrap(), "100.101.102.103:7411".parse().unwrap());
    }

    #[test]
    fn a_server_reached_by_tunnel_only_has_no_address() {
        for addresses in [&[][..], &["127.0.0.1:7410", "[::1]:7410", "n'importe quoi"]] {
            let failure = reachable(&listening(addresses)).unwrap_err();
            assert_eq!(failure.code, "phone_needs_tailscale");
        }
    }

    #[test]
    fn the_link_follows_the_contract() {
        let fingerprint = "ab".repeat(32);
        let address = "100.64.0.9:7410".parse().unwrap();
        assert_eq!(
            link(address, &fingerprint, "0A1B2C3D4E", "vps é&=1.net"),
            format!(
                "relay://pair?v=1&host=100.64.0.9&port=7410&fp={fingerprint}\
                 &code=0A1B2C3D4E&name=vps%20%C3%A9%26%3D1.net"
            )
        );
    }

    #[test]
    fn the_path_draws_exactly_the_modules_of_the_code() {
        let text = "relay://pair?v=1&host=100.64.0.9&port=7410&code=0A1B2C3D4E";
        let qr = draw(text).unwrap();
        let expected = QrCode::encode_text(text, QrCodeEcc::Medium).unwrap();
        assert_eq!(qr.size, expected.size());

        let mut drawn = vec![false; usize::try_from(qr.size * qr.size).unwrap()];
        for run in qr.path.split_terminator('z') {
            let (x, rest) = run.strip_prefix('M').unwrap().split_once(',').unwrap();
            let (y, rest) = rest.split_once('h').unwrap();
            let (width, back) = rest.split_once("v1h-").unwrap();
            assert_eq!(width, back);
            let [x, y, width] = [x, y, width].map(|value| value.parse::<i32>().unwrap());
            for column in x..x + width {
                let at = usize::try_from(y * qr.size + column).unwrap();
                assert!(!drawn[at]);
                drawn[at] = true;
            }
        }
        let modules: Vec<bool> = (0..qr.size)
            .flat_map(|y| (0..qr.size).map(move |x| (x, y)))
            .map(|(x, y)| expected.get_module(x, y))
            .collect();
        assert_eq!(drawn, modules);
    }
}
