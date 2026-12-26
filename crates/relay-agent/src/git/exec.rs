//! Appels à `git` sur un dépôt observé, dont la configuration n'est pas digne de confiance.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

use relay_protocol::projects::{Commit, GitSummary, GraphCommit, Worktree};

use super::parse::{self, Status};
use crate::error::{ApiError, ApiResult};
use crate::run::{self, Output, RunError};

const TIMEOUT: Duration = Duration::from_secs(10);

pub(super) struct Repo {
    dir: PathBuf,
    /// Réglages qui neutralisent les filtres déclarés par le dépôt lui-même.
    overrides: Vec<(OsString, &'static str)>,
}

impl Repo {
    /// Relève d'abord les filtres du dépôt : `git status` les exécuterait sur les fichiers
    /// modifiés. En cas d'échec, aucune autre commande n'est lancée.
    pub(super) async fn open(dir: &Path) -> ApiResult<Self> {
        let mut repo = Self { dir: dir.to_path_buf(), overrides: Vec::new() };
        let args = ["config", "--show-scope", "--name-only", "-z", "--get-regexp", "^filter\\."];
        let output = repo.run(&args).await.map_err(failure)?;
        // Code 1 : aucune clé ne correspond.
        if !output.success && output.code != Some(1) {
            return Err(ApiError::internal("git config failed", output.stderr.trim()));
        }
        for name in parse::repository_filters(&output.stdout) {
            for (variable, value) in
                [("clean", ""), ("smudge", ""), ("process", ""), ("required", "false")]
            {
                let mut key = OsString::from("filter.");
                key.push(&name);
                key.push(format!(".{variable}"));
                repo.overrides.push((key, value));
            }
        }
        Ok(repo)
    }

    async fn run(&self, args: &[&str]) -> Result<Output, RunError> {
        self.run_within(args, TIMEOUT).await
    }

    pub(super) async fn run_within(
        &self,
        args: &[&str],
        limit: Duration,
    ) -> Result<Output, RunError> {
        self.run_with(args, limit, |_| {}).await
    }

    /// Même neutralisation, pour une commande qui a besoin d'une entrée, d'un index à part ou
    /// d'arguments qui ne sont pas du texte.
    pub(super) async fn run_with(
        &self,
        args: &[&str],
        limit: Duration,
        prepare: impl FnOnce(&mut tokio::process::Command),
    ) -> Result<Output, RunError> {
        let mut command = self.command();
        command
            .args(["-c", "core.fsmonitor=false", "-c", "core.hooksPath=/dev/null"])
            .args(["-c", "protocol.ext.allow=never"])
            .args(args)
            .env("GIT_OPTIONAL_LOCKS", "0")
            // Une lecture n'a jamais besoin du réseau : un clone partiel piégé ne doit pas
            // pouvoir déclencher un transport.
            .env("GIT_NO_LAZY_FETCH", "1")
            .env("GIT_ALLOW_PROTOCOL", "");
        // Passés par l'environnement : un nom de filtre peut contenir `=`, que `-c` couperait.
        if !self.overrides.is_empty() {
            command.env("GIT_CONFIG_COUNT", self.overrides.len().to_string());
            for (index, (key, value)) in self.overrides.iter().enumerate() {
                command.env(format!("GIT_CONFIG_KEY_{index}"), key);
                command.env(format!("GIT_CONFIG_VALUE_{index}"), value);
            }
        }
        prepare(&mut command);
        run::capture(&mut command, limit).await
    }

    /// Écrit au nom de l'utilisateur, comme s'il tapait la commande : les hooks et les filtres du dépôt
    /// s'appliquent, sans quoi ses contrôles seraient contournés et ses gros fichiers mal enregistrés.
    pub(super) async fn write(
        &self,
        args: &[&str],
        home: &Path,
        index: Option<&Path>,
        limit: Duration,
    ) -> Result<Output, RunError> {
        let mut command = self.command();
        if let Some(index) = index {
            command.env("GIT_INDEX_FILE", index);
        }
        // Un hook appelle souvent Node, qu'un service ne trouve pas dans son `PATH`.
        let path = std::env::join_paths(crate::tools::directories(home)).unwrap_or_default();
        command.args(args).env("PATH", path).env("GIT_EDITOR", "true");
        run::forget_ai_session(&mut command);
        run::capture(&mut command, limit).await
    }

    /// Git dans ce dossier, sans rien hériter d'un autre dépôt.
    fn command(&self) -> tokio::process::Command {
        let mut command = run::command("git");
        command.arg("-C").arg(&self.dir).env("GIT_TERMINAL_PROMPT", "0").env("LC_ALL", "C");
        for variable in [
            "GIT_DIR",
            "GIT_WORK_TREE",
            "GIT_INDEX_FILE",
            "GIT_COMMON_DIR",
            "GIT_OBJECT_DIRECTORY",
            "GIT_NAMESPACE",
            "GIT_CONFIG_PARAMETERS",
            "GIT_CONFIG_COUNT",
        ] {
            command.env_remove(variable);
        }
        // Un `.git` invalide ne doit pas faire remonter git jusqu'à un dépôt parent.
        if let Some(parent) = self.dir.parent() {
            command.env("GIT_CEILING_DIRECTORIES", parent);
        }
        // Un chemin commence parfois par un signe que Git interprète.
        command.env("GIT_LITERAL_PATHSPECS", "1");
        command
    }

    /// Vrai si la commande réussit.
    pub(super) async fn succeeds(&self, args: &[&str]) -> bool {
        self.run(args).await.is_ok_and(|output| output.success)
    }

    /// Sortie d'une commande qui doit réussir.
    pub(super) async fn read(&self, args: &[&str]) -> ApiResult<Vec<u8>> {
        let output = self.run(args).await.map_err(failure)?;
        if output.success {
            Ok(output.stdout)
        } else {
            Err(ApiError::internal("git command failed", output.stderr.trim()))
        }
    }

    pub(super) async fn status(&self) -> Option<Status> {
        let args = [
            "status",
            "--porcelain=v2",
            "--branch",
            "-z",
            "--untracked-files=normal",
            "--renames",
            // Entrer dans un sous-module appliquerait sa configuration, non neutralisée ici.
            "--ignore-submodules=dirty",
        ];
        self.read(&args).await.ok().map(|output| parse::status(&output))
    }

    pub(super) async fn log(&self, limit: u32) -> ApiResult<Vec<Commit>> {
        Ok(parse::commits(&self.history(limit, parse::LOG_FORMAT, &["HEAD"]).await?))
    }

    pub(super) async fn between(
        &self,
        since: i64,
        until: i64,
        max: u32,
    ) -> ApiResult<(Vec<Commit>, u32)> {
        let (since, until) = (format!("--since=@{since}"), format!("--until=@{until}"));
        let span = ["--branches", &since, &until];
        let commits = parse::commits(&self.history(max, parse::LOG_FORMAT, &span).await?);
        let count = [&["rev-list", "--count"][..], &span, &["--"]].concat();
        let total = String::from_utf8_lossy(&self.read(&count).await?).trim().parse();
        let total = total.unwrap_or_else(|_| u32::try_from(commits.len()).unwrap_or(u32::MAX));
        Ok((commits, total))
    }

    /// Historique commun à plusieurs commits de départ, donnés par leur identifiant complet.
    pub(super) async fn graph(&self, limit: u32, starts: &[&str]) -> ApiResult<Vec<GraphCommit>> {
        let starts = [&["--date-order"], starts].concat();
        Ok(parse::graph(&self.history(limit, parse::GRAPH_FORMAT, &starts).await?))
    }

    async fn history(&self, limit: u32, format: &str, starts: &[&str]) -> ApiResult<Vec<u8>> {
        let count = format!("--max-count={limit}");
        let format = format!("--format={format}");
        let mut args = vec![
            "log",
            "-z",
            &count,
            &format,
            "--encoding=UTF-8",
            "--no-color",
            "--no-decorate",
            // `log.showSignature` lancerait le `gpg.program` choisi par le dépôt.
            "--no-show-signature",
        ];
        args.extend(starts);
        args.push("--");
        self.read(&args).await
    }

    /// Commit de HEAD, `None` dans un dépôt sans commit.
    pub(super) async fn head(&self) -> Option<String> {
        let hash = self.read(&["rev-parse", "-q", "--verify", "HEAD^{commit}"]).await.ok()?;
        Some(String::from_utf8_lossy(&hash).trim_end().to_owned())
    }

    /// Branche par défaut de `origin`, par exemple `main`.
    pub(super) async fn default_branch(&self) -> Option<String> {
        let name = self.read(&["symbolic-ref", "-q", "refs/remotes/origin/HEAD"]).await.ok()?;
        let name = String::from_utf8_lossy(&name);
        Some(name.trim_end().strip_prefix("refs/remotes/origin/")?.to_owned())
    }

    /// Vrai si HEAD désigne une branche qui n'a encore aucun commit.
    pub(super) async fn is_unborn(&self) -> bool {
        let Ok(head) = self.read(&["symbolic-ref", "-q", "HEAD"]).await else {
            return false;
        };
        let head = String::from_utf8_lossy(&head);
        let args = ["show-ref", "--verify", "-q", head.trim_end()];
        self.run(&args).await.is_ok_and(|output| output.code == Some(1))
    }

    pub(super) async fn summary(&self, status: &Status) -> GitSummary {
        let last_commit = match status.oid {
            Some(_) => self.log(1).await.ok().and_then(|commits| commits.into_iter().next()),
            None => None,
        };
        status.summary(last_commit)
    }

    pub(super) async fn remote_url(&self) -> Option<String> {
        let args = ["config", "-z", "--get-regexp", "^remote\\..*\\.url$"];
        parse::remote_url(&self.read(&args).await.ok()?)
    }

    pub(super) async fn worktrees(&self) -> Vec<Worktree> {
        self.read(&["worktree", "list", "--porcelain", "-z"])
            .await
            .map(|output| parse::worktrees(&output))
            .unwrap_or_default()
    }
}

pub(super) fn failure(error: RunError) -> ApiError {
    ApiError::internal("git could not be run", error)
}
