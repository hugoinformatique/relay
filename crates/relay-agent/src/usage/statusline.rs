//! Ligne d'état de Claude Code : enregistrement des chiffres transmis, puis affichage de la ligne
//! que l'utilisateur avait déjà.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use relay_protocol::usage::{RateLimit, RateLimits, UsageSource};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::{run, util};

const DIR: &str = "statusline";
const CHAIN_LIMIT: Duration = Duration::from_secs(3);
/// Posée pour la commande chaînée : si elle rappelle Relay, la chaîne s'arrête là.
const CHAINED: &str = "RELAY_STATUSLINE_CHAINED";
const MAX_INPUT: u64 = 1024 * 1024;
const MAX_OUTPUT: u64 = 64 * 1024;

/// Dernières données d'une conversation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct Session {
    conversation_id: String,
    pub(super) model: Option<String>,
    pub(super) context_used_percent: Option<f64>,
    pub(super) cost_usd: Option<f64>,
    pub(super) observed_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Window {
    used_percent: f64,
    resets_at_ms: Option<i64>,
    observed_at_ms: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Account {
    five_hour: Option<Window>,
    seven_day: Option<Window>,
}

#[derive(Debug, Default, PartialEq)]
pub(super) struct Snapshot {
    /// Par nom de fichier.
    sessions: BTreeMap<String, Session>,
    accounts: BTreeMap<String, Account>,
}

impl Snapshot {
    pub(super) fn session(&self, conversation_id: &str) -> Option<&Session> {
        self.sessions.get(&session_file(conversation_id))
    }
}

/// L'identifiant vient de l'extérieur : seule son empreinte sert de nom de fichier.
fn session_file(conversation_id: &str) -> String {
    format!("session-{}.json", &util::sha256_hex(conversation_id.as_bytes())[..32])
}

fn account_file(config_dir: &Path) -> String {
    format!("account-{}.json", util::path_id(config_dir))
}

/// Relit les fichiers enregistrés et efface les conversations sorties de la période.
pub(super) fn load(state_dir: &Path, cutoff_ms: i64) -> Snapshot {
    let mut snapshot = Snapshot::default();
    let Ok(entries) = std::fs::read_dir(state_dir.join(DIR)) else { return snapshot };
    for entry in entries.flatten() {
        let Ok(name) = entry.file_name().into_string() else { continue };
        let path = entry.path();
        if name.starts_with("session-") {
            match util::read_json::<Session>(&path) {
                Ok(Some(session)) if session.observed_at_ms >= cutoff_ms => {
                    snapshot.sessions.insert(name, session);
                }
                Ok(Some(_)) => {
                    let _ = std::fs::remove_file(&path);
                }
                _ => {}
            }
        } else if name.starts_with("account-")
            && let Ok(Some(account)) = util::read_json::<Account>(&path)
        {
            snapshot.accounts.insert(name, account);
        }
    }
    snapshot
}

/// Les fenêtres en cours d'un compte, et la durée de celles qui se sont renouvelées depuis.
pub(super) fn account_limits(
    snapshot: &Snapshot,
    config_dir: &Path,
    now: i64,
) -> (Option<RateLimits>, Vec<u32>) {
    let Some(account) = snapshot.accounts.get(&account_file(config_dir)) else {
        return (None, Vec::new());
    };
    let (open, renewed): (Vec<_>, Vec<_>) =
        [(300, &account.five_hour), (10_080, &account.seven_day)]
            .into_iter()
            .filter_map(|(minutes, window)| Some((minutes, window.as_ref()?)))
            .partition(|(_, window)| window.resets_at_ms.is_none_or(|reset| reset > now));
    let renewed = renewed.into_iter().map(|(minutes, _)| minutes).collect();
    // L'heure annoncée est celle du plus vieux chiffre affiché.
    let Some(observed_at_ms) = open.iter().map(|(_, window)| window.observed_at_ms).min() else {
        return (None, renewed);
    };
    let limits = RateLimits {
        limits: open
            .into_iter()
            .map(|(window_minutes, window)| RateLimit {
                window_minutes,
                used_percent: window.used_percent,
                resets_at_ms: window.resets_at_ms,
            })
            .collect(),
        source: UsageSource::Statusline,
        observed_at_ms,
    };
    (Some(limits), renewed)
}

fn number(value: &Value, pointer: &str) -> Option<f64> {
    value.pointer(pointer).and_then(Value::as_f64)
}

fn window(input: &Value, name: &str, now: i64) -> Option<Window> {
    let window = input.get("rate_limits")?.get(name)?;
    Some(Window {
        used_percent: window.get("used_percentage")?.as_f64()?,
        resets_at_ms: window
            .get("resets_at")
            .and_then(Value::as_i64)
            .and_then(|seconds| seconds.checked_mul(1000)),
        observed_at_ms: now,
    })
}

/// Enregistre les seuls champs utiles de ce que Claude Code transmet à sa ligne d'état.
/// Variable posée dans chaque terminal de Relay : elle relie avec certitude une conversation au
/// terminal où elle se déroule, même après `/clear` ou `/resume`.
pub const SESSION_VARIABLE: &str = "RELAY_SESSION";

fn link_path(state_dir: &Path, session: &str) -> PathBuf {
    state_dir.join("links").join(util::path_id(Path::new(session)))
}

fn record_link(state_dir: &Path, session: &str, input: &[u8]) -> io::Result<()> {
    let input: Value = serde_json::from_slice(input).map_err(io::Error::other)?;
    let conversation = input["session_id"].as_str().unwrap_or_default();
    let path = link_path(state_dir, session);
    if conversation.is_empty()
        || linked_conversation(state_dir, session).as_deref() == Some(conversation)
    {
        return Ok(());
    }
    util::write_atomic(&path, conversation.as_bytes())
}

/// Conversation en cours dans un terminal de Relay, d'après la ligne d'état de Claude Code.
#[must_use]
pub fn linked_conversation(state_dir: &Path, session: &str) -> Option<String> {
    let id = std::fs::read_to_string(link_path(state_dir, session)).ok()?;
    let valid = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-';
    (!id.is_empty() && id.len() <= 64 && id.bytes().all(valid)).then_some(id)
}

pub fn forget_link(state_dir: &Path, session: &str) {
    let _ = std::fs::remove_file(link_path(state_dir, session));
}

pub fn record_statusline(
    state_dir: &Path,
    account_config_dir: &Path,
    input: &[u8],
) -> io::Result<()> {
    let input: Value = serde_json::from_slice(input)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    let now = util::now_ms();
    let dir = state_dir.join(DIR);

    let id = input.get("session_id").and_then(Value::as_str);
    if let Some(id) = id.filter(|id| !id.is_empty()) {
        let session = Session {
            conversation_id: id.to_owned(),
            model: input.pointer("/model/id").and_then(Value::as_str).map(str::to_owned),
            context_used_percent: number(&input, "/context_window/used_percentage"),
            cost_usd: number(&input, "/cost/total_cost_usd"),
            observed_at_ms: now,
        };
        util::write_json(&dir.join(session_file(id)), &session)?;
    }

    let five_hour = window(&input, "five_hour", now);
    let seven_day = window(&input, "seven_day", now);
    if five_hour.is_some() || seven_day.is_some() {
        let path = dir.join(account_file(account_config_dir));
        // Une fenêtre absente de ce relevé garde sa dernière valeur connue.
        let old: Account = util::read_json(&path).ok().flatten().unwrap_or_default();
        let account = Account {
            five_hour: five_hour.or(old.five_hour),
            seven_day: seven_day.or(old.seven_day),
        };
        util::write_json(&path, &account)?;
    }
    Ok(())
}

/// Sous-commande `relay-agent statusline`.
pub async fn run_statusline(state_dir: PathBuf, account_config_dir: PathBuf) -> io::Result<()> {
    let mut input = Vec::new();
    tokio::io::stdin().take(MAX_INPUT).read_to_end(&mut input).await?;
    let chained = std::env::var_os(CHAINED).is_some();
    if let Some(session) = std::env::var(SESSION_VARIABLE).ok().filter(|_| !chained) {
        // Un lien perdu prive seulement le terminal de sa conso : l'affichage passe avant.
        let _ = record_link(&state_dir, &session, &input);
    }
    let output = respond(&state_dir, &account_config_dir, &input, chained).await;
    let mut stdout = tokio::io::stdout();
    stdout.write_all(&output).await?;
    stdout.flush().await
}

/// Enregistre puis rend ce qu'il faut afficher.
pub(super) async fn respond(
    state_dir: &Path,
    config_dir: &Path,
    input: &[u8],
    chained: bool,
) -> Vec<u8> {
    // Un enregistrement impossible ne doit jamais priver l'utilisateur de sa ligne d'état.
    if let Err(error) = record_statusline(state_dir, config_dir, input) {
        tracing::debug!(%error, "ligne d'état non enregistrée");
    }
    if !chained
        && let Some(command) = configured_command(config_dir)
        && let Some(output) = chain(&command, config_dir, input).await
    {
        return output;
    }
    default_line(input).into_bytes()
}

fn configured_command(config_dir: &Path) -> Option<String> {
    let settings: Value = util::read_json(&config_dir.join("settings.json")).ok()??;
    let command = settings.pointer("/statusLine/command")?.as_str()?.trim();
    // Une commande qui est déjà celle de Relay tournerait en rond.
    let own = command.contains("relay-agent") && command.contains("statusline");
    (!command.is_empty() && !own).then(|| command.to_owned())
}

/// Exécute la commande de l'utilisateur. `None` si elle échoue ou dépasse le délai.
async fn chain(command: &str, config_dir: &Path, input: &[u8]) -> Option<Vec<u8>> {
    let mut child = run::command("sh")
        .arg("-c")
        .arg(command)
        .env(CHAINED, config_dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .ok()?;
    let group = child.id().and_then(|id| i32::try_from(id).ok());
    let mut stdin = child.stdin.take()?;
    let mut stdout = child.stdout.take()?.take(MAX_OUTPUT);

    let exchange = async {
        let mut output = Vec::new();
        let feed = async move {
            // La commande peut se terminer sans lire son entrée.
            let _ = stdin.write_all(input).await;
        };
        let (_, read) = tokio::join!(feed, stdout.read_to_end(&mut output));
        read.ok()?;
        drop(stdout);
        child.wait().await.ok()?.success().then_some(output)
    };
    let result = tokio::time::timeout(CHAIN_LIMIT, exchange).await;
    if result.is_err()
        && let Some(group) = group.and_then(rustix::process::Pid::from_raw)
    {
        // Tout le groupe : `sh` peut avoir lancé d'autres programmes.
        let _ = rustix::process::kill_process_group(group, rustix::process::Signal::KILL);
    }
    result.ok().flatten()
}

fn default_line(input: &[u8]) -> String {
    let input: Value = serde_json::from_slice(input).unwrap_or_default();
    let model = ["/model/display_name", "/model/id"]
        .iter()
        .find_map(|pointer| input.pointer(pointer).and_then(Value::as_str))
        .map(|name| name.chars().filter(|c| !c.is_control()).collect::<String>());
    let context = number(&input, "/context_window/used_percentage")
        .map(|percent| format!("contexte {percent:.0} %"));
    let parts: Vec<String> = [model, context].into_iter().flatten().collect();
    if parts.is_empty() { String::new() } else { format!("{}\n", parts.join(" · ")) }
}
