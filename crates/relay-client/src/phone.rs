//! Appairage d'un iPhone : le dessin du QR code montré par l'app Mac.

use std::fmt::Write as _;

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
