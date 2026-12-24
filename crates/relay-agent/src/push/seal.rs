//! Ce que porte une notification, illisible pour qui la transporte.

use aws_lc_rs::aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use relay_protocol::live::Live;

/// Apple refuse une notification de plus de 4096 octets, enveloppe et base64 compris.
const LIMIT: usize = 2600;
/// Lie le message à son usage : un texte scellé pour autre chose ne s'ouvrirait pas ici.
const CONTEXT: &[u8] = b"relay-push-v1";

/// Clé AES de 256 bits d'un appareil, reçue en base64.
#[must_use]
pub fn key(text: &str) -> Option<[u8; 32]> {
    STANDARD.decode(text).ok()?.try_into().ok()
}

/// `nonce | texte chiffré | étiquette`, le format `combined` de CryptoKit, en base64.
pub fn seal(key: &[u8; 32], plain: &[u8]) -> std::io::Result<String> {
    let failed = |_| std::io::Error::other("the notification could not be sealed");
    let cipher = LessSafeKey::new(UnboundKey::new(&AES_256_GCM, key).map_err(failed)?);
    let mut nonce = [0; NONCE_LEN];
    getrandom::fill(&mut nonce).map_err(std::io::Error::other)?;
    let mut data = plain.to_vec();
    let sealing = Nonce::assume_unique_for_key(nonce);
    cipher.seal_in_place_append_tag(sealing, Aad::from(CONTEXT), &mut data).map_err(failed)?;
    Ok(STANDARD.encode([nonce.as_slice(), &data].concat()))
}

/// L'état, réduit jusqu'à tenir. Le plus pressant part en dernier.
#[must_use]
pub fn fit(live: &Live) -> Vec<u8> {
    let mut live = live.clone();
    loop {
        let text = serde_json::to_vec(&live).unwrap_or_default();
        if text.len() <= LIMIT {
            return text;
        }
        if live.lines.len() > 1 {
            live.lines.pop();
            live.more += 1;
        } else if live.lines.iter().any(|line| line.step.is_some() || line.tasks.is_some()) {
            for line in &mut live.lines {
                (line.step, line.tasks) = (None, None);
            }
        } else if live.ask.is_some() {
            // Des portées d'autorisation très longues : la demande se lit alors dans l'app.
            live.ask = None;
        } else {
            live.lines.clear();
            if serde_json::to_vec(&live).is_ok_and(|text| text.len() > LIMIT) {
                live.server.clear();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use relay_protocol::live::{LiveLine, LiveMood};
    use relay_protocol::sessions::SessionKind;

    #[test]
    fn only_the_key_opens_it_and_no_two_messages_look_alike() {
        let (mine, other) = ([7; 32], [8; 32]);
        let open = |key: &[u8; 32], text: &str| {
            let data = STANDARD.decode(text).unwrap();
            let (nonce, sealed) = data.split_at(NONCE_LEN);
            let cipher = LessSafeKey::new(UnboundKey::new(&AES_256_GCM, key).unwrap());
            let nonce = Nonce::try_assume_unique_for_key(nonce).unwrap();
            let mut sealed = sealed.to_vec();
            cipher
                .open_in_place(nonce, Aad::from(CONTEXT), &mut sealed)
                .map(|text| text.to_vec())
                .ok()
        };
        let (first, second) = (seal(&mine, b"rm").unwrap(), seal(&mine, b"rm").unwrap());
        assert_ne!(first, second);
        assert_eq!(open(&mine, &first).as_deref(), Some(&b"rm"[..]));
        assert_eq!(open(&other, &first), None);
        assert_eq!(key(&STANDARD.encode(mine)), Some(mine));
        assert_eq!(key(&STANDARD.encode([1; 16])), None);
    }

    #[test]
    fn a_crowded_state_still_fits() {
        let line = |index: usize| LiveLine {
            session: index.to_string(),
            name: "é".repeat(400),
            folder: Some("x".repeat(400)),
            kind: SessionKind::Claude,
            assistant: None,
            mood: LiveMood::Working,
            since_ms: 0,
            step: None,
            tasks: None,
            agents: 0,
            worked_ms: None,
        };
        let lines: Vec<LiveLine> = (0..4).map(line).collect();
        let live = Live {
            at_ms: 0,
            server: "v".into(),
            working: 4,
            waiting: 0,
            lines,
            more: 0,
            ask: None,
        };
        let fitted = fit(&live);
        assert!(fitted.len() <= LIMIT);
        let read: Live = serde_json::from_slice(&fitted).unwrap();
        assert_eq!(
            (read.lines[0].session.as_str(), read.lines.len() + read.more as usize),
            ("0", 4)
        );
        let huge = Live { server: "s".repeat(5000), ..live };
        assert!(fit(&huge).len() <= LIMIT);
    }
}
