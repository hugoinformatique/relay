//! Reconstruction d'un terminal à partir de ce que tmux en connaît.

use super::filter::{Filter, Tracked};

/// Lignes d'historique envoyées avec un instantané.
pub const HISTORY_LINES: u32 = 10_000;

const FIELDS: [&str; 22] = [
    "alternate_on",
    "pane_width",
    "pane_height",
    "cursor_x",
    "cursor_y",
    "cursor_flag",
    "insert_flag",
    "origin_flag",
    "wrap_flag",
    "scroll_region_upper",
    "scroll_region_lower",
    "history_size",
    "alternate_saved_x",
    "alternate_saved_y",
    "keypad_flag",
    "keypad_cursor_flag",
    "mouse_standard_flag",
    "mouse_button_flag",
    "mouse_all_flag",
    "mouse_utf8_flag",
    "mouse_sgr_flag",
    // Absent avant tmux 3.6 : la valeur est alors vide et le suivi de l'agent fait foi.
    "bracket_paste_flag",
];
/// Modes privés correspondant aux champs 15 à 21.
const MODES: [u16; 7] = [1, 1000, 1002, 1003, 1005, 1006, 2004];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Screen {
    fields: [Option<u32>; 22],
}

impl Screen {
    pub fn query(pane: &str) -> String {
        let format: Vec<String> = FIELDS.iter().map(|field| format!("#{{{field}}}")).collect();
        format!("display-message -p -t {pane} '{}'", format.join(","))
    }

    pub fn parse(lines: &[Vec<u8>]) -> Option<Self> {
        let line = std::str::from_utf8(lines.first()?).ok()?;
        let values: Vec<Option<u32>> = line.split(',').map(|value| value.parse().ok()).collect();
        let screen = Self { fields: values.try_into().ok()? };
        (screen.cols() > 0 && screen.rows() > 0).then_some(screen)
    }

    fn get(&self, index: usize) -> u32 {
        self.fields[index].unwrap_or(0)
    }

    fn flag(&self, index: usize) -> bool {
        self.get(index) == 1
    }

    pub fn alternate(&self) -> bool {
        self.flag(0)
    }

    pub fn cols(&self) -> u16 {
        u16::try_from(self.get(1)).unwrap_or(0)
    }

    pub fn rows(&self) -> u16 {
        u16::try_from(self.get(2)).unwrap_or(0)
    }

    /// Captures à demander dans le même envoi que `query`, donc au même instant.
    pub fn captures(&self, pane: &str) -> [String; 3] {
        if self.alternate() {
            [
                format!("capture-pane -p -e -J -S -{HISTORY_LINES} -E -1 -t {pane}"),
                format!("capture-pane -p -e -J -a -q -t {pane}"),
                format!("capture-pane -p -e -t {pane}"),
            ]
        } else {
            [
                format!("capture-pane -p -e -J -S -{HISTORY_LINES} -t {pane}"),
                format!("capture-pane -p -e -t {pane}"),
                String::from("display-message -p ''"),
            ]
        }
    }

    /// Reporte dans le suivi ce que tmux sait avec certitude.
    pub fn correct(&self, tracked: &mut Tracked) {
        let modes = MODES
            .into_iter()
            .zip(&self.fields[15..])
            .filter_map(|(mode, value)| value.map(|value| (mode, value == 1)));
        tracked.correct(modes, self.fields[14].map(|value| value == 1));
    }

    /// Octets à écrire dans un terminal vide de la même taille.
    pub fn render(&self, captures: &[Vec<Vec<u8>>; 3], tracked: &Tracked) -> Vec<u8> {
        let mut out = Vec::new();
        let visible = if self.alternate() {
            // Un historique vide fait rendre à tmux la première ligne visible.
            if self.get(11) > 0 {
                flow(&captures[0], &mut out);
                out.extend_from_slice(b"\r\n");
            }
            flow(&captures[1], &mut out);
            push(&mut out, &position(self.get(12), self.get(13)));
            out.extend_from_slice(b"\x1b[?1049h");
            let mut pen = Filter::default();
            for (row, line) in (0..).zip(&captures[2]) {
                push(&mut out, &position(0, row));
                pen.feed(line, &mut out);
            }
            &captures[2]
        } else {
            flow(&captures[0], &mut out);
            &captures[1]
        };
        out.extend_from_slice(b"\x1b[0m");

        let (top, bottom) = (self.get(9), self.get(10));
        if top > 0 || bottom + 1 < self.get(2) {
            push(&mut out, &format!("\x1b[{};{}r", top + 1, bottom + 1));
        }
        let (x, y) = (self.get(3), self.get(4));
        let row = usize::try_from(y).unwrap_or(usize::MAX);
        if x >= self.get(1) && row < visible.len() {
            // Curseur après la dernière colonne : seule l'écriture d'une ligne pleine recrée cette
            // attente, où le prochain caractère passe à la ligne.
            push(&mut out, &position(0, y));
            let mut pen = Filter::default();
            visible[..row].iter().for_each(|line| pen.feed(line, &mut Vec::new()));
            push(&mut out, &pen.tracked.pen());
            pen.feed(&visible[row], &mut out);
            out.extend_from_slice(b"\x1b[0m");
        } else {
            push(&mut out, &position(x, y));
        }
        // Le mode origine déplace le curseur : la position est redonnée dans son repère.
        if self.flag(7) {
            push(&mut out, &format!("\x1b[?6h{}", position(x, y.saturating_sub(top))));
        }
        if self.flag(6) {
            push(&mut out, "\x1b[4h");
        }
        if !self.flag(8) {
            push(&mut out, "\x1b[?7l");
        }
        if !self.flag(5) {
            push(&mut out, "\x1b[?25l");
        }
        push(&mut out, &tracked.restore());
        out
    }
}

fn push(out: &mut Vec<u8>, text: &str) {
    out.extend_from_slice(text.as_bytes());
}

/// Déplacement du curseur, à partir de coordonnées comptées depuis zéro.
fn position(x: u32, y: u32) -> String {
    format!("\x1b[{};{}H", y + 1, x + 1)
}

/// Écrit des lignes qui défilent. La couleur est neutralisée à chaque retour à la ligne : sinon une
/// ligne qui se termine sur un fond coloré teinterait toute la suivante.
fn flow(lines: &[Vec<u8>], out: &mut Vec<u8>) {
    let mut pen = Filter::default();
    for (index, line) in lines.iter().enumerate() {
        if index > 0 {
            let style = pen.tracked.pen();
            if style.is_empty() {
                out.extend_from_slice(b"\r\n");
            } else {
                push(out, &format!("\x1b[0m\r\n{style}"));
            }
        }
        pen.feed(line, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(values: &str) -> Screen {
        Screen::parse(&[values.as_bytes().to_vec()]).unwrap()
    }

    fn lines(text: &str) -> Vec<Vec<u8>> {
        text.split('\n').map(|line| line.as_bytes().to_vec()).collect()
    }

    #[test]
    fn main_screen() {
        let screen = screen("0,10,3,2,1,1,0,0,1,0,2,5,,,0,0,0,0,0,0,0,");
        let captures = [lines("\x1b[41mrouge\nbleu\n$ "), lines("a\nb\nc"), vec![]];
        let out = String::from_utf8(screen.render(&captures, &Tracked::default())).unwrap();
        assert_eq!(
            out,
            "\x1b[41mrouge\x1b[0m\r\n\x1b[41mbleu\x1b[0m\r\n\x1b[41m$ \x1b[0m\x1b[2;3H"
        );
    }

    #[test]
    fn cursor_waiting_past_the_last_column() {
        let screen = screen("0,3,2,3,1,1,0,0,1,0,1,0,,,0,0,0,0,0,0,0,");
        let captures = [lines("a\nxyz"), lines("\x1b[1ma\nxyz"), vec![]];
        let out = String::from_utf8(screen.render(&captures, &Tracked::default())).unwrap();
        assert!(out.ends_with("\x1b[0m\x1b[2;1H\x1b[1mxyz\x1b[0m"), "{out:?}");
    }

    #[test]
    fn alternate_screen_keeps_the_main_one_underneath() {
        let screen = screen("1,10,2,0,0,0,0,0,1,0,1,0,4,1,0,1,0,0,0,0,1,1");
        let captures = [lines("ignoré"), lines("$ vim\n"), lines("AA\nBB")];
        let mut tracked = Tracked::default();
        screen.correct(&mut tracked);
        let out = String::from_utf8(screen.render(&captures, &tracked)).unwrap();
        assert_eq!(
            out,
            "$ vim\r\n\x1b[2;5H\x1b[?1049h\x1b[1;1HAA\x1b[2;1HBB\x1b[0m\x1b[1;1H\x1b[?25l\
             \x1b[?1h\x1b[?1006h\x1b[?2004h"
        );
    }

    #[test]
    fn unusable_answers_are_rejected() {
        assert!(Screen::parse(&[]).is_none());
        assert!(Screen::parse(&[b"1,2,3".to_vec()]).is_none());
        assert!(Screen::parse(&[b",,,,,,,,,,,,,,,,,,,,,".to_vec()]).is_none());
    }
}
