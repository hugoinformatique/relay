//! État réel des serveurs MCP, demandé à la CLI de chaque compte. Leurs adresses et leurs arguments,
//! qui peuvent contenir un secret, ne quittent pas l'agent.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use futures_util::future::join_all;
use relay_protocol::aiconfig::{McpCheck, McpHealth, McpState};
use relay_protocol::tools::ToolId;
use serde::Deserialize;

use crate::accounts::AccountRef;
use crate::util::now_ms;
use crate::{run, tools};

const LIMIT: Duration = Duration::from_secs(90);
/// Vérifier démarre les serveurs locaux : pas à chaque affichage.
const MAX_AGE_MS: i64 = 10 * 60 * 1000;

#[derive(Debug, Default)]
pub struct Checks {
    last: Mutex<McpCheck>,
    /// Demandée pendant une vérification : son résultat datera d'avant la demande.
    again: AtomicBool,
}

impl Checks {
    pub fn get(&self) -> McpCheck {
        self.last.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Réserve la prochaine vérification. Faux si une autre est en cours, ou si la dernière suffit.
    pub fn begin(&self, force: bool) -> bool {
        let mut check = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        if check.checking && force {
            self.again.store(true, Ordering::Relaxed);
        }
        let fresh = check.checked_at_ms.is_some_and(|at| now_ms() - at < MAX_AGE_MS);
        if check.checking || (fresh && !force) {
            return false;
        }
        check.checking = true;
        true
    }

    /// Range le résultat. Vrai s'il faut recommencer aussitôt.
    pub fn finish(&self, servers: Vec<McpHealth>) -> bool {
        let mut check = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        let checking = self.again.swap(false, Ordering::Relaxed);
        *check = McpCheck { checking, checked_at_ms: Some(now_ms()), servers };
        checking
    }
}

pub async fn check(accounts: &[AccountRef], home: &Path) -> Vec<McpHealth> {
    let asked = accounts.iter().map(|account| ask(account, home));
    join_all(asked).await.into_iter().flatten().collect()
}

async fn ask(account: &AccountRef, home: &Path) -> Vec<McpHealth> {
    let Some(found) = tools::find(account.tool, home) else { return Vec::new() };
    let mut command = run::command(&found.path);
    run::forget_ai_session(&mut command);
    command.envs(account.environment()).current_dir(home).args(["mcp", "list"]);
    if account.tool == ToolId::Codex {
        command.arg("--json");
    }
    let Ok(output) = run::capture(&mut command, LIMIT).await else { return Vec::new() };
    let states = match account.tool {
        ToolId::Claude => parse_claude(&output.text()),
        ToolId::Codex => parse_codex(&output.stdout),
    };
    let described = states.into_iter().map(|(name, state)| McpHealth {
        tool: account.tool,
        account_id: account.id.clone(),
        name,
        state,
    });
    described.collect()
}

/// `nom: adresse ou commande - ✔ Connected`. La commande peut elle-même contenir ` - `.
fn parse_claude(text: &str) -> Vec<(String, McpState)> {
    const MARKS: [(&str, McpState); 5] = [
        (" - ✔ ", McpState::Connected),
        (" - ! ", McpState::NeedsLogin),
        (" - ✘ ", McpState::Failed),
        (" - ⏸ ", McpState::Pending),
        (" - - ", McpState::Unknown),
    ];
    let line = |line: &str| {
        let (name, rest) = line.split_once(": ")?;
        let marks = MARKS.iter().filter_map(|(mark, state)| Some((rest.rfind(mark)?, *state)));
        let (_, state) = marks.max_by_key(|(at, _)| *at)?;
        Some((name.to_owned(), state))
    };
    text.lines().filter_map(line).collect()
}

fn parse_codex(json: &[u8]) -> Vec<(String, McpState)> {
    #[derive(Deserialize)]
    struct Server {
        name: String,
        enabled: bool,
        auth_status: Option<String>,
    }
    let servers = serde_json::from_slice::<Vec<Server>>(json).unwrap_or_default();
    let state = |server: &Server| match server.auth_status.as_deref() {
        _ if !server.enabled => McpState::Disabled,
        Some("not_logged_in") => McpState::NeedsLogin,
        Some("bearer_token" | "o_auth" | "oauth") => McpState::SignedIn,
        _ => McpState::Unknown,
    };
    servers.into_iter().map(|server| (server.name.clone(), state(&server))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claude_states() {
        // Relevé avec Claude Code 2.1.357.
        let text = "Checking MCP server health…\n\n\
            claude.ai Gmail: https://gmail.example/mcp - ✔ Connected\n\
            plugin:vercel:vercel: https://mcp.example (HTTP) - ! Needs authentication\n\
            injoignable: https://mcp.invalid/mcp (HTTP) - ✘ Failed to connect — a - b\n\
            projet: npx outil - ⏸ Pending approval\n\
            echo: /bin/echo a - b - - Not checked (folder not trusted; run `claude` here)\n";
        let expected = [
            ("claude.ai Gmail", McpState::Connected),
            ("plugin:vercel:vercel", McpState::NeedsLogin),
            ("injoignable", McpState::Failed),
            ("projet", McpState::Pending),
            ("echo", McpState::Unknown),
        ];
        assert_eq!(parse_claude(text), expected.map(|(name, state)| (name.to_owned(), state)));
        assert!(parse_claude("No MCP servers configured. Use `claude mcp add`").is_empty());
    }

    #[test]
    fn codex_states() {
        // Relevé avec Codex 0.180.0.
        let json = br#"[
            {"name":"a","enabled":true,"auth_status":"not_logged_in"},
            {"name":"b","enabled":true,"auth_status":"bearer_token"},
            {"name":"c","enabled":true,"auth_status":"unsupported"},
            {"name":"d","enabled":false,"auth_status":"unsupported"}]"#;
        let states: Vec<_> = parse_codex(json).into_iter().map(|(_, state)| state).collect();
        let expected =
            [McpState::NeedsLogin, McpState::SignedIn, McpState::Unknown, McpState::Disabled];
        assert_eq!(states, expected);
    }

    #[test]
    fn a_recent_check_is_enough_unless_forced() {
        let checks = Checks::default();
        assert!(checks.begin(false));
        assert!(!checks.begin(false));
        assert!(!checks.finish(Vec::new()));
        assert!(!checks.begin(false));
        assert!(checks.begin(true));
    }

    #[test]
    fn a_check_asked_during_another_one_is_not_lost() {
        let checks = Checks::default();
        assert!(checks.begin(true));
        assert!(!checks.begin(true));
        assert!(checks.finish(Vec::new()));
        assert!(checks.get().checking);
        assert!(!checks.finish(Vec::new()));
        assert!(!checks.get().checking);
    }
}
