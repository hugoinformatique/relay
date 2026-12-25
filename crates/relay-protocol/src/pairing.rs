//! Lien qui relie un iPhone à l'agent. L'app Mac et `relay-agent pair` le montrent dans un QR code ; un
//! téléphone qui attend sur son écran d'accueil le reçoit directement, par Tailscale.

use std::fmt::Write as _;
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

/// Port où l'app iPhone attend qu'un serveur se signale. Fermé dès qu'elle quitte cet écran.
pub const PHONE_PORT: u16 = 7411;
/// Premiers mots de l'app iPhone : rien n'est envoyé à un programme qui ne les dit pas.
pub const PHONE_GREETING: &[u8] = b"relay-phone 1\n";
const PHONE_LIMIT: Duration = Duration::from_secs(2);

/// Remet le lien à un téléphone qui l'attend. Bloquant, quelques secondes au plus.
///
/// `ConnectionRefused` : le téléphone est joignable, mais Relay n'y attend pas de serveur.
pub fn hand_over(phone: SocketAddr, link: &str) -> io::Result<()> {
    let mut stream = TcpStream::connect_timeout(&phone, PHONE_LIMIT)?;
    stream.set_read_timeout(Some(PHONE_LIMIT))?;
    stream.set_write_timeout(Some(PHONE_LIMIT))?;
    let mut greeting = [0; PHONE_GREETING.len()];
    stream.read_exact(&mut greeting)?;
    if greeting != PHONE_GREETING {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "not the Relay app"));
    }
    stream.write_all(format!("{link}\n").as_bytes())
}

/// Première adresse de l'agent qu'un téléphone peut joindre : IPv4, hors de la machine elle-même.
#[must_use]
pub fn reachable(listening: &[String]) -> Option<SocketAddr> {
    listening
        .iter()
        .filter_map(|address| address.parse::<SocketAddr>().ok())
        .find(|address| address.is_ipv4() && !address.ip().is_loopback())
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

#[cfg(test)]
mod tests {
    use std::net::TcpListener;

    use super::*;

    /// Un programme qui dit `greeting` à qui l'appelle, et rend ce qu'il a reçu.
    fn answering(greeting: &'static [u8]) -> (SocketAddr, std::thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let received = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream.write_all(greeting).unwrap();
            let mut text = String::new();
            let _ = stream.read_to_string(&mut text);
            text
        });
        (address, received)
    }

    #[test]
    fn only_the_relay_app_receives_the_link() {
        let (phone, received) = answering(PHONE_GREETING);
        hand_over(phone, "relay://pair?v=1").unwrap();
        assert_eq!(received.join().unwrap(), "relay://pair?v=1\n");
        let (other, received) = answering(b"HTTP/1.1 400 Bad\r\n");
        assert_eq!(hand_over(other, "secret").unwrap_err().kind(), io::ErrorKind::InvalidData);
        assert_eq!(received.join().unwrap(), "");
    }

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
        assert_eq!(reachable(&addresses), "100.101.102.103:7411".parse().ok());
    }

    #[test]
    fn a_server_reached_by_tunnel_only_has_no_address() {
        for addresses in [&[][..], &["127.0.0.1:7410", "[::1]:7410", "n'importe quoi"]] {
            assert_eq!(reachable(&listening(addresses)), None);
        }
    }

    #[test]
    fn the_link_follows_the_contract() {
        let fingerprint = "ab".repeat(32);
        let address = SocketAddr::from(([100, 64, 0, 9], 7410));
        assert_eq!(
            link(address, &fingerprint, "0A1B2C3D4E", "vps é&=1.net"),
            format!(
                "relay://pair?v=1&host=100.64.0.9&port=7410&fp={fingerprint}\
                 &code=0A1B2C3D4E&name=vps%20%C3%A9%26%3D1.net"
            )
        );
    }
}
