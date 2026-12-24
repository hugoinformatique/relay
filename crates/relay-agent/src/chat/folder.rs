//! Dossier à approuver au premier lancement d'un outil.
//!
//! Claude Code et Codex posent cette question avant tout hook et avant toute conversation : seul
//! l'écran la montre. Relay la lit, la présente dans le chat et répond au clavier, après avoir vérifié
//! que l'écran montre toujours la même chose.

use std::time::Duration;

use relay_protocol::chat::{ApprovalChoice, ChatReply, ChatRequest, ChoiceEffect, RequestContent};
use relay_protocol::sessions::SessionKind;
use relay_protocol::system::Topic;

use super::{Inner, closed, lock, tmux};
use crate::error::{ApiError, ApiResult};
use crate::sessions::Watched;
use crate::util::{now_ms, random_hex};

pub const ALWAYS: &str = "always";
const ALLOW: &str = "allow";
const DENY: &str = "deny";
/// Le temps que l'outil redessine la ligne choisie.
const REDRAW: Duration = Duration::from_millis(120);
const TRIES: usize = 5;

/// Lignes à descendre (ou à monter) pour atteindre l'accord.
fn steps(screen: &str) -> Option<isize> {
    let lines: Vec<&str> = screen.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
    // Le pied d'abord : une conversation qui cite cette question n'en a pas.
    let foot = lines.last()?.to_lowercase();
    if !(foot.contains("enter") && foot.contains("esc")) {
        return None;
    }
    let asked = lines.iter().rposition(|line| {
        let line = line.to_lowercase();
        line.starts_with("trust this folder?") || line.starts_with("do you trust")
    })?;
    let after = &lines[asked + 1..lines.len() - 1];
    let chosen = after.iter().position(|line| line.starts_with(['❯', '›']))?;
    let accepts = |line: &&str| {
        let label = line.trim_start_matches(['❯', '›', ' ']);
        let label =
            label.trim_start_matches(|c: char| c.is_ascii_digit()).trim_start_matches(['.', ' ']);
        let label = label.to_lowercase();
        ["yes, i trust", "yes, proceed", "yes, continue", "trust and continue"]
            .iter()
            .any(|words| label.starts_with(words))
    };
    let accepted = after.iter().position(accepts)?;
    Some(accepted.cast_signed() - chosen.cast_signed())
}

fn choice(id: &str, effect: ChoiceEffect) -> ApprovalChoice {
    ApprovalChoice { id: id.to_owned(), effect, scope: None }
}

fn request(info: &Watched) -> ChatRequest {
    ChatRequest {
        id: random_hex(8).unwrap_or_default(),
        at_ms: now_ms(),
        agent_id: None,
        content: RequestContent::Folder {
            path: info.cwd.to_string_lossy().into_owned(),
            choices: vec![
                choice(ALLOW, ChoiceEffect::AllowOnce),
                choice(ALWAYS, ChoiceEffect::AllowAlways),
                choice(DENY, ChoiceEffect::Deny),
            ],
        },
    }
}

/// La question ne vient qu'au démarrage, avant que l'outil ait dit quoi que ce soit.
fn opening(info: &Watched) -> bool {
    let silent = match info.kind {
        SessionKind::Claude => !info.started,
        SessionKind::Codex => info.conversation_id.is_none(),
        SessionKind::Shell | SessionKind::Assistant => false,
    };
    silent && info.hub.is_some() && !info.quit
}

impl Inner {
    /// Dossier que cette session demande d'approuver.
    pub(super) fn folder(&self, session: &str) -> Option<ChatRequest> {
        lock(&self.folders).get(session).cloned()
    }

    fn set_folder(&self, session: &str, asked: Option<ChatRequest>) {
        let waiting = asked.is_some();
        let before = {
            let mut folders = lock(&self.folders);
            match asked {
                Some(asked) => folders.insert(session.to_owned(), asked),
                None => folders.remove(session),
            }
        };
        if waiting || before.is_some() {
            self.sessions.set_waiting(session, waiting);
            self.events.changed(Topic::Chat, Some(session.to_owned()));
        }
    }

    async fn capture(&self, session: &str) -> Option<String> {
        let target = format!("={session}:");
        tmux(self.sessions.tmux()?, &["capture-pane", "-p", "-t", &target]).await
    }

    /// Cherche la question sur les écrans des sessions qui démarrent.
    pub(super) async fn watch_folders(&self) {
        for session in self.sessions.list() {
            let info = self.sessions.watched(&session.id);
            let asked = match info.as_ref().filter(|info| opening(info)) {
                Some(_) => self.capture(&session.id).await.and_then(|screen| steps(&screen)),
                None => None,
            };
            let known = self.folder(&session.id).is_some();
            let Some(info) = info.filter(|_| asked.is_some()) else {
                self.set_folder(&session.id, None);
                continue;
            };
            if self.config.get().trust_folders && self.approve(&session.id).await.is_ok() {
                self.set_folder(&session.id, None);
            } else if !known {
                self.set_folder(&session.id, Some(request(&info)));
            }
        }
        let listed: Vec<String> = self.sessions.list().into_iter().map(|one| one.id).collect();
        lock(&self.folders).retain(|session, _| listed.contains(session));
    }

    /// Choisit l'accord à l'écran, puis valide. Entrée ne part que si la bonne ligne est choisie.
    async fn approve(&self, session: &str) -> ApiResult<()> {
        let _turn = self.sending.lock().await;
        for _ in 0..TRIES {
            let screen = self.capture(session).await.ok_or_else(closed)?;
            let steps = steps(&screen).ok_or_else(closed)?;
            if steps == 0 {
                return self.press(session, "Enter").await;
            }
            self.press(session, if steps > 0 { "Down" } else { "Up" }).await?;
            tokio::time::sleep(REDRAW).await;
        }
        Err(ApiError::internal("the folder could not be approved", "the choice did not move"))
    }

    async fn press(&self, session: &str, key: &str) -> ApiResult<()> {
        let failed = || ApiError::internal("the answer could not be sent", "tmux");
        let server = self.sessions.tmux().ok_or_else(failed)?;
        tmux(server, &["send-keys", "-t", &format!("={session}:"), key])
            .await
            .ok_or_else(failed)?;
        Ok(())
    }

    pub(super) async fn reply_folder(
        &self,
        session: &str,
        info: &Watched,
        reply: ChatReply,
    ) -> ApiResult<()> {
        let ChatReply::Choice { id, .. } = reply else {
            return Err(ApiError::invalid("invalid_reply", "this reply does not fit the request"));
        };
        match id.as_str() {
            ALLOW | ALWAYS => {
                self.approve(session).await?;
                if id == ALWAYS {
                    self.config
                        .update(|settings| settings.trust_folders = true)
                        .map_err(|error| ApiError::internal("cannot save the settings", error))?;
                }
            }
            DENY => {
                let screen = self.capture(session).await.ok_or_else(closed)?;
                steps(&screen).ok_or_else(closed)?;
                // Échap ramènerait Codex à son accueil, sans quitter.
                let key = if info.kind == SessionKind::Codex { "C-c" } else { "Escape" };
                self.press(session, key).await?;
            }
            _ => return Err(ApiError::invalid("invalid_reply", "unknown choice")),
        }
        self.set_folder(session, None);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::steps;

    /// Écrans relevés sur Claude Code 2.1.357 et Codex 0.180.0.
    const CLAUDE: &str = "\
 Trust this folder?
 /home/camille/atelier-velo
 Files here can run code without asking. Learn more

 ❯ No, exit
   Yes, I trust this folder

 enter to confirm · esc to cancel
";
    const CODEX: &str = "\
  Folder access
  /home/camille/atelier-velo

  Trust this folder? Codex can read, edit, and run files here, subject to your permission settings.
  Your trust decision will be saved.

› 1. Trust and continue
  2. Back to Agent Command Center

  enter continue · esc back · ^c quit
";

    #[test]
    fn the_way_to_the_agreement_is_read_on_screen() {
        assert_eq!(steps(CLAUDE), Some(1));
        assert_eq!(steps(CODEX), Some(0));
        let moved = CLAUDE.replace("❯ No, exit", "  No, exit").replace("  Yes, I", "❯ Yes, I");
        assert_eq!(steps(&moved), Some(0));
        let older = "Do you trust the files in this folder?\n❯ 2. No, exit\n  1. Yes, proceed\n\
                     Enter to confirm · Esc to exit";
        assert_eq!(steps(older), Some(1));
    }

    #[test]
    fn nothing_is_approved_when_the_screen_says_something_else() {
        // Une conversation qui cite la question, un autre dialogue, une réponse inconnue.
        assert_eq!(steps(&format!("{CLAUDE}\n> \n  ? for shortcuts")), None);
        assert_eq!(
            steps("Use this MCP server?\n❯ Yes\n  No\nenter to confirm · esc to cancel"),
            None
        );
        assert_eq!(steps(&CLAUDE.replace("Yes, I trust this folder", "Maybe later")), None);
        assert_eq!(steps(""), None);
    }
}
