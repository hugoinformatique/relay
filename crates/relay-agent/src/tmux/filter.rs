//! Filtre placé entre tmux et les clients.
//!
//! Il rend trois services :
//! - il ne laisse sortir que des séquences et des caractères complets, pour qu'un instantané puisse
//!   être pris entre deux blocs sans couper un caractère UTF-8 ;
//! - il retire les questions posées au terminal : tmux y a déjà répondu, une seconde réponse du
//!   client arriverait au programme comme une frappe parasite ;
//! - il suit l'état que tmux n'expose pas (collage encadré, couleur en cours), nécessaire pour
//!   restaurer un terminal à l'identique.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Au-delà, une séquence de contrôle est abandonnée.
const MAX_CSI: usize = 256;
/// Au-delà, une chaîne (titre, image) est abandonnée.
const MAX_STRING: usize = 1 << 20;
/// Modes privés à restaurer. L'écran alternatif et le curseur viennent de tmux.
const TRACKED_MODES: [u16; 11] = [1, 1000, 1002, 1003, 1004, 1005, 1006, 1015, 1016, 2004, 2031];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Ground,
    Utf8 { missing: u8 },
    Escape,
    EscapeIntermediate,
    Csi,
    Text { kind: u8, escape: bool, overflow: bool },
}

#[derive(Debug)]
pub struct Filter {
    state: State,
    pending: Vec<u8>,
    pub tracked: Tracked,
}

impl Default for Filter {
    fn default() -> Self {
        Self::with_state(Tracked::default())
    }
}

impl Filter {
    #[must_use]
    pub fn with_state(tracked: Tracked) -> Self {
        Self { state: State::Ground, pending: Vec::new(), tracked }
    }

    /// Ajoute à `out` ce qui est complet dans `input` ; le reste attend la suite.
    pub fn feed(&mut self, input: &[u8], out: &mut Vec<u8>) {
        for &byte in input {
            self.step(byte, out);
        }
    }

    fn step(&mut self, byte: u8, out: &mut Vec<u8>) {
        match self.state {
            State::Ground => self.ground(byte, out),
            State::Utf8 { missing } => {
                if byte & 0xC0 == 0x80 {
                    self.pending.push(byte);
                    if missing == 1 {
                        self.flush(out);
                    } else {
                        self.state = State::Utf8 { missing: missing - 1 };
                    }
                } else {
                    // Caractère tronqué par le programme : le client affichera un remplacement.
                    self.flush(out);
                    self.ground(byte, out);
                }
            }
            State::Escape => self.escape(byte, out),
            State::EscapeIntermediate => match byte {
                0x20..=0x2F => self.push_bounded(byte),
                0x30..=0x7E => {
                    self.pending.push(byte);
                    self.finish_escape(out);
                }
                _ => self.interrupt(byte, out),
            },
            State::Csi => match byte {
                0x40..=0x7E => {
                    self.pending.push(byte);
                    self.finish_csi(out);
                }
                0x20..=0x3F => self.push_bounded(byte),
                // Un caractère de contrôle est exécuté au milieu de la séquence.
                0x00..=0x17 | 0x19 | 0x1C..=0x1F => out.push(byte),
                _ => self.interrupt(byte, out),
            },
            State::Text { kind, escape, overflow } => self.text(byte, kind, escape, overflow, out),
        }
    }

    fn ground(&mut self, byte: u8, out: &mut Vec<u8>) {
        let missing = match byte {
            0x1B => {
                self.pending.push(byte);
                self.state = State::Escape;
                return;
            }
            0xC2..=0xDF => 1,
            0xE0..=0xEF => 2,
            0xF0..=0xF4 => 3,
            _ => {
                match byte {
                    0x0E => self.tracked.shifted = true,
                    0x0F => self.tracked.shifted = false,
                    _ => {}
                }
                out.push(byte);
                return;
            }
        };
        self.pending.push(byte);
        self.state = State::Utf8 { missing };
    }

    fn escape(&mut self, byte: u8, out: &mut Vec<u8>) {
        self.state = match byte {
            b'[' => State::Csi,
            b']' | b'P' | b'k' | b'_' | b'^' | b'X' => {
                State::Text { kind: byte, escape: false, overflow: false }
            }
            0x20..=0x2F => State::EscapeIntermediate,
            0x30..=0x7E => {
                self.pending.push(byte);
                self.finish_escape(out);
                return;
            }
            _ => {
                self.interrupt(byte, out);
                return;
            }
        };
        self.pending.push(byte);
    }

    fn text(&mut self, byte: u8, kind: u8, escape: bool, overflow: bool, out: &mut Vec<u8>) {
        match byte {
            b'\\' if escape => {
                self.pending.push(byte);
                self.finish_text(kind, overflow, out);
            }
            // Seules les commandes OSC acceptent BEL comme fin.
            0x07 if kind == b']' && !escape => {
                self.pending.push(byte);
                self.finish_text(kind, overflow, out);
            }
            0x18 | 0x1A => self.discard(),
            _ if escape => {
                // ESC suivi d'autre chose que `\` : la chaîne est abandonnée, une séquence commence.
                self.discard();
                self.pending.push(0x1B);
                self.state = State::Escape;
                self.step(byte, out);
            }
            _ => {
                let overflow = overflow || self.pending.len() >= MAX_STRING;
                if overflow {
                    self.pending.clear();
                } else {
                    self.pending.push(byte);
                }
                self.state = State::Text { kind, escape: byte == 0x1B, overflow };
            }
        }
    }

    /// La séquence en cours est annulée par `byte`, comme le ferait un terminal.
    fn interrupt(&mut self, byte: u8, out: &mut Vec<u8>) {
        self.discard();
        if !matches!(byte, 0x18 | 0x1A) {
            self.ground(byte, out);
        }
    }

    fn push_bounded(&mut self, byte: u8) {
        if self.pending.len() < MAX_CSI {
            self.pending.push(byte);
        }
    }

    fn discard(&mut self) {
        self.pending.clear();
        self.state = State::Ground;
    }

    fn flush(&mut self, out: &mut Vec<u8>) {
        out.append(&mut self.pending);
        self.state = State::Ground;
    }

    fn finish_escape(&mut self, out: &mut Vec<u8>) {
        match self.pending.get(1..).unwrap_or_default() {
            // Demande d'identification.
            b"Z" => return self.discard(),
            b"c" => self.tracked = Tracked::default(),
            b"=" => self.tracked.keypad = true,
            b">" => self.tracked.keypad = false,
            [b'(', set] => self.tracked.g0 = *set,
            [b')', set] => self.tracked.g1 = *set,
            _ => {}
        }
        self.flush(out);
    }

    fn finish_csi(&mut self, out: &mut Vec<u8>) {
        let keep = self.pending.len() <= MAX_CSI && self.tracked.csi(&self.pending[2..]);
        if keep { self.flush(out) } else { self.discard() }
    }

    fn finish_text(&mut self, kind: u8, overflow: bool, out: &mut Vec<u8>) {
        let keep = !overflow
            && match kind {
                b']' => !is_osc_query(&self.pending[2..]),
                // Passage direct vers le terminal extérieur et demandes de réglages exclus.
                b'P' => {
                    let body = &self.pending[2..];
                    !(body.starts_with(b"$q")
                        || body.starts_with(b"+q")
                        || body.starts_with(b"tmux;"))
                }
                // Titre façon screen, APC, PM, SOS : aucun client ne les affiche, certains
                // imprimeraient leur contenu à l'écran.
                _ => false,
            };
        if keep { self.flush(out) } else { self.discard() }
    }
}

/// Une commande OSC est une question si l'un de ses champs est exactement `?`.
fn is_osc_query(body: &[u8]) -> bool {
    let body = body.strip_suffix(b"\x07").or_else(|| body.strip_suffix(b"\x1b\\")).unwrap_or(body);
    let mut fields = body.split(|byte| *byte == b';');
    let command = fields.next().unwrap_or_default();
    matches!(command, b"4" | b"5" | b"10" | b"11" | b"12" | b"13" | b"14" | b"17" | b"19" | b"52")
        && fields.any(|field| field == b"?")
}

/// État du terminal que tmux ne donne pas, ou pas dans toutes ses versions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tracked {
    modes: BTreeMap<u16, bool>,
    keypad: bool,
    modify_other_keys: Option<String>,
    g0: u8,
    g1: u8,
    shifted: bool,
    pen: Pen,
}

impl Default for Tracked {
    fn default() -> Self {
        Self {
            modes: BTreeMap::new(),
            keypad: false,
            modify_other_keys: None,
            g0: b'B',
            g1: b'B',
            shifted: false,
            pen: Pen::default(),
        }
    }
}

impl Tracked {
    /// Enregistre l'effet d'une séquence CSI. Rend `false` si elle ne doit pas être transmise.
    fn csi(&mut self, sequence: &[u8]) -> bool {
        let Some((&last, body)) = sequence.split_last() else { return true };
        let (prefix, body) = match body.split_first() {
            Some((&byte @ b'<'..=b'?', rest)) => (byte, rest),
            _ => (0, body),
        };
        let split = body.iter().position(|byte| (0x20..=0x2F).contains(byte));
        let (params, intermediate) = body.split_at(split.unwrap_or(body.len()));
        let params = std::str::from_utf8(params).unwrap_or_default();
        match (prefix, intermediate, last) {
            // Identification, position du curseur, réglages, version, clavier étendu, fenêtre.
            (_, b"", b'c' | b't')
            | (0 | b'?', b"", b'n')
            | (0, b"", b'x')
            | (_, b"$", b'p')
            | (b'>', b"", b'q')
            | (b'<'..=b'?', b"", b'u')
            | (b'?', b"", b'm') => return false,
            (b'?', b"", b'h' | b'l') => {
                for mode in params.split(';').filter_map(|mode| mode.parse().ok()) {
                    if TRACKED_MODES.contains(&mode) {
                        self.modes.insert(mode, last == b'h');
                    }
                }
            }
            (b'>', b"", b'm') => {
                self.modify_other_keys = params
                    .strip_prefix("4;")
                    .filter(|level| *level != "0")
                    .map(|_| params.to_owned());
            }
            (0, b"", b'm') => self.pen.apply(params),
            (0, b"!", b'p') => {
                let modes = std::mem::take(&mut self.modes);
                *self = Self { modes, ..Self::default() };
                self.modes.insert(1, false);
            }
            _ => {}
        }
        true
    }

    /// Adopte les valeurs que tmux connaît. Elles priment : après un redémarrage de l'agent, le
    /// suivi peut avoir manqué des changements.
    pub fn correct(&mut self, modes: impl IntoIterator<Item = (u16, bool)>, keypad: Option<bool>) {
        self.modes.extend(modes);
        if let Some(keypad) = keypad {
            self.keypad = keypad;
        }
    }

    /// Séquence qui rétablit la couleur et le style en cours.
    #[must_use]
    pub fn pen(&self) -> String {
        self.pen.sequence()
    }

    /// Séquences qui remettent un terminal neuf dans cet état.
    #[must_use]
    pub fn restore(&self) -> String {
        let mut out = String::new();
        for (mode, _) in self.modes.iter().filter(|(_, enabled)| **enabled) {
            out.push_str(&format!("\x1b[?{mode}h"));
        }
        if self.keypad {
            out.push_str("\x1b=");
        }
        if let Some(params) = &self.modify_other_keys {
            out.push_str(&format!("\x1b[>{params}m"));
        }
        for (slot, set) in [('(', self.g0), (')', self.g1)] {
            if set != b'B' {
                out.push_str(&format!("\x1b{slot}{}", char::from(set)));
            }
        }
        if self.shifted {
            out.push('\x0e');
        }
        out.push_str(&self.pen.sequence());
        out
    }
}

/// Style du prochain caractère écrit.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Pen {
    /// Attributs simples, indexés par le code qui les active.
    attributes: BTreeMap<u8, String>,
    foreground: Option<String>,
    background: Option<String>,
    underline_color: Option<String>,
}

impl Pen {
    fn apply(&mut self, params: &str) {
        let mut params = params.split(';');
        while let Some(param) = params.next() {
            let code = param.split(':').next().unwrap_or_default();
            let code: u8 = if code.is_empty() { 0 } else { code.parse().unwrap_or(u8::MAX) };
            match code {
                0 => *self = Self::default(),
                4 if param == "4:0" => {
                    self.attributes.remove(&4);
                }
                1..=5 | 7..=9 | 53 => {
                    self.attributes.insert(code, param.to_owned());
                }
                22 => self.attributes.retain(|code, _| !matches!(code, 1 | 2)),
                24 => {
                    self.attributes.remove(&4);
                }
                23 | 25 | 27..=29 => {
                    self.attributes.remove(&(code - 20));
                }
                55 => {
                    self.attributes.remove(&53);
                }
                30..=37 | 90..=97 => self.foreground = Some(param.to_owned()),
                40..=47 | 100..=107 => self.background = Some(param.to_owned()),
                38 => self.foreground = extended(param, &mut params),
                48 => self.background = extended(param, &mut params),
                58 => self.underline_color = extended(param, &mut params),
                39 => self.foreground = None,
                49 => self.background = None,
                59 => self.underline_color = None,
                _ => {}
            }
        }
    }

    fn sequence(&self) -> String {
        let colors = [&self.foreground, &self.background, &self.underline_color];
        let params: Vec<&str> = self
            .attributes
            .values()
            .chain(colors.into_iter().flatten())
            .map(String::as_str)
            .collect();
        if params.is_empty() { String::new() } else { format!("\x1b[{}m", params.join(";")) }
    }
}

/// Couleur étendue : `38:2::r:g:b` en un bloc, ou `38;5;n` et `38;2;r;g;b` en plusieurs.
fn extended<'a>(param: &str, rest: &mut impl Iterator<Item = &'a str>) -> Option<String> {
    if param.contains(':') {
        return Some(param.to_owned());
    }
    let kind = rest.next()?;
    let count = match kind {
        "5" => 1,
        "2" => 3,
        _ => return None,
    };
    let values: Vec<&str> = rest.take(count).collect();
    (values.len() == count).then(|| format!("{param};{kind};{}", values.join(";")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(chunks: &[&[u8]]) -> (Vec<u8>, Filter) {
        let mut filter = Filter::default();
        let mut out = Vec::new();
        for chunk in chunks {
            filter.feed(chunk, &mut out);
        }
        (out, filter)
    }

    fn restored(input: &[u8]) -> String {
        run(&[input]).1.tracked.restore()
    }

    #[test]
    fn ordinary_output_is_untouched() {
        let input = "é日🎉 \x1b[1;38;5;12mgras\x1b[0m\r\n\x1b]8;;https://a.fr\x1b\\lien\x1b]8;;\x07\
                     \x1b[?1049h\x1b[2;5H\x1b(0q\x1b(B\x1b[3 q\x1b7\x1b8\x1b[s\x1b[u\x1b]52;c;YQ==\x07";
        assert_eq!(run(&[input.as_bytes()]).0, input.as_bytes());
    }

    #[test]
    fn queries_are_removed_and_neighbours_kept() {
        for query in [
            "\x1b[c",
            "\x1b[0c",
            "\x1b[>c",
            "\x1b[>0c",
            "\x1b[=c",
            "\x1bZ",
            "\x1b[5n",
            "\x1b[6n",
            "\x1b[?6n",
            "\x1b[?996n",
            "\x1b[?2026$p",
            "\x1b[4$p",
            "\x1b[>q",
            "\x1b[>0q",
            "\x1b[?u",
            "\x1b[>1u",
            "\x1b[<u",
            "\x1b[=1;1u",
            "\x1b[14t",
            "\x1b[18t",
            "\x1b[?4m",
            "\x1b[x",
            "\x1b]10;?\x07",
            "\x1b]11;?\x1b\\",
            "\x1b]4;1;?\x07",
            "\x1b]52;c;?\x07",
            "\x1bP$qm\x1b\\",
            "\x1bP+q544e\x1b\\",
            "\x1bktitre\x1b\\",
            "\x1b_Gi=1\x1b\\",
        ] {
            let (out, _) = run(&[format!("a{query}b").as_bytes()]);
            assert_eq!(out, b"ab", "{query:?}");
        }
    }

    #[test]
    fn any_split_gives_the_same_output_and_never_a_partial_sequence() {
        let input = "x\x1b[38;2;1;2;3mé\x1b[6n🎉\x1b]0;titré\x07\x1b[?2004h\x1bP$q\x1b\\日\x1b(0y"
            .as_bytes();
        let (whole, reference) = run(&[input]);
        for cut in 0..=input.len() {
            let mut filter = Filter::default();
            let mut out = Vec::new();
            filter.feed(&input[..cut], &mut out);
            let first = out.clone();
            assert!(std::str::from_utf8(&first).is_ok(), "caractère coupé à {cut}");
            // Rejoué seul, ce premier bloc ne laisse rien en suspens.
            let (again, alone) = run(&[&first]);
            assert_eq!((again, alone.state), (first, State::Ground));
            filter.feed(&input[cut..], &mut out);
            assert_eq!(out, whole, "coupure à {cut}");
            assert_eq!(filter.tracked, reference.tracked);
        }
    }

    #[test]
    fn broken_sequences_do_not_swallow_what_follows() {
        assert_eq!(run(&[b"a\x1b[12\x18b"]).0, b"ab");
        assert_eq!(run(&[b"a\x1b[12\x1b[1mb"]).0, b"a\x1b[1mb");
        assert_eq!(run(&[b"a\x1b]0;titre\x1b[1mb"]).0, b"a\x1b[1mb");
        assert_eq!(run(&[b"\xE2\x82A"]).0, b"\xE2\x82A");
        assert_eq!(run(&[b"\x1b[1\r2mx"]).0, b"\r\x1b[12mx");
    }

    #[test]
    fn oversized_sequences_are_dropped_with_bounded_memory() {
        let mut filter = Filter::default();
        let mut out = Vec::new();
        filter.feed(b"\x1b]0;", &mut out);
        for _ in 0..40 {
            filter.feed(&[b'x'; 65536], &mut out);
            assert!(filter.pending.len() <= MAX_STRING);
        }
        filter.feed(b"\x07ok\x1b[", &mut out);
        filter.feed(&[b'1'; 5000], &mut out);
        filter.feed(b"mfin", &mut out);
        assert_eq!(out, b"okfin");
    }

    #[test]
    fn state_is_restored() {
        assert_eq!(restored(b"\x1b[?2004h\x1b[?1000;1006h\x1b[?1000l"), "\x1b[?1006h\x1b[?2004h");
        assert_eq!(restored(b"\x1b=\x1b(0\x0e\x1b[>4;2m"), "\x1b=\x1b[>4;2m\x1b(0\x0e");
        assert_eq!(restored(b"\x1b[?2004h\x1b[1m\x1bc"), "");
        let mut filter = run(&[b"\x1b[?2004h\x1b="]).1;
        let saved = serde_json::to_string(&filter.tracked).unwrap();
        assert_eq!(serde_json::from_str::<Tracked>(&saved).unwrap(), filter.tracked);
        filter.tracked.correct([(2004, false), (1, true)], Some(false));
        assert_eq!(filter.tracked.restore(), "\x1b[?1h");
    }

    #[test]
    fn pen_follows_colors_and_attributes() {
        assert_eq!(
            restored(b"\x1b[1;38;5;0;4:3m\x1b[48;2;1;2;3m"),
            "\x1b[1;4:3;38;5;0;48;2;1;2;3m"
        );
        assert_eq!(restored(b"\x1b[1;2;31m\x1b[22;39m"), "");
        assert_eq!(restored(b"\x1b[31m\x1b[m"), "");
        assert_eq!(restored(b"\x1b[3;7m\x1b[23m\x1b[38:2::1:2:3m"), "\x1b[7;38:2::1:2:3m");
        assert_eq!(restored(b"\x1b[38;5m"), "");
    }
}
