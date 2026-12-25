//! `relay-agent hook` : passe à l'agent ce que Claude Code annonce, et rend sa décision.
//!
//! La commande ne doit jamais gêner la session : sans agent, ou au moindre imprévu, elle se tait et
//! sort avec le code 0. Tout est synchrone, sans moteur asynchrone, pour démarrer vite.

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::paths::Paths;
use crate::usage::SESSION_VARIABLE;
use crate::util::random_hex;

pub const ROUTE: &str = "/admin/hook";
/// Une écriture entière (`Write`) voyage dans la demande d'autorisation.
pub const MAX_INPUT: usize = 16 * 1024 * 1024;
/// Événement dont la réponse décide quelque chose : lui seul attend.
pub const PERMISSION: &str = "PermissionRequest";
const SHORT: Duration = Duration::from_secs(2);
/// Temps laissé à l'agent pour revenir d'un redémarrage.
const RETURN_LIMIT: Duration = Duration::from_secs(300);
const RETRY: Duration = Duration::from_millis(500);

#[derive(Debug, Serialize, Deserialize)]
pub struct HookCall {
    pub session: String,
    /// Le même d'une tentative à l'autre : il identifie la demande.
    pub id: String,
    /// Nouvelle tentative après la perte de l'agent.
    pub retry: bool,
    pub input: Value,
}

pub fn run() {
    // L'entrée est lue d'abord : l'outil ne doit pas écrire dans un tube fermé.
    let mut input = Vec::new();
    if std::io::stdin().take(MAX_INPUT as u64).read_to_end(&mut input).is_err() {
        return;
    }
    let Ok(session) = std::env::var(SESSION_VARIABLE) else { return };
    let Ok(paths) = Paths::from_env() else { return };
    let Ok(input) = serde_json::from_slice::<Value>(&input) else { return };
    let waits = input["hook_event_name"] == PERMISSION;
    let Ok(id) = random_hex(8) else { return };
    let mut call = HookCall { session, id, retry: false, input };
    let socket = paths.admin_socket();
    let mut lost: Option<Instant> = None;
    loop {
        match UnixStream::connect(&socket) {
            Ok(stream) => {
                if let Some(answer) = exchange(stream, &call, waits) {
                    let _ = std::io::stdout().write_all(&answer);
                    return;
                }
                if !waits {
                    return;
                }
                lost = Some(Instant::now());
                call.retry = true;
            }
            // Jamais joint : l'agent est arrêté, la question reste dans le terminal.
            Err(_) if lost.is_none_or(|since| since.elapsed() > RETURN_LIMIT) => return,
            Err(_) => {}
        }
        std::thread::sleep(RETRY);
    }
}

/// Corps d'une réponse complète. `None` si la liaison a été perdue avant.
fn exchange(stream: UnixStream, call: &HookCall, waits: bool) -> Option<Vec<u8>> {
    stream.set_write_timeout(Some(SHORT)).ok()?;
    stream.set_read_timeout((!waits).then_some(SHORT)).ok()?;
    post(stream, ROUTE, &serde_json::to_vec(call).ok()?)
}

/// Envoie du JSON à l'agent par sa socket locale. `None` si la liaison a été perdue avant la fin de
/// la réponse ; vide si l'agent a refusé.
pub fn post(mut stream: UnixStream, route: &str, body: &[u8]) -> Option<Vec<u8>> {
    let head = format!(
        "POST {route} HTTP/1.1\r\nhost: relay\r\nconnection: close\r\n\
         content-type: application/json\r\ncontent-length: {}\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes()).ok()?;
    stream.write_all(body).ok()?;
    let mut answer = Vec::new();
    stream.read_to_end(&mut answer).ok()?;
    parse(&answer)
}

fn parse(answer: &[u8]) -> Option<Vec<u8>> {
    let end = answer.windows(4).position(|window| window == b"\r\n\r\n")?;
    let head = std::str::from_utf8(&answer[..end]).ok()?.to_ascii_lowercase();
    let body = &answer[end + 4..];
    if !head.starts_with("http/1.1 200") {
        // Refus ou rien à dire : insister n'y changerait rien.
        return Some(Vec::new());
    }
    let length = head.lines().find_map(|line| line.strip_prefix("content-length:"));
    let length = length.and_then(|length| length.trim().parse::<usize>().ok());
    (length.is_none_or(|length| body.len() == length)).then(|| body.to_vec())
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn only_a_complete_answer_counts() {
        let whole = b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\n{}";
        assert_eq!(parse(whole).as_deref(), Some(&b"{}"[..]));
        assert_eq!(parse(b"HTTP/1.1 204 No Content\r\n\r\n").as_deref(), Some(&b""[..]));
        assert_eq!(parse(&whole[..whole.len() - 1]), None);
        assert_eq!(parse(b""), None);
    }
}
