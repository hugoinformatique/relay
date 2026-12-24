//! Lecture du protocole texte de tmux en mode contrôle (`tmux -C`).

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// Sortie brute d'un terminal.
    Output { pane: String, data: Vec<u8> },
    /// Réponse à une commande envoyée par nous.
    Reply { ok: bool, lines: Vec<Vec<u8>> },
    /// Valeur suivie par un abonnement (`refresh-client -B`).
    Subscription { name: String, value: String },
    /// Le client est détaché : session terminée ou serveur arrêté.
    Exit,
}

#[derive(Debug, Default)]
pub struct Parser {
    block: Option<Block>,
}

#[derive(Debug)]
struct Block {
    /// Date, numéro et drapeaux : la ligne de fin porte les mêmes. Sans cette comparaison, un
    /// programme affichant `%end` à l'écran romprait la lecture d'une capture.
    tag: Vec<u8>,
    lines: Vec<Vec<u8>>,
}

impl Parser {
    /// Traite une ligne, sans son retour à la ligne final.
    pub fn line(&mut self, line: &[u8]) -> Option<Message> {
        if let Some(block) = &mut self.block {
            let ending = [(&b"%end "[..], true), (&b"%error "[..], false)]
                .into_iter()
                .find(|(prefix, _)| line.strip_prefix(*prefix) == Some(&block.tag));
            let Some((_, ok)) = ending else {
                block.lines.push(line.to_vec());
                return None;
            };
            let block = self.block.take()?;
            // Drapeau 1 : la commande vient de ce client. Le reste (attachement) n'est pas attendu.
            return block.tag.ends_with(b" 1").then_some(Message::Reply { ok, lines: block.lines });
        }
        if let Some(tag) = line.strip_prefix(b"%begin ") {
            self.block = Some(Block { tag: tag.to_vec(), lines: Vec::new() });
            return None;
        }
        if let Some(rest) = line.strip_prefix(b"%output ") {
            let (pane, data) = split_once(rest, b" ")?;
            return Some(Message::Output { pane: text(pane), data: unescape(data) });
        }
        if let Some(rest) = line.strip_prefix(b"%subscription-changed ") {
            let (head, value) = split_once(rest, b" : ")?;
            let name = head.split(|byte| *byte == b' ').next()?;
            return Some(Message::Subscription { name: text(name), value: text(value) });
        }
        (line == b"%exit" || line.starts_with(b"%exit ")).then_some(Message::Exit)
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn split_once<'a>(bytes: &'a [u8], separator: &[u8]) -> Option<(&'a [u8], &'a [u8])> {
    let at = bytes.windows(separator.len()).position(|window| window == separator)?;
    Some((&bytes[..at], &bytes[at + separator.len()..]))
}

/// tmux écrit les octets non imprimables et `\` sous la forme `\ooo`.
fn unescape(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    let mut rest = data;
    while let Some((&byte, tail)) = rest.split_first() {
        if byte == b'\\'
            && let Some(digits) = tail.first_chunk::<3>()
            && digits.iter().all(|digit| (b'0'..=b'7').contains(digit))
        {
            let value = digits.iter().fold(0_u16, |sum, digit| sum * 8 + u16::from(digit - b'0'));
            out.push(value.to_le_bytes()[0]);
            rest = &tail[3..];
        } else {
            out.push(byte);
            rest = tail;
        }
    }
    out
}

/// Commande de saisie : chaque octet en hexadécimal, sans interprétation par tmux.
#[must_use]
pub fn input_command(pane: &str, data: &[u8]) -> String {
    let mut command = format!("send-keys -H -t {pane}");
    for byte in data {
        command.push_str(&format!(" {byte:02x}"));
    }
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_is_decoded() {
        let mut parser = Parser::default();
        assert_eq!(
            parser.line("%output %3 a\\033[1m\\134 é\\015\\012".as_bytes()),
            Some(Message::Output { pane: "%3".into(), data: "a\x1b[1m\\ é\r\n".into() })
        );
        assert_eq!(
            parser.line(b"%output %3  x "),
            Some(Message::Output { pane: "%3".into(), data: b" x ".to_vec() })
        );
    }

    #[test]
    fn a_screen_showing_protocol_lines_does_not_break_a_reply() {
        let mut parser = Parser::default();
        for line in [&b"%begin 100 7 1"[..], b"%end 100 6 1", b"%output %1 x", b"%begin 1 1 1"] {
            assert_eq!(parser.line(line), None);
        }
        let Some(Message::Reply { ok: true, lines }) = parser.line(b"%end 100 7 1") else {
            panic!("réponse attendue");
        };
        assert_eq!(lines.len(), 3);
    }

    #[test]
    fn errors_attach_block_subscription_and_exit() {
        let mut parser = Parser::default();
        parser.line(b"%begin 1 2 0");
        assert_eq!(parser.line(b"%end 1 2 0"), None);
        parser.line(b"%begin 1 3 1");
        parser.line(b"can't find pane");
        assert!(matches!(parser.line(b"%error 1 3 1"), Some(Message::Reply { ok: false, .. })));
        assert_eq!(
            parser.line(b"%subscription-changed fg $1 @1 0 %1 : vim : x"),
            Some(Message::Subscription { name: "fg".into(), value: "vim : x".into() })
        );
        assert_eq!(parser.line(b"%exit server exited"), Some(Message::Exit));
        assert_eq!(parser.line(b"%window-add @1"), None);
    }

    #[test]
    fn input_is_hexadecimal() {
        assert_eq!(input_command("%1", "é\r;".as_bytes()), "send-keys -H -t %1 c3 a9 0d 3b");
    }
}
