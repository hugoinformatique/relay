//! GitHub, par `gh`, son outil officiel. Relay ne lit ni ne garde aucun jeton : `gh` a le sien, et
//! l'utilisateur s'y connecte lui-même dans un terminal.

pub mod issues;
mod read;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures_util::future::join_all;
use relay_protocol::pulls::{
    MergeMethod, MergePull, Merged, PullAccess, PullDetail, PullRepository, PullVerdict, Pulls,
    ReviewPull,
};
use relay_protocol::system::Job;
use serde_json::Value;
use tokio::sync::{Mutex, Semaphore};

use crate::app::App;
use crate::error::{ApiError, ApiResult};
use crate::git;
use crate::needs;
use crate::run::{self, Output, RunError};
use crate::tools::{self, Found, Plan};
use crate::util::now_ms;

const PROGRAM: &str = "gh";
const HOST: &str = "github.com";
/// Large exprès : `gh` renouvelle parfois son jeton pendant un appel, et l'interrompre le perdrait.
const LIMIT: Duration = Duration::from_secs(90);
/// Une liste lue depuis moins longtemps est rendue telle quelle.
const FRESH: Duration = Duration::from_secs(60);
/// Dépôts lus par requête : GitHub abandonne celles qui durent plus de dix secondes.
const BATCH: usize = 5;
const PARALLEL: usize = 3;
const MAX_REPOSITORIES: usize = 60;
/// Limite de GitHub pour un commentaire.
const MAX_BODY: usize = 65_536;

const SIGNED_OUT: &str = "github_signed_out";

const LIST: &str = include_str!("list.graphql");
const DETAIL: &str = include_str!("detail.graphql");
const INSTALL: &str = include_str!("install.sh");

/// Dépôt sur GitHub. Ses deux parties ne contiennent que des caractères sans effet dans une requête.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slug {
    owner: String,
    name: String,
}

impl std::fmt::Display for Slug {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}/{}", self.owner, self.name)
    }
}

impl Slug {
    /// D'après l'adresse d'un dépôt distant. `None` s'il est hébergé ailleurs.
    #[must_use]
    pub fn parse(url: &str) -> Option<Self> {
        let (host, path) = match url.split_once("://") {
            Some((_, rest)) => rest.split_once('/')?,
            None => url.split_once(':')?,
        };
        let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
        let host = host.split_once(':').map_or(host, |(host, _)| host).to_ascii_lowercase();
        if !matches!(host.as_str(), "github.com" | "www.github.com" | "ssh.github.com") {
            return None;
        }
        let path = path.trim_matches('/');
        let (owner, name) = path.strip_suffix(".git").unwrap_or(path).split_once('/')?;
        let plain = |text: &str| {
            let allowed = |byte: u8| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte);
            !text.is_empty() && !matches!(text, "." | "..") && text.bytes().all(allowed)
        };
        (plain(owner) && plain(name) && !owner.starts_with('-') && !name.starts_with('-'))
            .then(|| Self { owner: owner.to_owned(), name: name.to_owned() })
    }

    async fn of(project: &Path) -> Option<Self> {
        Self::parse(&git::remote(project).await?)
    }
}

/// Dernière liste lue. Le verrou est gardé pendant la lecture : deux écrans n'en lancent qu'une.
#[derive(Debug, Default)]
pub struct Store(Mutex<Option<(Instant, Pulls)>>);

impl Store {
    async fn forget(&self) {
        *self.0.lock().await = None;
    }

    /// Pull requests ouvertes de tous ces projets, dépôt par dépôt.
    pub async fn list(
        &self,
        home: &Path,
        projects: Vec<(String, PathBuf)>,
        fresh: bool,
    ) -> ApiResult<Pulls> {
        let mut last = self.0.lock().await;
        let (repositories, gh) = (repositories(projects).await, find(home));
        let same = |read: &Pulls| {
            let known = read.repositories.iter().map(|known| (&known.name, &known.projects));
            known.eq(repositories.iter().map(|known| (&known.1.name, &known.1.projects)))
        };
        if let Some((at, read)) = &*last
            && !fresh
            && at.elapsed() < FRESH
            && same(read)
        {
            return Ok(read.clone());
        }
        *last = None;
        let without = |access| Pulls {
            access,
            me: None,
            repositories: repositories.iter().map(|(_, repository)| repository.clone()).collect(),
            read_at_ms: now_ms(),
        };
        if repositories.is_empty() {
            return Ok(without(PullAccess::NoRepository));
        }
        let Some(gh) = gh else { return Ok(without(PullAccess::ToolMissing)) };
        let slugs: Vec<&Slug> = repositories.iter().map(|(slug, _)| slug).collect();
        let batches = batched(&gh, home, &slugs, |slugs| read::list_query(LIST, slugs)).await;
        let mut pulls = without(PullAccess::Ready);
        for (batch, answer) in pulls.repositories.chunks_mut(BATCH).zip(batches) {
            match answer {
                Ok(data) => pulls.me = read::list(&data, batch),
                Err(error) if error.code == SIGNED_OUT => {
                    return Ok(without(PullAccess::SignedOut));
                }
                Err(error) => return Err(error),
            }
        }
        *last = Some((Instant::now(), pulls.clone()));
        Ok(pulls)
    }

    pub async fn review(
        &self,
        home: &Path,
        project: &Path,
        number: u32,
        review: &ReviewPull,
    ) -> ApiResult<()> {
        let body = review.body.trim();
        if body.is_empty() && review.verdict != PullVerdict::Approve {
            return Err(ApiError::invalid("review_empty", "say what you think of it"));
        }
        if body.len() > MAX_BODY {
            return Err(ApiError::invalid("review_too_long", "this text is too long for GitHub"));
        }
        let event = match review.verdict {
            PullVerdict::Approve => "APPROVE",
            PullVerdict::RequestChanges => "REQUEST_CHANGES",
            PullVerdict::Comment => "COMMENT",
        };
        let (gh, slug) = open(home, project).await?;
        let args = [
            "api".to_owned(),
            format!("--hostname={HOST}"),
            "--method=POST".to_owned(),
            format!("repos/{slug}/pulls/{number}/reviews"),
            // `raw-field` : la valeur est prise telle quelle, même si elle commence par `@`.
            format!("--raw-field=event={event}"),
            format!("--raw-field=body={body}"),
            format!("--raw-field=commit_id={}", commit(&review.head)?),
        ];
        let output = call(&gh, home, args.to_vec()).await?;
        self.forget().await;
        if output.success { Ok(()) } else { Err(refusal(&output)) }
    }

    /// Fusionne, puis relit l'état : la réponse de `gh` seule ne le prouve pas.
    pub async fn merge(
        &self,
        home: &Path,
        project: &Path,
        number: u32,
        merge: &MergePull,
    ) -> ApiResult<Merged> {
        let method = match merge.method {
            MergeMethod::Merge => "--merge",
            MergeMethod::Squash => "--squash",
            MergeMethod::Rebase => "--rebase",
        };
        let (gh, slug) = open(home, project).await?;
        // Jamais `--admin` : les règles du dépôt s'appliquent. La branche proposée n'est pas supprimée.
        let args = [
            "pr".to_owned(),
            "merge".to_owned(),
            number.to_string(),
            format!("--repo={HOST}/{slug}"),
            method.to_owned(),
            format!("--match-head-commit={}", commit(&merge.head)?),
        ];
        let output = call(&gh, home, args.to_vec()).await?;
        self.forget().await;
        if !output.success {
            return Err(refusal(&output));
        }
        let detail = detail(home, project, number).await?;
        Ok(Merged { state: detail.pull.state, pending: detail.merge_pending })
    }
}

/// Une pull request, avec ses fichiers et sa discussion.
pub async fn detail(home: &Path, project: &Path, number: u32) -> ApiResult<PullDetail> {
    let (gh, slug) = open(home, project).await?;
    let variables = [
        format!("--raw-field=owner={}", slug.owner),
        format!("--raw-field=name={}", slug.name),
        format!("--field=number={number}"),
        format!("--raw-field=asked={}", read::asked(&[&slug])),
    ];
    let files = [
        "api".to_owned(),
        format!("--hostname={HOST}"),
        format!("repos/{slug}/pulls/{number}/files?per_page={}", read::MAX_FILES),
    ];
    // L'un après l'autre : si le jeton doit être renouvelé, un seul `gh` s'en charge.
    let data = graphql(&gh, home, DETAIL, &variables).await?;
    let output = call(&gh, home, files.to_vec()).await?;
    if !output.success {
        return Err(refusal(&output));
    }
    let files: Value = serde_json::from_slice(&output.stdout)
        .map_err(|error| ApiError::internal("GitHub's answer could not be read", error))?;
    read::detail(&data, &files, &slug).ok_or_else(|| {
        ApiError::not_found("pull_not_found", "GitHub does not show this pull request")
    })
}

#[must_use]
pub fn find(home: &Path) -> Option<Found> {
    tools::find_program(PROGRAM, home, &[])
}

/// Connexion par le navigateur : un code à recopier sur github.com, rien à saisir ici.
#[must_use]
pub fn login_args() -> Vec<String> {
    ["auth", "login", "--hostname", HOST, "--git-protocol", "https", "--web"]
        .map(str::to_owned)
        .to_vec()
}

/// Installe `gh` dans le home. Ne remplace jamais une copie déjà là.
pub fn install(app: &Arc<App>) -> ApiResult<Job> {
    if let Some(job) = app.jobs.running(PROGRAM) {
        return Ok(job);
    }
    if find(&app.paths.home).is_some() {
        return Err(ApiError::conflict("already_installed", "gh is already installed"));
    }
    if !needs::installed("curl") {
        return Err(ApiError::conflict("curl_missing", "curl is not installed on this server"));
    }
    let failed = |error| ApiError::internal("the command could not start", error);
    let plan = Plan {
        program: "sh".into(),
        args: vec!["-c".to_owned(), INSTALL.to_owned()],
        shown: "curl https://github.com/cli/cli/releases/latest".to_owned(),
    };
    let command = tools::command(&plan, &app.paths.home).map_err(failed)?;
    let home = app.paths.home.clone();
    let verify = move |_| async move { tools::judge(PROGRAM, find(&home), None).await };
    app.jobs.start("tool_install", PROGRAM, plan.shown, command, verify).map_err(failed)
}

async fn open(home: &Path, project: &Path) -> ApiResult<(Found, Slug)> {
    let slug = Slug::of(project).await.ok_or_else(|| {
        ApiError::conflict("not_on_github", "this project has no repository on GitHub")
    })?;
    let gh = find(home)
        .ok_or_else(|| ApiError::conflict("github_tool_missing", "gh is not installed"))?;
    Ok((gh, slug))
}

/// Identifiant de commit, seule forme acceptée dans un argument.
fn commit(head: &str) -> ApiResult<&str> {
    let hexadecimal = head.bytes().all(|byte| byte.is_ascii_hexdigit());
    if hexadecimal && (40..=64).contains(&head.len()) {
        Ok(head)
    } else {
        Err(ApiError::invalid("invalid_request", "a full commit is expected"))
    }
}

/// Projets rangés par dépôt : deux copies d'un même dépôt ne le font lire qu'une fois.
async fn grouped(projects: Vec<(String, PathBuf)>) -> Vec<(Slug, Vec<String>)> {
    let slugs = join_all(projects.iter().map(|(_, path)| Slug::of(path))).await;
    let mut found: Vec<(Slug, Vec<String>)> = Vec::new();
    for ((id, _), slug) in projects.into_iter().zip(slugs) {
        let Some(slug) = slug else { continue };
        let name = slug.to_string();
        // GitHub ne distingue pas les majuscules.
        let known =
            found.iter().position(|(known, _)| known.to_string().eq_ignore_ascii_case(&name));
        if let Some(rank) = known {
            found[rank].1.push(id);
        } else if found.len() < MAX_REPOSITORIES {
            found.push((slug, vec![id]));
        }
    }
    found
}

async fn repositories(projects: Vec<(String, PathBuf)>) -> Vec<(Slug, PullRepository)> {
    let repository = |(slug, projects): (Slug, Vec<String>)| {
        let name = slug.to_string();
        let repository =
            PullRepository { name, projects, readable: false, pulls: Vec::new(), open: None };
        (slug, repository)
    };
    grouped(projects).await.into_iter().map(repository).collect()
}

/// Une réponse par lot de `BATCH` dépôts, dans leur ordre.
async fn batched(
    gh: &Found,
    home: &Path,
    slugs: &[&Slug],
    query: impl Fn(&[&Slug]) -> String,
) -> Vec<ApiResult<Value>> {
    let gate = Semaphore::new(PARALLEL);
    let ask = async |batch: &[&Slug]| {
        let _turn = gate.acquire().await;
        graphql(gh, home, &query(batch), &[]).await
    };
    // Le premier part seul : un jeton à renouveler ne l'est ainsi que par un seul `gh`.
    let (first, others) = slugs.split_at(BATCH.min(slugs.len()));
    let mut batches = vec![ask(first).await];
    batches.extend(join_all(others.chunks(BATCH).map(&ask)).await);
    batches
}

/// Lance `gh` à l'écart de la requête en cours : si le client s'en va, il finit quand même.
async fn call(gh: &Found, home: &Path, args: Vec<String>) -> ApiResult<Output> {
    let mut command = run::command(&gh.path);
    command
        .args(args)
        // Hors de tout projet : `gh` n'y lance pas Git et n'en lit pas la configuration.
        .current_dir(home)
        .env("GH_PROMPT_DISABLED", "1")
        .env("GH_NO_UPDATE_NOTIFIER", "1")
        .env("GH_TELEMETRY", "false")
        .env("NO_COLOR", "1");
    for variable in ["GH_DEBUG", "DEBUG", "GH_HOST", "GH_REPO", "CLICOLOR_FORCE", "GH_FORCE_TTY"] {
        command.env_remove(variable);
    }
    let run = tokio::spawn(async move { run::capture(&mut command, LIMIT).await });
    match run.await {
        Ok(Ok(output)) if output.code == Some(4) => {
            Err(ApiError::conflict(SIGNED_OUT, "gh is not signed in"))
        }
        Ok(Ok(output)) => Ok(output),
        Ok(Err(RunError::Timeout { .. })) => Err(unreachable()),
        Ok(Err(error)) => Err(ApiError::internal("gh could not run", error)),
        Err(error) => Err(ApiError::internal("gh could not run", error)),
    }
}

fn unreachable() -> ApiError {
    ApiError::new(
        axum::http::StatusCode::BAD_GATEWAY,
        "github_unreachable",
        "GitHub did not answer",
    )
}

/// Données d'une requête. Un dépôt refusé y vaut `null`, sans faire échouer les autres.
async fn graphql(gh: &Found, home: &Path, query: &str, variables: &[String]) -> ApiResult<Value> {
    let mut args = vec!["api".to_owned(), "graphql".to_owned(), format!("--hostname={HOST}")];
    args.push(format!("--raw-field=query={query}"));
    args.extend_from_slice(variables);
    let output = call(gh, home, args).await?;
    let mut answer: Value = serde_json::from_slice(&output.stdout).unwrap_or_default();
    match answer.get_mut("data").map(Value::take) {
        Some(data) if data.is_object() => Ok(data),
        _ => Err(refusal(&output)),
    }
}

/// Refus de GitHub, avec sa propre explication.
fn refusal(output: &Output) -> ApiError {
    let answer: Value = serde_json::from_slice(&output.stdout).unwrap_or_default();
    let said = output.stderr.lines().rfind(|line| !line.trim().is_empty()).unwrap_or_default();
    let lower = output.stderr.to_lowercase();
    if lower.contains("error connecting to") || lower.contains("dial tcp") {
        return unreachable();
    }
    if lower.contains("http 401") || lower.contains("bad credentials") {
        return ApiError::conflict(SIGNED_OUT, "GitHub no longer accepts this sign-in");
    }
    if lower.contains("rate limit") {
        return ApiError::new(
            axum::http::StatusCode::TOO_MANY_REQUESTS,
            "github_rate_limited",
            "GitHub asks to wait",
        );
    }
    let first = &answer["errors"][0];
    let detail = first["message"].as_str().or(first.as_str());
    let message = detail.or(answer["message"].as_str()).unwrap_or(said);
    let message = message.trim().trim_start_matches("gh: ").trim_start_matches(['X', ' ']);
    let message: String = message.chars().filter(|kept| !kept.is_control()).take(300).collect();
    if lower.contains("head branch was modified") || lower.contains("http 409") {
        return ApiError::conflict("pull_changed", message);
    }
    ApiError::conflict("github_refused", message)
}

#[cfg(test)]
mod tests;
