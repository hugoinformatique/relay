use axum::Extension;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use relay_protocol::history::{Digest, OpenConversation, SearchResults};
use relay_protocol::sessions::Session;
use serde::Deserialize;

use super::{Caller, Json, Shared};
use crate::error::{ApiError, ApiResult};
use crate::history;

#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SearchQuery {
    /// Au moins deux caractères.
    pub q: String,
    /// Conversations à rendre, 30 par défaut, 100 au plus.
    pub limit: Option<u32>,
}

#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct DigestQuery {
    /// `AAAA-MM-JJ`. Par défaut, aujourd'hui.
    pub day: Option<String>,
    /// Fuseau de l'appareil, `Europe/Paris`.
    pub timezone: String,
}

/// Cherche dans toutes les conversations du serveur.
#[utoipa::path(get, path = "/v1/search", params(SearchQuery), responses((status = 200, body = SearchResults)), security(("token" = [])))]
pub async fn search(
    State(app): Shared,
    Extension(Caller(device)): Extension<Caller>,
    Query(query): Query<SearchQuery>,
) -> ApiResult<axum::Json<SearchResults>> {
    history::search(&app, device, &query.q, query.limit).await.map(axum::Json)
}

/// Rouvre une conversation passée. Rend la session déjà ouverte sur elle, s'il y en a une.
#[utoipa::path(post, path = "/v1/conversations/open", request_body = OpenConversation, responses((status = 201, body = Session)), security(("token" = [])))]
pub async fn open(
    State(app): Shared,
    Json(request): Json<OpenConversation>,
) -> ApiResult<(StatusCode, axum::Json<Session>)> {
    // Ouvrir prend du temps : un téléphone qui raccroche ne doit pas laisser la session à moitié faite.
    let opening = tokio::spawn(async move { history::open(&app, request).await });
    let opened = opening.await.map_err(|error| ApiError::internal("the session failed", error))?;
    Ok((StatusCode::CREATED, axum::Json(opened?)))
}

/// Ce que les agents ont fait dans la journée.
#[utoipa::path(get, path = "/v1/digest", params(DigestQuery), responses((status = 200, body = Digest)), security(("token" = [])))]
pub async fn digest(
    State(app): Shared,
    Query(query): Query<DigestQuery>,
) -> ApiResult<axum::Json<Digest>> {
    history::digest(&app, query.day.as_deref(), &query.timezone).await.map(axum::Json)
}
