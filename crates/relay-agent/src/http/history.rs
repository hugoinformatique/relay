use axum::extract::{Query, State};
use axum::http::StatusCode;
use relay_protocol::history::{Digest, OpenConversation, SearchResults};
use relay_protocol::sessions::Session;
use serde::Deserialize;

use super::{Json, Shared};
use crate::error::{ApiError, ApiResult};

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
    State(_app): Shared,
    Query(_query): Query<SearchQuery>,
) -> ApiResult<axum::Json<SearchResults>> {
    Err(ApiError::planned())
}

/// Rouvre une conversation passée. Rend la session déjà ouverte sur elle, s'il y en a une.
#[utoipa::path(post, path = "/v1/conversations/open", request_body = OpenConversation, responses((status = 201, body = Session)), security(("token" = [])))]
pub async fn open(
    State(_app): Shared,
    Json(_request): Json<OpenConversation>,
) -> ApiResult<(StatusCode, axum::Json<Session>)> {
    Err(ApiError::planned())
}

/// Ce que les agents ont fait dans la journée.
#[utoipa::path(get, path = "/v1/digest", params(DigestQuery), responses((status = 200, body = Digest)), security(("token" = [])))]
pub async fn digest(
    State(_app): Shared,
    Query(_query): Query<DigestQuery>,
) -> ApiResult<axum::Json<Digest>> {
    Err(ApiError::planned())
}
