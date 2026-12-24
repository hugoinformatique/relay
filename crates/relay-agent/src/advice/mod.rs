//! Réglages de Claude Code qui font consommer plus que nécessaire, et leur retrait.
//!
//! Relay ne règle rien de lui-même : il montre ce qui s'écarte du réglage d'origine et le retire si on
//! le lui demande. Source des noms : `settings-reference` et `env-vars` de la documentation officielle.
//!
//! Fonctions synchrones : l'appelant passe par `spawn_blocking`.

#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use relay_protocol::advice::{Advice, Finding, FindingKind};
use relay_protocol::aiconfig::Scope;
use relay_protocol::tools::ToolId;
use serde_json::Value;

use crate::aiconfig::{self, Sources};
use crate::error::{ApiError, ApiResult};
use crate::util::{is_absent, sha256_hex, write_atomic};

/// Longueur conseillée d'un `CLAUDE.md`, d'après la documentation de Claude Code.
const LONG_INSTRUCTIONS: usize = 200;
const MAX_BYTES: u64 = 4 * 1024 * 1024;

/// Fichiers lus par le shell au démarrage d'une session. Ils s'exécutent : on les signale, sans y toucher.
const SHELL_FILES: [&str; 7] =
    [".profile", ".bash_profile", ".bash_login", ".bashrc", ".zshenv", ".zprofile", ".zshrc"];

/// Variables d'environnement en cause, et la valeur qui pose problème.
const VARIABLES: [(&str, Wrong, FindingKind); 10] = [
    ("DISABLE_PROMPT_CACHING", Wrong::On, FindingKind::CacheOff),
    ("DISABLE_PROMPT_CACHING_FABLE", Wrong::On, FindingKind::CacheOff),
    ("DISABLE_PROMPT_CACHING_OPUS", Wrong::On, FindingKind::CacheOff),
    ("DISABLE_PROMPT_CACHING_SONNET", Wrong::On, FindingKind::CacheOff),
    ("DISABLE_PROMPT_CACHING_HAIKU", Wrong::On, FindingKind::CacheOff),
    ("FORCE_PROMPT_CACHING_5M", Wrong::On, FindingKind::CacheShort),
    ("CLAUDE_CODE_PROMPT_CACHE_TTL", Wrong::Is("5m"), FindingKind::CacheShort),
    ("ENABLE_TOOL_SEARCH", Wrong::Off, FindingKind::ToolsUpfront),
    ("DISABLE_AUTO_COMPACT", Wrong::On, FindingKind::CompactionOff),
    ("DISABLE_COMPACT", Wrong::On, FindingKind::CompactionOff),
];

#[derive(Clone, Copy)]
enum Wrong {
    On,
    Off,
    Is(&'static str),
}

impl Wrong {
    fn matches(self, value: &str) -> bool {
        let value = value.trim().to_ascii_lowercase();
        let off = matches!(value.as_str(), "0" | "false" | "no" | "off");
        match self {
            Self::On => !value.is_empty() && !off,
            Self::Off => off,
            Self::Is(expected) => value == expected,
        }
    }
}

/// Fichier de réglages et ce à quoi il s'applique.
struct Settings {
    path: PathBuf,
    account_id: Option<String>,
    project_path: Option<String>,
}

#[must_use]
pub fn advice(sources: &Sources) -> Advice {
    let mut findings = Vec::new();
    for file in settings_files(sources) {
        in_settings(&file, sources, &mut findings);
    }
    in_shell_files(&sources.home, &mut findings);
    // Sans serveur MCP, charger les outils d'emblée ne coûte rien.
    if findings.iter().any(|finding| finding.kind == FindingKind::ToolsUpfront) {
        let servers = aiconfig::mcp(sources).servers;
        if !servers.iter().any(|mcp| mcp.tool == ToolId::Claude && mcp.enabled != Some(false)) {
            findings.retain(|finding| finding.kind != FindingKind::ToolsUpfront);
        }
    }
    long_instructions(sources, &mut findings);
    Advice { findings }
}

/// Retire le réglage signalé. L'identifiant est comparé aux constats du moment, jamais décodé.
pub fn fix(sources: &Sources, id: &str) -> ApiResult<()> {
    let unknown = || ApiError::not_found("finding_not_found", "this setting is no longer there");
    let finding = advice(sources)
        .findings
        .into_iter()
        .find(|finding| finding.id == id)
        .ok_or_else(unknown)?;
    let setting = finding.setting.as_deref().filter(|_| finding.fixable).ok_or_else(|| {
        ApiError::conflict("finding_not_fixable", "this setting has to be changed by hand")
    })?;
    // Le fichier peut être un lien vers un dossier de réglages partagé : c'est lui qu'on réécrit.
    let failed = |error| ApiError::internal("cannot change the settings", error);
    let path = Path::new(&finding.path).canonicalize().map_err(failed)?;
    let mut settings = read_settings(&path).ok_or_else(unknown)?;
    let root = settings.as_object_mut().ok_or_else(unknown)?;
    if let Some(variable) = setting.strip_prefix("env.") {
        let env = root.get_mut("env").and_then(Value::as_object_mut).ok_or_else(unknown)?;
        env.shift_remove(variable).ok_or_else(unknown)?;
        if env.is_empty() {
            root.shift_remove("env");
        }
    } else {
        root.shift_remove(setting).ok_or_else(unknown)?;
    }
    let mut text = serde_json::to_vec_pretty(&settings)
        .map_err(|error| ApiError::internal("cannot change the settings", error))?;
    text.push(b'\n');
    let permissions = std::fs::metadata(&path).map_err(failed)?.permissions();
    write_atomic(&path, &text).map_err(failed)?;
    std::fs::set_permissions(&path, permissions).map_err(failed)
}

fn settings_files(sources: &Sources) -> Vec<Settings> {
    let accounts = sources.accounts_of(ToolId::Claude).map(|account| Settings {
        path: account.config_dir.join("settings.json"),
        account_id: Some(account.id.clone()),
        project_path: None,
    });
    let projects = sources.unique_projects().into_iter().flat_map(|project| {
        ["settings.json", "settings.local.json"].map(|name| Settings {
            path: project.join(".claude").join(name),
            account_id: None,
            project_path: Some(project.to_string_lossy().into_owned()),
        })
    });
    // Plusieurs comptes peuvent partager un même fichier, et le home être aussi un projet.
    let mut seen = HashSet::new();
    accounts
        .chain(projects)
        .filter(|file| file.path.canonicalize().is_ok_and(|real| seen.insert(real)))
        .collect()
}

fn read_settings(path: &Path) -> Option<Value> {
    let size = std::fs::metadata(path).ok().filter(std::fs::Metadata::is_file)?.len();
    // Un fichier illisible est déjà signalé par l'écran des réglages.
    (size <= MAX_BYTES)
        .then(|| std::fs::read(path).ok())?
        .and_then(|data| serde_json::from_slice::<Value>(&data).ok().filter(Value::is_object))
}

fn in_settings(file: &Settings, sources: &Sources, findings: &mut Vec<Finding>) {
    let Some(settings) = read_settings(&file.path) else { return };
    // Les réglages d'un autre dossier que le home ne sont pas à nous : on les montre seulement.
    let home = sources.home.canonicalize().unwrap_or_else(|_| sources.home.clone());
    let fixable = file.path.canonicalize().is_ok_and(|real| real.starts_with(home));
    let mut found = |kind, setting: String| {
        findings.push(Finding {
            id: id(kind, &file.path, &setting),
            kind,
            path: file.path.to_string_lossy().into_owned(),
            setting: Some(setting),
            lines: None,
            account_id: file.account_id.clone(),
            project_path: file.project_path.clone(),
            fixable,
        });
    };
    for (name, wrong, kind) in VARIABLES {
        let value = settings.get("env").and_then(|env| env.get(name));
        let value = match value {
            Some(Value::String(text)) => text.clone(),
            Some(value @ (Value::Bool(_) | Value::Number(_))) => value.to_string(),
            _ => continue,
        };
        if wrong.matches(&value) {
            found(kind, format!("env.{name}"));
        }
    }
    if settings.get("promptCacheTtl").and_then(Value::as_str) == Some("5m") {
        found(FindingKind::CacheShort, "promptCacheTtl".to_owned());
    }
    if settings.get("autoCompactEnabled").and_then(Value::as_bool) == Some(false) {
        found(FindingKind::CompactionOff, "autoCompactEnabled".to_owned());
    }
}

fn in_shell_files(home: &Path, findings: &mut Vec<Finding>) {
    for name in SHELL_FILES {
        let path = home.join(name);
        let Ok(content) = std::fs::read(&path) else { continue };
        for (index, line) in String::from_utf8_lossy(&content).lines().enumerate() {
            let line = line.trim_start();
            let line = line.strip_prefix("export ").unwrap_or(line).trim_start();
            let Some((variable, value)) = line.split_once('=') else { continue };
            let known = VARIABLES.iter().find(|(name, ..)| *name == variable);
            let Some((_, wrong, kind)) = known else { continue };
            let value = value.split([' ', '\t', ';', '#']).next().unwrap_or_default();
            if wrong.matches(value.trim_matches(['"', '\''])) {
                findings.push(Finding {
                    id: id(*kind, &path, variable),
                    kind: *kind,
                    path: path.to_string_lossy().into_owned(),
                    setting: Some(variable.to_owned()),
                    lines: u32::try_from(index + 1).ok(),
                    account_id: None,
                    project_path: None,
                    fixable: false,
                });
            }
        }
    }
}

fn long_instructions(sources: &Sources, findings: &mut Vec<Finding>) {
    let mut seen = HashSet::new();
    for file in aiconfig::instructions(sources).files {
        // Les règles et fichiers annexes ne sont pas forcément chargés à chaque message.
        let always = matches!(file.name.as_str(), "CLAUDE.md" | "CLAUDE.local.md");
        if file.tool != ToolId::Claude || !always || file.size_bytes > MAX_BYTES {
            continue;
        }
        let path = Path::new(&file.path);
        let Ok(real) = path.canonicalize() else { continue };
        if !seen.insert(real) {
            continue;
        }
        let lines = match std::fs::read(path) {
            Ok(content) => String::from_utf8_lossy(&content).lines().count(),
            Err(error) => {
                if !is_absent(&error) {
                    tracing::debug!(%error, "consignes illisibles");
                }
                continue;
            }
        };
        if lines > LONG_INSTRUCTIONS {
            findings.push(Finding {
                id: id(FindingKind::LongInstructions, path, ""),
                kind: FindingKind::LongInstructions,
                path: file.path,
                setting: None,
                lines: u32::try_from(lines).ok(),
                account_id: file.account_id.filter(|_| file.scope == Scope::User),
                project_path: file.project_path,
                fixable: false,
            });
        }
    }
}

fn id(kind: FindingKind, path: &Path, setting: &str) -> String {
    sha256_hex(format!("{kind:?}\0{}\0{setting}", path.display()).as_bytes())[..16].to_owned()
}
