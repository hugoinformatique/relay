use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use relay_protocol::issues::{IssueDetail, Issues, StartIssue};
use relay_protocol::sessions::Session;

use super::pulls::PullsQuery;
use super::{Json, Shared};
use crate::error::{ApiError, ApiResult};

/// Tickets ouverts des projets hébergés sur GitHub.
#[utoipa::path(get, path = "/v1/issues", params(PullsQuery), responses((status = 200, body = Issues)), security(("token" = [])))]
pub async fn list(
    State(_app): Shared,
    Query(_query): Query<PullsQuery>,
) -> ApiResult<axum::Json<Issues>> {
    Err(ApiError::planned())
}

/// Un ticket et sa discussion.
#[utoipa::path(get, path = "/v1/projects/{id}/issues/{number}", params(("id" = String, Path), ("number" = u32, Path)), responses((status = 200, body = IssueDetail)), security(("token" = [])))]
pub async fn get(
    State(_app): Shared,
    Path((_id, _number)): Path<(String, u32)>,
) -> ApiResult<axum::Json<IssueDetail>> {
    Err(ApiError::planned())
}

/// Confie un ticket à un agent, dans une copie du projet.
#[utoipa::path(post, path = "/v1/projects/{id}/issues/{number}/start", params(("id" = String, Path), ("number" = u32, Path)), request_body = StartIssue, responses((status = 201, body = Session)), security(("token" = [])))]
pub async fn start(
    State(_app): Shared,
    Path((_id, _number)): Path<(String, u32)>,
    Json(_request): Json<StartIssue>,
) -> ApiResult<(StatusCode, axum::Json<Session>)> {
    Err(ApiError::planned())
}
