use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use relay_protocol::library::{BankContent, InstallSkill, InstalledSkill, Library, SkillPreview};
use serde::Deserialize;
use utoipa::IntoParams;

use super::{Json, Shared};
use crate::error::ApiResult;

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct BankQuery {
    /// `propriétaire/dépôt`.
    source: String,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SkillQuery {
    source: String,
    /// Sha complet rendu par la liste de la banque.
    commit: String,
    /// Dossier de la skill, vide pour la racine du dépôt.
    path: String,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct RemoveQuery {
    /// Supprime aussi une skill modifiée à la main.
    force: Option<bool>,
}

/// Catalogue et skills installées, sans accès au réseau.
#[utoipa::path(get, path = "/v1/library", responses((status = 200, body = Library)), security(("token" = [])))]
pub async fn library(State(app): Shared) -> ApiResult<axum::Json<Library>> {
    app.library.overview().await.map(axum::Json)
}

/// Skills d'une banque.
#[utoipa::path(get, path = "/v1/library/bank", params(BankQuery), responses((status = 200, body = BankContent)), security(("token" = [])))]
pub async fn bank(
    State(app): Shared,
    Query(query): Query<BankQuery>,
) -> ApiResult<axum::Json<BankContent>> {
    app.library.bank(&query.source).await.map(axum::Json)
}

/// Tout ce qu'installerait une skill.
#[utoipa::path(get, path = "/v1/library/skill", params(SkillQuery), responses((status = 200, body = SkillPreview)), security(("token" = [])))]
pub async fn skill(
    State(app): Shared,
    Query(query): Query<SkillQuery>,
) -> ApiResult<axum::Json<SkillPreview>> {
    let preview = app.library.preview(&query.source, &query.commit, &query.path);
    preview.await.map(axum::Json)
}

/// Installe la skill dont l'aperçu a été accepté.
#[utoipa::path(post, path = "/v1/library/install", request_body = InstallSkill, responses((status = 200, body = InstalledSkill)), security(("token" = [])))]
pub async fn install(
    State(app): Shared,
    Json(request): Json<InstallSkill>,
) -> ApiResult<axum::Json<InstalledSkill>> {
    app.library.install(request, app.accounts()).await.map(axum::Json)
}

/// Retire une skill installée par Relay.
#[utoipa::path(delete, path = "/v1/library/installed/{id}", params(("id" = String, Path), RemoveQuery), responses((status = 204)), security(("token" = [])))]
pub async fn remove(
    State(app): Shared,
    Path(id): Path<String>,
    Query(query): Query<RemoveQuery>,
) -> ApiResult<StatusCode> {
    app.library.remove(id, query.force.unwrap_or(false)).await?;
    Ok(StatusCode::NO_CONTENT)
}
