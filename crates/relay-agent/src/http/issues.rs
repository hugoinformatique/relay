use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use relay_protocol::issues::{IssueDetail, Issues, StartIssue};
use relay_protocol::sessions::Session;

use super::pulls::PullsQuery;
use super::{Json, Shared};
use crate::error::{ApiError, ApiResult};
use crate::github;
use crate::util::path_id;

/// Tickets ouverts des projets hébergés sur GitHub.
#[utoipa::path(get, path = "/v1/issues", params(PullsQuery), responses((status = 200, body = Issues)), security(("token" = [])))]
pub async fn list(
    State(app): Shared,
    Query(query): Query<PullsQuery>,
) -> ApiResult<axum::Json<Issues>> {
    let mut paths = app.known_projects().await;
    paths.sort();
    let projects = paths.into_iter().map(|path| (path_id(&path), path)).collect();
    let issues = app.issues.list(&app.paths, &app.sessions, projects, query.fresh).await;
    issues.map(axum::Json)
}

/// Un ticket et sa discussion.
#[utoipa::path(get, path = "/v1/projects/{id}/issues/{number}", params(("id" = String, Path), ("number" = u32, Path)), responses((status = 200, body = IssueDetail)), security(("token" = [])))]
pub async fn get(
    State(app): Shared,
    Path((id, number)): Path<(String, u32)>,
) -> ApiResult<axum::Json<IssueDetail>> {
    let project = app.project_path(&id).await?;
    let detail = github::issues::detail(&app.paths, &app.sessions, &project, number).await;
    detail.map(axum::Json)
}

/// Confie un ticket à un agent, dans une copie du projet.
#[utoipa::path(post, path = "/v1/projects/{id}/issues/{number}/start", params(("id" = String, Path), ("number" = u32, Path)), request_body = StartIssue, responses((status = 201, body = Session)), security(("token" = [])))]
pub async fn start(
    State(app): Shared,
    Path((id, number)): Path<(String, u32)>,
    Json(request): Json<StartIssue>,
) -> ApiResult<(StatusCode, axum::Json<Session>)> {
    // Comme une session ordinaire : la copie ne reste pas à moitié faite si le client s'en va.
    let starting = tokio::spawn(async move { app.issues.start(&app, &id, number, request).await });
    let session = starting.await;
    let session = session.map_err(|error| ApiError::internal("the session failed", error))??;
    Ok((StatusCode::CREATED, axum::Json(session)))
}
