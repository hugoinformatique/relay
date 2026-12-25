//! Claude Code et Codex : détection, installation, mise à jour.
//!
//! Plusieurs copies d'une même CLI peuvent cohabiter, dont une posée par root et devenue vieille. La
//! copie du home passe donc toujours en premier, et la commande de mise à jour dépend de la copie.

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use relay_protocol::tools::{InstallMethod, Tool, ToolId};
use rustix::fs::{Access, access};
use serde::Deserialize;
use tokio::process::Command;

use crate::run;
use crate::util::read_json;

const VERSION_LIMIT: Duration = Duration::from_secs(15);
const LATEST_LIFETIME: Duration = Duration::from_secs(3600);

/// Installation officielle, telle que documentée par chaque éditeur.
const CLAUDE_INSTALL: &str = "curl -fsSL https://claude.ai/install.sh | bash";
const CODEX_INSTALL: &str = "curl -fsSL https://chatgpt.com/codex/install.sh | sh";

#[must_use]
pub fn program(tool: ToolId) -> &'static str {
    match tool {
        ToolId::Claude => "claude",
        ToolId::Codex => "codex",
    }
}

#[must_use]
pub fn name(tool: ToolId) -> &'static str {
    match tool {
        ToolId::Claude => "Claude Code",
        ToolId::Codex => "Codex",
    }
}

fn package(tool: ToolId) -> &'static str {
    match tool {
        ToolId::Claude => "@anthropic-ai/claude-code",
        ToolId::Codex => "@openai/codex",
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// Chemin à lancer.
    pub path: PathBuf,
    pub method: InstallMethod,
    /// Vrai si l'utilisateur peut remplacer cette copie.
    pub writable: bool,
    pub others: Vec<PathBuf>,
}

/// Commande à exécuter, et le texte montré à l'utilisateur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub program: OsString,
    pub args: Vec<String>,
    pub shown: String,
}

/// Dossiers où chercher, du plus personnel au plus général.
pub(crate) fn directories(home: &Path) -> Vec<PathBuf> {
    let mut directories: Vec<PathBuf> =
        [".local/bin", ".npm-global/bin", ".npm-packages/bin", ".bun/bin", ".volta/bin"]
            .map(|path| home.join(path))
            .into();
    // nvm garde une version de Node par dossier ; la plus récente d'abord.
    let mut nodes: Vec<PathBuf> = std::fs::read_dir(home.join(".nvm/versions/node"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .collect();
    nodes.sort_by_key(|path| {
        std::cmp::Reverse(version_numbers(&path.file_name().unwrap_or_default().to_string_lossy()))
    });
    directories.extend(nodes.into_iter().map(|path| path.join("bin")));
    let path = std::env::var_os("PATH").unwrap_or_default();
    directories.extend(std::env::split_paths(&path).filter(|path| path.is_absolute()));
    directories.extend(["/usr/local/bin", "/usr/bin"].map(PathBuf::from));
    directories
}

#[must_use]
pub fn find(tool: ToolId, home: &Path) -> Option<Found> {
    find_in(program(tool), &directories(home))
}

/// Un programme quelconque. `own` : dossiers du home où son installateur le pose.
#[must_use]
pub fn find_program(program: &str, home: &Path, own: &[String]) -> Option<Found> {
    let mut folders: Vec<PathBuf> = own.iter().map(|folder| home.join(folder)).collect();
    folders.extend(directories(home));
    find_in(program, &folders)
}

fn find_in(program: &str, directories: &[PathBuf]) -> Option<Found> {
    let mut copies: Vec<(PathBuf, PathBuf)> = Vec::new();
    for directory in directories {
        let path = directory.join(program);
        let Ok(real) = path.canonicalize() else { continue };
        let runnable = real.is_file() && access(&real, Access::EXEC_OK).is_ok();
        if runnable && !copies.iter().any(|(_, known)| *known == real) {
            copies.push((path, real));
        }
    }
    let mut copies = copies.into_iter();
    let (path, real) = copies.next()?;
    let (method, root) = origin(&real);
    let writable = access(root, Access::WRITE_OK).is_ok();
    Some(Found { path, method, writable, others: copies.map(|(path, _)| path).collect() })
}

/// Mode d'installation, et dossier qu'une mise à jour devrait modifier.
fn origin(real: &Path) -> (InstallMethod, &Path) {
    let modules = real.ancestors().filter(|path| path.ends_with("node_modules")).last();
    if let Some(modules) = modules {
        return (InstallMethod::Npm, modules);
    }
    let text = real.to_string_lossy();
    let native = text.contains("/claude/versions/") || text.contains("/packages/standalone/");
    let method = if native { InstallMethod::Native } else { InstallMethod::Other };
    (method, real.parent().unwrap_or(real))
}

#[must_use]
pub fn install_plan(tool: ToolId) -> Plan {
    let script = match tool {
        ToolId::Claude => CLAUDE_INSTALL,
        ToolId::Codex => CODEX_INSTALL,
    };
    Plan {
        program: "bash".into(),
        // Sans `pipefail`, un téléchargement raté passerait pour une réussite.
        args: vec!["-c".into(), format!("set -o pipefail; {script}")],
        shown: script.to_owned(),
    }
}

/// Mise à jour adaptée à la copie trouvée. Choix établis par essais, voir ARCHITECTURE.md § 3.5.
#[must_use]
pub fn update_plan(tool: ToolId, found: &Found) -> Plan {
    let npm = found.method == InstallMethod::Npm;
    let argument = match tool {
        ToolId::Claude if npm && found.writable => "update",
        // Aussi pour une copie npm de root : pose une version à jour dans le home.
        ToolId::Claude => "install",
        ToolId::Codex if npm && !found.writable => return install_plan(tool),
        ToolId::Codex => "update",
    };
    Plan {
        program: found.path.clone().into(),
        args: vec![argument.to_owned()],
        shown: format!("{} {argument}", program(tool)),
    }
}

/// Prépare un plan. La copie du home et le Node qui l'accompagne passent en premier dans `PATH`.
pub fn command(plan: &Plan, home: &Path) -> std::io::Result<Command> {
    let mut command = run::command(&plan.program);
    run::forget_ai_session(&mut command);
    let path = std::env::join_paths(directories(home)).map_err(std::io::Error::other)?;
    command.args(&plan.args).current_dir(home).env("PATH", path);
    command.env("CODEX_NON_INTERACTIVE", "1").env("NO_COLOR", "1").env("TERM", "dumb");
    Ok(command)
}

pub async fn version(path: &Path) -> Option<String> {
    let mut command = run::command(path);
    run::forget_ai_session(&mut command);
    let output = run::capture(command.arg("--version"), VERSION_LIMIT).await.ok()?;
    output.success.then(|| parse_version(&output.text()))?
}

/// `2.1.356 (Claude Code)`, `codex-cli 0.179.0` : premier mot qui ressemble à une version.
fn parse_version(text: &str) -> Option<String> {
    text.split_whitespace()
        .map(|word| word.trim_start_matches('v'))
        .find(|word| word.contains('.') && word.starts_with(|first: char| first.is_ascii_digit()))
        .map(str::to_owned)
}

fn version_numbers(version: &str) -> Vec<u64> {
    let release = version.trim_start_matches('v').split(['-', '+']).next().unwrap_or_default();
    release.split('.').map(|part| part.parse().unwrap_or(0)).collect()
}

#[must_use]
pub fn is_newer(candidate: &str, current: &str) -> bool {
    version_numbers(candidate) > version_numbers(current)
}

/// Dernières versions publiées, gardées une heure.
#[derive(Debug, Default)]
pub struct Latest(Mutex<HashMap<String, (Instant, String)>>);

/// Canal de versions suivi. `claude install` respecte ce réglage : comparer à un autre canal
/// annoncerait sans fin une mise à jour qui ne s'installe pas.
fn channel(tool: ToolId, home: &Path) -> &'static str {
    let settings: Option<serde_json::Value> = match tool {
        ToolId::Claude => read_json(&home.join(".claude/settings.json")).ok().flatten(),
        ToolId::Codex => None,
    };
    let chosen =
        settings.as_ref().and_then(|settings| settings.get("autoUpdatesChannel")?.as_str());
    if chosen == Some("stable") { "stable" } else { "latest" }
}

impl Latest {
    /// Version d'un paquet npm sur un canal, d'après le registre public.
    pub async fn published(&self, package: &str, channel: &str) -> Option<String> {
        let key = format!("{package}/{channel}");
        let known = self.0.lock().unwrap_or_else(PoisonError::into_inner).get(&key).cloned();
        if let Some((_, version)) = known.filter(|(at, _)| at.elapsed() < LATEST_LIFETIME) {
            return Some(version);
        }
        #[derive(Deserialize)]
        struct Manifest {
            version: String,
        }
        let url = format!("https://registry.npmjs.org/{key}");
        let mut command = run::command("curl");
        command.args(["-fsS", "--max-time", "8", "--proto", "=https", &url]);
        let output = run::capture(&mut command, Duration::from_secs(10)).await.ok()?;
        let version = serde_json::from_slice::<Manifest>(&output.stdout).ok()?.version;
        let mut known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        known.insert(key, (Instant::now(), version.clone()));
        Some(version)
    }
}

pub async fn describe(tool: ToolId, home: &Path, latest: Option<&Latest>) -> Tool {
    let found = find(tool, home);
    let current = async {
        match &found {
            Some(found) => version(&found.path).await,
            None => None,
        }
    };
    let published = async {
        match latest {
            Some(latest) => latest.published(package(tool), channel(tool, home)).await,
            None => None,
        }
    };
    let (version, latest_version) = tokio::join!(current, published);
    let text = |path: &PathBuf| path.to_string_lossy().into_owned();
    Tool {
        id: tool,
        name: name(tool).to_owned(),
        installed: found.is_some(),
        update_available: version
            .as_ref()
            .zip(latest_version.as_ref())
            .map(|(version, latest)| is_newer(latest, version)),
        version,
        path: found.as_ref().map(|found| text(&found.path)),
        method: found.as_ref().map(|found| found.method),
        other_paths: found.iter().flat_map(|found| found.others.iter().map(text)).collect(),
        latest_version,
        install_command: install_plan(tool).shown,
        update_command: found.as_ref().map(|found| update_plan(tool, found).shown),
    }
}

/// Juge une installation ou une mise à jour sur la version réellement obtenue.
pub async fn judge(
    name: &str,
    found: Option<Found>,
    before: Option<String>,
) -> Result<String, String> {
    let after = match found {
        Some(found) => version(&found.path).await,
        None => None,
    };
    match (before, after) {
        (_, None) => Err(format!("{name} does not start after this command")),
        (None, Some(after)) => Ok(format!("{name} {after}")),
        (Some(before), Some(after)) if is_newer(&before, &after) => {
            Err(format!("{name} went back from {before} to {after}"))
        }
        (Some(before), Some(after)) => Ok(format!("{name} {before} -> {after}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};

    fn executable(path: &Path) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    fn the_stable_channel_chosen_by_the_user_is_followed() {
        let home = tempfile::tempdir().unwrap();
        assert_eq!(channel(ToolId::Claude, home.path()), "latest");
        std::fs::create_dir(home.path().join(".claude")).unwrap();
        let settings = home.path().join(".claude/settings.json");
        std::fs::write(&settings, r#"{"autoUpdatesChannel":"stable"}"#).unwrap();
        assert_eq!(channel(ToolId::Claude, home.path()), "stable");
        assert_eq!(channel(ToolId::Codex, home.path()), "latest");
        std::fs::write(settings, "{").unwrap();
        assert_eq!(channel(ToolId::Claude, home.path()), "latest");
    }

    #[test]
    fn the_home_copy_wins_over_an_older_system_one() {
        let dir = tempfile::tempdir().unwrap();
        let (home, system) = (dir.path().join("home/bin"), dir.path().join("usr/bin"));
        let native = dir.path().join("home/share/claude/versions/2.1.356");
        executable(&native);
        std::fs::create_dir_all(&home).unwrap();
        symlink(&native, home.join("claude")).unwrap();
        executable(&system.join("claude"));
        let found = find_in("claude", &[home.clone(), system.clone(), home.clone()]).unwrap();
        assert_eq!(found.path, home.join("claude"));
        assert_eq!((found.method, found.writable), (InstallMethod::Native, true));
        assert_eq!(found.others, [system.join("claude")]);
        assert_eq!(find_in("codex", &[home, system]), None);
    }

    #[test]
    fn npm_copies_are_recognised_with_their_rights() {
        let dir = tempfile::tempdir().unwrap();
        let modules = dir.path().join("lib/node_modules");
        let real = modules.join("@openai/codex/node_modules/x/bin/codex");
        executable(&real);
        let bin = dir.path().join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        symlink(&real, bin.join("codex")).unwrap();
        let found = find_in("codex", std::slice::from_ref(&bin)).unwrap();
        assert_eq!((found.method, found.writable), (InstallMethod::Npm, true));
        std::fs::set_permissions(&modules, std::fs::Permissions::from_mode(0o555)).unwrap();
        assert!(!find_in("codex", &[bin]).unwrap().writable);
        std::fs::set_permissions(&modules, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    fn update_command_depends_on_the_installation() {
        let shown = |tool, method, writable| {
            let found = Found { path: "/x/bin/cli".into(), method, writable, others: vec![] };
            update_plan(tool, &found).shown
        };
        use InstallMethod::{Native, Npm};
        assert_eq!(shown(ToolId::Claude, Native, true), "claude install");
        assert_eq!(shown(ToolId::Claude, Npm, true), "claude update");
        assert_eq!(shown(ToolId::Claude, Npm, false), "claude install");
        assert_eq!(shown(ToolId::Codex, Native, true), "codex update");
        assert_eq!(shown(ToolId::Codex, Npm, true), "codex update");
        assert_eq!(shown(ToolId::Codex, Npm, false), CODEX_INSTALL);
    }

    #[test]
    fn versions() {
        assert_eq!(parse_version("2.1.356 (Claude Code)").as_deref(), Some("2.1.356"));
        assert_eq!(parse_version("codex-cli 0.179.0\n").as_deref(), Some("0.179.0"));
        assert_eq!(parse_version("erreur"), None);
        assert!(is_newer("2.1.10", "2.1.9") && !is_newer("2.1.9", "2.1.9"));
        assert!(!is_newer("2.1.9", "2.2.0"));
    }

    #[tokio::test]
    async fn an_installation_without_effect_is_a_failure() {
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join(".local/bin/codex");
        executable(&bin);
        std::fs::write(&bin, "#!/bin/sh\necho codex-cli 0.2.0\n").unwrap();
        let judge = |before: Option<&str>| {
            judge("Codex", find(ToolId::Codex, dir.path()), before.map(str::to_owned))
        };
        assert_eq!(judge(Some("0.1.0")).await.unwrap(), "Codex 0.1.0 -> 0.2.0");
        assert!(judge(Some("0.3.0")).await.is_err());
        std::fs::write(&bin, "#!/bin/sh\nexit 1\n").unwrap();
        assert!(judge(None).await.is_err());
    }
}
