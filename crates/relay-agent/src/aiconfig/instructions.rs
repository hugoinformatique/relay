//! Fichiers de consignes (`CLAUDE.md`, `AGENTS.md`, règles).

use std::collections::HashSet;
use std::io::{Read, Seek};
use std::path::{Path, PathBuf};

use relay_protocol::aiconfig::{InstructionContent, InstructionFile, Instructions, Scope};
use relay_protocol::tools::ToolId;
use rustix::fs::OFlags;

use super::{MAX_DIR_ENTRIES, Sources, list_dir, open_regular, text};
use crate::error::{ApiError, ApiResult};
use crate::util;

const MAX_FILES: usize = 500;
const MAX_CONTENT_BYTES: u64 = 256 * 1024;
const MAX_RULES_DEPTH: usize = 8;

/// Fichier retenu, avec son chemin réel pour la lecture.
struct Found {
    file: InstructionFile,
    real: PathBuf,
}

#[derive(Clone, Copy)]
struct Origin<'a> {
    tool: ToolId,
    account_id: Option<&'a str>,
    project: Option<&'a str>,
}

struct Collector {
    files: Vec<Found>,
    seen: HashSet<(ToolId, Option<String>, Option<String>, PathBuf)>,
    user_files: HashSet<(ToolId, PathBuf)>,
    home: Option<PathBuf>,
}

#[must_use]
pub fn instructions(sources: &Sources) -> Instructions {
    Instructions { files: collect(sources).into_iter().map(|found| found.file).collect() }
}

/// L'identifiant est seulement comparé à ceux de la liste courante, jamais lu comme un chemin.
pub fn instruction_content(sources: &Sources, id: &str) -> ApiResult<InstructionContent> {
    let missing = || ApiError::not_found("instruction_not_found", "unknown instruction file");
    let found =
        collect(sources).into_iter().find(|found| found.file.id == id).ok_or_else(missing)?;
    let unreadable = |error| ApiError::internal("instruction file unreadable", error);
    // Le chemin est déjà résolu : un lien apparu depuis le contrôle est refusé.
    let mut handle =
        open_regular(&found.real, OFlags::NOFOLLOW).map_err(unreadable)?.ok_or_else(missing)?;
    let mut data = Vec::new();
    handle.by_ref().take(MAX_CONTENT_BYTES).read_to_end(&mut data).map_err(unreadable)?;
    let position = handle.stream_position().map_err(unreadable)?;
    let truncated = handle.metadata().map_err(unreadable)?.len() > position;
    if truncated {
        // Ne pas terminer sur un caractère coupé en deux.
        if let Err(error) = std::str::from_utf8(&data)
            && error.error_len().is_none()
        {
            data.truncate(error.valid_up_to());
        }
    }
    let content = String::from_utf8_lossy(&data).into_owned();
    Ok(InstructionContent { file: found.file, content, truncated })
}

fn collect(sources: &Sources) -> Vec<Found> {
    let mut found = Collector {
        files: Vec::new(),
        seen: HashSet::new(),
        user_files: HashSet::new(),
        home: std::fs::canonicalize(&sources.home).ok(),
    };
    for account in &sources.accounts {
        let origin = Origin { tool: account.tool, account_id: Some(&account.id), project: None };
        let dir = &account.config_dir;
        let roots = found.roots(dir);
        match account.tool {
            ToolId::Claude => {
                found.add(&dir.join("CLAUDE.md"), Scope::User, origin, &roots);
                found.rules(&dir.join("rules"), Scope::User, origin, &roots);
            }
            ToolId::Codex => {
                for name in ["AGENTS.md", "AGENTS.override.md"] {
                    found.add(&dir.join(name), Scope::User, origin, &roots);
                }
            }
        }
    }
    for project in sources.unique_projects() {
        let name = text(project);
        let roots = found.roots(project);
        let claude = Origin { tool: ToolId::Claude, account_id: None, project: Some(&name) };
        for file in ["CLAUDE.md", ".claude/CLAUDE.md"] {
            found.add(&project.join(file), Scope::Project, claude, &roots);
        }
        found.add(&project.join("CLAUDE.local.md"), Scope::Local, claude, &roots);
        found.rules(&project.join(".claude/rules"), Scope::Project, claude, &roots);
        let codex = Origin { tool: ToolId::Codex, ..claude };
        for file in ["AGENTS.md", "AGENTS.override.md"] {
            found.add(&project.join(file), Scope::Project, codex, &roots);
        }
    }
    found.files.sort_by(|a, b| {
        let (a, b) = (&a.file, &b.file);
        (a.tool, a.scope as u8, &a.account_id, &a.project_path, &a.path).cmp(&(
            b.tool,
            b.scope as u8,
            &b.account_id,
            &b.project_path,
            &b.path,
        ))
    });
    found.files
}

impl Collector {
    /// Dossiers réels où un fichier de consignes a le droit de se trouver.
    fn roots(&self, base: &Path) -> Vec<PathBuf> {
        self.home.iter().cloned().chain(std::fs::canonicalize(base).ok()).collect()
    }

    fn add(&mut self, path: &Path, scope: Scope, origin: Origin<'_>, roots: &[PathBuf]) {
        if self.files.len() >= MAX_FILES {
            return;
        }
        let Ok(real) = std::fs::canonicalize(path) else { return };
        // La cible doit rester du Markdown : un lien ne doit pas faire servir un fichier de clés.
        let markdown = real.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("md"));
        if !markdown || !roots.iter().any(|root| real.starts_with(root)) {
            return;
        }
        let Ok(metadata) = std::fs::metadata(&real) else { return };
        if !metadata.is_file() {
            return;
        }
        if origin.account_id.is_some() {
            self.user_files.insert((origin.tool, real.clone()));
        } else if self.user_files.contains(&(origin.tool, real.clone())) {
            return;
        }
        let account_id = origin.account_id.map(str::to_owned);
        let project_path = origin.project.map(str::to_owned);
        let key = (origin.tool, account_id.clone(), project_path.clone(), real.clone());
        if !self.seen.insert(key) {
            return;
        }
        let shown = text(path);
        let identity =
            format!("{:?}\0{:?}\0{account_id:?}\0{project_path:?}\0{shown}", origin.tool, scope);
        let mut id = util::sha256_hex(identity.as_bytes());
        id.truncate(24);
        let file = InstructionFile {
            id,
            name: path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            tool: origin.tool,
            scope,
            account_id,
            project_path,
            path: shown,
            size_bytes: metadata.len(),
            modified_at_ms: metadata.modified().ok().map(util::to_ms),
        };
        self.files.push(Found { file, real });
    }

    /// Parcours des règles, liens de dossiers compris, sans boucle.
    fn rules(&mut self, root: &Path, scope: Scope, origin: Origin<'_>, roots: &[PathBuf]) {
        let mut pending = vec![(root.to_path_buf(), 0)];
        let mut visited = HashSet::new();
        let mut examined = 0;
        // Les consignes n'ont pas de liste de problèmes : un dossier illisible est passé.
        let mut ignored = Vec::new();
        while let Some((directory, depth)) = pending.pop() {
            let Ok(real) = std::fs::canonicalize(&directory) else { continue };
            if !roots.iter().any(|allowed| real.starts_with(allowed)) || !visited.insert(real) {
                continue;
            }
            for path in list_dir(&directory, &mut ignored) {
                examined += 1;
                if examined > MAX_DIR_ENTRIES || self.files.len() >= MAX_FILES {
                    return;
                }
                if path.is_dir() {
                    if depth < MAX_RULES_DEPTH {
                        pending.push((path, depth + 1));
                    }
                } else if path.extension().is_some_and(|ext| ext == "md") {
                    self.add(&path, scope, origin, roots);
                }
            }
        }
    }
}
