use axum::extract::{Path, State};
use relay_protocol::points::{PointDetail, Points, Restored};

use super::Shared;
use crate::error::{ApiError, ApiResult};

/// États des fichiers gardés avant chaque demande d'une session.
#[utoipa::path(get, path = "/v1/sessions/{id}/points", params(("id" = String, Path)), responses((status = 200, body = Points)), security(("token" = [])))]
pub async fn list(State(app): Shared, Path(id): Path<String>) -> ApiResult<axum::Json<Points>> {
    app.chats.points().list(&id).await.map(axum::Json)
}

/// Ce que changerait un retour à cet état.
#[utoipa::path(get, path = "/v1/sessions/{id}/points/{point}", params(("id" = String, Path), ("point" = String, Path)), responses((status = 200, body = PointDetail)), security(("token" = [])))]
pub async fn get(
    State(app): Shared,
    Path((id, point)): Path<(String, String)>,
) -> ApiResult<axum::Json<PointDetail>> {
    app.chats.points().detail(&id, &point).await.map(axum::Json)
}

/// Remet les fichiers dans cet état. Refusé tant qu'un outil travaille dans le dossier.
#[utoipa::path(post, path = "/v1/sessions/{id}/points/{point}/restore", params(("id" = String, Path), ("point" = String, Path)), responses((status = 200, body = Restored)), security(("token" = [])))]
pub async fn restore(
    State(app): Shared,
    Path((id, point)): Path<(String, String)>,
) -> ApiResult<axum::Json<Restored>> {
    // Un téléphone qui raccroche ne doit pas laisser les fichiers à moitié rétablis.
    let restoring = tokio::spawn(async move { app.restore_point(&id, &point).await });
    let restored = restoring.await;
    let restored = restored.map_err(|error| ApiError::internal("the restore failed", error))?;
    restored.map(axum::Json)
}
