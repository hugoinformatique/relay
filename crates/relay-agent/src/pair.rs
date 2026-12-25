//! `relay-agent pair` : relier un iPhone depuis le serveur, sans l'app Mac.

use std::fmt::Write as _;
use std::io::IsTerminal;

use hyper::Method;
use qrcodegen::{QrCode, QrCodeEcc};
use relay_protocol::pairing;
use relay_protocol::system::{Health, PairingCode};

use crate::paths::Paths;
use crate::tls;
use crate::update::admin;

/// Marge claire autour du code, en modules. Sans elle, un appareil photo ne le trouve pas.
const MARGIN: i32 = 2;

/// Lien à usage unique, valable cinq minutes. L'agent en cours l'ouvre, comme pour l'app Mac.
pub async fn link(paths: &Paths) -> Result<String, String> {
    let silent = "the agent is not running";
    let health: Health = admin(paths, Method::GET, "/v1/health").await.ok_or(silent)?;
    // Avant de demander un code : il serait perdu sans adresse à lui donner.
    let address = pairing::reachable(&health.listening)
        .ok_or("this server has no Tailscale address: connect Tailscale, then try again")?;
    let fingerprint = tls::identity(paths).map_err(|error| error.to_string())?.fingerprint;
    let opened: PairingCode = admin(paths, Method::POST, "/v1/pairing").await.ok_or(silent)?;
    Ok(pairing::link(address, &fingerprint, &opened.code, &health.host.hostname))
}

/// Dans un terminal, le QR code et le lien ; ailleurs, le lien seul.
pub fn show(link: &str) -> Result<(), String> {
    let output = std::io::stdout();
    if !output.is_terminal() {
        println!("{link}");
        return Ok(());
    }
    let code = QrCode::encode_text(link, QrCodeEcc::Low).map_err(|error| error.to_string())?;
    let needed = code.size() + 2 * MARGIN;
    let width = rustix::termios::tcgetwinsize(&output).map_or(0, |size| i32::from(size.ws_col));
    if width == 0 || width >= needed {
        println!("\n{}", draw(&code));
        println!("Scan this code with Relay on your iPhone.");
    } else {
        println!("Widen this terminal to {needed} columns to see the QR code.");
    }
    println!("Or copy this link and paste it in the app's scanner:\n\n{link}\n");
    println!("It works once, for five minutes. The iPhone must be connected to Tailscale.");
    Ok(())
}

/// Deux modules par caractère. Couleurs imposées : noir sur blanc, même dans un terminal sombre.
fn draw(code: &QrCode) -> String {
    let mut out = String::new();
    let range = -MARGIN..code.size() + MARGIN;
    for y in range.clone().step_by(2) {
        out.push_str("\x1b[38;5;16;48;5;231m");
        for x in range.clone() {
            out.push(match (code.get_module(x, y), code.get_module(x, y + 1)) {
                (true, true) => '█',
                (true, false) => '▀',
                (false, true) => '▄',
                (false, false) => ' ',
            });
        }
        let _ = writeln!(out, "\x1b[0m");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_drawing_holds_every_module_and_its_margin() {
        let text = "relay://pair?v=1&host=100.64.0.9&port=7410&code=0A1B2C3D4E";
        let code = QrCode::encode_text(text, QrCodeEcc::Low).unwrap();
        let drawing = draw(&code);
        let side = usize::try_from(code.size() + 2 * MARGIN).unwrap();
        let rows: Vec<Vec<char>> = drawing
            .lines()
            .map(|line| {
                let line = line.strip_prefix("\x1b[38;5;16;48;5;231m").unwrap();
                line.strip_suffix("\x1b[0m").unwrap().chars().collect()
            })
            .collect();
        assert_eq!(rows.len(), side.div_ceil(2));
        for (y, row) in rows.iter().enumerate() {
            assert_eq!(row.len(), side);
            for (x, shown) in row.iter().enumerate() {
                let [x, top] = [x, 2 * y].map(|at| i32::try_from(at).unwrap() - MARGIN);
                let seen = (matches!(shown, '█' | '▀'), matches!(shown, '█' | '▄'));
                assert_eq!(seen, (code.get_module(x, top), code.get_module(x, top + 1)));
            }
        }
    }
}
