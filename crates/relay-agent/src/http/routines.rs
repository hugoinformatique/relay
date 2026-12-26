use axum::extract::{Path, State};
use axum::http::StatusCode;
use relay_protocol::routines::{Routine, RoutineSettings};

use super::{Json, Shared};
use crate::error::ApiResult;

/// Tâches programmées, la prochaine d'abord.
#[utoipa::path(get, path = "/v1/routines", responses((status = 200, body = Vec<Routine>)), security(("token" = [])))]
pub async fn list(State(app): Shared) -> ApiResult<axum::Json<Vec<Routine>>> {
    Ok(axum::Json(app.routines.list(&app)))
}

/// Programme une tâche.
#[utoipa::path(post, path = "/v1/routines", request_body = RoutineSettings, responses((status = 201, body = Routine)), security(("token" = [])))]
pub async fn create(
    State(app): Shared,
    Json(settings): Json<RoutineSettings>,
) -> ApiResult<(StatusCode, axum::Json<Routine>)> {
    Ok((StatusCode::CREATED, axum::Json(app.routines.create(&app, settings)?)))
}

/// Change une tâche, l'arrête ou la relance.
#[utoipa::path(put, path = "/v1/routines/{id}", params(("id" = String, Path)), request_body = RoutineSettings, responses((status = 200, body = Routine)), security(("token" = [])))]
pub async fn update(
    State(app): Shared,
    Path(id): Path<String>,
    Json(settings): Json<RoutineSettings>,
) -> ApiResult<axum::Json<Routine>> {
    Ok(axum::Json(app.routines.update(&app, &id, settings)?))
}

/// Retire une tâche. Les sessions qu'elle a ouvertes restent.
#[utoipa::path(delete, path = "/v1/routines/{id}", params(("id" = String, Path)), responses((status = 204)), security(("token" = [])))]
pub async fn remove(State(app): Shared, Path(id): Path<String>) -> ApiResult<StatusCode> {
    app.routines.remove(&id)?;
    Ok(StatusCode::NO_CONTENT)
}

/// Lance une tâche tout de suite, sans changer son prochain passage.
#[utoipa::path(post, path = "/v1/routines/{id}/run", params(("id" = String, Path)), responses((status = 202, body = Routine)), security(("token" = [])))]
pub async fn run(
    State(app): Shared,
    Path(id): Path<String>,
) -> ApiResult<(StatusCode, axum::Json<Routine>)> {
    Ok((StatusCode::ACCEPTED, axum::Json(app.routines.run(&app, &id)?)))
}
