use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use relay_protocol::advice::Advice;
use relay_protocol::aiconfig::{
    InstructionContent, Instructions, McpCheck, McpHealth, McpLogin, McpServers, Skills,
};
use relay_protocol::sessions::Session;

use super::projects::{ProjectFilter, read};
use super::{Json, Shared};
use crate::error::{ApiError, ApiResult};
use crate::{advice, aiconfig};

/// Serveurs MCP, sans aucune valeur secrète.
#[utoipa::path(get, path = "/v1/config/mcp", params(ProjectFilter), responses((status = 200, body = McpServers)), security(("token" = [])))]
pub async fn mcp(
    State(app): Shared,
    Query(filter): Query<ProjectFilter>,
) -> ApiResult<axum::Json<McpServers>> {
    read(&app, &filter, aiconfig::mcp).await.map(axum::Json)
}

/// État réel des serveurs MCP. Une vérification trop ancienne est relancée ; `checking` l'indique et
/// un événement `mcp` en annonce la fin.
#[utoipa::path(get, path = "/v1/config/mcp/health", responses((status = 200, body = McpCheck)), security(("token" = [])))]
pub async fn mcp_health(State(app): Shared) -> axum::Json<McpCheck> {
    app.check_mcp(false);
    axum::Json(app.mcp.get())
}

/// Vérifie de nouveau les serveurs MCP.
#[utoipa::path(post, path = "/v1/config/mcp/health", responses((status = 202, body = McpCheck)), security(("token" = [])))]
pub async fn check_mcp(State(app): Shared) -> (StatusCode, axum::Json<McpCheck>) {
    app.check_mcp(true);
    (StatusCode::ACCEPTED, axum::Json(app.mcp.get()))
}

/// Ouvre un terminal sur la connexion d'un serveur MCP.
#[utoipa::path(post, path = "/v1/config/mcp/login", request_body = McpLogin, responses((status = 201, body = Session)), security(("token" = [])))]
pub async fn mcp_login(
    State(app): Shared,
    Json(request): Json<McpLogin>,
) -> ApiResult<(StatusCode, axum::Json<Session>)> {
    let known =
        |server: &McpHealth| server.account_id == request.account_id && server.name == request.name;
    // Le nom part dans une commande : seulement un de ceux que la CLI vient de donner.
    if !app.mcp.get().servers.iter().any(known) {
        return Err(ApiError::not_found("mcp_not_found", "unknown MCP server"));
    }
    let account = app.account(&request.account_id)?;
    let session = app.sessions.mcp_login(&account, &request.name).await?;
    Ok((StatusCode::CREATED, axum::Json(session)))
}

/// Skills installés.
#[utoipa::path(get, path = "/v1/config/skills", params(ProjectFilter), responses((status = 200, body = Skills)), security(("token" = [])))]
pub async fn skills(
    State(app): Shared,
    Query(filter): Query<ProjectFilter>,
) -> ApiResult<axum::Json<Skills>> {
    read(&app, &filter, aiconfig::skills).await.map(axum::Json)
}

/// Fichiers de consignes (`CLAUDE.md`, `AGENTS.md`…).
#[utoipa::path(get, path = "/v1/config/instructions", params(ProjectFilter), responses((status = 200, body = Instructions)), security(("token" = [])))]
pub async fn instructions(
    State(app): Shared,
    Query(filter): Query<ProjectFilter>,
) -> ApiResult<axum::Json<Instructions>> {
    read(&app, &filter, aiconfig::instructions).await.map(axum::Json)
}

/// Contenu d'un fichier de consignes.
#[utoipa::path(get, path = "/v1/config/instructions/{id}", params(("id" = String, Path)), responses((status = 200, body = InstructionContent)), security(("token" = [])))]
pub async fn instruction(
    State(app): Shared,
    Path(id): Path<String>,
) -> ApiResult<axum::Json<InstructionContent>> {
    let everywhere = ProjectFilter { project: None };
    let content =
        read(&app, &everywhere, move |sources| aiconfig::instruction_content(sources, &id));
    content.await?.map(axum::Json)
}

/// Réglages qui font consommer plus que nécessaire.
#[utoipa::path(get, path = "/v1/advice", responses((status = 200, body = Advice)), security(("token" = [])))]
pub async fn advice(State(app): Shared) -> ApiResult<axum::Json<Advice>> {
    read(&app, &ProjectFilter { project: None }, advice::advice).await.map(axum::Json)
}

/// Retire un réglage signalé, qui revient à sa valeur d'origine.
#[utoipa::path(post, path = "/v1/advice/{id}/fix", params(("id" = String, Path)), responses((status = 204)), security(("token" = [])))]
pub async fn fix_advice(State(app): Shared, Path(id): Path<String>) -> ApiResult<StatusCode> {
    let everywhere = ProjectFilter { project: None };
    read(&app, &everywhere, move |sources| advice::fix(sources, &id)).await??;
    Ok(StatusCode::NO_CONTENT)
}
