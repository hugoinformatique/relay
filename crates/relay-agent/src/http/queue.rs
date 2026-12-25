use axum::extract::{Path, State};
use axum::http::StatusCode;
use relay_protocol::queue::{AddToQueue, Queue, SetQueue};

use super::{Json, Shared};
use crate::error::ApiResult;

/// Demandes à la suite d'une session.
#[utoipa::path(get, path = "/v1/sessions/{id}/queue", params(("id" = String, Path)), responses((status = 200, body = Queue)), security(("token" = [])))]
pub async fn read(State(app): Shared, Path(id): Path<String>) -> ApiResult<axum::Json<Queue>> {
    app.sessions.get(&id)?;
    Ok(axum::Json(app.queue.read(&id)))
}

/// Met une demande à la suite. Elle part quand l'outil a fini les précédentes, app fermée ou non.
#[utoipa::path(post, path = "/v1/sessions/{id}/queue", params(("id" = String, Path)), request_body = AddToQueue, responses((status = 201, body = Queue)), security(("token" = [])))]
pub async fn add(
    State(app): Shared,
    Path(id): Path<String>,
    Json(message): Json<AddToQueue>,
) -> ApiResult<(StatusCode, axum::Json<Queue>)> {
    Ok((StatusCode::CREATED, axum::Json(app.queue.add(&app, &id, message)?)))
}

/// Met la suite en pause, ou la reprend.
#[utoipa::path(put, path = "/v1/sessions/{id}/queue", params(("id" = String, Path)), request_body = SetQueue, responses((status = 200, body = Queue)), security(("token" = [])))]
pub async fn set(
    State(app): Shared,
    Path(id): Path<String>,
    Json(request): Json<SetQueue>,
) -> ApiResult<axum::Json<Queue>> {
    app.sessions.get(&id)?;
    Ok(axum::Json(app.queue.set(&app.sessions, &id, request.paused)?))
}

/// Retire une demande qui n'est pas encore partie.
#[utoipa::path(delete, path = "/v1/sessions/{id}/queue/{item}", params(("id" = String, Path), ("item" = String, Path)), responses((status = 200, body = Queue)), security(("token" = [])))]
pub async fn remove(
    State(app): Shared,
    Path((id, item)): Path<(String, String)>,
) -> ApiResult<axum::Json<Queue>> {
    Ok(axum::Json(app.queue.remove(&app.sessions, &id, &item)?))
}
