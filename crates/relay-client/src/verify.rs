//! Dernière étape de la configuration : un vrai terminal est coupé puis repris, et le résultat comparé.

use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use hyper::Method;
use relay_protocol::stream::{FRAME_SNAPSHOT, ServerMessage, decode_frame};
use serde_json::json;
use tokio_tungstenite::tungstenite::Message;

use crate::failure::{Failure, Outcome};
use crate::link::{Link, Socket};

const LIMIT: Duration = Duration::from_secs(15);
const LINES: usize = 40;

pub const STEPS: [&str; 4] = ["open", "write", "cut", "resume"];

struct Probe {
    socket: Socket,
    epoch: String,
    resumed: bool,
    position: u64,
    text: Vec<u8>,
}

impl Probe {
    async fn open(link: &Link, session: &str, query: &str) -> Outcome<Self> {
        let mut socket = link.socket(&format!("/v1/sessions/{session}/stream{query}")).await?;
        while let Some(Ok(message)) = socket.next().await {
            let Message::Text(text) = message else { continue };
            if let Ok(ServerMessage::Hello { epoch, resumed, .. }) = serde_json::from_str(&text) {
                return Ok(Self { socket, epoch, resumed, position: 0, text: Vec::new() });
            }
        }
        Err(Failure::new("agent_unreachable"))
    }

    async fn receive(&mut self) -> Outcome<()> {
        loop {
            let message = self.socket.next().await;
            let Some(Ok(message)) = message else { return Err(Failure::new("verify_cut")) };
            let Message::Binary(frame) = message else { continue };
            let Some((kind, seq, data)) = decode_frame(&frame) else { continue };
            self.position = if kind == FRAME_SNAPSHOT { seq } else { seq + data.len() as u64 };
            self.text.extend_from_slice(data);
            return Ok(());
        }
    }

    async fn until(&mut self, needle: &str) -> Outcome<()> {
        let reading = async {
            while !self.text.windows(needle.len()).any(|part| part == needle.as_bytes()) {
                self.receive().await?;
            }
            Ok(())
        };
        tokio::time::timeout(LIMIT, reading).await.unwrap_or(Err(Failure::new("verify_timeout")))
    }
}

/// `progress` reçoit chaque étape réussie.
pub async fn run(link: &Link, progress: impl Fn(&'static str)) -> Outcome<()> {
    let request = json!({ "kind": "shell", "name": "Relay", "cols": 80, "rows": 24 });
    let session = link.request(Method::POST, "/v1/sessions", Some(&request)).await?;
    let id = session["id"].as_str().ok_or(Failure::new("invalid_response"))?.to_owned();
    let result = exercise(link, &id, &progress).await;
    let closed = link.request(Method::DELETE, &format!("/v1/sessions/{id}"), None).await;
    result.and(closed.map(drop))
}

async fn exercise(link: &Link, id: &str, progress: &impl Fn(&'static str)) -> Outcome<()> {
    let mut first = Probe::open(link, id, "?cols=80&rows=24").await?;
    // L'écran de départ d'abord : photographié après la commande, il en ferait partie.
    let screen = tokio::time::timeout(LIMIT, first.receive()).await;
    screen.unwrap_or(Err(Failure::new("verify_timeout")))?;
    progress("open");
    // `sh` partout, quel que soit le shell du compte. La marque est coupée en deux dans la commande :
    // la retrouver entière prouve l'exécution.
    let command = format!(
        "sh -c 'sleep 1; i=0; while [ $i -lt {LINES} ]; do i=$((i+1)); echo relay-$i; \
         [ $i -eq 5 ] && sleep 1; done; echo relay-fi\"\"n'\r"
    );
    let sent = first.socket.send(Message::Binary(command.into_bytes().into())).await;
    sent.map_err(|_| Failure::new("verify_cut"))?;
    first.until("relay-5\r\n").await?;
    progress("write");
    let (epoch, position) = (first.epoch.clone(), first.position);
    let mut text = std::mem::take(&mut first.text);
    // Coupure sèche, pendant que le programme continue d'écrire.
    drop(first);
    tokio::time::sleep(Duration::from_millis(1500)).await;
    progress("cut");

    let query = format!("?since={position}&epoch={epoch}");
    let mut second = Probe::open(link, id, &query).await?;
    if !second.resumed {
        return Err(Failure::new("verify_not_resumed"));
    }
    second.until("relay-fin\r\n").await?;
    text.extend_from_slice(&second.text);
    let text = String::from_utf8_lossy(&text);
    if !numbers(&text).eq(1..=LINES) {
        return Err(Failure::new("verify_mismatch"));
    }
    progress("resume");
    Ok(())
}

/// Numéros reçus, dans l'ordre. Selon le shell, des séquences de contrôle précèdent la première ligne,
/// avec ou sans retour chariot.
fn numbers(text: &str) -> impl Iterator<Item = usize> {
    text.split(['\r', '\n']).filter_map(|line| line.rsplit_once("relay-")?.1.parse().ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shell_decorations_are_ignored() {
        let text = "$ sh -c 'echo relay-$i'\r\n\u{1b}[?2004l\rrelay-1\r\nrelay-2\r\nrelay-fin\r\n";
        assert!(numbers(text).eq([1, 2]));
        // Curseur replacé par un instantané, marque de commande de fish.
        for before in ["\u{1b}[0m\u{1b}[3;1H", "\u{1b}]133;C;cmdline_url=echo%20relay-%24i\u{7}"] {
            assert!(numbers(&format!("{before}relay-1\r\nrelay-2\r\n")).eq([1, 2]));
        }
        // Une ligne perdue ou répétée se voit toujours.
        assert!(!numbers("relay-1\r\nrelay-3\r\n").eq(1..=3));
        assert!(!numbers("relay-1\r\nrelay-1\r\nrelay-2\r\n").eq(1..=2));
    }
}
