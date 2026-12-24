//! Planche des dessins de la barre de menus, sur fond clair et sombre, au format PPM.
//!
//! `cargo run -p relay-client --example glyphs > planche.ppm`

#![allow(clippy::unwrap_used)]

use std::io::Write;

use relay_client::glyph::{HEIGHT, WIDTH, frames};
use relay_client::pulse::Mood;

const COLUMNS: usize = 14;

fn main() {
    let rows: Vec<Vec<Vec<u8>>> = [Mood::Idle, Mood::Working, Mood::Asking, Mood::Done]
        .map(|mood| frames(mood, false).0.into_iter().take(COLUMNS).collect())
        .into();
    let (width, height) = (WIDTH as usize, HEIGHT as usize);
    let mut out = std::io::stdout().lock();
    writeln!(out, "P6 {} {} 255", COLUMNS * width, 2 * rows.len() * height).unwrap();
    for (paper, ink) in [([236, 238, 240], 25_u32), ([38, 40, 44], 240)] {
        for row in &rows {
            for y in 0..height {
                for x in 0..COLUMNS * width {
                    let alpha = row
                        .get(x / width)
                        .map_or(0, |frame| u32::from(frame[(y * width + x % width) * 4 + 3]));
                    let mix = |paper: u32| (paper * (255 - alpha) + ink * alpha) / 255;
                    out.write_all(&paper.map(|part| u8::try_from(mix(part)).unwrap())).unwrap();
                }
            }
        }
    }
}
