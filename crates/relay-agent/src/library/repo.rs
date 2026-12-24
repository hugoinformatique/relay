//! Git sur les dépôts nus des banques. Le dépôt et sa configuration sont à nous ; son contenu vient
//! d'inconnus, et rien n'en est jamais extrait par Git ni exécuté.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use axum::http::StatusCode;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio::process::Command;

use crate::error::{ApiError, ApiResult};
use crate::run;

const LOCAL_LIMIT: Duration = Duration::from_secs(15);
const PROBE_LIMIT: Duration = Duration::from_secs(15);
const FETCH_LIMIT: Duration = Duration::from_secs(120);
/// Sous les 30 s au bout desquelles l'app abandonne.
const BLOBS_LIMIT: Duration = Duration::from_secs(20);
/// Un dépôt minuscule peut décrire des millions d'entrées en réutilisant ses arbres.
const MAX_LISTING: u64 = 32 * 1024 * 1024;
const MAX_OBJECTS: u64 = 128 * 1024 * 1024;
const MAX_STDERR: u64 = 64 * 1024;
/// Git ne permet pas de borner un téléchargement : la taille du dépôt est surveillée.
pub(super) const MAX_REPO_BYTES: u64 = 300 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Blob,
    Tree,
    /// Sous-module.
    Commit,
}

#[derive(Debug, Clone)]
pub(super) struct Entry {
    pub mode: u32,
    pub kind: Kind,
    pub oid: String,
    /// `None` pour un dossier, ou un blob trop gros pour avoir été téléchargé.
    pub size: Option<u64>,
    /// Octets tels que dans l'arbre : ils peuvent contenir n'importe quoi.
    pub path: Vec<u8>,
}

impl Entry {
    /// Fichier ordinaire : ni lien symbolique, ni sous-module.
    pub(super) fn is_file(&self) -> bool {
        self.kind == Kind::Blob && self.mode & 0o170_000 == 0o100_000
    }
}

pub(super) struct Repo {
    pub dir: PathBuf,
    /// Sert de `HOME` à Git : ni `~/.gitconfig` ni `~/.netrc` ne s'appliquent.
    pub home: PathBuf,
    /// Seul transport permis.
    pub protocol: &'static str,
}

struct Call<'a> {
    args: &'a [&'a str],
    input: Vec<u8>,
    limit: Duration,
    max_output: u64,
    /// Commande réseau : surveiller la taille du dépôt.
    network: bool,
}

struct Reply {
    success: bool,
    stdout: Vec<u8>,
    stderr: String,
}

/// Tue Git et ses processus fils (`git-remote-https`, `index-pack`) si l'appel est abandonné.
struct Group(Option<rustix::process::Pid>);

impl Drop for Group {
    fn drop(&mut self) {
        if let Some(pid) = self.0 {
            let _ = rustix::process::kill_process_group(pid, rustix::process::Signal::KILL);
        }
    }
}

impl Repo {
    fn command(&self) -> Command {
        let mut command = run::command("git");
        for (name, _) in std::env::vars_os() {
            let name_text = name.to_string_lossy();
            if name_text.starts_with("GIT_") || name_text == "SSH_ASKPASS" {
                command.env_remove(&name);
            }
        }
        for config in [
            "core.hooksPath=/dev/null",
            "core.fsmonitor=false",
            "core.askPass=",
            "protocol.ext.allow=never",
            "credential.helper=",
            "http.followRedirects=initial",
            "gc.auto=0",
            "maintenance.auto=false",
        ] {
            command.args(["-c", config]);
        }
        command
            .env("HOME", &self.home)
            .env("XDG_CONFIG_HOME", &self.home)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_ASKPASS", "")
            .env("GIT_ALLOW_PROTOCOL", self.protocol)
            .env("GIT_NO_REPLACE_OBJECTS", "1")
            // Aucune lecture ne déclenche de réseau : ce qui manque est demandé par `fetch_blobs`.
            .env("GIT_NO_LAZY_FETCH", "1")
            .env("LC_ALL", "C");
        command
    }

    async fn run(&self, call: Call<'_>) -> ApiResult<Reply> {
        let mut command = self.command();
        let mut dir = std::ffi::OsString::from("--git-dir=");
        dir.push(&self.dir);
        command
            .arg(dir)
            .args(call.args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0);
        let mut child = command.spawn().map_err(spawn_error)?;
        let pid = child.id().and_then(|id| i32::try_from(id).ok());
        let mut group = Group(pid.and_then(rustix::process::Pid::from_raw));
        let stdin = child.stdin.take();
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        let work = async {
            let write = async {
                if let Some(mut stdin) = stdin {
                    // Git peut sortir avant d'avoir tout lu : son code de retour le dira.
                    let _ = stdin.write_all(&call.input).await;
                }
                Ok(())
            };
            let (_, stdout, stderr) = tokio::try_join!(
                write,
                bounded(stdout, call.max_output),
                bounded(stderr, MAX_STDERR),
            )?;
            let status = child.wait().await?;
            Ok::<_, io::Error>(Reply {
                success: status.success(),
                stdout,
                stderr: String::from_utf8_lossy(&stderr).into_owned(),
            })
        };
        let watch = async {
            loop {
                tokio::time::sleep(Duration::from_millis(500)).await;
                if call.network && self.size().await > MAX_REPO_BYTES {
                    return;
                }
            }
        };
        let reply = tokio::select! {
            reply = tokio::time::timeout(call.limit, work) => reply,
            () = watch => return Err(too_big()),
        };
        match reply {
            Err(_) if call.network => Err(slow()),
            Err(_) => Err(ApiError::internal("git did not finish in time", call.args.join(" "))),
            Ok(Err(error)) if error.kind() == io::ErrorKind::FileTooLarge => Err(too_big()),
            Ok(Err(error)) => Err(ApiError::internal("git could not be run", error)),
            Ok(Ok(reply)) => {
                // Terminé et attendu : son numéro peut désormais désigner un autre processus.
                group.0 = None;
                Ok(reply)
            }
        }
    }

    async fn local(&self, args: &[&str], input: Vec<u8>, max_output: u64) -> ApiResult<Reply> {
        self.run(Call { args, input, limit: LOCAL_LIMIT, max_output, network: false }).await
    }

    async fn read(&self, args: &[&str], input: Vec<u8>, max_output: u64) -> ApiResult<Vec<u8>> {
        let reply = self.local(args, input, max_output).await?;
        if reply.success {
            Ok(reply.stdout)
        } else {
            Err(ApiError::internal("git command failed", useful_line(&reply.stderr)))
        }
    }

    async fn remote(&self, args: &[&str], input: Vec<u8>, limit: Duration) -> ApiResult<Vec<u8>> {
        let call = Call { args, input, limit, max_output: MAX_LISTING, network: true };
        let reply = self.run(call).await?;
        if reply.success { Ok(reply.stdout) } else { Err(remote_error(&reply.stderr)) }
    }

    /// Octets occupés sur le disque.
    pub(super) async fn size(&self) -> u64 {
        let dir = self.dir.clone();
        tokio::task::spawn_blocking(move || dir_size(&dir)).await.unwrap_or(0)
    }

    pub(super) async fn init(&self) -> ApiResult<()> {
        let mut command = self.command();
        command.args(["init", "--bare", "-q", "--template="]).arg(&self.dir);
        let output =
            run::capture(&mut command, LOCAL_LIMIT).await.map_err(|error| match error {
                run::RunError::NotFound { .. } => git_missing(),
                other => ApiError::internal("git init failed", other),
            })?;
        if output.success {
            Ok(())
        } else {
            Err(ApiError::internal("git init failed", useful_line(&output.stderr)))
        }
    }

    pub(super) async fn set_url(&self, url: &str) -> ApiResult<()> {
        self.read(&["config", "remote.origin.url", url], Vec::new(), MAX_STDERR).await.map(drop)
    }

    /// Commit désigné par `HEAD` chez GitHub.
    pub(super) async fn remote_head(&self) -> ApiResult<Option<String>> {
        let args = ["ls-remote", "origin", "HEAD"];
        let output = self.remote(&args, Vec::new(), PROBE_LIMIT).await?;
        let output = String::from_utf8_lossy(&output);
        Ok(output.split_whitespace().next().map(str::to_owned))
    }

    /// Télécharge la tête du dépôt, sans les gros fichiers, et rend son commit.
    pub(super) async fn fetch(&self) -> ApiResult<String> {
        let args = [
            "fetch",
            "-q",
            "--depth",
            "1",
            "--no-tags",
            "--no-recurse-submodules",
            "--filter=blob:limit=256k",
            "origin",
            "HEAD",
        ];
        self.remote(&args, Vec::new(), FETCH_LIMIT).await?;
        let head = ["rev-parse", "--verify", "FETCH_HEAD^{commit}"];
        let head = self.read(&head, Vec::new(), MAX_STDERR).await?;
        Ok(String::from_utf8_lossy(&head).trim().to_owned())
    }

    /// Les gros fichiers laissés de côté, demandés en une seule fois.
    pub(super) async fn fetch_blobs(&self, oids: &[String]) -> ApiResult<()> {
        let args = [
            "-c",
            "fetch.negotiationAlgorithm=noop",
            "fetch",
            "-q",
            "--no-tags",
            "--no-write-fetch-head",
            "--no-recurse-submodules",
            "--filter=blob:none",
            "--stdin",
            "origin",
        ];
        let input = oids.join("\n").into_bytes();
        self.remote(&args, input, BLOBS_LIMIT).await.map(drop)
    }

    pub(super) async fn has_commit(&self, oid: &str) -> ApiResult<bool> {
        let reply = self.local(&["cat-file", "-t", oid], Vec::new(), MAX_STDERR).await?;
        Ok(reply.success && reply.stdout.trim_ascii() == b"commit")
    }

    /// Arbre racine et date d'un commit.
    pub(super) async fn commit_info(&self, oid: &str) -> ApiResult<(String, Option<i64>)> {
        let data = self.read(&["cat-file", "commit", oid], Vec::new(), MAX_LISTING).await?;
        let data = String::from_utf8_lossy(&data);
        let header = data.lines().take_while(|line| !line.is_empty());
        let mut tree = None;
        let mut at = None;
        for line in header {
            if let Some(value) = line.strip_prefix("tree ") {
                tree = Some(value.to_owned());
            } else if let Some(value) = line.strip_prefix("committer ") {
                let seconds = value.split_whitespace().rev().nth(1);
                at = seconds.and_then(|seconds| seconds.parse::<i64>().ok()?.checked_mul(1000));
            }
        }
        let tree = tree.ok_or_else(|| ApiError::internal("unreadable commit", oid))?;
        Ok((tree, at))
    }

    /// Tout ce que contient un arbre, dossiers compris.
    pub(super) async fn list(&self, tree: &str) -> ApiResult<Vec<Entry>> {
        let args = ["ls-tree", "-r", "-t", "-z", "--long", "--full-tree", tree];
        let data = self.read(&args, Vec::new(), MAX_LISTING).await?;
        data.split(|byte| *byte == 0)
            .filter(|record| !record.is_empty())
            .map(|record| {
                entry(record).ok_or_else(|| ApiError::internal("unreadable git tree", tree))
            })
            .collect()
    }

    /// Contenu des blobs présents, en une seule exécution. Les absents manquent au résultat.
    pub(super) async fn blobs(&self, oids: &[&str]) -> ApiResult<HashMap<String, Vec<u8>>> {
        let mut unique: Vec<&str> = oids.to_vec();
        unique.sort_unstable();
        unique.dedup();
        if unique.is_empty() {
            return Ok(HashMap::new());
        }
        let input = format!("{}\n", unique.join("\n")).into_bytes();
        let data = self.read(&["cat-file", "--batch"], input, MAX_OBJECTS).await?;
        let mut rest = data.as_slice();
        let mut found = HashMap::new();
        while let Some(end) = rest.iter().position(|byte| *byte == b'\n') {
            let header = String::from_utf8_lossy(&rest[..end]).into_owned();
            rest = &rest[end + 1..];
            let mut words = header.split(' ');
            let (Some(oid), Some(_), Some(size)) = (words.next(), words.next(), words.next())
            else {
                continue; // `<oid> missing`
            };
            let size = size.parse::<usize>().ok().filter(|size| *size < rest.len());
            let size = size.ok_or_else(|| ApiError::internal("unreadable git object", oid))?;
            found.insert(oid.to_owned(), rest[..size].to_vec());
            rest = &rest[size + 1..];
        }
        Ok(found)
    }
}

/// `<mode> <type> <oid> <taille>\t<chemin>`
fn entry(record: &[u8]) -> Option<Entry> {
    let tab = record.iter().position(|byte| *byte == b'\t')?;
    let mut words = std::str::from_utf8(&record[..tab]).ok()?.split_whitespace();
    let mode = u32::from_str_radix(words.next()?, 8).ok()?;
    let kind = match words.next()? {
        "blob" => Kind::Blob,
        "tree" => Kind::Tree,
        "commit" => Kind::Commit,
        _ => return None,
    };
    let oid = words.next()?.to_owned();
    let size = words.next()?.parse().ok();
    Some(Entry { mode, kind, oid, size, path: record[tab + 1..].to_vec() })
}

async fn bounded(source: Option<impl AsyncRead + Unpin>, limit: u64) -> io::Result<Vec<u8>> {
    let mut data = Vec::new();
    if let Some(source) = source {
        source.take(limit + 1).read_to_end(&mut data).await?;
    }
    if data.len() as u64 > limit {
        return Err(io::ErrorKind::FileTooLarge.into());
    }
    Ok(data)
}

fn dir_size(dir: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else { return 0 };
    entries
        .flatten()
        .map(|entry| match entry.metadata() {
            Ok(metadata) if metadata.is_dir() => dir_size(&entry.path()),
            Ok(metadata) => metadata.len(),
            Err(_) => 0,
        })
        .sum()
}

/// La ligne de Git qui explique l'échec, bornée.
fn useful_line(stderr: &str) -> String {
    let line = stderr
        .lines()
        .find(|line| line.starts_with("fatal:") || line.starts_with("error:"))
        .or_else(|| stderr.lines().find(|line| !line.trim().is_empty()))
        .unwrap_or("git failed");
    line.chars().take(200).collect()
}

fn remote_error(stderr: &str) -> ApiError {
    let has = |needle: &str| stderr.contains(needle);
    // Un dépôt absent ou privé se reconnaît à la demande d'identifiant.
    if has("could not read Username")
        || has("terminal prompts disabled")
        || has("Authentication failed")
        || has("Repository not found")
        || has("returned error: 401")
        || has("returned error: 404")
        || has("does not appear to be a git repository")
        || (has("repository '") && has("' not found"))
    {
        ApiError::not_found("bank_not_found", "this repository does not exist or is private")
    } else if has("couldn't find remote ref HEAD") {
        empty()
    } else {
        let message = format!("GitHub could not be reached: {}", useful_line(stderr));
        ApiError::new(StatusCode::BAD_GATEWAY, "bank_unreachable", message)
    }
}

pub(super) fn slow() -> ApiError {
    let message = "the download is taking a while, try again";
    ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "bank_slow", message)
}

pub(super) fn empty() -> ApiError {
    ApiError::invalid("bank_empty", "this repository contains no skill")
}

fn too_big() -> ApiError {
    ApiError::invalid("bank_too_big", "this repository is too large")
}

fn git_missing() -> ApiError {
    ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "git_missing", "git is not installed")
}

fn spawn_error(error: io::Error) -> ApiError {
    if error.kind() == io::ErrorKind::NotFound {
        git_missing()
    } else {
        ApiError::internal("git could not be run", error)
    }
}
