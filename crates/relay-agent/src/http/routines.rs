use axum::extract::{Path, State};
use axum::http::StatusCode;
use relay_protocol::routines::{Routine, RoutineSettings};

use super::{Json, Shared};
use crate::error::{ApiError, ApiResult};

/// Tâches programmées, la prochaine d'abord.
#[utoipa::path(get, path = "/v1/routines", responses((status = 200, body = Vec<Routine>)), security(("token" = [])))]
pub async fn list(State(_app): Shared) -> ApiResult<axum::Json<Vec<Routine>>> {
    Err(ApiError::planned())
}

/// Programme une tâche.
#[utoipa::path(post, path = "/v1/routines", request_body = RoutineSettings, responses((status = 201, body = Routine)), security(("token" = [])))]
pub async fn create(
    State(_app): Shared,
    Json(_settings): Json<RoutineSettings>,
) -> ApiResult<(StatusCode, axum::Json<Routine>)> {
    Err(ApiError::planned())
}

/// Change une tâche, l'arrête ou la relance.
#[utoipa::path(put, path = "/v1/routines/{id}", params(("id" = String, Path)), request_body = RoutineSettings, responses((status = 200, body = Routine)), security(("token" = [])))]
pub async fn update(
    State(_app): Shared,
    Path(_id): Path<String>,
    Json(_settings): Json<RoutineSettings>,
) -> ApiResult<axum::Json<Routine>> {
    Err(ApiError::planned())
}

/// Retire une tâche. Les sessions qu'elle a ouvertes restent.
#[utoipa::path(delete, path = "/v1/routines/{id}", params(("id" = String, Path)), responses((status = 204)), security(("token" = [])))]
pub async fn remove(State(_app): Shared, Path(_id): Path<String>) -> ApiResult<StatusCode> {
    Err(ApiError::planned())
}

/// Lance une tâche tout de suite, sans changer son prochain passage.
#[utoipa::path(post, path = "/v1/routines/{id}/run", params(("id" = String, Path)), responses((status = 202, body = Routine)), security(("token" = [])))]
pub async fn run(
    State(_app): Shared,
    Path(_id): Path<String>,
) -> ApiResult<(StatusCode, axum::Json<Routine>)> {
    Err(ApiError::planned())
}
