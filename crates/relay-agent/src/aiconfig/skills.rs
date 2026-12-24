//! Skills : un dossier par skill, décrit par l'en-tête de son `SKILL.md`.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use relay_protocol::aiconfig::{ConfigProblem, Scope, Skill, Skills};
use relay_protocol::tools::ToolId;
use rustix::fs::OFlags;
use serde_json::Value;

use super::{
    Sources, list_dir, open_regular, problem, read_config, read_up_to, sort_problems, text,
};
use crate::accounts::AccountRef;

const MAX_SKILLS: usize = 2000;
const MAX_HEADER_BYTES: u64 = 64 * 1024;
const MAX_NAME_CHARS: usize = 256;
const MAX_DESCRIPTION_CHARS: usize = 4096;

/// Ce qui est commun aux skills d'un même dossier.
#[derive(Clone, Copy)]
struct Origin<'a> {
    tool: ToolId,
    scope: Scope,
    account_id: Option<&'a str>,
    project: Option<&'a str>,
    plugin: Option<&'a str>,
}

/// Clé de dédoublonnage : outil, compte ou projet, fichier réel.
type Key = (ToolId, Option<String>, Option<String>, PathBuf);

#[derive(Default)]
struct Collector {
    out: Skills,
    seen: HashSet<Key>,
    /// Fichiers réels déjà attribués à un compte.
    user_files: HashSet<(ToolId, PathBuf)>,
}

#[must_use]
pub fn skills(sources: &Sources) -> Skills {
    let mut found = Collector::default();
    for account in sources.accounts_of(ToolId::Claude) {
        let origin = Origin {
            tool: ToolId::Claude,
            scope: Scope::User,
            account_id: Some(&account.id),
            project: None,
            plugin: None,
        };
        found.scan(&account.config_dir.join("skills"), origin);
        plugins(account, &mut found);
    }
    for account in sources.accounts_of(ToolId::Codex) {
        let origin = Origin {
            tool: ToolId::Codex,
            scope: Scope::User,
            account_id: Some(&account.id),
            project: None,
            plugin: None,
        };
        let root = account.config_dir.join("skills");
        found.scan(&root, origin);
        // Skills livrés avec Codex.
        found.scan(&root.join(".system"), origin);
        found.scan(&sources.home.join(".agents/skills"), origin);
    }
    for project in sources.unique_projects() {
        let name = text(project);
        for (tool, folder) in [(ToolId::Claude, ".claude"), (ToolId::Codex, ".agents")] {
            let origin = Origin {
                tool,
                scope: Scope::Project,
                account_id: None,
                project: Some(&name),
                plugin: None,
            };
            found.scan(&project.join(folder).join("skills"), origin);
        }
    }
    let mut out = found.out;
    out.skills.sort_by(|a, b| {
        (a.tool, a.scope as u8, &a.account_id, &a.project_path, &a.name, &a.path).cmp(&(
            b.tool,
            b.scope as u8,
            &b.account_id,
            &b.project_path,
            &b.name,
            &b.path,
        ))
    });
    sort_problems(&mut out.problems);
    out
}

/// Plugins installés d'un compte Claude, sauf ceux que ses réglages désactivent.
fn plugins(account: &AccountRef, found: &mut Collector) {
    let registry = account.config_dir.join("plugins/installed_plugins.json");
    let Some(registry_value) = json(&registry, &mut found.out.problems) else { return };
    let settings = json(&account.config_dir.join("settings.json"), &mut found.out.problems);
    let enabled = settings.as_ref().and_then(|settings| settings.get("enabledPlugins"));
    let Some(installed) = registry_value.get("plugins").and_then(Value::as_object) else {
        problem(&mut found.out.problems, &registry, "registre de plugins de format inconnu");
        return;
    };
    // Tri explicite : l'ordre décide quelle entrée survit au dédoublonnage.
    let installed: BTreeMap<_, _> = installed.iter().collect();
    for (key, installs) in installed {
        if enabled.and_then(|enabled| enabled.get(key)?.as_bool()) == Some(false) {
            continue;
        }
        let plugin = key.split_once('@').map_or(key.as_str(), |(plugin, _)| plugin);
        for install in installs.as_array().into_iter().flatten() {
            let path = install.get("installPath").and_then(Value::as_str).map(Path::new);
            let Some(path) = path.filter(|path| path.is_absolute()) else { continue };
            let origin = Origin {
                tool: ToolId::Claude,
                scope: Scope::Plugin,
                account_id: Some(&account.id),
                project: install.get("projectPath").and_then(Value::as_str),
                plugin: Some(plugin),
            };
            found.scan(&path.join("skills"), origin);
        }
    }
}

fn json(path: &Path, problems: &mut Vec<ConfigProblem>) -> Option<Value> {
    let content = read_config(path, problems)?;
    serde_json::from_str(&content)
        .map_err(|error| {
            let message =
                format!("JSON invalide (ligne {}, colonne {})", error.line(), error.column());
            problem(problems, path, message);
        })
        .ok()
}

impl Collector {
    fn scan(&mut self, root: &Path, origin: Origin<'_>) {
        for directory in list_dir(root, &mut self.out.problems) {
            let hidden =
                directory.file_name().is_none_or(|name| name.as_encoded_bytes().starts_with(b"."));
            if hidden {
                continue;
            }
            if self.out.skills.len() >= MAX_SKILLS {
                problem(&mut self.out.problems, root, "limite de 2000 skills atteinte");
                return;
            }
            self.add(&directory, origin);
        }
    }

    fn add(&mut self, directory: &Path, origin: Origin<'_>) {
        let path = directory.join("SKILL.md");
        let data = open_regular(&path, OFlags::empty())
            .and_then(|file| file.map(|file| read_up_to(file, MAX_HEADER_BYTES)).transpose());
        let data = match data {
            Ok(Some(data)) => data,
            Ok(None) => return,
            Err(error) => {
                let message = format!("lecture impossible : {}", error.kind());
                problem(&mut self.out.problems, &path, message);
                return;
            }
        };
        let Ok(real) = std::fs::canonicalize(&path) else { return };
        if origin.account_id.is_some() {
            self.user_files.insert((origin.tool, real.clone()));
        } else if self.user_files.contains(&(origin.tool, real.clone())) {
            // Le home pris comme projet : déjà listé au niveau du compte.
            return;
        }
        let project_key = origin.project.filter(|_| origin.account_id.is_none()).map(str::to_owned);
        let account_key = origin.account_id.map(str::to_owned);
        if !self.seen.insert((origin.tool, account_key.clone(), project_key, real)) {
            return;
        }
        let header = parse_header(&String::from_utf8_lossy(&data)).unwrap_or_else(|| {
            problem(&mut self.out.problems, &path, "en-tête non terminé");
            Header::default()
        });
        let folder = directory.file_name().map(|name| name.to_string_lossy().into_owned());
        let name = header.name.filter(|name| !name.is_empty()).or(folder).unwrap_or_default();
        let name = match origin.plugin {
            Some(plugin) => format!("{plugin}:{name}"),
            None => name,
        };
        self.out.skills.push(Skill {
            name: name.chars().take(MAX_NAME_CHARS).collect(),
            description: header
                .description
                .filter(|description| !description.is_empty())
                .map(|description| description.chars().take(MAX_DESCRIPTION_CHARS).collect()),
            tool: origin.tool,
            scope: origin.scope,
            account_id: account_key,
            project_path: origin.project.map(str::to_owned),
            path: text(&path),
        });
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Header {
    pub(crate) name: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) license: Option<String>,
}

/// Lit l'en-tête YAML. `None` s'il n'est pas refermé.
pub(crate) fn parse_header(content: &str) -> Option<Header> {
    let mut lines = content.trim_start_matches('\u{feff}').lines();
    if lines.next().map(str::trim_end) != Some("---") {
        return Some(Header::default());
    }
    let mut block = Vec::new();
    loop {
        match lines.next()? {
            line if matches!(line.trim_end(), "---" | "...") => break,
            line => block.push(line),
        }
    }
    let mut header = Header::default();
    for (index, line) in block.iter().enumerate() {
        let Some((key, value)) = line.split_once(':') else { continue };
        let slot = match key {
            "name" => &mut header.name,
            "description" => &mut header.description,
            "license" => &mut header.license,
            _ => continue,
        };
        // Les lignes en retrait (ou vides) qui suivent appartiennent à la valeur.
        let following: Vec<&str> = block[index + 1..]
            .iter()
            .take_while(|line| line.starts_with([' ', '\t']) || line.trim().is_empty())
            .copied()
            .collect();
        *slot = Some(scalar(value.trim(), &following));
    }
    Some(header)
}

fn scalar(value: &str, following: &[&str]) -> String {
    if value.starts_with('|') {
        return block_scalar(following, false);
    }
    if value.starts_with('>') {
        return block_scalar(following, true);
    }
    let joined = std::iter::once(value)
        .chain(following.iter().map(|line| line.trim()))
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    if let Some(quoted) = joined.strip_prefix('"') {
        let mut out = String::new();
        let mut chars = quoted.chars();
        while let Some(c) = chars.next() {
            match c {
                '"' => break,
                '\\' => match chars.next() {
                    Some('n') => out.push('\n'),
                    Some('t') => out.push('\t'),
                    Some(other) => out.push(other),
                    None => {}
                },
                other => out.push(other),
            }
        }
        out
    } else if let Some(quoted) = joined.strip_prefix('\'') {
        let mut out = String::new();
        let mut chars = quoted.chars().peekable();
        while let Some(c) = chars.next() {
            // Deux apostrophes de suite en représentent une ; une seule ferme la valeur.
            if c == '\'' && chars.next_if_eq(&'\'').is_none() {
                break;
            }
            out.push(c);
        }
        out
    } else {
        joined.split(" #").next().unwrap_or_default().trim_end().to_owned()
    }
}

fn block_scalar(lines: &[&str], folded: bool) -> String {
    let indent = lines
        .iter()
        .find(|line| !line.trim().is_empty())
        .map_or(0, |line| line.len() - line.trim_start().len());
    let mut out = String::new();
    let mut previous_text = false;
    for line in lines {
        let line = line.get(indent..).unwrap_or_else(|| line.trim_start());
        let has_text = !line.trim().is_empty();
        if !folded {
            out.push_str(line);
            out.push('\n');
        } else if has_text {
            if previous_text {
                out.push(' ');
            }
            out.push_str(line);
        } else {
            out.push('\n');
        }
        previous_text = has_text;
    }
    out.trim().to_owned()
}

#[cfg(test)]
mod unit {
    use super::*;

    fn description(yaml: &str) -> Option<String> {
        parse_header(&format!("---\n{yaml}\n---\ncorps")).and_then(|header| header.description)
    }

    #[test]
    fn header_scalar_styles() {
        for (yaml, expected) in [
            ("description: simple # note", "simple"),
            ("description: \"a: \\\"b\\\" # c\"", "a: \"b\" # c"),
            ("description: 'l''outil'", "l'outil"),
            ("description: >-\n  une\n  ligne\n\n  autre\nname: x", "une ligne\nautre"),
            ("description: |\n  une\n    deux", "une\n  deux"),
            ("description:\n  suite\n  repliée", "suite repliée"),
        ] {
            assert_eq!(description(yaml).as_deref(), Some(expected), "{yaml}");
        }
    }

    #[test]
    fn header_absent_or_unterminated() {
        assert_eq!(parse_header("# titre"), Some(Header::default()));
        assert_eq!(parse_header("---\nname: x\n"), None);
    }
}
