//! Comptes : une CLI et son dossier de configuration. Les fichiers d'identifiants ne sont jamais
//! ouverts ; l'état de connexion est demandé à la CLI.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use futures_util::future::join_all;
use relay_protocol::tools::{Account, Accounts, AddAccount, DetectedAccount, LoginState, ToolId};
use serde::Deserialize;

use crate::auth::clean_name;
use crate::config::{Config, SavedAccount};
use crate::error::{ApiError, ApiResult};
use crate::run;
use crate::tools;
use crate::util::{create_private_dir, expand_home, path_id};

const LOGIN_LIFETIME: Duration = Duration::from_secs(60);
/// Durée laissée à une connexion pour aboutir, et mémoire de son état pendant ce temps.
const SIGN_IN: Duration = Duration::from_secs(15 * 60);
const SIGN_IN_LIFETIME: Duration = Duration::from_secs(2);
const LOGIN_LIMIT: Duration = Duration::from_secs(15);
const TOOLS: [ToolId; 2] = [ToolId::Claude, ToolId::Codex];

/// Ce que les autres modules ont besoin de savoir d'un compte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountRef {
    pub id: String,
    pub tool: ToolId,
    pub config_dir: PathBuf,
    pub default: bool,
}

impl AccountRef {
    /// Variable qui sélectionne ce compte. Le compte par défaut n'en reçoit pas : Claude Code range
    /// ses réglages ailleurs dès que `CLAUDE_CONFIG_DIR` existe, même égale au dossier habituel.
    #[must_use]
    pub fn environment(&self) -> Option<(String, String)> {
        let name = match self.tool {
            ToolId::Claude => "CLAUDE_CONFIG_DIR",
            ToolId::Codex => "CODEX_HOME",
        };
        (!self.default).then(|| (name.to_owned(), self.config_dir.to_string_lossy().into_owned()))
    }
}

#[derive(Debug, Clone)]
struct Login {
    state: LoginState,
    identity: Option<String>,
    plan: Option<String>,
    expires_at_ms: Option<i64>,
}

const UNKNOWN: Login =
    Login { state: LoginState::Unknown, identity: None, plan: None, expires_at_ms: None };

#[derive(Debug, Default)]
pub struct Logins {
    known: Mutex<HashMap<String, (Instant, Login)>>,
    /// Comptes en cours de connexion : leur état est relu vite, pour le voir aboutir.
    signing_in: Mutex<HashMap<String, Instant>>,
}

impl Logins {
    pub fn signing_in(&self, id: &str) {
        let mut accounts = self.signing_in.lock().unwrap_or_else(PoisonError::into_inner);
        accounts.insert(id.to_owned(), Instant::now());
        self.known.lock().unwrap_or_else(PoisonError::into_inner).remove(id);
    }

    /// Le compte est déconnecté, d'après son outil. Dans le doute, non.
    pub async fn logged_out(&self, account: &AccountRef, home: &Path) -> bool {
        self.get(account, home).await.state == LoginState::LoggedOut
    }

    fn lifetime(&self, id: &str) -> Duration {
        let accounts = self.signing_in.lock().unwrap_or_else(PoisonError::into_inner);
        let recent = accounts.get(id).is_some_and(|since| since.elapsed() < SIGN_IN);
        if recent { SIGN_IN_LIFETIME } else { LOGIN_LIFETIME }
    }

    async fn get(&self, account: &AccountRef, home: &Path) -> Login {
        let lifetime = self.lifetime(&account.id);
        let known =
            self.known.lock().unwrap_or_else(PoisonError::into_inner).get(&account.id).cloned();
        if let Some((_, login)) = known.filter(|(at, _)| at.elapsed() < lifetime) {
            return login;
        }
        let login = ask(account, home).await;
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        known.insert(account.id.clone(), (Instant::now(), login.clone()));
        login
    }
}

async fn ask(account: &AccountRef, home: &Path) -> Login {
    let Some(found) = tools::find(account.tool, home) else { return UNKNOWN };
    let mut command = run::command(&found.path);
    run::forget_ai_session(&mut command);
    command.envs(account.environment()).current_dir(home);
    match account.tool {
        ToolId::Claude => command.args(["auth", "status"]),
        ToolId::Codex => command.args(["login", "status"]),
    };
    match (account.tool, run::capture(&mut command, LOGIN_LIMIT).await) {
        (_, Err(_)) => UNKNOWN,
        (ToolId::Claude, Ok(output)) => parse_claude(&output.stdout),
        (ToolId::Codex, Ok(output)) => {
            parse_codex(output.success, &format!("{}{}", output.text(), output.stderr))
        }
    }
}

fn parse_claude(json: &[u8]) -> Login {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Status {
        logged_in: bool,
        email: Option<String>,
        subscription_type: Option<String>,
        login_expires_at: Option<String>,
    }
    let moment = |text: String| text.parse::<jiff::Timestamp>().ok();
    serde_json::from_slice::<Status>(json).map_or(UNKNOWN, |status| Login {
        state: if status.logged_in { LoginState::LoggedIn } else { LoginState::LoggedOut },
        identity: status.email,
        plan: status.subscription_type,
        expires_at_ms: status
            .login_expires_at
            .filter(|_| status.logged_in)
            .and_then(moment)
            .map(jiff::Timestamp::as_millisecond),
    })
}

fn parse_codex(success: bool, text: &str) -> Login {
    // L'ordre compte : « Not logged in » contient aussi « logged in ».
    let state = if text.contains("Not logged in") {
        LoginState::LoggedOut
    } else if success && text.contains("Logged in") {
        LoginState::LoggedIn
    } else {
        LoginState::Unknown
    };
    Login { state, ..UNKNOWN }
}

fn default_dir(tool: ToolId, home: &Path) -> PathBuf {
    home.join(match tool {
        ToolId::Claude => ".claude",
        ToolId::Codex => ".codex",
    })
}

/// Comptes connus, dans un ordre stable : celui par défaut de chaque CLI, puis les ajoutés.
#[must_use]
pub fn known(config: &Config, home: &Path) -> Vec<AccountRef> {
    named(config, home).into_iter().map(|(account, _)| account).collect()
}

fn named(config: &Config, home: &Path) -> Vec<(AccountRef, String)> {
    let mut accounts = Vec::new();
    for tool in TOOLS {
        let config_dir = default_dir(tool, home);
        if config_dir.is_dir() || tools::find(tool, home).is_some() {
            let id = tools::program(tool).to_owned();
            let label = tools::name(tool).to_owned();
            accounts.push((AccountRef { id, tool, config_dir, default: true }, label));
        }
    }
    for saved in config.get().accounts {
        let SavedAccount { id, tool, label, config_dir } = saved;
        accounts.push((AccountRef { id, tool, config_dir, default: false }, label));
    }
    accounts
}

pub fn resolve(config: &Config, home: &Path, id: &str) -> ApiResult<AccountRef> {
    known(config, home)
        .into_iter()
        .find(|account| account.id == id)
        .ok_or_else(|| ApiError::not_found("account_not_found", "unknown account"))
}

pub async fn list(config: &Config, logins: &Logins, home: &Path) -> Accounts {
    let named = named(config, home);
    let detected = detect(home, &named);
    let described = named.into_iter().map(|(account, label)| async move {
        let login = logins.get(&account, home).await;
        Account {
            config_dir: account.config_dir.to_string_lossy().into_owned(),
            id: account.id,
            tool: account.tool,
            label,
            default: account.default,
            login: login.state,
            identity: login.identity,
            plan: login.plan,
            login_expires_at_ms: login.expires_at_ms,
        }
    });
    Accounts { accounts: join_all(described).await, detected }
}

/// Un dossier est celui d'un compte s'il contient ce que la CLI y écrit elle-même.
fn belongs_to(tool: ToolId, path: &Path) -> bool {
    let markers: &[&str] = match tool {
        ToolId::Claude => &[".claude.json", "projects"],
        ToolId::Codex => &["config.toml", "sessions"],
    };
    markers.iter().any(|marker| path.join(marker).exists())
}

fn detect(home: &Path, known: &[(AccountRef, String)]) -> Vec<DetectedAccount> {
    let entries = |path: &Path| {
        let entries = std::fs::read_dir(path).into_iter().flatten().flatten();
        entries.map(|entry| entry.path()).filter(|path| path.is_dir()).collect::<Vec<_>>()
    };
    let mut detected = Vec::new();
    for (tool, base) in [(ToolId::Claude, ".claude"), (ToolId::Codex, ".codex")] {
        let prefix = format!("{base}-");
        let named = entries(home).into_iter().filter(|path| {
            path.file_name().is_some_and(|name| name.to_string_lossy().starts_with(&prefix))
        });
        for path in named.chain(entries(&home.join(format!("{base}-accounts")))) {
            let taken = known.iter().any(|(account, _)| account.config_dir == path);
            if taken || !belongs_to(tool, &path) {
                continue;
            }
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            detected.push(DetectedAccount {
                tool,
                label: name.strip_prefix(&prefix).unwrap_or(&name).to_owned(),
                config_dir: path.to_string_lossy().into_owned(),
            });
        }
    }
    detected.sort_by(|left, right| left.config_dir.cmp(&right.config_dir));
    detected
}

pub fn add(config: &Config, home: &Path, request: &AddAccount) -> ApiResult<AccountRef> {
    let label = clean_name(&request.label);
    if label.is_empty() {
        return Err(ApiError::invalid("invalid_label", "label is empty"));
    }
    let config_dir = match &request.config_dir {
        Some(path) => {
            let path = expand_home(path, home).canonicalize().ok();
            path.filter(|path| path.starts_with(home) && belongs_to(request.tool, path))
                .ok_or_else(|| {
                    ApiError::invalid(
                        "invalid_config_dir",
                        "not a configuration folder in the home",
                    )
                })?
        }
        None => {
            let lower = label.to_lowercase();
            let words = lower.split(|character: char| !character.is_ascii_alphanumeric());
            let slug = words.filter(|word| !word.is_empty()).collect::<Vec<_>>().join("-");
            let base = default_dir(request.tool, home);
            let name = base.file_name().unwrap_or_default().to_string_lossy();
            let path = home.join(format!("{name}-{slug}"));
            if slug.is_empty() || path.exists() {
                return Err(ApiError::conflict("account_exists", "this name is already used"));
            }
            create_private_dir(&path)
                .map_err(|error| ApiError::internal("cannot create the account folder", error))?;
            path
        }
    };
    if known(config, home).iter().any(|account| account.config_dir == config_dir) {
        return Err(ApiError::conflict("account_exists", "this folder is already an account"));
    }
    let id = path_id(&config_dir);
    let saved =
        SavedAccount { id: id.clone(), tool: request.tool, label, config_dir: config_dir.clone() };
    config
        .update(|settings| settings.accounts.push(saved))
        .map_err(|error| ApiError::internal("cannot save the settings", error))?;
    Ok(AccountRef { id, tool: request.tool, config_dir, default: false })
}

/// Oublie un compte. Son dossier et sa connexion restent sur le disque.
pub fn forget(config: &Config, id: &str) -> ApiResult<()> {
    let removed = config
        .update(|settings| {
            let before = settings.accounts.len();
            settings.accounts.retain(|account| account.id != id);
            settings.accounts.len() != before
        })
        .map_err(|error| ApiError::internal("cannot save the settings", error))?;
    if removed {
        Ok(())
    } else {
        Err(ApiError::not_found("account_not_found", "unknown or default account"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paths::Paths;

    #[test]
    fn login_answers() {
        let claude =
            parse_claude(br#"{"loggedIn":true,"email":"a@example.com","subscriptionType":"max"}"#);
        assert_eq!(claude.state, LoginState::LoggedIn);
        assert_eq!(claude.plan.as_deref(), Some("max"));
        assert_eq!(parse_claude(br#"{"loggedIn":false}"#).state, LoginState::LoggedOut);
        assert_eq!(parse_claude(b"erreur").state, LoginState::Unknown);
        assert_eq!(parse_codex(true, "Logged in using ChatGPT").state, LoginState::LoggedIn);
        assert_eq!(parse_codex(false, "Not logged in").state, LoginState::LoggedOut);
        assert_eq!(parse_codex(false, "panic").state, LoginState::Unknown);
    }

    #[test]
    fn accounts_are_detected_added_and_forgotten_without_losing_files() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().canonicalize().unwrap();
        for path in [
            ".claude/projects",
            ".claude-accounts/pro/projects",
            ".claude-vide",
            ".codex-b/sessions",
        ] {
            std::fs::create_dir_all(home.join(path)).unwrap();
        }
        let config = Config::load(&Paths::at(&home)).unwrap();
        let labels = |detected: Vec<DetectedAccount>| {
            detected.into_iter().map(|account| account.label).collect::<Vec<_>>()
        };
        assert_eq!(labels(detect(&home, &named(&config, &home))), ["pro", "b"]);
        let request = |label: &str, dir: Option<&str>| AddAccount {
            tool: ToolId::Claude,
            label: label.into(),
            config_dir: dir.map(str::to_owned),
        };
        let added = add(&config, &home, &request("Pro", Some("~/.claude-accounts/pro"))).unwrap();
        assert_eq!(added.environment().unwrap().0, "CLAUDE_CONFIG_DIR");
        assert_eq!(labels(detect(&home, &named(&config, &home))), ["b"]);
        assert_eq!(resolve(&config, &home, &added.id).unwrap(), added);
        for refused in ["/etc", "~/.claude-vide", "~/../..", "~/.claude-accounts/pro", "~/.claude"]
        {
            assert!(add(&config, &home, &request("X", Some(refused))).is_err(), "{refused}");
        }
        let created = add(&config, &home, &request("Équipe / A", None)).unwrap();
        assert_eq!(created.config_dir, home.join(".claude-quipe-a"));
        assert!(add(&config, &home, &request("../..", None)).is_err());
        forget(&config, &added.id).unwrap();
        assert!(forget(&config, "claude").is_err());
        assert!(home.join(".claude-accounts/pro/projects").exists());
        assert!(resolve(&config, &home, "claude").unwrap().environment().is_none());
    }
}
