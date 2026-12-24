use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use relay_protocol::assistants::Assistant;
use relay_protocol::system::Job;

use super::Shared;
use super::tools::{UpdateQuery, started};
use crate::assistants::{self, Entry};
use crate::error::{ApiError, ApiResult};
use crate::upkeep::{self, Target};

fn entry(id: &str) -> ApiResult<&'static Entry> {
    assistants::entry(id)
        .ok_or_else(|| ApiError::not_found("unknown_assistant", "this tool is not in the catalog"))
}

/// Outils IA d'autres éditeurs, installés ou proposés.
#[utoipa::path(get, path = "/v1/assistants", responses((status = 200, body = Vec<Assistant>)), security(("token" = [])))]
pub async fn list(State(app): Shared) -> axum::Json<Vec<Assistant>> {
    axum::Json(assistants::list(&app.paths.home, &app.assistants).await)
}

/// Installe un outil du catalogue dans le home, par la méthode de son éditeur.
#[utoipa::path(post, path = "/v1/assistants/{id}/install", params(("id" = String, Path)), responses((status = 202, body = Job)), security(("token" = [])))]
pub async fn install(
    State(app): Shared,
    Path(id): Path<String>,
) -> ApiResult<(StatusCode, axum::Json<Job>)> {
    started(upkeep::install(&app, Target::Assistant(entry(&id)?)))
}

/// Met à jour un outil du catalogue.
#[utoipa::path(post, path = "/v1/assistants/{id}/update", params(("id" = String, Path), UpdateQuery), responses((status = 202, body = Job)), security(("token" = [])))]
pub async fn update(
    State(app): Shared,
    Path(id): Path<String>,
    Query(query): Query<UpdateQuery>,
) -> ApiResult<(StatusCode, axum::Json<Job>)> {
    started(upkeep::update(&app, Target::Assistant(entry(&id)?), query.close_sessions).await)
}
