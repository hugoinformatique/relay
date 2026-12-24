//! Flux d'un terminal sur WebSocket.
//!
//! Les données circulent en trames binaires, le contrôle en trames texte JSON.
//!
//! Trame binaire du serveur : `type (1 octet) | seq (u64 gros-boutiste) | octets`.
//! `seq` est la position du premier octet dans le flux de la session.
//! Pour un instantané, `seq` est la position à partir de laquelle le direct reprend.
//!
//! Trame binaire du client : octets bruts saisis, sans en-tête.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

pub const FRAME_OUTPUT: u8 = 1;
pub const FRAME_SNAPSHOT: u8 = 2;
pub const FRAME_HEADER_LEN: usize = 9;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMessage {
    /// Premier message. `resumed` : la suite exacte arrive, sans instantané.
    Hello {
        session_id: String,
        /// Change quand la numérotation repart de zéro. À renvoyer avec `since`.
        epoch: String,
        resumed: bool,
        cols: u16,
        rows: u16,
    },
    /// La prochaine trame binaire est un instantané : vider le terminal avant de l'écrire.
    Snapshot {
        cols: u16,
        rows: u16,
    },
    Resized {
        cols: u16,
        rows: u16,
    },
    /// La session est terminée ou interrompue. Le serveur ferme ensuite la connexion.
    Ended {
        interrupted: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMessage {
    Resize {
        cols: u16,
        rows: u16,
    },
    /// Couleurs du client, transmises aux programmes qui les demandent. Format `#rrggbb`.
    Theme {
        foreground: String,
        background: String,
    },
}

/// Assemble une trame binaire du serveur.
#[must_use]
pub fn encode_frame(kind: u8, seq: u64, data: &[u8]) -> Vec<u8> {
    let mut frame = Vec::with_capacity(FRAME_HEADER_LEN + data.len());
    frame.push(kind);
    frame.extend_from_slice(&seq.to_be_bytes());
    frame.extend_from_slice(data);
    frame
}

/// Décompose une trame binaire du serveur en `(type, seq, octets)`.
#[must_use]
pub fn decode_frame(frame: &[u8]) -> Option<(u8, u64, &[u8])> {
    let (head, data) = frame.split_at_checked(FRAME_HEADER_LEN)?;
    let (kind, seq) = head.split_first()?;
    Some((*kind, u64::from_be_bytes(seq.try_into().ok()?), data))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_round_trip() {
        let frame = encode_frame(FRAME_OUTPUT, 1 << 40, b"\x1b[1mabc");
        assert_eq!(decode_frame(&frame), Some((FRAME_OUTPUT, 1 << 40, &b"\x1b[1mabc"[..])));
        assert_eq!(decode_frame(&frame[..8]), None);
    }
}
