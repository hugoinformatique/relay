use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use relay_protocol::pulls::{MergePull, Merged, PullDetail, Pulls, ReviewPull};
use relay_protocol::sessions::Session;
use relay_protocol::system::Job;
use serde::Deserialize;

use super::tools::started;
use super::{Json, Shared};
use crate::error::{ApiError, ApiResult};
use crate::github;
use crate::util::path_id;

#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct PullsQuery {
    /// Relit GitHub, même si la dernière lecture date de moins d'une minute.
    #[serde(default)]
    pub fresh: bool,
}

/// Pull requests ouvertes des projets hébergés sur GitHub.
#[utoipa::path(get, path = "/v1/pulls", params(PullsQuery), responses((status = 200, body = Pulls)), security(("token" = [])))]
pub async fn list(
    State(app): Shared,
    Query(query): Query<PullsQuery>,
) -> ApiResult<axum::Json<Pulls>> {
    let mut paths = app.known_projects().await;
    paths.sort();
    let projects = paths.into_iter().map(|path| (path_id(&path), path)).collect();
    app.pulls.list(&app.paths.home, projects, query.fresh).await.map(axum::Json)
}

/// Une pull request, avec ses fichiers, ses vérifications et sa discussion.
#[utoipa::path(get, path = "/v1/projects/{id}/pulls/{number}", params(("id" = String, Path), ("number" = u32, Path)), responses((status = 200, body = PullDetail)), security(("token" = [])))]
pub async fn get(
    State(app): Shared,
    Path((id, number)): Path<(String, u32)>,
) -> ApiResult<axum::Json<PullDetail>> {
    let project = app.project_path(&id).await?;
    github::detail(&app.paths.home, &project, number).await.map(axum::Json)
}

/// Publie un avis sur GitHub, au nom du compte connecté.
#[utoipa::path(post, path = "/v1/projects/{id}/pulls/{number}/reviews", params(("id" = String, Path), ("number" = u32, Path)), request_body = ReviewPull, responses((status = 204)), security(("token" = [])))]
pub async fn review(
    State(app): Shared,
    Path((id, number)): Path<(String, u32)>,
    Json(request): Json<ReviewPull>,
) -> ApiResult<StatusCode> {
    let project = app.project_path(&id).await?;
    app.pulls.review(&app.paths.home, &project, number, &request).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Fusionne une pull request, selon les règles du dépôt.
#[utoipa::path(post, path = "/v1/projects/{id}/pulls/{number}/merge", params(("id" = String, Path), ("number" = u32, Path)), request_body = MergePull, responses((status = 200, body = Merged)), security(("token" = [])))]
pub async fn merge(
    State(app): Shared,
    Path((id, number)): Path<(String, u32)>,
    Json(request): Json<MergePull>,
) -> ApiResult<axum::Json<Merged>> {
    let project = app.project_path(&id).await?;
    app.pulls.merge(&app.paths.home, &project, number, &request).await.map(axum::Json)
}

/// Installe `gh`, l'outil officiel de GitHub, dans le home.
#[utoipa::path(post, path = "/v1/github/install", responses((status = 202, body = Job)), security(("token" = [])))]
pub async fn install(State(app): Shared) -> ApiResult<(StatusCode, axum::Json<Job>)> {
    started(github::install(&app))
}

/// Ouvre un terminal sur la connexion à GitHub.
#[utoipa::path(post, path = "/v1/github/login", responses((status = 201, body = Session)), security(("token" = [])))]
pub async fn login(State(app): Shared) -> ApiResult<(StatusCode, axum::Json<Session>)> {
    let gh = github::find(&app.paths.home)
        .ok_or_else(|| ApiError::conflict("github_tool_missing", "gh is not installed"))?;
    Ok((StatusCode::CREATED, axum::Json(app.sessions.github_login(&gh.path).await?)))
}
