//! Commandes Git des points de retour. L'état du dossier est écrit dans les objets du dépôt octet
//! pour octet, sans passer par `git add` : ses conversions (fins de ligne, filtres) rendraient au
//! retour un fichier différent de celui qui a été gardé. Ni la branche, ni HEAD, ni l'index de
//! l'utilisateur ne sont écrits.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use relay_protocol::chat::FileChange;

use super::exec::{Repo, failure};
use super::parse;
use super::review::{COMPARE, MAX_BYTES, MAX_LINES, MAX_TOTAL, keep};
use crate::error::{ApiError, ApiResult};
use crate::run::Output;
use crate::util::{create_private_dir, random_hex};

/// Espace des références : ni une branche ni une étiquette, un `git push` ordinaire les laisse là.
pub const REFS: &str = "refs/relay/points";
/// La première lecture d'un gros dépôt est longue : elle se poursuit même si plus rien ne l'attend.
const LIMIT: Duration = Duration::from_secs(300);
/// Au-delà, un fichier non suivi n'est pas gardé.
const MAX_FILE: u64 = 20 * 1024 * 1024;
const MAX_UNTRACKED: u64 = 500 * 1024 * 1024;
const MAX_UNTRACKED_FILES: usize = 20_000;
/// Arguments passés à un même `git`.
const CHUNK: usize = 500;
/// Une date plus récente ne prouve pas que le fichier n'a pas été réécrit dans le même instant.
const RACY: Duration = Duration::from_secs(2);

pub const EXECUTABLE: u32 = 0o100_755;
pub const PLAIN: u32 = 0o100_644;
pub const LINK: u32 = 0o120_000;

/// Ce qui change à chaque écriture d'un fichier, sans avoir à le lire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    device: u64,
    inode: u64,
    size: u64,
    mode: u32,
    modified: (i64, i64),
    changed: (i64, i64),
}

impl Stamp {
    #[must_use]
    pub fn of(facts: &std::fs::Metadata) -> Self {
        Self {
            device: facts.dev(),
            inode: facts.ino(),
            size: facts.size(),
            mode: facts.mode(),
            modified: (facts.mtime(), facts.mtime_nsec()),
            changed: (facts.ctime(), facts.ctime_nsec()),
        }
    }

    fn settled(&self) -> bool {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        let limit = i64::try_from(now.saturating_sub(RACY).as_secs()).unwrap_or(0);
        self.changed.0 < limit
    }
}

/// Fichier ou lien d'un état gardé. L'empreinte n'existe que pour l'état présent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub mode: u32,
    pub oid: String,
    pub stamp: Option<Stamp>,
}

impl Entry {
    #[must_use]
    pub fn same(&self, other: &Self) -> bool {
        self.mode == other.mode && self.oid == other.oid
    }
}

pub type Tree = BTreeMap<Vec<u8>, Entry>;

/// Contenus déjà écrits, pour ne pas relire à chaque demande ce qui n'a pas bougé.
pub type Cache = HashMap<Vec<u8>, (Stamp, String)>;

/// Ce que Git voit du dossier, avant toute lecture des contenus.
#[derive(Debug, Default)]
pub struct Listing {
    /// Chemins à garder, avec leurs informations sur le disque.
    files: Vec<(Vec<u8>, std::fs::Metadata)>,
    /// Ce qu'un retour ne doit jamais toucher : ignoré, trop lourd, dépôt imbriqué. Un dossier
    /// entier finit par `/`.
    pub protected: BTreeSet<Vec<u8>>,
    /// Fichiers trop lourds pour être gardés.
    pub skipped: Vec<Vec<u8>>,
    pub too_large: bool,
}

/// L'état présent du dossier, écrit dans le dépôt.
#[derive(Debug)]
pub struct Snapshot {
    pub id: String,
    pub files: Tree,
    pub protected: BTreeSet<Vec<u8>>,
    pub skipped: Vec<Vec<u8>>,
}

/// Dépôt d'un dossier de travail.
pub struct Worktree {
    repo: Repo,
    top: PathBuf,
}

impl Worktree {
    pub async fn open(top: &Path) -> ApiResult<Self> {
        Ok(Self { repo: Repo::open(top).await?, top: top.to_path_buf() })
    }

    pub async fn head(&self) -> Option<String> {
        self.repo.head().await
    }

    /// Dossier Git partagé par toutes les copies : les références y restent quand une copie part.
    pub async fn common_dir(&self) -> ApiResult<PathBuf> {
        let folder = self.repo.read(&["rev-parse", "--git-common-dir"]).await?;
        let folder = folder.strip_suffix(b"\n").unwrap_or(&folder);
        let folder = self.top.join(OsStr::from_bytes(folder));
        Ok(folder.canonicalize().unwrap_or(folder))
    }

    async fn run(
        &self,
        args: &[&str],
        prepare: impl FnOnce(&mut tokio::process::Command),
    ) -> ApiResult<Vec<u8>> {
        let output = self.repo.run_with(args, LIMIT, prepare).await.map_err(failure)?;
        succeeded(output)
    }

    pub async fn list(&self) -> ApiResult<Listing> {
        let tracked = self.run(&["ls-files", "-z", "--cached"], |_| {}).await?;
        // `matching` : un dossier ignoré par une règle reste entier au lieu d'être parcouru.
        let status = [
            "status",
            "--porcelain",
            "-z",
            "--no-renames",
            "--ignored=matching",
            "--untracked-files=all",
            "--ignore-submodules=all",
        ];
        let status = self.run(&status, |_| {}).await?;
        let top = self.top.clone();
        tokio::task::spawn_blocking(move || survey(&top, &tracked, &status))
            .await
            .map_err(|error| ApiError::internal("the folder could not be read", error))
    }

    /// Écrit l'état du dossier dans les objets du dépôt. `scratch` : dossier privé, pour l'index à
    /// part.
    pub async fn snapshot(
        &self,
        listing: Listing,
        scratch: &Path,
        cache: &mut Cache,
    ) -> ApiResult<Snapshot> {
        let folder = scratch.join(random_hex(8).map_err(unwritable)?);
        create_private_dir(&folder).map_err(unwritable)?;
        let mut result = self.write_tree(&listing, &folder, cache).await;
        // Un objet retenu a pu être effacé par `git gc` depuis : tout est alors relu.
        if result.is_err() && !cache.is_empty() {
            cache.clear();
            result = self.write_tree(&listing, &folder, cache).await;
        }
        let _ = std::fs::remove_dir_all(&folder);
        let (id, files) = result?;
        Ok(Snapshot { id, files, protected: listing.protected, skipped: listing.skipped })
    }

    async fn write_tree(
        &self,
        listing: &Listing,
        folder: &Path,
        cache: &mut Cache,
    ) -> ApiResult<(String, Tree)> {
        let mut files = Tree::new();
        let mut kept = Cache::new();
        let mut read: Vec<(Vec<u8>, Stamp, u32, PathBuf)> = Vec::new();
        for (rank, (path, facts)) in listing.files.iter().enumerate() {
            let stamp = Stamp::of(facts);
            let link = facts.is_symlink();
            let mode = if link {
                LINK
            } else if facts.permissions().mode() & 0o100 != 0 {
                EXECUTABLE
            } else {
                PLAIN
            };
            if let Some((known, oid)) = cache.get(path)
                && *known == stamp
            {
                kept.insert(path.clone(), (stamp, oid.clone()));
                files.insert(path.clone(), Entry { mode, oid: oid.clone(), stamp: Some(stamp) });
                continue;
            }
            let mut source = self.top.join(OsStr::from_bytes(path));
            if link {
                // `hash-object` suivrait le lien : c'est son texte qui est gardé.
                let target = std::fs::read_link(&source).map_err(unreadable)?;
                source = folder.join(format!("lien-{rank}"));
                std::fs::write(&source, target.as_os_str().as_bytes()).map_err(unwritable)?;
            }
            read.push((path.clone(), stamp, mode, source));
        }
        for chunk in read.chunks(CHUNK) {
            let output = self
                .run(&["hash-object", "-w", "--no-filters", "--"], |command| {
                    command.args(chunk.iter().map(|(.., source)| source));
                })
                .await?;
            let output = String::from_utf8_lossy(&output);
            let oids: Vec<&str> = output.lines().collect();
            if oids.len() != chunk.len() {
                return Err(ApiError::internal("git hash-object gave a partial answer", ""));
            }
            for ((path, stamp, mode, _), oid) in chunk.iter().zip(oids) {
                if stamp.settled() {
                    kept.insert(path.clone(), (*stamp, oid.to_owned()));
                }
                let entry = Entry { mode: *mode, oid: oid.to_owned(), stamp: Some(*stamp) };
                files.insert(path.clone(), entry);
            }
        }

        let mut records = Vec::new();
        for (path, entry) in &files {
            records.extend_from_slice(format!("{:o} {}\t", entry.mode, entry.oid).as_bytes());
            records.extend_from_slice(path);
            records.push(0);
        }
        let input = folder.join("entrees");
        std::fs::write(&input, records).map_err(unwritable)?;
        let input = std::fs::File::open(&input).map_err(unreadable)?;
        let index = folder.join("index");
        let _ = std::fs::remove_file(&index);
        self.run(&["update-index", "-z", "--index-info"], |command| {
            command.env("GIT_INDEX_FILE", &index).stdin(input);
        })
        .await?;
        let tree = self
            .run(&["write-tree"], |command| {
                command.env("GIT_INDEX_FILE", &index);
            })
            .await?;
        *cache = kept;
        Ok((trimmed(&tree), files))
    }

    /// Commit qui retient un arbre, avec HEAD pour parent et une identité fixe.
    pub async fn commit(&self, tree: &str, parent: &str) -> ApiResult<String> {
        let args = ["commit-tree", tree, "-p", parent, "-m", "Relay : point de retour"];
        let commit = self
            .run(&args, |command| {
                for role in ["AUTHOR", "COMMITTER"] {
                    command.env(format!("GIT_{role}_NAME"), "Relay");
                    command.env(format!("GIT_{role}_EMAIL"), "relay@localhost");
                    command.env_remove(format!("GIT_{role}_DATE"));
                }
            })
            .await?;
        Ok(trimmed(&commit))
    }

    pub async fn keep_ref(&self, name: &str, commit: &str) -> ApiResult<()> {
        self.run(&["update-ref", name, commit], |_| {}).await.map(drop)
    }

    /// Fichiers d'un commit gardé.
    pub async fn files_of(&self, commit: &str) -> ApiResult<Tree> {
        let output = self.run(&["ls-tree", "-r", "-z", "--full-tree", commit], |_| {}).await?;
        let mut files = Tree::new();
        for record in output.split(|byte| *byte == 0).filter(|record| !record.is_empty()) {
            let unreadable = || ApiError::internal("git ls-tree gave an unknown line", "");
            let tab = record.iter().position(|byte| *byte == b'\t').ok_or_else(unreadable)?;
            let head = String::from_utf8_lossy(&record[..tab]);
            let mut words = head.split(' ');
            let mode = words.next().and_then(|mode| u32::from_str_radix(mode, 8).ok());
            let (Some(mode), Some("blob"), Some(oid)) = (mode, words.next(), words.next()) else {
                return Err(unreadable());
            };
            let entry = Entry { mode, oid: oid.to_owned(), stamp: None };
            files.insert(record[tab + 1..].to_vec(), entry);
        }
        Ok(files)
    }

    /// Contenus demandés, par identifiant. Une erreur s'il en manque un.
    pub async fn blobs(
        &self,
        wanted: &[&str],
        scratch: &Path,
    ) -> ApiResult<HashMap<String, Vec<u8>>> {
        let wanted: BTreeSet<&str> = wanted.iter().copied().collect();
        if wanted.is_empty() {
            return Ok(HashMap::new());
        }
        create_private_dir(scratch).map_err(unwritable)?;
        let input = scratch.join(random_hex(8).map_err(unwritable)?);
        let list: String = wanted.iter().map(|oid| format!("{oid}\n")).collect();
        std::fs::write(&input, list).map_err(unwritable)?;
        let stdin = std::fs::File::open(&input).map_err(unreadable);
        let output = match stdin {
            Ok(stdin) => {
                self.run(&["cat-file", "--batch"], |command| {
                    command.stdin(stdin);
                })
                .await
            }
            Err(error) => Err(error),
        };
        let _ = std::fs::remove_file(&input);
        let output = output?;
        let mut rest = &output[..];
        let mut blobs = HashMap::new();
        for oid in wanted {
            let missing = || ApiError::internal("a saved file is missing from the repository", oid);
            let end = rest.iter().position(|byte| *byte == b'\n').ok_or_else(missing)?;
            let head = String::from_utf8_lossy(&rest[..end]);
            let size = head.split(' ').nth(2).and_then(|size| size.parse::<usize>().ok());
            let size = size.ok_or_else(missing)?;
            let content = rest.get(end + 1..end + 1 + size).ok_or_else(missing)?;
            blobs.insert(oid.to_owned(), content.to_vec());
            rest = rest.get(end + 2 + size..).ok_or_else(missing)?;
        }
        Ok(blobs)
    }

    pub async fn commits_since(&self, head: &str) -> Option<u32> {
        let range = format!("{head}..HEAD");
        let count = self.repo.read(&["rev-list", "--count", &range, "--"]).await.ok()?;
        String::from_utf8_lossy(&count).trim().parse().ok()
    }

    /// Différences entre deux arbres pour ces chemins, avec les mêmes limites que la relecture.
    pub async fn diff(
        &self,
        from: &str,
        to: &str,
        paths: &[&[u8]],
        sizes: &HashMap<String, u64>,
    ) -> ApiResult<Vec<FileChange>> {
        let compare = |extra: &'static [&'static str]| {
            let mut args = COMPARE.to_vec();
            // Un renommage compte pour deux fichiers : celui qui revient et celui qui part.
            args.retain(|arg| *arg != "-M");
            args.push("--no-renames");
            args.extend_from_slice(extra);
            args.extend([from, to, "--"]);
            args
        };
        let selected = |paths: &[&[u8]]| {
            let paths: Vec<_> =
                paths.iter().map(|path| OsStr::from_bytes(path).to_owned()).collect();
            move |command: &mut tokio::process::Command| {
                command.args(paths);
            }
        };
        if paths.is_empty() {
            return Ok(Vec::new());
        }
        let sums = self.run(&compare(&["--numstat", "-z"]), selected(paths)).await?;
        let sums = parse::sums(&sums);
        let mut files = Vec::new();
        let mut small = Vec::new();
        for path in paths {
            let name = String::from_utf8_lossy(path).into_owned();
            let (added, removed) = sums.get(&name).copied().unwrap_or_default();
            let size = sizes.get(&name).copied().unwrap_or(0);
            let truncated = added.saturating_add(removed) > MAX_LINES || size > MAX_BYTES;
            if !truncated {
                small.push(*path);
            }
            files.push(FileChange { path: name, added, removed, patch: String::new(), truncated });
        }
        if small.is_empty() {
            return Ok(files);
        }
        let names = self.run(&compare(&["--name-status", "-z"]), selected(&small)).await?;
        let mut names = parse::names(&names);
        // Un fichier devenu un lien, ou l'inverse, occupe deux places dans le différentiel.
        names.retain(|(letter, ..)| *letter != b'T');
        let retyped: HashSet<&String> = names.iter().map(|(_, _, path)| path).collect();
        let small: Vec<&[u8]> = small
            .into_iter()
            .filter(|path| retyped.contains(&String::from_utf8_lossy(path).into_owned()))
            .collect();
        if small.is_empty() {
            return Ok(files);
        }
        let args = compare(&["--src-prefix=a/", "--dst-prefix=b/", "--unified=3"]);
        let patches = parse::patches(&self.run(&args, selected(&small)).await?);
        let mut found: HashMap<String, String> = HashMap::new();
        if names.len() == patches.len() {
            found.extend(names.into_iter().map(|(_, _, path)| path).zip(patches));
        }
        let mut room = MAX_TOTAL;
        for file in &mut files {
            if let Some(patch) = found.remove(&file.path) {
                keep(file, patch, &mut room);
            }
        }
        Ok(files)
    }
}

/// Retire les références d'une session qui ne sont pas à garder. `common` : dossier Git partagé.
pub async fn prune(common: &Path, session: &str, keep: &HashSet<String>) -> ApiResult<()> {
    if !common.is_dir() {
        return Ok(());
    }
    let repo = Repo::open(common).await?;
    let prefix = format!("{REFS}/{session}/");
    let names = repo.read(&["for-each-ref", "--format=%(refname)", &prefix]).await?;
    for name in String::from_utf8_lossy(&names).lines() {
        let id = name.strip_prefix(&prefix).unwrap_or_default();
        if !keep.contains(id) {
            repo.read(&["update-ref", "-d", name]).await?;
        }
    }
    Ok(())
}

fn succeeded(output: Output) -> ApiResult<Vec<u8>> {
    if output.success {
        Ok(output.stdout)
    } else {
        Err(ApiError::internal("git command failed", output.stderr.trim()))
    }
}

fn trimmed(output: &[u8]) -> String {
    String::from_utf8_lossy(output).trim().to_owned()
}

fn unreadable(error: std::io::Error) -> ApiError {
    ApiError::internal("a file could not be read", error)
}

fn unwritable(error: std::io::Error) -> ApiError {
    ApiError::internal("the point could not be written", error)
}

/// Trie ce que Git a listé, d'après ce qui est réellement sur le disque.
fn survey(top: &Path, tracked: &[u8], status: &[u8]) -> Listing {
    let mut listing = Listing::default();
    let records = |output: &'_ [u8]| -> Vec<Vec<u8>> {
        output
            .split(|byte| *byte == 0)
            .filter(|record| !record.is_empty())
            .map(<[u8]>::to_vec)
            .collect()
    };
    let tracked: BTreeSet<Vec<u8>> = records(tracked).into_iter().collect();
    let mut others = Vec::new();
    for record in records(status) {
        let (Some(kind), Some(path)) = (record.get(..3), record.get(3..)) else { continue };
        match kind {
            b"!! " => drop(listing.protected.insert(path.to_vec())),
            // Un dépôt posé dans un autre finit par `/` : il vit sa vie.
            b"?? " if path.ends_with(b"/") => drop(listing.protected.insert(path.to_vec())),
            b"?? " => others.push(path.to_vec()),
            _ => {}
        }
    }
    let mut folders = HashMap::new();
    let mut untracked = (0_usize, 0_u64);
    let known = tracked.iter().map(|path| (path, true));
    for (path, followed) in known.chain(others.iter().map(|path| (path, false))) {
        // Derrière un lien, le fichier n'est pas dans le dépôt.
        if !behind_folders(top, path, &mut folders) {
            continue;
        }
        let Ok(facts) = top.join(OsStr::from_bytes(path)).symlink_metadata() else { continue };
        if facts.is_dir() {
            // Sous-module : jamais touché.
            listing.protected.insert([path, &b"/"[..]].concat());
        } else if facts.is_file() || facts.is_symlink() {
            if !followed {
                if facts.is_file() && facts.len() > MAX_FILE {
                    listing.skipped.push(path.clone());
                    listing.protected.insert(path.clone());
                    continue;
                }
                untracked = (untracked.0 + 1, untracked.1.saturating_add(facts.len()));
            }
            listing.files.push((path.clone(), facts));
        }
    }
    listing.too_large = untracked.0 > MAX_UNTRACKED_FILES || untracked.1 > MAX_UNTRACKED;
    listing
}

/// Vrai si chaque dossier au-dessus du chemin est un vrai dossier, et non un lien.
fn behind_folders(top: &Path, path: &[u8], seen: &mut HashMap<Vec<u8>, bool>) -> bool {
    let Some(end) = path.iter().rposition(|byte| *byte == b'/') else { return true };
    let parent = &path[..end];
    if let Some(known) = seen.get(parent) {
        return *known;
    }
    let real = behind_folders(top, parent, seen)
        && top.join(OsStr::from_bytes(parent)).symlink_metadata().is_ok_and(|facts| facts.is_dir());
    seen.insert(parent.to_vec(), real);
    real
}
