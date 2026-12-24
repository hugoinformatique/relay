//! Copie des skills chez l'utilisateur et registre de ce que Relay y a mis.
//!
//! Fonctions synchrones, appelées sous verrou. Relay ne remplace et n'efface que les dossiers de son
//! registre, et ne passe jamais à travers un lien symbolique.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::Permissions;
use std::io::{self, Read, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use relay_protocol::library::{InstallSkill, InstalledSkill};
use relay_protocol::tools::ToolId;
use rustix::fs::OFlags;
use serde::{Deserialize, Serialize};

use super::{MAX_SKILL_BYTES, Skill};
use crate::accounts::AccountRef;
use crate::error::{ApiError, ApiResult};
use crate::paths::Paths;
use crate::util::{is_absent, now_ms, open_regular, random_hex, read_json, sha256_hex, write_json};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Record {
    id: String,
    name: String,
    source: String,
    path: String,
    commit: String,
    tree: String,
    installed_at_ms: i64,
    folders: Vec<Folder>,
    /// Chemin relatif et empreinte de chaque fichier installé.
    files: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Folder {
    /// Chemin réel.
    path: String,
    /// Plusieurs quand leurs dossiers `skills` sont le même.
    tools: BTreeSet<ToolId>,
}

impl Record {
    fn view(&self) -> InstalledSkill {
        let tools: BTreeSet<ToolId> =
            self.folders.iter().flat_map(|folder| folder.tools.iter().copied()).collect();
        InstalledSkill {
            id: self.id.clone(),
            name: self.name.clone(),
            source: self.source.clone(),
            path: self.path.clone(),
            commit: self.commit.clone(),
            tree: self.tree.clone(),
            tools: tools.into_iter().collect(),
            folders: self.folders.iter().map(|folder| folder.path.clone()).collect(),
            installed_at_ms: self.installed_at_ms,
            modified: self.folders.iter().any(|folder| self.changed(Path::new(&folder.path))),
        }
    }

    /// Vrai si le dossier diffère de ce qui a été installé. Un dossier disparu n'est pas modifié.
    fn changed(&self, folder: &Path) -> bool {
        match std::fs::symlink_metadata(folder) {
            Err(error) if is_absent(&error) => false,
            Ok(metadata) if metadata.is_dir() => {
                let mut seen = BTreeMap::new();
                let mut budget = MAX_SKILL_BYTES;
                fingerprint(folder, "", &self.files, &mut seen, &mut budget).is_err()
                    || seen != self.files
            }
            _ => true,
        }
    }
}

/// Empreintes d'un dossier. Échoue dès qu'il sort de ce qui était attendu.
fn fingerprint(
    folder: &Path,
    prefix: &str,
    expected: &BTreeMap<String, String>,
    seen: &mut BTreeMap<String, String>,
    budget: &mut u64,
) -> io::Result<()> {
    let differs = || io::Error::other("changed");
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name().into_string().map_err(|_| differs())?;
        let path = format!("{prefix}{name}");
        let kind = entry.file_type()?;
        if kind.is_dir() {
            fingerprint(&entry.path(), &format!("{path}/"), expected, seen, budget)?;
        } else if kind.is_file() && expected.contains_key(&path) {
            let file = open_regular(&entry.path(), OFlags::NOFOLLOW)?.ok_or_else(differs)?;
            *budget = budget.checked_sub(file.metadata()?.len()).ok_or_else(differs)?;
            let mut data = Vec::new();
            file.take(MAX_SKILL_BYTES).read_to_end(&mut data)?;
            seen.insert(path, sha256_hex(&data));
        } else {
            return Err(differs());
        }
    }
    Ok(())
}

fn registry(paths: &Paths) -> PathBuf {
    paths.state().join("library.json")
}

/// Le registre, débarrassé des dossiers disparus.
fn load(paths: &Paths) -> ApiResult<Vec<Record>> {
    let mut records: Vec<Record> = read_json(&registry(paths))
        .map_err(|error| ApiError::internal("the skill registry is unreadable", error))?
        .unwrap_or_default();
    let mut pruned = false;
    records.retain_mut(|record| {
        let before = record.folders.len();
        record.folders.retain(|folder| {
            !matches!(std::fs::symlink_metadata(&folder.path), Err(error) if is_absent(&error))
        });
        pruned |= before != record.folders.len();
        !record.folders.is_empty()
    });
    if pruned {
        save(paths, &records)?;
    }
    Ok(records)
}

fn save(paths: &Paths, records: &[Record]) -> ApiResult<()> {
    write_json(&registry(paths), &records)
        .map_err(|error| ApiError::internal("the skill registry could not be saved", error))
}

pub(super) fn list(paths: &Paths) -> ApiResult<Vec<InstalledSkill>> {
    Ok(load(paths)?.iter().map(Record::view).collect())
}

pub(super) fn install(
    paths: &Paths,
    accounts: &[AccountRef],
    skill: &Skill,
    request: &InstallSkill,
    tools: &[ToolId],
) -> ApiResult<InstalledSkill> {
    let mut records = load(paths)?;
    let previous = records
        .iter()
        .position(|record| record.source == request.source && record.path == request.path);
    let previous = previous.map(|index| records.remove(index));
    let targets = targets(paths, accounts, &skill.name, tools)?;

    // Tout est vérifié avant la première écriture.
    let ours = |folder: &str| {
        previous.as_ref().filter(|record| record.folders.iter().any(|f| f.path == folder))
    };
    for folder in &targets {
        let metadata = match std::fs::symlink_metadata(&folder.path) {
            Ok(metadata) => metadata,
            Err(error) if is_absent(&error) => continue,
            Err(error) => return Err(disk(error)),
        };
        let Some(record) = ours(&folder.path).filter(|_| metadata.is_dir()) else {
            let message = "a skill with this name is already there, not installed by Relay";
            return Err(ApiError::conflict("skill_exists", message));
        };
        if !request.replace && record.changed(Path::new(&folder.path)) {
            return Err(modified_error());
        }
    }
    // Copies qui ne sont plus demandées : retirées seulement si intactes.
    let obsolete: Vec<PathBuf> = previous
        .iter()
        .flat_map(|record| record.folders.iter().map(move |folder| (record, folder)))
        .filter(|(record, folder)| {
            !targets.iter().any(|target| target.path == folder.path)
                && is_real_dir(paths, Path::new(&folder.path))
                && !record.changed(Path::new(&folder.path))
        })
        .map(|(_, folder)| PathBuf::from(&folder.path))
        .collect();

    let id = match &previous {
        Some(record) => record.id.clone(),
        None => random_hex(16).map_err(disk)?,
    };
    let record = Record {
        id,
        name: skill.name.clone(),
        source: request.source.clone(),
        path: request.path.clone(),
        commit: request.commit.clone(),
        tree: skill.tree.clone(),
        installed_at_ms: now_ms(),
        files: skill.files.iter().map(|file| (file.path.clone(), sha256_hex(&file.data))).collect(),
        folders: targets,
    };

    let mut change = Change::default();
    for folder in &record.folders {
        change.put(Path::new(&folder.path), skill).map_err(disk)?;
    }
    for folder in &obsolete {
        change.take(folder).map_err(disk)?;
    }
    let view = record.view();
    records.push(record);
    save(paths, &records)?;
    change.commit();
    Ok(view)
}

pub(super) fn remove(paths: &Paths, id: &str, force: bool) -> ApiResult<()> {
    let mut records = load(paths)?;
    let index = records.iter().position(|record| record.id == id);
    let index = index.ok_or_else(|| ApiError::not_found("not_found", "unknown installed skill"))?;
    let record = records.remove(index);
    let folders: Vec<&Path> = record.folders.iter().map(|folder| Path::new(&folder.path)).collect();
    if !force && folders.iter().any(|folder| record.changed(folder)) {
        return Err(modified_error());
    }
    let mut change = Change::default();
    // Un dossier devenu un lien, ou passé sous un lien, est laissé en place.
    for folder in folders.into_iter().filter(|folder| is_real_dir(paths, folder)) {
        change.take(folder).map_err(disk)?;
    }
    save(paths, &records)?;
    change.commit();
    Ok(())
}

fn modified_error() -> ApiError {
    ApiError::conflict("skill_modified", "this skill was changed by hand since it was installed")
}

fn disk(error: io::Error) -> ApiError {
    ApiError::internal("the skill files could not be written", error)
}

/// Vrai dossier du home, sans lien symbolique sur le chemin.
fn is_real_dir(paths: &Paths, folder: &Path) -> bool {
    let Ok(home) = std::fs::canonicalize(&paths.home) else { return false };
    std::fs::symlink_metadata(folder).is_ok_and(|metadata| metadata.is_dir())
        && std::fs::canonicalize(folder).is_ok_and(|real| real == folder && real.starts_with(&home))
}

/// Dossiers à créer, par chemin réel.
fn targets(
    paths: &Paths,
    accounts: &[AccountRef],
    name: &str,
    tools: &[ToolId],
) -> ApiResult<Vec<Folder>> {
    let home = std::fs::canonicalize(&paths.home).map_err(disk)?;
    let mut roots = Vec::new();
    for tool in tools {
        match tool {
            ToolId::Claude => {
                let claude = accounts.iter().filter(|account| account.tool == ToolId::Claude);
                let before = roots.len();
                roots.extend(claude.map(|account| (*tool, account.config_dir.join("skills"))));
                if roots.len() == before {
                    return Err(ApiError::invalid("no_tool", "Claude Code has no account here"));
                }
            }
            ToolId::Codex => roots.push((*tool, paths.home.join(".agents/skills"))),
        }
    }
    let mut targets: Vec<Folder> = Vec::new();
    for (tool, root) in roots {
        let real = real_path(&root).filter(|real| real.starts_with(&home)).ok_or_else(|| {
            ApiError::invalid("outside_home", "the skills folder leads outside your home")
        })?;
        let path = real.join(name).into_os_string().into_string();
        let path = path.map_err(|_| disk(io::Error::other("folder name is not UTF-8")))?;
        match targets.iter_mut().find(|folder| folder.path == path) {
            Some(folder) => {
                folder.tools.insert(tool);
            }
            None => targets.push(Folder { path, tools: BTreeSet::from([tool]) }),
        }
    }
    Ok(targets)
}

/// Chemin réel d'un dossier qui n'existe peut-être pas encore. `None` pour un lien cassé.
fn real_path(path: &Path) -> Option<PathBuf> {
    match std::fs::canonicalize(path) {
        Ok(real) => Some(real),
        Err(_) if std::fs::symlink_metadata(path).is_ok() => None,
        Err(_) => Some(real_path(path.parent()?)?.join(path.file_name()?)),
    }
}

/// Renommages à défaire tant que `commit` n'a pas été appelé.
#[derive(Default)]
struct Change {
    /// Dossiers mis de côté : (emplacement d'origine, copie).
    taken: Vec<(PathBuf, PathBuf)>,
    /// Dossiers écrits par nous.
    placed: Vec<PathBuf>,
    /// Dossiers parents créés, du plus haut au plus bas.
    parents: Vec<PathBuf>,
    done: bool,
}

impl Change {
    fn aside(folder: &Path) -> io::Result<PathBuf> {
        let parent = folder.parent().ok_or_else(|| io::Error::other("folder has no parent"))?;
        Ok(parent.join(format!(".relay-{}", random_hex(8)?)))
    }

    /// Met un dossier de côté.
    fn take(&mut self, folder: &Path) -> io::Result<()> {
        let aside = Self::aside(folder)?;
        std::fs::rename(folder, &aside)?;
        self.taken.push((folder.to_path_buf(), aside));
        Ok(())
    }

    /// Écrit la skill à côté, puis la met en place d'un renommage.
    fn put(&mut self, folder: &Path, skill: &Skill) -> io::Result<()> {
        let parent = folder.parent().ok_or_else(|| io::Error::other("folder has no parent"))?;
        let absent: Vec<&Path> = parent.ancestors().take_while(|path| !path.exists()).collect();
        for path in absent.into_iter().rev() {
            std::fs::create_dir(path)?;
            self.parents.push(path.to_path_buf());
        }
        let staged = Self::aside(folder)?;
        let written = write_skill(&staged, skill).and_then(|()| {
            if std::fs::symlink_metadata(folder).is_ok() {
                self.take(folder)?;
            }
            std::fs::rename(&staged, folder)
        });
        match written {
            Ok(()) => self.placed.push(folder.to_path_buf()),
            Err(_) => {
                let _ = std::fs::remove_dir_all(&staged);
            }
        }
        written
    }

    fn commit(mut self) {
        self.done = true;
        for (_, aside) in &self.taken {
            if let Err(error) = std::fs::remove_dir_all(aside) {
                tracing::warn!(kind = %error.kind(), "an old skill copy could not be removed");
            }
        }
    }
}

impl Drop for Change {
    fn drop(&mut self) {
        if self.done {
            return;
        }
        for folder in &self.placed {
            let _ = std::fs::remove_dir_all(folder);
        }
        for (folder, aside) in self.taken.iter().rev() {
            if let Err(error) = std::fs::rename(aside, folder) {
                tracing::error!(kind = %error.kind(), "a skill folder could not be restored");
            }
        }
        for parent in self.parents.iter().rev() {
            let _ = std::fs::remove_dir(parent);
        }
    }
}

/// Droits fixés ici, jamais repris du dépôt : 0755 ou 0644, sans setuid.
fn write_skill(root: &Path, skill: &Skill) -> io::Result<()> {
    let folder = |path: &Path| {
        std::fs::create_dir(path)?;
        std::fs::set_permissions(path, Permissions::from_mode(0o755))
    };
    folder(root)?;
    for file in &skill.files {
        let path = root.join(&file.path);
        let absent: Vec<&Path> = path
            .ancestors()
            .skip(1)
            .take_while(|parent| *parent != root && !parent.exists())
            .collect();
        for parent in absent.into_iter().rev() {
            folder(parent)?;
        }
        let mode = if file.executable { 0o755 } else { 0o644 };
        let mut out =
            std::fs::OpenOptions::new().write(true).create_new(true).mode(mode).open(&path)?;
        out.write_all(&file.data)?;
        out.set_permissions(Permissions::from_mode(mode))?;
        out.sync_all()?;
    }
    Ok(())
}
