//! Commandes « / » : demandées à un `claude` sans terminal, qui répond sans appeler le modèle et
//! sans écrire de journal. Sa réponse décrit aussi le compte : elle n'est ni gardée ni journalisée.

use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use relay_protocol::chat::ChatCommand;
use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

use crate::{launch, run};

const LIMIT: Duration = Duration::from_secs(20);
const REQUEST: &str = concat!(
    r#"{"type":"control_request","request_id":"relay","request":{"subtype":"initialize"}}"#,
    "\n"
);
/// Elles ouvrent un menu ou un écran dans le terminal.
const MENUS: [&str; 24] = [
    "add-dir",
    "agents",
    "bashes",
    "color",
    "config",
    "cost",
    "doctor",
    "effort",
    "export",
    "help",
    "hooks",
    "ide",
    "login",
    "logout",
    "mcp",
    "memory",
    "model",
    "output-style",
    "permissions",
    "plugin",
    "resume",
    "status",
    "theme",
    "usage",
];

/// `environment` choisit le compte, `cwd` les commandes du projet.
pub async fn list(
    program: &Path,
    cwd: &Path,
    environment: Option<(String, String)>,
) -> Option<Vec<ChatCommand>> {
    let args = [
        "-p",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--verbose",
        "--strict-mcp-config",
        "--no-session-persistence",
    ]
    .map(str::to_owned);
    let line = launch::program(&launch::login_shell(), program, &args);
    let (first, rest) = line.split_first()?;
    let mut command = run::command(first);
    command.args(rest).current_dir(cwd);
    run::forget_ai_session(&mut command);
    command.envs(environment);
    command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = command.spawn().ok()?;
    let mut stdin = child.stdin.take()?;
    let mut lines = BufReader::new(child.stdout.take()?).lines();
    let exchange = async {
        stdin.write_all(REQUEST.as_bytes()).await.ok()?;
        while let Some(line) = lines.next_line().await.ok()? {
            let message: Value = serde_json::from_str(&line).unwrap_or_default();
            if message["type"] == "control_response" {
                return Some(parse(&message["response"]["response"]["commands"]));
            }
        }
        None
    };
    // L'entrée reste ouverte jusqu'à la réponse ; le programme est tué en sortant.
    tokio::time::timeout(LIMIT, exchange).await.ok()?
}

fn parse(commands: &Value) -> Vec<ChatCommand> {
    let text = |value: &Value| value.as_str().filter(|text| !text.is_empty()).map(str::to_owned);
    let command = |command: &Value| {
        let name = text(&command["name"])?;
        // Les noms en `__` servent à l'outil lui-même.
        (!name.starts_with("__")).then(|| ChatCommand {
            description: text(&command["description"]),
            argument_hint: text(&command["argumentHint"]),
            terminal: MENUS.contains(&name.as_str()),
            name,
        })
    };
    commands.as_array().into_iter().flatten().filter_map(command).collect()
}
