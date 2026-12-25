//! Lecture des formats machine de git, séparés par des octets nuls.

use std::collections::{BTreeSet, HashMap};
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt;

use relay_protocol::projects::{
    Branch, ChangeKind, ChangedFile, Commit, GitSummary, GraphCommit, Worktree,
};

pub(super) const LOG_FORMAT: &str = "%H%x00%h%x00%s%x00%an%x00%ct";

/// Les mêmes champs, puis les parents.
pub(super) const GRAPH_FORMAT: &str = "%H%x00%h%x00%s%x00%an%x00%ct%x00%P";

pub(super) const BRANCH_FORMAT: &str = "%(refname)%00%(HEAD)%00%(symref)%00%(upstream:short)%00\
    %(upstream:track,nobracket)%00%(objectname)%00%(objectname:short)%00%(contents:subject)%00\
    %(authorname)%00%(committerdate:unix)%00";
const BRANCH_FIELDS: usize = 10;

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn fields(output: &[u8]) -> impl Iterator<Item = &[u8]> {
    output.split(|byte| *byte == 0)
}

#[derive(Debug, Default)]
pub(super) struct Status {
    /// `None` tant que le dépôt n'a aucun commit.
    pub(super) oid: Option<String>,
    branch: Option<String>,
    upstream: Option<String>,
    ahead: Option<u32>,
    behind: Option<u32>,
    staged: u32,
    modified: u32,
    untracked: u32,
    conflicted: u32,
    /// Un fichier à la fois indexé et modifié ensuite figure deux fois.
    pub(super) files: Vec<ChangedFile>,
}

impl Status {
    pub(super) fn branch(&self) -> Option<&str> {
        self.branch.as_deref()
    }

    pub(super) fn summary(&self, last_commit: Option<Commit>) -> GitSummary {
        let abbreviated = || self.oid.as_deref().map(abbreviate);
        GitSummary {
            branch: self.branch.clone(),
            head: last_commit.as_ref().map(|c| c.short_hash.clone()).or_else(abbreviated),
            upstream: self.upstream.clone(),
            ahead: self.ahead,
            behind: self.behind,
            staged: self.staged,
            modified: self.modified,
            untracked: self.untracked,
            conflicted: self.conflicted,
            last_commit,
        }
    }

    fn header(&mut self, header: &str) {
        let Some((key, value)) = header.split_once(' ') else { return };
        match key {
            "branch.oid" if value != "(initial)" => self.oid = Some(value.to_owned()),
            "branch.head" if value != "(detached)" => self.branch = Some(value.to_owned()),
            "branch.upstream" => self.upstream = Some(value.to_owned()),
            "branch.ab" => {
                let mut counts = value.split(' ');
                self.ahead = counts.next().and_then(|v| v.strip_prefix('+')?.parse().ok());
                self.behind = counts.next().and_then(|v| v.strip_prefix('-')?.parse().ok());
            }
            _ => {}
        }
    }

    fn push(&mut self, path: &[u8], change: ChangeKind, staged: bool) {
        self.files.push(ChangedFile { path: text(path), change, staged });
    }

    /// Entrée suivie : `XY` donne l'état de l'index puis celui du dossier de travail.
    fn tracked(&mut self, xy: &[u8], path: &[u8]) {
        let kind = |code| match code {
            b'.' => None,
            b'A' | b'C' => Some(ChangeKind::Added),
            b'D' => Some(ChangeKind::Deleted),
            b'R' => Some(ChangeKind::Renamed),
            _ => Some(ChangeKind::Modified),
        };
        if let Some(change) = xy.first().copied().and_then(kind) {
            self.staged += 1;
            self.push(path, change, true);
        }
        if let Some(change) = xy.get(1).copied().and_then(kind) {
            self.modified += 1;
            self.push(path, change, false);
        }
    }
}

/// `git status --porcelain=v2 --branch -z`.
pub(super) fn status(output: &[u8]) -> Status {
    let mut status = Status::default();
    let mut records = fields(output);
    while let Some(record) = records.next() {
        let Some((&kind, rest)) = record.split_first() else { continue };
        let Some(rest) = rest.strip_prefix(b" ") else { continue };
        // Le chemin est le dernier champ : ses espaces ne doivent pas être découpés.
        let columns = |count| rest.splitn(count, |byte| *byte == b' ').collect::<Vec<_>>();
        match kind {
            b'#' => status.header(&text(rest)),
            b'1' => {
                if let [xy, .., path] = columns(8)[..] {
                    status.tracked(xy, path);
                }
            }
            b'2' => {
                if let [xy, .., path] = columns(9)[..] {
                    status.tracked(xy, path);
                }
                // L'ancien chemin d'un renommage occupe l'enregistrement suivant.
                records.next();
            }
            b'u' => {
                if let [_, .., path] = columns(10)[..] {
                    status.conflicted += 1;
                    status.push(path, ChangeKind::Conflicted, false);
                }
            }
            b'?' => {
                status.untracked += 1;
                status.push(rest, ChangeKind::Untracked, false);
            }
            _ => {}
        }
    }
    status
}

/// Un fichier de `git diff --name-status -z` : sa lettre, son ancien chemin s'il est renommé, son chemin.
pub(super) fn names(output: &[u8]) -> Vec<(u8, Option<String>, String)> {
    let mut records = fields(output);
    let mut names = Vec::new();
    while let (Some([letter, ..]), Some(path)) = (records.next(), records.next()) {
        let moved = matches!(letter, b'R' | b'C').then(|| records.next()).flatten();
        names.push(match moved {
            Some(new) => (*letter, Some(text(path)), text(new)),
            None => (*letter, None, text(path)),
        });
    }
    names
}

/// `git diff --numstat -z` : lignes ajoutées et retirées par chemin. Un fichier binaire n'y est pas.
pub(super) fn sums(output: &[u8]) -> HashMap<String, (u32, u32)> {
    let mut records = fields(output);
    let mut sums = HashMap::new();
    while let Some(record) = records.next() {
        let mut columns = record.splitn(3, |byte| *byte == b'\t');
        let (Some(added), Some(removed), Some(path)) =
            (columns.next(), columns.next(), columns.next())
        else {
            continue;
        };
        // Renommé : le chemin est vide, l'ancien puis le nouveau suivent.
        let path = if path.is_empty() { records.nth(1).unwrap_or_default() } else { path };
        if let (Ok(added), Ok(removed)) = (text(added).parse(), text(removed).parse()) {
            sums.insert(text(path), (added, removed));
        }
    }
    sums
}

/// Coupe un différentiel en fichiers, sans leurs en-têtes. Une ligne de contenu commence toujours par
/// ` `, `+`, `-` ou `\\` : seule une vraie en-tête peut commencer par `diff`.
pub(super) fn patches(output: &[u8]) -> Vec<String> {
    let mut patches: Vec<String> = Vec::new();
    let mut inside = false;
    for line in text(output).split_inclusive('\n') {
        if line.starts_with("diff --git ") {
            patches.push(String::new());
            inside = false;
        }
        inside |= line.starts_with("@@ ");
        if let Some(patch) = patches.last_mut().filter(|_| inside) {
            patch.push_str(line);
        }
    }
    patches
}

fn commit(hash: &[u8], short: &[u8], subject: &[u8], author: &[u8], date: &[u8]) -> Option<Commit> {
    let seconds: i64 = std::str::from_utf8(date).ok()?.parse().ok()?;
    Some(Commit {
        hash: text(hash),
        short_hash: text(short),
        subject: text(subject),
        author: text(author),
        committed_at_ms: seconds.checked_mul(1000)?,
    })
}

/// `git log -z --format=LOG_FORMAT`.
pub(super) fn commits(output: &[u8]) -> Vec<Commit> {
    fields(output)
        .collect::<Vec<_>>()
        .as_chunks::<5>()
        .0
        .iter()
        .filter_map(|[hash, short, subject, author, date]| {
            commit(hash, short, subject, author, date)
        })
        .collect()
}

/// `git log -z --format=GRAPH_FORMAT`. Les branches s'ajoutent ensuite.
pub(super) fn graph(output: &[u8]) -> Vec<GraphCommit> {
    fields(output)
        .collect::<Vec<_>>()
        .as_chunks::<6>()
        .0
        .iter()
        .filter_map(|[hash, short, subject, author, date, parents]| {
            Some(GraphCommit {
                commit: commit(hash, short, subject, author, date)?,
                parents: text(parents).split_whitespace().map(str::to_owned).collect(),
                refs: Vec::new(),
            })
        })
        .collect()
}

/// `git for-each-ref --format=BRANCH_FORMAT`.
pub(super) fn branches(output: &[u8]) -> Vec<Branch> {
    fields(output)
        .collect::<Vec<_>>()
        .as_chunks::<BRANCH_FIELDS>()
        .0
        .iter()
        .filter_map(|record| {
            let [refname, head, symref, upstream, track, hash, short, subject, author, date] =
                record;
            // Git termine chaque référence par un saut de ligne, qui précède donc la suivante.
            let refname = text(refname.strip_prefix(b"\n").unwrap_or(refname));
            // `origin/HEAD` n'est qu'un alias d'une autre branche.
            if !symref.is_empty() {
                return None;
            }
            let (name, remote) = match refname.strip_prefix("refs/heads/") {
                Some(name) => (name, false),
                None => (refname.strip_prefix("refs/remotes/")?, true),
            };
            let upstream = (!upstream.is_empty()).then(|| text(upstream));
            let (ahead, behind) = match upstream {
                Some(_) => tracking(&text(track)),
                None => (None, None),
            };
            Some(Branch {
                name: name.to_owned(),
                current: head == b"*",
                remote,
                upstream,
                ahead,
                behind,
                last_commit: commit(hash, short, subject, author, date),
            })
        })
        .collect()
}

/// `ahead 1, behind 2`, vide si à jour, `gone` si la branche suivie a disparu.
fn tracking(track: &str) -> (Option<u32>, Option<u32>) {
    if track == "gone" {
        return (None, None);
    }
    let count = |prefix| {
        track
            .split(", ")
            .find_map(|part| part.strip_prefix(prefix))
            .map_or(Some(0), |value| value.parse().ok())
    };
    (count("ahead "), count("behind "))
}

fn abbreviate(oid: &str) -> String {
    oid.chars().take(7).collect()
}

/// `git worktree list --porcelain -z` : un champ vide sépare les worktrees, le premier est le
/// principal.
pub(super) fn worktrees(output: &[u8]) -> Vec<Worktree> {
    let mut worktrees: Vec<Worktree> = Vec::new();
    for field in fields(output) {
        if let Some(path) = field.strip_prefix(b"worktree ") {
            let main = worktrees.is_empty();
            worktrees.push(Worktree { path: text(path), branch: None, head: None, main });
        } else if let Some(current) = worktrees.last_mut() {
            if let Some(head) = field.strip_prefix(b"HEAD ") {
                // Des zéros désignent une branche sans commit.
                current.head = head.iter().any(|b| *b != b'0').then(|| abbreviate(&text(head)));
            } else if let Some(branch) = field.strip_prefix(b"branch ") {
                let branch = text(branch);
                current.branch =
                    Some(branch.strip_prefix("refs/heads/").unwrap_or(&branch).to_owned());
            }
        }
    }
    worktrees
}

/// Noms des filtres déclarés par le dépôt (`config --show-scope --name-only -z`). Ceux de
/// l'utilisateur (global, système) restent actifs.
pub(super) fn repository_filters(output: &[u8]) -> BTreeSet<OsString> {
    let parts: Vec<_> = fields(output).collect();
    parts
        .as_chunks::<2>()
        .0
        .iter()
        .filter(|[scope, _]| matches!(*scope, b"local" | b"worktree"))
        .filter_map(|[_, key]| {
            // En octets : un nom converti en UTF-8 ne désignerait plus le même filtre.
            let name = key.strip_prefix(b"filter.")?;
            let end = name.iter().rposition(|byte| *byte == b'.')?;
            Some(OsStr::from_bytes(&name[..end]).to_owned())
        })
        .collect()
}

/// Adresse de `origin`, à défaut du premier dépôt distant (`config -z --get-regexp`).
pub(super) fn remote_url(output: &[u8]) -> Option<String> {
    let remotes: Vec<(String, String)> = fields(output)
        .filter_map(|entry| {
            let entry = text(entry);
            let (key, value) = entry.split_once('\n')?;
            Some((key.to_owned(), value.to_owned()))
        })
        .collect();
    let (_, url) =
        remotes.iter().find(|(key, _)| key == "remote.origin.url").or_else(|| remotes.first())?;
    without_credentials(url)
}

/// Retire tout identifiant d'une adresse. `None` si on ne sait pas le faire avec certitude.
pub(super) fn without_credentials(url: &str) -> Option<String> {
    if let Some((scheme, rest)) = url.split_once("://") {
        // Forme `assistant::adresse` : contenu arbitraire.
        if scheme.contains("::") {
            return None;
        }
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let (authority, mut path) = rest.split_at(end);
        let host = authority.rsplit_once('@').map_or(authority, |(_, host)| host);
        // Un port non numérique trahit un mot de passe contenant `/`, `?` ou `#`.
        let port = host.rsplit_once(':').filter(|_| !host.ends_with(']')).map(|(_, port)| port);
        if port.is_some_and(|port| !port.bytes().all(|b| b.is_ascii_digit())) {
            return None;
        }
        // Certains services acceptent un jeton dans les paramètres.
        if scheme.starts_with("http") {
            path = &path[..path.find(['?', '#']).unwrap_or(path.len())];
        }
        return Some(format!("{scheme}://{host}{path}"));
    }
    if url.contains("::") && !url.contains('[') {
        return None;
    }
    // Forme `utilisateur@hôte:chemin` ; un chemin local contenant `@` reste intact.
    let head = &url[..url.find('/').unwrap_or(url.len())];
    match head.rfind('@') {
        Some(at) if url[at..].contains(':') => Some(url[at + 1..].to_owned()),
        _ => Some(url.to_owned()),
    }
}
