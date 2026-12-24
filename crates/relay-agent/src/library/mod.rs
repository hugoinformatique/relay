//! Bibliothèque de skills : banques GitHub, aperçu, installation et retrait.
//!
//! Le contenu vient d'inconnus et parlera à un agent qui agit : il est lu dans des dépôts nus,
//! jamais exécuté, et rien n'est écrit chez l'utilisateur avant d'avoir été entièrement contrôlé.

mod install;
mod repo;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;

use axum::http::StatusCode;
use relay_protocol::library::{
    Bank, BankContent, BankSkill, InstallSkill, InstalledSkill, Library, Pick, SkillFile,
    SkillPreview, SkillWarning,
};
use relay_protocol::tools::ToolId;
use serde::{Deserialize, Serialize};
use tokio::sync::watch;

use self::repo::{Entry, Kind, Repo};
use crate::accounts::AccountRef;
use crate::aiconfig::parse_header;
use crate::error::{ApiError, ApiResult};
use crate::paths::Paths;
use crate::util::{create_private_dir, now_ms, read_json, write_json};

const GITHUB: &str = "https://github.com";
const MAX_SOURCE_PART: usize = 100;
const MAX_SKILLS: usize = 400;
const MAX_REPOS: usize = 12;
const MAX_FILES: usize = 500;
const MAX_SKILL_BYTES: u64 = 25 * 1024 * 1024;
/// Plus petit fichier que le filtre du téléchargement laisse de côté.
const FILTERED_BYTES: u64 = 256 * 1024;
const MAX_CONTENT_BYTES: usize = 200 * 1024;
const MAX_NAME_CHARS: usize = 64;
const MAX_DESCRIPTION_CHARS: usize = 4096;
const EXCLUDED: [&str; 6] = ["test", "tests", "fixtures", "node_modules", "template", "templates"];
const HIDDEN_ALLOWED: [&str; 3] = [".claude", ".agents", ".curated"];
const PROGRAMS: [&str; 13] =
    ["sh", "bash", "zsh", "py", "js", "mjs", "cjs", "ts", "rb", "pl", "php", "ps1", "bat"];

#[derive(Debug, Deserialize)]
struct Catalog {
    banks: Vec<CatalogBank>,
    picks: Vec<Pick>,
}

#[derive(Debug, Deserialize)]
struct CatalogBank {
    source: String,
    title: String,
    summary: String,
    /// Licence par défaut quand le dépôt n'a pas de fichier.
    license: Option<String>,
}

fn catalog() -> &'static Catalog {
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(|| {
        serde_json::from_str(include_str!("catalog.json")).unwrap_or_else(|error| {
            tracing::error!(%error, "invalid skill catalog");
            Catalog { banks: Vec::new(), picks: Vec::new() }
        })
    })
}

/// État d'un dépôt local, rangé dans le dépôt lui-même.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct State {
    source: String,
    head: String,
    checked_at_ms: i64,
    used_at_ms: i64,
}

type Flight = watch::Receiver<Option<ApiResult<()>>>;

struct Inner {
    paths: Paths,
    base: String,
    /// Durée pendant laquelle une liste est rendue sans interroger GitHub.
    fresh_ms: i64,
    /// Attente d'une requête avant `bank_slow`.
    patience: Duration,
    /// Téléchargement en cours, un seul par source.
    flights: Mutex<HashMap<String, Flight>>,
    /// Une seule écriture chez l'utilisateur à la fois.
    lock: Arc<tokio::sync::Mutex<()>>,
}

pub struct Store(Arc<Inner>);

/// Skill lue en entier et contrôlée, prête à être montrée ou installée.
pub(crate) struct Skill {
    name: String,
    description: Option<String>,
    tree: String,
    files: Vec<File>,
    license: Option<String>,
}

pub(crate) struct File {
    path: String,
    executable: bool,
    data: Vec<u8>,
}

impl Skill {
    fn skill_md(&self) -> &[u8] {
        let file = self.files.iter().find(|file| file.path == "SKILL.md");
        file.map_or(&[], |file| file.data.as_slice())
    }
}

/// Skill repérée dans un arbre.
struct Found {
    path: String,
    tree: String,
    header: String,
}

impl Store {
    #[must_use]
    pub fn new(paths: &Paths) -> Self {
        let base = std::env::var("RELAY_SKILLS_BASE")
            .ok()
            .filter(|_| cfg!(debug_assertions))
            .unwrap_or_else(|| GITHUB.to_owned());
        Self::at(paths, base, 10 * 60 * 1000, Duration::from_secs(20))
    }

    fn at(paths: &Paths, base: String, fresh_ms: i64, patience: Duration) -> Self {
        Self(Arc::new(Inner {
            paths: paths.clone(),
            base,
            fresh_ms,
            patience,
            flights: Mutex::default(),
            lock: Arc::default(),
        }))
    }

    /// Catalogue et skills installées, sans réseau.
    pub async fn overview(&self) -> ApiResult<Library> {
        let installed = self.locked(install::list).await?;
        let catalog = catalog();
        let banks = catalog.banks.iter().map(|bank| Bank {
            source: bank.source.clone(),
            title: bank.title.clone(),
            summary: bank.summary.clone(),
        });
        Ok(Library { banks: banks.collect(), picks: catalog.picks.clone(), installed })
    }

    pub async fn bank(&self, source: &str) -> ApiResult<BankContent> {
        check_source(source)?;
        self.ensure(source).await?;
        let repo = self.0.repo(source);
        let mut state = self.0.state(source).ok_or_else(repo::slow)?;
        state.used_at_ms = now_ms();
        self.0.save(&state)?;
        let (root, committed_at_ms) = repo.commit_info(&state.head).await?;
        let entries = repo.list(&root).await?;
        let (found, truncated) = discover(&repo, &root, &entries).await?;
        let skills: Vec<BankSkill> = found
            .into_iter()
            .filter_map(|found| {
                let header = parse_header(&found.header).unwrap_or_default();
                Some(BankSkill {
                    name: skill_name(header.name.as_deref(), &found.path, source)?,
                    description: describe(header.description),
                    path: found.path,
                    tree: found.tree,
                })
            })
            .collect();
        if skills.is_empty() {
            return Err(repo::empty());
        }
        Ok(BankContent {
            source: source.to_owned(),
            commit: state.head,
            committed_at_ms,
            skills,
            truncated,
        })
    }

    pub async fn preview(&self, source: &str, commit: &str, path: &str) -> ApiResult<SkillPreview> {
        let skill = self.read_skill(source, commit, path).await?;
        let content = String::from_utf8_lossy(skill.skill_md()).into_owned();
        let warnings = warnings(&skill.files, &content);
        let mut end = content.len().min(MAX_CONTENT_BYTES);
        while !content.is_char_boundary(end) {
            end -= 1;
        }
        let files = skill.files.iter().map(|file| SkillFile {
            path: file.path.clone(),
            size_bytes: file.data.len() as u64,
            program: is_program(file),
        });
        Ok(SkillPreview {
            source: source.to_owned(),
            commit: commit.to_owned(),
            path: path.to_owned(),
            files: files.collect(),
            truncated: end < content.len(),
            content: content[..end].to_owned(),
            warnings,
            name: skill.name,
            description: skill.description,
            tree: skill.tree,
            license: skill.license,
        })
    }

    pub async fn install(
        &self,
        request: InstallSkill,
        accounts: Vec<AccountRef>,
    ) -> ApiResult<InstalledSkill> {
        let mut tools: Vec<ToolId> = request.tools.clone();
        tools.sort_unstable();
        tools.dedup();
        if tools.is_empty() {
            return Err(ApiError::invalid("no_tool", "choose at least one tool"));
        }
        let skill = self.read_skill(&request.source, &request.commit, &request.path).await?;
        self.locked(move |paths| install::install(paths, &accounts, &skill, &request, &tools)).await
    }

    pub async fn remove(&self, id: String, force: bool) -> ApiResult<()> {
        self.locked(move |paths| install::remove(paths, &id, force)).await
    }

    /// Travail disque sous verrou. Le verrou suit la tâche : une requête abandonnée ne le rend pas
    /// avant la fin des écritures.
    async fn locked<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Paths) -> ApiResult<T> + Send + 'static,
    ) -> ApiResult<T> {
        let guard = Arc::clone(&self.0.lock).lock_owned().await;
        let paths = self.0.paths.clone();
        tokio::task::spawn_blocking(move || {
            let _guard = guard;
            work(&paths)
        })
        .await
        .map_err(|error| ApiError::internal("the operation stopped", error))?
    }

    /// Rend une copie locale assez récente, ou la plus ancienne si GitHub ne répond pas.
    async fn ensure(&self, source: &str) -> ApiResult<()> {
        let local = self.0.state(source);
        if let Some(state) = &local
            && now_ms() - state.checked_at_ms < self.0.fresh_ms
        {
            return Ok(());
        }
        let mut flight = self.flight(source);
        let done = tokio::time::timeout(self.0.patience, flight.wait_for(Option::is_some)).await;
        let result = match done {
            Err(_) => Err(repo::slow()),
            Ok(Err(error)) => Err(ApiError::internal("the download stopped", error)),
            Ok(Ok(result)) => result.clone().unwrap_or_else(|| Err(repo::slow())),
        };
        match result {
            Err(error)
                if local.is_some()
                    && matches!(error.code, "bank_unreachable" | "bank_slow" | "git_missing") =>
            {
                Ok(())
            }
            other => other,
        }
    }

    /// Le téléchargement vit dans sa propre tâche : il survit à la requête qui l'a lancé.
    fn flight(&self, source: &str) -> Flight {
        let mut flights = self.0.flights.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(flight) = flights.get(source)
            && flight.has_changed().is_ok()
        {
            return flight.clone();
        }
        let (sender, receiver) = watch::channel(None);
        flights.insert(source.to_owned(), receiver.clone());
        let inner = Arc::clone(&self.0);
        let source = source.to_owned();
        tokio::spawn(async move {
            let result = inner.refresh(&source).await;
            if let Err(error) = &result {
                tracing::warn!(source, code = error.code, "skill bank refresh failed");
            }
            inner.flights.lock().unwrap_or_else(PoisonError::into_inner).remove(&source);
            let succeeded = result.is_ok();
            let _ = sender.send(Some(result));
            if succeeded {
                inner.purge().await;
            }
        });
        receiver
    }

    async fn read_skill(&self, source: &str, commit: &str, path: &str) -> ApiResult<Skill> {
        check_source(source)?;
        let expired =
            || ApiError::conflict("preview_expired", "this version is gone, open the skill again");
        let full_sha = matches!(commit.len(), 40 | 64)
            && commit.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
        let repo = self.0.repo(source);
        if !full_sha || self.0.state(source).is_none() || !repo.has_commit(commit).await? {
            return Err(expired());
        }
        let (root, _) = repo.commit_info(commit).await?;
        let entries = repo.list(&root).await?;
        let (found, _) = discover(&repo, &root, &entries).await?;
        // Le chemin reçu n'est jamais passé à Git : il ne sert qu'à choisir parmi les skills vues.
        let found = found
            .into_iter()
            .find(|found| found.path == path)
            .ok_or_else(|| invalid_skill("there is no skill at this path"))?;
        let header = parse_header(&found.header).unwrap_or_default();
        let name = skill_name(header.name.as_deref(), path, source)
            .ok_or_else(|| invalid_skill("this skill has no usable name"))?;
        let files = read_files(&repo, &found.tree).await?;
        let license = match license_from_files(&repo, path, &entries).await? {
            Some(recognized) => {
                recognized.or_else(|| header.license.as_deref().and_then(named_license))
            }
            None => header.license.as_deref().and_then(named_license).or_else(|| {
                let bank = catalog().banks.iter().find(|bank| bank.source == source);
                bank.and_then(|bank| bank.license.clone())
            }),
        };
        let description = describe(header.description);
        Ok(Skill { name, description, tree: found.tree, files, license })
    }
}

impl Inner {
    fn root(&self) -> PathBuf {
        self.paths.state().join("library")
    }

    fn repo(&self, source: &str) -> Repo {
        let protocol = if self.base.starts_with("file://") { "file" } else { "https" };
        let dir = self.root().join(format!("{}.git", source.replace('/', "--")));
        Repo { dir, home: self.root(), protocol }
    }

    /// `None` si le dépôt n'est pas complet ou appartient à une autre source de même nom de dossier.
    fn state(&self, source: &str) -> Option<State> {
        let path = self.repo(source).dir.join("relay.json");
        read_json::<State>(&path).ok().flatten().filter(|state| state.source == source)
    }

    fn save(&self, state: &State) -> ApiResult<()> {
        write_json(&self.repo(&state.source).dir.join("relay.json"), state)
            .map_err(|error| ApiError::internal("the bank state could not be saved", error))
    }

    async fn refresh(&self, source: &str) -> ApiResult<()> {
        create_private_dir(&self.root()).map_err(|error| {
            ApiError::internal("the library folder could not be created", error)
        })?;
        let repo = self.repo(source);
        let url = format!("{}/{source}.git", self.base);
        let mut state = self.state(source);
        // Les téléchargements successifs s'empilent : repartir de zéro avant la limite.
        if state.is_some() && repo.size().await > repo::MAX_REPO_BYTES / 2 {
            state = None;
        }
        if let Some(state) = &mut state {
            repo.set_url(&url).await?;
            if repo.remote_head().await?.as_deref() == Some(state.head.as_str()) {
                state.checked_at_ms = now_ms();
                return self.save(state);
            }
        } else {
            let _ = tokio::fs::remove_dir_all(&repo.dir).await;
            repo.init().await?;
            repo.set_url(&url).await?;
        }
        match repo.fetch().await {
            Ok(head) => {
                let now = now_ms();
                let used_at_ms = state.map_or(now, |state| state.used_at_ms);
                let source = source.to_owned();
                self.save(&State { source, head, checked_at_ms: now, used_at_ms })
            }
            Err(error) => {
                if state.is_none() || error.code == "bank_too_big" {
                    let _ = tokio::fs::remove_dir_all(&repo.dir).await;
                }
                Err(error)
            }
        }
    }

    /// Ne garde que les dépôts les plus récemment lus.
    async fn purge(&self) {
        let _guard = self.lock.lock().await;
        let root = self.root();
        let busy: Vec<PathBuf> = {
            let flights = self.flights.lock().unwrap_or_else(PoisonError::into_inner);
            flights.keys().map(|source| self.repo(source).dir).collect()
        };
        let _ = tokio::task::spawn_blocking(move || {
            let mut repos = BTreeMap::new();
            for entry in std::fs::read_dir(root).into_iter().flatten().flatten() {
                let dir = entry.path();
                if dir.extension().is_some_and(|extension| extension == "git")
                    && !busy.contains(&dir)
                {
                    // Sans état : peut-être un téléchargement qui vient de commencer.
                    if let Ok(Some(state)) = read_json::<State>(&dir.join("relay.json")) {
                        repos.insert((state.used_at_ms, dir.clone()), dir);
                    }
                }
            }
            let excess = (repos.len() + busy.len()).saturating_sub(MAX_REPOS);
            for dir in repos.into_values().take(excess) {
                let _ = std::fs::remove_dir_all(dir);
            }
        })
        .await;
    }
}

fn check_source(source: &str) -> ApiResult<()> {
    let part = |part: &str| {
        !matches!(part, "" | "." | "..")
            && !part.starts_with('-')
            && part.len() <= MAX_SOURCE_PART
            && part.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
    };
    match source.split_once('/') {
        Some((owner, name)) if part(owner) && part(name) => Ok(()),
        _ => Err(ApiError::invalid("invalid_source", "expected owner/repository")),
    }
}

fn invalid_skill(message: &str) -> ApiError {
    ApiError::invalid("invalid_skill", message)
}

fn unsafe_skill(message: &str) -> ApiError {
    ApiError::invalid("unsafe_skill", message)
}

fn skill_too_big() -> ApiError {
    let message = "a skill is limited to 500 files and 25 MiB";
    ApiError::new(StatusCode::UNPROCESSABLE_ENTITY, "skill_too_big", message)
}

/// Dossiers qui contiennent un `SKILL.md`, triés, avec leur en-tête ; vrai si la liste est coupée.
async fn discover(repo: &Repo, root: &str, entries: &[Entry]) -> ApiResult<(Vec<Found>, bool)> {
    let trees: HashMap<&[u8], &str> = entries
        .iter()
        .filter(|entry| entry.kind == Kind::Tree)
        .map(|entry| (entry.path.as_slice(), entry.oid.as_str()))
        .collect();
    let mut found: Vec<(&str, &str, &str)> = entries
        .iter()
        .filter(|entry| entry.is_file())
        .filter_map(|entry| {
            let path = std::str::from_utf8(&entry.path).ok()?;
            let folder = match path.strip_suffix("SKILL.md")? {
                "" => "",
                prefix => prefix.strip_suffix('/')?,
            };
            if !listed(folder) {
                return None;
            }
            let tree = if folder.is_empty() { root } else { trees.get(folder.as_bytes())? };
            Some((folder, tree, entry.oid.as_str()))
        })
        .collect();
    found.sort_unstable();
    found.dedup_by_key(|found| found.0);
    let truncated = found.len() > MAX_SKILLS;
    found.truncate(MAX_SKILLS);
    let oids: Vec<&str> = found.iter().map(|found| found.2).collect();
    let headers = repo.blobs(&oids).await?;
    let found = found.into_iter().map(|(path, tree, oid)| Found {
        path: path.to_owned(),
        tree: tree.to_owned(),
        // Absent : `SKILL.md` de plus de 256 Kio, lu seulement avec la skill.
        header: headers.get(oid).map_or_else(String::new, |data| head_of(data)),
    });
    Ok((found.collect(), truncated))
}

fn head_of(data: &[u8]) -> String {
    String::from_utf8_lossy(&data[..data.len().min(64 * 1024)]).into_owned()
}

fn listed(folder: &str) -> bool {
    folder.is_empty()
        || folder.split('/').all(|part| {
            !EXCLUDED.contains(&part) && (!part.starts_with('.') || HIDDEN_ALLOWED.contains(&part))
        })
}

/// Chemin relatif qui reste dans son dossier et ne touche pas à Git.
fn safe_path(path: &[u8]) -> Option<&str> {
    let path = std::str::from_utf8(path).ok()?;
    let safe = !path.chars().any(char::is_control)
        && path
            .split('/')
            .all(|part| !matches!(part, "" | "." | "..") && !part.eq_ignore_ascii_case(".git"));
    safe.then_some(path)
}

/// Contrôle tout le dossier avant de lire, puis lit tout.
async fn read_files(repo: &Repo, tree: &str) -> ApiResult<Vec<File>> {
    let mut entries = repo.list(tree).await?;
    let mut count = 0;
    let mut bytes = 0_u64;
    let mut missing = Vec::new();
    for entry in &entries {
        if safe_path(&entry.path).is_none() {
            return Err(unsafe_skill("this skill contains a forbidden file name"));
        }
        // Claude Code charge un tel dossier comme un plugin, avec ses hooks et ses serveurs MCP.
        let first = entry.path.split(|byte| *byte == b'/').next().unwrap_or_default();
        if first.eq_ignore_ascii_case(b".claude-plugin") {
            return Err(unsafe_skill("this folder is a plugin, not a skill"));
        }
        if entry.kind == Kind::Tree {
            continue;
        }
        if !entry.is_file() {
            return Err(unsafe_skill("this skill contains a link or a submodule"));
        }
        count += 1;
        bytes = bytes.saturating_add(entry.size.unwrap_or(FILTERED_BYTES));
        if entry.size.is_none() {
            missing.push(entry.oid.clone());
        }
        if count > MAX_FILES || bytes > MAX_SKILL_BYTES {
            return Err(skill_too_big());
        }
    }
    if !missing.is_empty() {
        repo.fetch_blobs(&missing).await?;
        entries = repo.list(tree).await?;
    }
    entries.retain(Entry::is_file);
    let total = entries.iter().try_fold(0_u64, |total, entry| total.checked_add(entry.size?));
    if total.is_none_or(|total| total > MAX_SKILL_BYTES) {
        return Err(skill_too_big());
    }
    let oids: Vec<&str> = entries.iter().map(|entry| entry.oid.as_str()).collect();
    let blobs = repo.blobs(&oids).await?;
    entries
        .iter()
        .map(|entry| {
            let path = safe_path(&entry.path).map(str::to_owned);
            let data = blobs.get(&entry.oid).cloned();
            let (Some(path), Some(data)) = (path, data) else {
                return Err(ApiError::internal("a skill file is unreadable", &entry.oid));
            };
            Ok(File { path, executable: entry.mode & 0o111 != 0, data })
        })
        .collect()
}

/// `None` sans fichier de licence ; `Some(None)` si le plus proche n'est pas reconnu.
async fn license_from_files(
    repo: &Repo,
    folder: &str,
    entries: &[Entry],
) -> ApiResult<Option<Option<String>>> {
    let mut folder = folder;
    loop {
        let mut oids: Vec<(&[u8], &str)> = entries
            .iter()
            .filter(|entry| entry.is_file())
            .filter_map(|entry| {
                let name = match folder {
                    "" => entry.path.as_slice(),
                    _ => entry.path.strip_prefix(folder.as_bytes())?.strip_prefix(b"/")?,
                };
                let upper = name.to_ascii_uppercase();
                let license = !name.contains(&b'/')
                    && (upper.starts_with(b"LICENSE") || upper.starts_with(b"COPYING"));
                license.then_some((name, entry.oid.as_str()))
            })
            .collect();
        if !oids.is_empty() {
            oids.sort_unstable();
            let blobs = repo.blobs(&oids.iter().map(|(_, oid)| *oid).collect::<Vec<_>>()).await?;
            let recognized = oids
                .iter()
                .find_map(|(_, oid)| recognize_license(&String::from_utf8_lossy(blobs.get(*oid)?)));
            return Ok(Some(recognized));
        }
        if folder.is_empty() {
            return Ok(None);
        }
        folder = folder.rsplit_once('/').map_or("", |(parent, _)| parent);
    }
}

fn recognize_license(text: &str) -> Option<String> {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    let title: String = text.chars().take(300).collect();
    let has = |needle: &str| text.contains(needle);
    let named = |needle: &str| title.contains(needle);
    let name = if named("apache license") && named("version 2.0") {
        "Apache 2.0"
    } else if named("mozilla public license") && named("2.0") {
        "MPL 2.0"
    } else if named("gnu affero general public license") {
        "AGPL"
    } else if named("gnu lesser general public license") {
        "LGPL"
    } else if named("gnu general public license") {
        if named("version 2") { "GPL 2.0" } else { "GPL 3.0" }
    } else if has("permission is hereby granted, free of charge") {
        "MIT"
    } else if has("permission to use, copy, modify, and/or distribute") {
        "ISC"
    } else if has("redistribution and use in source and binary forms") {
        "BSD"
    } else if has("all rights reserved")
        && (has("may not") || has("prohibited"))
        && (has("copy") || has("reproduc"))
    {
        "Propriétaire"
    } else if named("attribution-sharealike 4.0") {
        "CC BY-SA 4.0"
    } else if named("attribution 4.0") {
        "CC BY 4.0"
    } else {
        return None;
    };
    Some(name.to_owned())
}

/// Champ `license` de l'en-tête, seulement s'il nomme une licence.
fn named_license(value: &str) -> Option<String> {
    let value = value.trim().to_lowercase().replace([' ', '_'], "-");
    let name = [
        ("apache-2", "Apache 2.0"),
        ("apache-license-2", "Apache 2.0"),
        ("mit", "MIT"),
        ("bsd", "BSD"),
        ("isc", "ISC"),
        ("mpl-2", "MPL 2.0"),
        ("agpl", "AGPL"),
        ("lgpl", "LGPL"),
        ("gpl", "GPL"),
        ("cc-by-sa-4", "CC BY-SA 4.0"),
        ("cc-by-4", "CC BY 4.0"),
        ("proprietary", "Propriétaire"),
    ]
    .into_iter()
    .find(|(prefix, _)| {
        // Un mot entier : « mitigation » n'est pas MIT.
        value.strip_prefix(prefix).is_some_and(|rest| !rest.starts_with(char::is_alphabetic))
    })?;
    Some(name.1.to_owned())
}

fn valid_name(name: &str) -> bool {
    name.len() <= MAX_NAME_CHARS
        && name.split('-').all(|word| {
            !word.is_empty()
                && word.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        })
}

/// Nom du dossier à créer : celui de l'en-tête, sinon celui du dossier.
fn skill_name(header: Option<&str>, path: &str, source: &str) -> Option<String> {
    let whole = if path.is_empty() { source } else { path };
    let folder = whole.rsplit('/').next();
    [header, folder].into_iter().flatten().find(|name| valid_name(name)).map(str::to_owned)
}

fn describe(description: Option<String>) -> Option<String> {
    description
        .filter(|description| !description.is_empty())
        .map(|description| description.chars().take(MAX_DESCRIPTION_CHARS).collect())
}

fn is_program(file: &File) -> bool {
    let extension = std::path::Path::new(&file.path).extension();
    let extension = extension.and_then(std::ffi::OsStr::to_str).map(str::to_ascii_lowercase);
    file.executable
        || extension.is_some_and(|extension| PROGRAMS.contains(&extension.as_str()))
        || file.data.starts_with(b"#!")
}

/// Par excès : mieux vaut un avertissement de trop.
fn warnings(files: &[File], skill_md: &str) -> Vec<SkillWarning> {
    let mut warnings = Vec::new();
    if files.iter().any(is_program) {
        warnings.push(SkillWarning::Programs);
    }
    // Syntaxe de Claude Code : « !`commande` » en début de mot, ou bloc « ```! ».
    let inline = skill_md
        .match_indices("!`")
        .any(|(at, _)| skill_md[..at].chars().next_back().is_none_or(char::is_whitespace));
    if inline || skill_md.contains("```!") {
        warnings.push(SkillWarning::RunsOnLoad);
    }
    if header_has(skill_md, "allowed-tools") {
        warnings.push(SkillWarning::SkipsPermission);
    }
    if header_has(skill_md, "hooks") {
        warnings.push(SkillWarning::Hooks);
    }
    warnings
}

/// Cherche une clé dans l'en-tête YAML sous toutes ses écritures : entre guillemets, dans une
/// accolade, après « ? ». Une clé écrite avec des échappements compte aussi : rien ne la justifie.
fn header_has(content: &str, key: &str) -> bool {
    let mut lines = content.trim_start_matches('\u{feff}').lines();
    if lines.next().map(str::trim_end) != Some("---") {
        return false;
    }
    lines.take_while(|line| !matches!(line.trim_end(), "---" | "...")).any(|line| {
        let start = line.trim_start();
        let escaped = start.starts_with('"')
            && start.split_once("\":").is_some_and(|(name, _)| name.contains('\\'));
        escaped
            || line.match_indices(key).any(|(at, _)| {
                let before = line[..at].chars().next_back();
                let after = line[at + key.len()..].trim_start_matches(['"', '\'', ' ', '\t']);
                before.is_none_or(|c| matches!(c, ' ' | '\t' | '{' | ',' | '"' | '\'' | '?'))
                    && (after.starts_with(':') || start.starts_with('?'))
            })
    })
}
