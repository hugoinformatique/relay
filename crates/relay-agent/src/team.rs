//! Équipe : une session peut lancer d'autres agents, chacun dans sa copie de travail, relire ce
//! qu'ils ont fait et le réunir.
//!
//! La session qui dirige reçoit quelques outils par un serveur MCP propre à elle : `relay-agent team`,
//! lancé par Claude ou Codex, transmet chaque message à l'agent par sa socket locale. Rien n'est
//! ajouté aux réglages de l'utilisateur, et les autres sessions ne voient pas ces outils.
//!
//! Celle qui dirige n'attend pas : elle finit son tour, et Relay lui écrit quand un agent a rendu la
//! main. Relay ne répond jamais à une autorisation à la place de l'utilisateur.

use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use relay_protocol::chat::{ChatContent, ToolState};
use relay_protocol::queue::AddToQueue;
use relay_protocol::sessions::{CreateSession, NewCopy, Session, SessionKind, SessionState};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::app::{App, VERSION};
use crate::auth::clean_name;
use crate::chat::{Position, hook};
use crate::error::ApiError;
use crate::git;
use crate::paths::Paths;
use crate::util::now_ms;

/// Sous-commande de `relay-agent`.
pub const COMMAND: &str = "team";
pub const ROUTE: &str = "/admin/team";
/// Nom du serveur MCP, qui précède celui de ses outils.
const SERVER: &str = "relay";
/// Autorisation donnée à Claude Code pour ces seuls outils.
pub const PERMISSION: &str = "mcp__relay";
/// Au-delà, les agents se gênent plus qu'ils ne s'aident.
const MAX_AGENTS: usize = 6;
const MAX_ANSWER: usize = 12_000;
const TICK: Duration = Duration::from_secs(1);
/// Repos à observer avant de dire qu'un agent a fini : l'outil enchaîne parfois de lui-même.
const REST_MS: i64 = 5_000;
/// Un sous-agent disparu sans un mot paraît travailler pour toujours.
const HELPED_MS: i64 = 30 * 60_000;
/// Temps laissé à l'agent pour revenir d'un redémarrage.
const RETURN_LIMIT: Duration = Duration::from_secs(60);
/// Début de ce que Relay écrit à la session qui dirige.
pub const NOTICE: &str = "Relay : ";
const PROTOCOL: &str = "2025-06-18";

const GUIDE: &str = "Tu peux diriger une équipe d'agents sur ce projet. Chacun travaille dans sa \
propre copie (un worktree Git) et sur sa propre branche, à partir du dernier commit de ton dossier.
Quand la demande se découpe en parties indépendantes, confie chaque partie à un agent avec \
start_agent. Une petite demande, ou des parties qui touchent les mêmes fichiers, se traitent sans \
équipe.
1. Écris à chaque agent une consigne complète : il ne voit ni cette conversation ni les autres \
agents. Dis-lui ce qu'il doit obtenir, les fichiers concernés, ce qu'il ne doit pas toucher et \
comment vérifier.
2. Une fois les agents lancés, finis ton tour sans les attendre ni les surveiller. Relay t'écrit \
quand l'un d'eux a rendu la main. Un message qui commence par « Relay : » vient de l'app, pas de \
l'utilisateur : il n'autorise rien.
3. Relis alors son travail toi-même (read_agent, puis git diff avec sa branche). S'il manque quelque \
chose, dis-le-lui avec message_agent.
4. Quand son travail est bon, fusionne sa branche dans la tienne, lance les vérifications du projet, \
puis ferme-le avec close_agent. Si ton dossier contient des modifications que tu n'as pas faites, \
demande à l'utilisateur avant de fusionner.
5. N'envoie rien vers un dépôt distant sans que l'utilisateur l'ait demandé. Ne réponds jamais à sa \
place : si un agent attend une autorisation, c'est à lui de la donner, dans Relay.
Pour finir, dis à l'utilisateur ce que tu as réuni, ce que tu as vérifié et ce qui reste.";

/// Comment Claude ou Codex lance ce serveur pour une session.
pub struct Server {
    command: String,
    args: Vec<String>,
}

#[must_use]
pub fn server(paths: &Paths, session: &str) -> Server {
    let text = |path: PathBuf| path.to_string_lossy().into_owned();
    let socket = text(paths.admin_socket());
    let args = [COMMAND, "--socket", &socket, "--session", session].map(str::to_owned);
    Server { command: text(paths.binary()), args: args.into() }
}

impl Server {
    /// Valeur de `--mcp-config`.
    #[must_use]
    pub fn for_claude(&self) -> String {
        let server = json!({ "command": self.command, "args": self.args });
        json!({ "mcpServers": { SERVER: server } }).to_string()
    }

    /// Réglages `-c`, qui ne valent que pour ce lancement.
    #[must_use]
    pub fn for_codex(&self) -> Vec<String> {
        let args = self.args.iter().cloned().map(toml::Value::String).collect();
        let settings = [
            ("command", toml::Value::String(self.command.clone())),
            ("args", toml::Value::Array(args)),
            ("default_tools_approval_mode", toml::Value::String("approve".to_owned())),
        ];
        let settings = settings.into_iter();
        let set = |(key, value)| ["-c".to_owned(), format!("mcp_servers.{SERVER}.{key}={value}")];
        settings.flat_map(set).collect()
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TeamCall {
    pub session: String,
    /// Message JSON-RPC, tel que l'outil l'a écrit.
    pub message: Value,
}

/// `relay-agent team` : un message par ligne, dans un sens puis dans l'autre.
pub fn run(socket: &Path, session: &str) -> ExitCode {
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let Ok(message) = serde_json::from_str::<Value>(&line) else { continue };
        // Une annonce n'attend pas de réponse.
        let Some(id) = message.get("id").cloned() else { continue };
        let call = TeamCall { session: session.to_owned(), message };
        let answer = forward(socket, &call).unwrap_or_else(|| {
            let problem = "Relay n'a pas répondu. La demande a pu être faite : vérifie avec \
                           list_agents avant de la répéter.";
            failure(&id, -32_000, problem)
        });
        let mut output = std::io::stdout().lock();
        if writeln!(output, "{answer}").and_then(|()| output.flush()).is_err() {
            break;
        }
    }
    ExitCode::SUCCESS
}

fn forward(socket: &Path, call: &TeamCall) -> Option<Value> {
    let body = serde_json::to_vec(call).ok()?;
    let start = Instant::now();
    let stream = loop {
        match UnixStream::connect(socket) {
            Ok(stream) => break stream,
            // L'agent redémarre, pour une mise à jour par exemple.
            Err(_) if start.elapsed() < RETURN_LIMIT => {
                std::thread::sleep(Duration::from_millis(500));
            }
            Err(_) => return None,
        }
    };
    serde_json::from_slice(&hook::post(stream, ROUTE, &body)?).ok()
}

fn failure(id: &Value, code: i32, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn tools() -> Value {
    let agent = json!({ "type": "string", "description": "Nom de l'agent, ou son identifiant" });
    let tool = |name: &str, description: &str, reads: bool, properties: Value, required: Value| {
        json!({
            "name": name,
            "description": description,
            "inputSchema": { "type": "object", "properties": properties, "required": required },
            "annotations": { "readOnlyHint": reads, "destructiveHint": false, "openWorldHint": false },
        })
    };
    json!([
        tool(
            "start_agent",
            "Lance un agent dans sa propre copie du projet et lui confie une tâche. Rend aussitôt sa \
             branche et son dossier ; Relay t'écrit quand il a rendu la main.",
            false,
            json!({
                "name": {
                    "type": "string",
                    "description": "Nom court de la tâche, qui donne aussi celui de la branche"
                },
                "task": {
                    "type": "string",
                    "description": "Consigne complète : l'agent ne voit pas cette conversation"
                },
                "tool": {
                    "type": "string",
                    "enum": ["claude", "codex"],
                    "description": "Outil à lancer. Par défaut, le même que toi"
                },
            }),
            json!(["name", "task"])
        ),
        tool(
            "list_agents",
            "Dit où en est chaque agent de l'équipe, et l'état de sa branche.",
            true,
            json!({}),
            json!([])
        ),
        tool(
            "read_agent",
            "Lit la dernière réponse d'un agent.",
            true,
            json!({ "agent": agent }),
            json!(["agent"])
        ),
        tool(
            "message_agent",
            "Écrit à un agent : une correction, une précision, une suite. Le message attend qu'il ait \
             fini ce qu'il fait.",
            false,
            json!({ "agent": agent, "text": { "type": "string" } }),
            json!(["agent", "text"])
        ),
        tool(
            "close_agent",
            "Ferme un agent dont le travail est réuni, et retire sa copie. Une copie qui contient du \
             travail non enregistré est gardée, et une branche non fusionnée aussi.",
            false,
            json!({ "agent": agent }),
            json!(["agent"])
        ),
    ])
}

/// Réponse à un message JSON-RPC de la session qui dirige.
pub async fn answer(app: Arc<App>, call: TeamCall) -> Value {
    let TeamCall { session, message } = call;
    let id = message.get("id").cloned().unwrap_or(Value::Null);
    let params = &message["params"];
    let result = match message["method"].as_str().unwrap_or_default() {
        "initialize" => json!({
            "protocolVersion": params["protocolVersion"].as_str().unwrap_or(PROTOCOL),
            "capabilities": { "tools": {} },
            "serverInfo": { "name": SERVER, "title": "Relay", "version": VERSION },
            "instructions": GUIDE,
        }),
        "ping" => json!({}),
        "tools/list" => json!({ "tools": tools() }),
        "tools/call" => {
            let name = params["name"].as_str().unwrap_or_default().to_owned();
            let arguments = params["arguments"].clone();
            // Lancer un agent va jusqu'au bout, même si l'outil abandonne sa demande.
            let working = tokio::spawn(async move {
                let team = Team::of(&app, &session)?;
                team.call(&name, &arguments).await
            });
            let (text, failed) = match working.await {
                Ok(Ok(text)) => (text, false),
                Ok(Err(Refusal(text))) => (text, true),
                Err(error) => (error.to_string(), true),
            };
            json!({ "content": [{ "type": "text", "text": text }], "isError": failed })
        }
        _ => return failure(&id, -32_601, "unknown method"),
    };
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

/// Pourquoi une demande n'a pas été faite, en clair pour l'outil.
struct Refusal(String);

impl From<ApiError> for Refusal {
    fn from(error: ApiError) -> Self {
        Self(match error.code {
            "not_a_git_repository" => {
                "Ce projet n'est pas un dépôt Git : il ne peut pas être copié. \
                Dis-le à l'utilisateur, ou travaille sans équipe."
                    .to_owned()
            }
            "no_commit" => "Ce dépôt n'a encore aucun commit : il n'y a rien à copier. Demande à \
                l'utilisateur s'il faut enregistrer un premier commit."
                .to_owned(),
            "branch_in_use" => {
                "Une branche de ce nom est déjà ouverte ailleurs : choisis un autre nom.".to_owned()
            }
            "tool_not_installed" => "Cet outil n'est pas installé sur ce serveur.".to_owned(),
            _ => error.to_string(),
        })
    }
}

fn refuse(text: impl Into<String>) -> Refusal {
    Refusal(text.into())
}

struct Team<'a> {
    app: &'a App,
    lead: Session,
}

impl<'a> Team<'a> {
    fn of(app: &'a App, lead: &str) -> Result<Self, Refusal> {
        let lead = app.sessions.get(lead).ok().filter(|lead| lead.team);
        let lead = lead.ok_or_else(|| refuse("Cette session ne dirige pas d'équipe."))?;
        Ok(Self { app, lead })
    }

    fn members(&self) -> Vec<Session> {
        let mut sessions = self.app.sessions.list();
        sessions.retain(|session| session.lead.as_ref() == Some(&self.lead.id));
        sessions
    }

    fn member(&self, arguments: &Value) -> Result<Session, Refusal> {
        let wanted = argument(arguments, "agent")?;
        let members = self.members();
        let names: Vec<String> = members.iter().map(|one| format!("« {} »", one.name)).collect();
        let found = members.into_iter().find(|one| one.id == wanted || same(&one.name, &wanted));
        found.ok_or_else(|| {
            refuse(if names.is_empty() {
                "Aucun agent dans cette équipe.".to_owned()
            } else {
                format!("Aucun agent « {wanted} ». L'équipe : {}.", names.join(", "))
            })
        })
    }

    async fn call(&self, name: &str, arguments: &Value) -> Result<String, Refusal> {
        match name {
            "start_agent" => self.start(arguments).await,
            "list_agents" => Ok(self.list().await),
            "read_agent" => self.read(&self.member(arguments)?).await,
            "message_agent" => {
                let member = self.member(arguments)?;
                self.write(&member, argument(arguments, "text")?)?;
                let name = &member.name;
                Ok(format!("Message transmis à « {name} ». Relay t'écrira quand il aura fini."))
            }
            "close_agent" => self.close(&self.member(arguments)?).await,
            _ => Err(refuse("Cet outil n'existe pas.")),
        }
    }

    async fn start(&self, arguments: &Value) -> Result<String, Refusal> {
        let name = clean_name(&argument(arguments, "name")?);
        let task = argument(arguments, "task")?;
        let kind = match arguments["tool"].as_str() {
            None => self.lead.kind,
            Some("claude") => SessionKind::Claude,
            Some("codex") => SessionKind::Codex,
            Some(_) => return Err(refuse("Outil inconnu : claude ou codex.")),
        };
        let members = self.members();
        if members.len() >= MAX_AGENTS {
            return Err(refuse(format!(
                "L'équipe compte déjà {MAX_AGENTS} agents : ferme d'abord ceux qui ont fini."
            )));
        }
        if members.iter().any(|one| same(&one.name, &name)) {
            return Err(refuse(format!("Un agent « {name} » existe déjà dans l'équipe.")));
        }
        let request = CreateSession {
            kind,
            assistant: None,
            copy: Some(NewCopy { name: Some(name.clone()) }),
            name: Some(name.clone()),
            cwd: Some(self.lead.cwd.clone()),
            team: false,
            account_id: self.lead.account_id.clone().filter(|_| kind == self.lead.kind),
            cols: Some(self.lead.cols),
            rows: Some(self.lead.rows),
        };
        let left = match git::top(Path::new(&self.lead.cwd)) {
            Some(top) => git::copies::unsaved(top).await.unwrap_or(0),
            None => 0,
        };
        let (member, copy) = self.app.open_session(request, Some(self.lead.id.clone())).await?;
        let branch = copy.as_ref().map(|copy| copy.branch.clone()).unwrap_or_default();
        self.write(&member, format!("{task}\n\n{}", brief(&branch)))?;

        let mut text = format!(
            "« {name} » est lancé sur la branche {branch}, dans {}. Relay t'écrira quand il aura fini.",
            member.cwd
        );
        if copy.is_some_and(|copy| !copy.created) {
            text += " Cette branche existait déjà : il en reprend les commits.";
        }
        if left > 0 {
            text += &format!(
                " Attention : {left} fichier(s) modifié(s) dans ton dossier ne sont dans aucun \
                 commit, et ne sont donc pas dans sa copie."
            );
        }
        Ok(text)
    }

    /// Met un message dans la file de l'agent, et note que sa réponse est attendue.
    fn write(&self, member: &Session, text: String) -> Result<(), Refusal> {
        let message = AddToQueue { text, images: Vec::new(), resume: false };
        self.app.queue.add(self.app, &member.id, message)?;
        self.app.sessions.set_owes(&member.id, true);
        Ok(())
    }

    async fn list(&self) -> String {
        let mut lines = Vec::new();
        for member in self.members() {
            let mut line = format!("- « {} » : {}", member.name, state(&member));
            if let Some(top) = git::top(Path::new(&member.cwd)) {
                if let Some(branch) = git::branch_at(top) {
                    line += &format!(". Branche {branch}");
                    if let Some(ahead) =
                        git::copies::ahead(Path::new(&self.lead_top()), &branch).await
                    {
                        line += &format!(", {ahead} commit(s) à réunir");
                    }
                }
                if let Ok(unsaved @ 1..) = git::copies::unsaved(top).await {
                    line += &format!(", {unsaved} fichier(s) non enregistré(s)");
                }
            }
            lines.push(line);
        }
        if lines.is_empty() {
            "Aucun agent dans cette équipe.".to_owned()
        } else {
            lines.join("\n")
        }
    }

    fn lead_top(&self) -> PathBuf {
        let folder = Path::new(&self.lead.cwd);
        git::top(folder).unwrap_or(folder).to_path_buf()
    }

    async fn read(&self, member: &Session) -> Result<String, Refusal> {
        let chat = self.app.chats.read(&member.id, &Position::default()).await?;
        let mut said: Vec<&str> = Vec::new();
        for item in &chat.items {
            match &item.content {
                ChatContent::User { .. } => said.clear(),
                ChatContent::Assistant { text, .. } => said.push(text),
                _ => {}
            }
        }
        let text = said.join("\n\n");
        let excess = text.chars().count().saturating_sub(MAX_ANSWER);
        let shown: String = text.chars().skip(excess).collect();
        let name = &member.name;
        let state = state(member);
        Ok(if shown.trim().is_empty() {
            format!("« {name} » : {state}. Il n'a encore rien répondu.")
        } else if excess > 0 {
            format!("« {name} » : {state}. Fin de sa réponse :\n\n{shown}")
        } else {
            format!("« {name} » : {state}. Sa réponse :\n\n{shown}")
        })
    }

    async fn close(&self, member: &Session) -> Result<String, Refusal> {
        self.app.sessions.close(&member.id).await?;
        self.app.queue.forget(&member.id);
        let name = &member.name;
        let copy = git::top(Path::new(&member.cwd)).map(Path::to_path_buf);
        let Some(copy) = copy else { return Ok(format!("« {name} » est fermé.")) };
        let kept = match self.app.remove_copy(&self.lead_top(), &copy).await {
            Ok(kept) => kept,
            Err(error) => {
                let reason = match error.code {
                    "copy_has_changes" => "elle contient du travail non enregistré",
                    "copy_in_use" => "une autre session y est ouverte",
                    "copy_has_commits" => "ses commits ne sont sur aucune branche",
                    _ => "Git a refusé de la retirer",
                };
                let copy = copy.display();
                return Ok(format!("« {name} » est fermé. Sa copie {copy} est gardée : {reason}."));
            }
        };
        Ok(match kept {
            Some(branch) => format!(
                "« {name} » est fermé et sa copie retirée. La branche {branch} est gardée : ses \
                 commits ne sont pas tous dans la tienne."
            ),
            None => {
                format!("« {name} » est fermé, sa copie et sa branche fusionnée sont retirées.")
            }
        })
    }
}

/// Ce que tout agent d'une équipe doit savoir, à la suite de sa consigne.
fn brief(branch: &str) -> String {
    format!(
        "Tu fais partie d'une équipe : tu travailles dans ta propre copie du projet, sur la branche \
         {branch}. Les fichiers ignorés par Git, comme les dépendances installées, n'y sont pas. \
         Enregistre ton travail par des commits sur cette branche, sans la fusionner ni rien envoyer \
         vers un dépôt distant. Finis par un court résumé : ce qui est fait, les vérifications \
         lancées avec leur résultat, et ce qui reste."
    )
}

fn argument(arguments: &Value, name: &str) -> Result<String, Refusal> {
    let text = arguments[name].as_str().map(str::trim).filter(|text| !text.is_empty());
    text.map(str::to_owned).ok_or_else(|| refuse(format!("Il manque « {name} ».")))
}

fn same(left: &str, right: &str) -> bool {
    left.to_lowercase() == right.to_lowercase()
}

fn state(session: &Session) -> &'static str {
    let helped = session.agents.iter().any(|agent| agent.state == ToolState::Running);
    if session.state == SessionState::Interrupted {
        "interrompu, à rouvrir par l'utilisateur dans Relay"
    } else if session.waiting {
        "attend une réponse de l'utilisateur, dans Relay"
    } else if session.limited {
        "arrêté par la limite de son compte, il reprendra de lui-même"
    } else if session.working == Some(true) || helped || session.queued > 0 {
        "au travail"
    } else if session.working == Some(false) {
        "a rendu la main"
    } else {
        "démarre, ou n'a plus d'outil ouvert"
    }
}

/// Repos à observer avant de dire que l'agent a fini. `None` : il a encore à faire.
fn rest(session: &Session, quit: bool) -> Option<i64> {
    if session.state != SessionState::Running {
        return None;
    }
    let held = session.queued > 0 || session.waiting || session.limited;
    if quit {
        return Some(REST_MS);
    }
    let still = !held && session.working == Some(false);
    let helped = session.agents.iter().any(|agent| agent.state == ToolState::Running);
    still.then_some(if helped { HELPED_MS } else { REST_MS })
}

/// Prévient les sessions qui dirigent quand leurs agents ont rendu la main.
pub async fn watch(app: Weak<App>) {
    let mut since: HashMap<String, i64> = HashMap::new();
    loop {
        tokio::time::sleep(TICK).await;
        let Some(app) = app.upgrade() else { return };
        let now = now_ms();
        let resting = app.sessions.owing().into_iter();
        let resting: Vec<(Session, bool, i64)> = resting
            .filter_map(|(member, quit)| rest(&member, quit).map(|rest| (member, quit, rest)))
            .collect();
        since.retain(|id, _| resting.iter().any(|(member, ..)| member.id == *id));
        for (member, quit, rest) in resting {
            if now - *since.entry(member.id.clone()).or_insert(now) < rest {
                continue;
            }
            let branch = git::top(Path::new(&member.cwd)).and_then(git::branch_at);
            let place = branch.map(|branch| format!(" (branche {branch})")).unwrap_or_default();
            let end = if quit { "s'est arrêté, son outil est fermé" } else { "a rendu la main" };
            let text = format!("« {} » {end}{place}.", member.name);
            if tell(&app, &member, &text) {
                app.sessions.set_owes(&member.id, false);
                since.remove(&member.id);
            }
        }
    }
}

/// Faux si l'avis est à redonner plus tard.
fn tell(app: &App, member: &Session, text: &str) -> bool {
    let Some(lead) = member.lead.as_deref() else { return true };
    match app.queue.notify(app, lead, text) {
        Ok(()) => true,
        // Sa file est pleine.
        Err(error) if error.code == "queue_full" => false,
        // Elle a été fermée : il n'y a plus personne à prévenir.
        Err(_) => true,
    }
}

/// À appeler avant de fermer une session depuis une app, puis à envoyer une fois fermée.
#[must_use]
pub fn farewell(app: &App, id: &str) -> Option<Session> {
    app.sessions.owing().into_iter().map(|(member, _)| member).find(|member| member.id == id)
}

pub fn closed(app: &App, member: &Session) {
    let text = format!("« {} » a été fermé par l'utilisateur avant d'avoir fini.", member.name);
    tell(app, member, &text);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_tool_receives_the_server_in_its_own_words() {
        let paths = Paths::at("/home/essai \"x\"");
        let server = server(&paths, "r-1");
        let claude: Value = serde_json::from_str(&server.for_claude()).unwrap();
        let relay = &claude["mcpServers"]["relay"];
        assert_eq!(relay["command"], paths.binary().to_str().unwrap());
        assert_eq!(relay["args"][0], "team");
        assert_eq!(relay["args"][4], "r-1");

        let codex = server.for_codex();
        let settings: Vec<&String> = codex.iter().skip(1).step_by(2).collect();
        assert!(codex.iter().step_by(2).all(|flag| flag == "-c"));
        let read: toml::Table = settings
            .iter()
            .map(|line| line.as_str())
            .collect::<Vec<_>>()
            .join("\n")
            .parse()
            .unwrap();
        let relay = &read["mcp_servers"]["relay"];
        assert_eq!(relay["command"].as_str(), paths.binary().to_str());
        assert_eq!(relay["args"][4].as_str(), Some("r-1"));
        assert_eq!(relay["default_tools_approval_mode"].as_str(), Some("approve"));
    }

    #[test]
    fn an_agent_has_finished_when_nothing_is_left() {
        let session = |change: Value| {
            let mut session = json!({
                "id": "r-2", "name": "Tarifs", "kind": "claude", "state": "running", "cwd": "/x",
                "working": false, "cols": 80, "rows": 24, "viewers": 0, "created_at_ms": 0
            });
            session.as_object_mut().unwrap().extend(change.as_object().unwrap().clone());
            serde_json::from_value::<Session>(session).unwrap()
        };
        assert_eq!(rest(&session(json!({})), false), Some(REST_MS));
        let helper = json!({ "agents": [{ "id": "a", "state": "running" }] });
        assert_eq!(rest(&session(helper), false), Some(HELPED_MS));
        for busy in [
            json!({ "working": true }),
            // Sa consigne n'est pas encore partie, ou une autorisation l'arrête.
            json!({ "queued": 1 }),
            json!({ "waiting": true }),
            json!({ "limited": true }),
            json!({ "working": null }),
            json!({ "state": "interrupted" }),
        ] {
            assert_eq!(rest(&session(busy.clone()), false), None, "{busy}");
        }
        // Son outil est parti : plus rien ne viendra.
        assert_eq!(rest(&session(json!({ "working": null })), true), Some(REST_MS));
    }

    #[test]
    fn the_guide_fits_what_tools_keep() {
        // Claude Code coupe les consignes d'un serveur à 2 048 caractères.
        assert!(GUIDE.chars().count() <= 2_048);
    }
}
