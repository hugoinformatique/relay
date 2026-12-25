use std::path::{Path as FilePath, PathBuf};

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use relay_protocol::ports::Port;
use relay_protocol::projects::{
    Branch, Changes, Commit, CommitChanges, CreateProject, Graph, Project, ProjectDetail,
    RemovedCopy, Roots,
};
use relay_protocol::system::{Job, Topic};
use serde::Deserialize;

use super::{Json, Shared, blocking};
use crate::error::{ApiError, ApiResult};
use crate::git;
use crate::run;
use crate::util::{expand_home, path_id};

fn text(path: &FilePath) -> String {
    path.to_string_lossy().into_owned()
}

/// Dossiers où chercher des projets.
#[utoipa::path(get, path = "/v1/roots", responses((status = 200, body = Roots)), security(("token" = [])))]
pub async fn roots(State(app): Shared) -> axum::Json<Roots> {
    axum::Json(Roots { roots: app.roots().iter().map(|root| text(root)).collect() })
}

/// Dossier de projets utilisable, créé s'il n'existe pas encore : un serveur neuf n'en a aucun.
fn prepare_root(path: &FilePath, home: &FilePath) -> Option<PathBuf> {
    // Le home entier rendrait le parcours interminable et mêlerait caches et projets.
    let usable = |path: &FilePath| path.is_dir() && path.starts_with(home) && path != home;
    if !path.exists() {
        // Le premier parent existant décide : ni `..` ni lien symbolique ne font sortir du home.
        let plain = path.components().all(|part| part != std::path::Component::ParentDir);
        let parent = path.ancestors().find(|parent| parent.exists())?.canonicalize().ok()?;
        if !plain || !parent.starts_with(home) || std::fs::create_dir_all(path).is_err() {
            return None;
        }
    }
    path.canonicalize().ok().filter(|path| usable(path))
}

/// Remplace les dossiers de projets. Ils restent dans le home et sont créés au besoin.
#[utoipa::path(put, path = "/v1/roots", request_body = Roots, responses((status = 200, body = Roots)), security(("token" = [])))]
pub async fn set_roots(
    State(app): Shared,
    Json(request): Json<Roots>,
) -> ApiResult<axum::Json<Roots>> {
    let home = app.paths.home.canonicalize().unwrap_or_else(|_| app.paths.home.clone());
    let mut roots: Vec<PathBuf> = Vec::new();
    for root in &request.roots {
        let path = prepare_root(&expand_home(root, &home), &home).ok_or_else(|| {
            ApiError::invalid("invalid_root", "each root must be a folder inside the home")
        })?;
        if !roots.contains(&path) {
            roots.push(path);
        }
    }
    app.config
        .update(|settings| settings.roots = Some(roots))
        .map_err(|error| ApiError::internal("cannot save the settings", error))?;
    app.events.changed(Topic::Projects, None);
    Ok(self::roots(State(app)).await)
}

/// Projets et état Git de chacun.
#[utoipa::path(get, path = "/v1/projects", responses((status = 200, body = Vec<Project>)), security(("token" = [])))]
pub async fn list(State(app): Shared) -> axum::Json<Vec<Project>> {
    axum::Json(app.discover().await)
}

/// Résultat d'une création : le projet, ou l'opération de clonage à suivre.
#[derive(serde::Serialize, utoipa::ToSchema)]
pub struct CreatedProject {
    /// Identifiant du projet, valable dès la fin de l'opération.
    project_id: String,
    path: String,
    job: Option<Job>,
}

/// Crée un dossier de projet, ou clone un dépôt.
#[utoipa::path(post, path = "/v1/projects", request_body = CreateProject, responses((status = 201, body = CreatedProject), (status = 202, body = CreatedProject)), security(("token" = [])))]
pub async fn create(
    State(app): Shared,
    Json(mut request): Json<CreateProject>,
) -> ApiResult<(StatusCode, axum::Json<CreatedProject>)> {
    request.root = text(&expand_home(&request.root, &app.paths.home));
    let plan = git::plan_create(&request, &app.roots())?;
    let destination = plan.destination;
    let created = |job| {
        let path = text(&destination);
        axum::Json(CreatedProject { project_id: path_id(&destination), path, job })
    };
    let Some(args) = plan.clone_args else {
        std::fs::create_dir(&destination)
            .map_err(|error| ApiError::internal("the folder could not be created", error))?;
        app.events.changed(Topic::Projects, None);
        return Ok((StatusCode::CREATED, created(None)));
    };
    let subject = text(&destination);
    if app.jobs.running(&subject).is_some() {
        return Err(ApiError::conflict("already_running", "this project is already being cloned"));
    }
    let mut command = run::command("git");
    command.args(&args).current_dir(&app.paths.home);
    // Sans réponse possible, une demande de mot de passe bloquerait l'opération.
    command.env("GIT_TERMINAL_PROMPT", "0").env("GIT_SSH_COMMAND", "ssh -oBatchMode=yes");
    let (events, target) = (app.events.clone(), destination.clone());
    let verify = move |success: bool| async move {
        events.changed(Topic::Projects, None);
        if success && target.join(".git").exists() {
            Ok(String::new())
        } else {
            Err("the repository was not cloned".to_owned())
        }
    };
    let shown = format!("git clone {}", request.clone_url.unwrap_or_default());
    let job = app
        .jobs
        .start("project_clone", &subject, shown, command, verify)
        .map_err(|error| ApiError::internal("git could not start", error))?;
    Ok((StatusCode::ACCEPTED, created(Some(job))))
}

#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct FolderQuery {
    /// Copie de travail du projet à regarder, ou un dossier qu'elle contient. Par défaut, le dossier
    /// principal. Un agent sans la capacité `projects.copies` ignore ce choix.
    folder: Option<String>,
}

/// Détail d'un projet : fichiers modifiés et worktrees.
#[utoipa::path(get, path = "/v1/projects/{id}", params(("id" = String, Path), FolderQuery), responses((status = 200, body = ProjectDetail)), security(("token" = [])))]
pub async fn get(
    State(app): Shared,
    Path(id): Path<String>,
    Query(query): Query<FolderQuery>,
) -> ApiResult<axum::Json<ProjectDetail>> {
    let folder = app.project_folder(&id, query.folder.as_deref()).await?;
    let mut detail = git::detail(&folder).await?;
    // Une copie n'est pas un projet de plus : son identifiant ne mènerait nulle part.
    detail.project.id = id;
    Ok(axum::Json(detail))
}

#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct CopyQuery {
    /// Dossier de la copie, ou un dossier qu'elle contient.
    path: String,
}

/// Retire une copie de travail. Refusé si une session y est ouverte ou si elle contient du travail
/// non enregistré.
#[utoipa::path(delete, path = "/v1/projects/{id}/copies", params(("id" = String, Path), CopyQuery), responses((status = 200, body = RemovedCopy)), security(("token" = [])))]
pub async fn remove_copy(
    State(app): Shared,
    Path(id): Path<String>,
    Query(query): Query<CopyQuery>,
) -> ApiResult<axum::Json<RemovedCopy>> {
    let project = app.project_path(&id).await?;
    let removing =
        tokio::spawn(async move { app.remove_copy(&project, FilePath::new(&query.path)).await });
    let kept = removing.await.map_err(|error| ApiError::internal("the copy was kept", error))??;
    Ok(axum::Json(RemovedCopy { kept_branch: kept }))
}

/// Fichiers pas encore enregistrés et leur contenu, pour les relire.
#[utoipa::path(get, path = "/v1/projects/{id}/changes", params(("id" = String, Path), FolderQuery), responses((status = 200, body = Changes)), security(("token" = [])))]
pub async fn changes(
    State(app): Shared,
    Path(id): Path<String>,
    Query(query): Query<FolderQuery>,
) -> ApiResult<axum::Json<Changes>> {
    let folder = app.project_folder(&id, query.folder.as_deref()).await?;
    git::review::changes(&folder).await.map(axum::Json)
}

/// Enregistre dans un commit les fichiers relus. Refusé si l'un d'eux a changé depuis. Les hooks du
/// dépôt s'appliquent : la réponse peut prendre plusieurs minutes.
#[utoipa::path(post, path = "/v1/projects/{id}/commit", params(("id" = String, Path), FolderQuery), request_body = CommitChanges, responses((status = 200, body = Commit)), security(("token" = [])))]
pub async fn commit(
    State(app): Shared,
    Path(id): Path<String>,
    Query(query): Query<FolderQuery>,
    Json(wanted): Json<CommitChanges>,
) -> ApiResult<axum::Json<Commit>> {
    let folder = app.project_folder(&id, query.folder.as_deref()).await?;
    // Un appareil qui s'en va ne doit pas arrêter Git au milieu.
    let saving = tokio::spawn(async move { app.commit(&folder, &wanted).await });
    let commit =
        saving.await.map_err(|error| ApiError::internal("no commit was made", error))??;
    Ok(axum::Json(commit))
}

#[utoipa::path(get, path = "/v1/projects/{id}/branches", params(("id" = String, Path)), responses((status = 200, body = Vec<Branch>)), security(("token" = [])))]
pub async fn branches(
    State(app): Shared,
    Path(id): Path<String>,
) -> ApiResult<axum::Json<Vec<Branch>>> {
    git::branches(&app.project_path(&id).await?).await.map(axum::Json)
}

#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct CommitsQuery {
    /// Nombre de commits, 30 par défaut et 200 au plus.
    limit: Option<u32>,
}

#[utoipa::path(get, path = "/v1/projects/{id}/commits", params(("id" = String, Path), CommitsQuery), responses((status = 200, body = Vec<Commit>)), security(("token" = [])))]
pub async fn commits(
    State(app): Shared,
    Path(id): Path<String>,
    Query(query): Query<CommitsQuery>,
) -> ApiResult<axum::Json<Vec<Commit>>> {
    let path = app.project_path(&id).await?;
    git::commits(&path, query.limit.unwrap_or(30)).await.map(axum::Json)
}

/// Branches récentes et leurs liens, de quoi les dessiner.
#[utoipa::path(get, path = "/v1/projects/{id}/graph", params(("id" = String, Path), CommitsQuery, FolderQuery), responses((status = 200, body = Graph)), security(("token" = [])))]
pub async fn graph(
    State(app): Shared,
    Path(id): Path<String>,
    Query(query): Query<CommitsQuery>,
    Query(place): Query<FolderQuery>,
) -> ApiResult<axum::Json<Graph>> {
    let path = app.project_folder(&id, place.folder.as_deref()).await?;
    git::graph(&path, query.limit.unwrap_or(30)).await.map(axum::Json)
}

/// Filtre commun aux routes de configuration : un projet, par son identifiant.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ProjectFilter {
    /// Limite la réponse à ce projet, en plus de la configuration de l'utilisateur.
    pub project: Option<String>,
}

/// Sources de configuration, restreintes à un projet si demandé.
pub async fn sources(
    app: &crate::app::App,
    filter: &ProjectFilter,
) -> ApiResult<crate::aiconfig::Sources> {
    let Some(id) = &filter.project else { return Ok(app.config_sources().await) };
    let project = app.project_path(id).await?;
    Ok(crate::aiconfig::Sources {
        home: app.paths.home.clone(),
        accounts: app.accounts(),
        projects: vec![project],
    })
}

pub async fn read<T: Send + 'static>(
    app: &crate::app::App,
    filter: &ProjectFilter,
    work: impl FnOnce(&crate::aiconfig::Sources) -> T + Send + 'static,
) -> ApiResult<T> {
    let sources = sources(app, filter).await?;
    blocking(move || work(&sources)).await
}

/// Apps en développement ouvertes par l'utilisateur depuis un projet ou un de ses worktrees.
#[utoipa::path(get, path = "/v1/ports", responses((status = 200, body = Vec<Port>)), security(("token" = [])))]
pub async fn ports(State(app): Shared) -> axum::Json<Vec<Port>> {
    axum::Json(app.ports.list(app.known_projects().await).await)
}
