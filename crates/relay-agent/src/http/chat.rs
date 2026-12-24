use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use relay_protocol::chat::{Chat, ChatCommand, ChatReply, SendMessage};

use super::{Json, Shared};
use crate::chat::Position;
use crate::chat::hook::HookCall;
use crate::error::ApiResult;

/// Appel de `relay-agent hook`, sur la socket d'administration seulement. La réponse à une demande
/// d'autorisation n'arrive qu'une fois la décision prise.
pub async fn hook(State(app): Shared, axum::Json(call): axum::Json<HookCall>) -> Response {
    match app.chats.hook(call).await {
        Some(decision) => axum::Json(decision).into_response(),
        None => StatusCode::NO_CONTENT.into_response(),
    }
}

/// Fil d'une session Claude Code ou Codex.
#[utoipa::path(get, path = "/v1/sessions/{id}/chat", params(("id" = String, Path), Position), responses((status = 200, body = Chat)), security(("token" = [])))]
pub async fn read(
    State(app): Shared,
    Path(id): Path<String>,
    Query(position): Query<Position>,
) -> ApiResult<axum::Json<Chat>> {
    app.chats.read(&id, &position).await.map(axum::Json)
}

/// Fil d'un sous-agent, en lecture seule.
#[utoipa::path(get, path = "/v1/sessions/{id}/chat/agents/{agent}", params(("id" = String, Path), ("agent" = String, Path), Position), responses((status = 200, body = Chat)), security(("token" = [])))]
pub async fn agent(
    State(app): Shared,
    Path((id, agent)): Path<(String, String)>,
    Query(position): Query<Position>,
) -> ApiResult<axum::Json<Chat>> {
    app.chats.read_agent(&id, &agent, &position).await.map(axum::Json)
}

/// Envoie un message ou une commande « / », comme si on l'écrivait dans le terminal.
#[utoipa::path(post, path = "/v1/sessions/{id}/chat/messages", params(("id" = String, Path)), request_body = SendMessage, responses((status = 202)), security(("token" = [])))]
pub async fn send(
    State(app): Shared,
    Path(id): Path<String>,
    Json(message): Json<SendMessage>,
) -> ApiResult<StatusCode> {
    app.chats.send(&id, &message.text).await?;
    Ok(StatusCode::ACCEPTED)
}

/// Arrête ce que l'outil est en train de faire.
#[utoipa::path(post, path = "/v1/sessions/{id}/chat/interrupt", params(("id" = String, Path)), responses((status = 202)), security(("token" = [])))]
pub async fn interrupt(State(app): Shared, Path(id): Path<String>) -> ApiResult<StatusCode> {
    app.chats.interrupt(&id).await?;
    Ok(StatusCode::ACCEPTED)
}

/// Répond à une question ou à une demande d'autorisation.
#[utoipa::path(post, path = "/v1/sessions/{id}/chat/requests/{request}", params(("id" = String, Path), ("request" = String, Path)), request_body = ChatReply, responses((status = 204)), security(("token" = [])))]
pub async fn reply(
    State(app): Shared,
    Path((id, request)): Path<(String, String)>,
    Json(reply): Json<ChatReply>,
) -> ApiResult<StatusCode> {
    app.chats.reply(&id, &request, reply).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Commandes « / » proposées par l'outil dans ce dossier.
#[utoipa::path(get, path = "/v1/sessions/{id}/chat/commands", params(("id" = String, Path)), responses((status = 200, body = Vec<ChatCommand>)), security(("token" = [])))]
pub async fn commands(
    State(app): Shared,
    Path(id): Path<String>,
) -> ApiResult<axum::Json<Vec<ChatCommand>>> {
    app.chats.commands(&id).await.map(axum::Json)
}
