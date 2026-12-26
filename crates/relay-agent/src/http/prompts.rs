use axum::extract::{Path, State};
use axum::http::StatusCode;
use relay_protocol::prompts::{PromptSettings, SavedPrompt};

use super::{Json, Shared};
use crate::error::{ApiError, ApiResult};

/// Demandes enregistrées, par nom.
#[utoipa::path(get, path = "/v1/prompts", responses((status = 200, body = Vec<SavedPrompt>)), security(("token" = [])))]
pub async fn list(State(_app): Shared) -> ApiResult<axum::Json<Vec<SavedPrompt>>> {
    Err(ApiError::planned())
}

/// Enregistre une demande.
#[utoipa::path(post, path = "/v1/prompts", request_body = PromptSettings, responses((status = 201, body = SavedPrompt)), security(("token" = [])))]
pub async fn create(
    State(_app): Shared,
    Json(_settings): Json<PromptSettings>,
) -> ApiResult<(StatusCode, axum::Json<SavedPrompt>)> {
    Err(ApiError::planned())
}

/// Change une demande enregistrée.
#[utoipa::path(put, path = "/v1/prompts/{id}", params(("id" = String, Path)), request_body = PromptSettings, responses((status = 200, body = SavedPrompt)), security(("token" = [])))]
pub async fn update(
    State(_app): Shared,
    Path(_id): Path<String>,
    Json(_settings): Json<PromptSettings>,
) -> ApiResult<axum::Json<SavedPrompt>> {
    Err(ApiError::planned())
}

/// Retire une demande enregistrée.
#[utoipa::path(delete, path = "/v1/prompts/{id}", params(("id" = String, Path)), responses((status = 204)), security(("token" = [])))]
pub async fn remove(State(_app): Shared, Path(_id): Path<String>) -> ApiResult<StatusCode> {
    Err(ApiError::planned())
}
