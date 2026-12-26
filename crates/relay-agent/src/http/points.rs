use axum::extract::{Path, State};
use relay_protocol::points::{PointDetail, Points, Restored};

use super::Shared;
use crate::error::{ApiError, ApiResult};

/// États des fichiers gardés avant chaque demande d'une session.
#[utoipa::path(get, path = "/v1/sessions/{id}/points", params(("id" = String, Path)), responses((status = 200, body = Points)), security(("token" = [])))]
pub async fn list(State(_app): Shared, Path(_id): Path<String>) -> ApiResult<axum::Json<Points>> {
    Err(ApiError::planned())
}

/// Ce que changerait un retour à cet état.
#[utoipa::path(get, path = "/v1/sessions/{id}/points/{point}", params(("id" = String, Path), ("point" = String, Path)), responses((status = 200, body = PointDetail)), security(("token" = [])))]
pub async fn get(
    State(_app): Shared,
    Path((_id, _point)): Path<(String, String)>,
) -> ApiResult<axum::Json<PointDetail>> {
    Err(ApiError::planned())
}

/// Remet les fichiers dans cet état. Refusé tant qu'un outil travaille dans le dossier.
#[utoipa::path(post, path = "/v1/sessions/{id}/points/{point}/restore", params(("id" = String, Path), ("point" = String, Path)), responses((status = 200, body = Restored)), security(("token" = [])))]
pub async fn restore(
    State(_app): Shared,
    Path((_id, _point)): Path<(String, String)>,
) -> ApiResult<axum::Json<Restored>> {
    Err(ApiError::planned())
}
