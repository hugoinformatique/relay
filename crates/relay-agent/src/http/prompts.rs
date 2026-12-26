use axum::extract::{Path, State};
use axum::http::StatusCode;
use relay_protocol::prompts::{PromptSettings, SavedPrompt};

use super::{Json, Shared};
use crate::error::ApiResult;

/// Demandes enregistrées, par nom.
#[utoipa::path(get, path = "/v1/prompts", responses((status = 200, body = Vec<SavedPrompt>)), security(("token" = [])))]
pub async fn list(State(app): Shared) -> ApiResult<axum::Json<Vec<SavedPrompt>>> {
    Ok(axum::Json(app.prompts.list()))
}

/// Enregistre une demande.
#[utoipa::path(post, path = "/v1/prompts", request_body = PromptSettings, responses((status = 201, body = SavedPrompt)), security(("token" = [])))]
pub async fn create(
    State(app): Shared,
    Json(settings): Json<PromptSettings>,
) -> ApiResult<(StatusCode, axum::Json<SavedPrompt>)> {
    Ok((StatusCode::CREATED, axum::Json(app.prompts.create(settings)?)))
}

/// Change une demande enregistrée.
#[utoipa::path(put, path = "/v1/prompts/{id}", params(("id" = String, Path)), request_body = PromptSettings, responses((status = 200, body = SavedPrompt)), security(("token" = [])))]
pub async fn update(
    State(app): Shared,
    Path(id): Path<String>,
    Json(settings): Json<PromptSettings>,
) -> ApiResult<axum::Json<SavedPrompt>> {
    Ok(axum::Json(app.prompts.update(&id, settings)?))
}

/// Retire une demande enregistrée.
#[utoipa::path(delete, path = "/v1/prompts/{id}", params(("id" = String, Path)), responses((status = 204)), security(("token" = [])))]
pub async fn remove(State(app): Shared, Path(id): Path<String>) -> ApiResult<StatusCode> {
    app.prompts.remove(&id)?;
    Ok(StatusCode::NO_CONTENT)
}
