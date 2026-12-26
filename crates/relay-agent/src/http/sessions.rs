use axum::extract::{Path, State};
use axum::http::StatusCode;
use relay_protocol::sessions::{
    CreateSession, RenameSession, Session, SwitchAccount, TrustFolders,
};

use super::{Json, Shared};
use crate::error::{ApiError, ApiResult};
use crate::team::{self, TeamCall};
use crate::upkeep;

/// Terminaux connus, y compris ceux que le redémarrage du VPS a interrompus.
#[utoipa::path(get, path = "/v1/sessions", responses((status = 200, body = Vec<Session>)), security(("token" = [])))]
pub async fn list(State(app): Shared) -> axum::Json<Vec<Session>> {
    axum::Json(app.sessions.list())
}

/// Ouvre un terminal, dans une copie du projet si la demande en contient une.
#[utoipa::path(post, path = "/v1/sessions", request_body = CreateSession, responses((status = 201, body = Session)), security(("token" = [])))]
pub async fn create(
    State(app): Shared,
    Json(request): Json<CreateSession>,
) -> ApiResult<(StatusCode, axum::Json<Session>)> {
    // Une copie prend du temps : un téléphone qui raccroche ne doit pas la laisser à moitié faite.
    let opening = tokio::spawn(async move { app.open_session(request, None).await });
    let opened = opening.await.map_err(|error| ApiError::internal("the session failed", error))?;
    Ok((StatusCode::CREATED, axum::Json(opened?.0)))
}

#[utoipa::path(get, path = "/v1/sessions/{id}", params(("id" = String, Path)), responses((status = 200, body = Session)), security(("token" = [])))]
pub async fn get(State(app): Shared, Path(id): Path<String>) -> ApiResult<axum::Json<Session>> {
    app.sessions.get(&id).map(axum::Json)
}

/// Renomme un terminal.
#[utoipa::path(patch, path = "/v1/sessions/{id}", params(("id" = String, Path)), request_body = RenameSession, responses((status = 200, body = Session)), security(("token" = [])))]
pub async fn rename(
    State(app): Shared,
    Path(id): Path<String>,
    Json(request): Json<RenameSession>,
) -> ApiResult<axum::Json<Session>> {
    app.sessions.rename(&id, &request.name).map(axum::Json)
}

/// Ferme un terminal et les programmes qui y tournent.
#[utoipa::path(delete, path = "/v1/sessions/{id}", params(("id" = String, Path)), responses((status = 204)), security(("token" = [])))]
pub async fn close(State(app): Shared, Path(id): Path<String>) -> ApiResult<StatusCode> {
    let awaited = team::farewell(&app, &id);
    app.sessions.close(&id).await?;
    app.queue.forget(&id);
    app.chats.points().forget(&id).await;
    if let Some(member) = awaited {
        team::closed(&app, &member);
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Rouvre un terminal interrompu, en reprenant la conversation quand c'est possible.
#[utoipa::path(post, path = "/v1/sessions/{id}/reopen", params(("id" = String, Path)), responses((status = 200, body = Session)), security(("token" = [])))]
pub async fn reopen(State(app): Shared, Path(id): Path<String>) -> ApiResult<axum::Json<Session>> {
    let session = app.sessions.get(&id)?;
    upkeep::ready(&app, session.kind, session.assistant.as_deref())?;
    app.reopen(&id).await.map(axum::Json)
}

/// Ferme l'outil, puis rouvre la même conversation avec un autre compte.
///
/// Le journal de la conversation est recopié dans le dossier de ce compte ; l'original reste en place.
#[utoipa::path(post, path = "/v1/sessions/{id}/account", params(("id" = String, Path)), request_body = SwitchAccount, responses((status = 200, body = Session)), security(("token" = [])))]
pub async fn switch_account(
    State(app): Shared,
    Path(id): Path<String>,
    Json(request): Json<SwitchAccount>,
) -> ApiResult<axum::Json<Session>> {
    let session = app.sessions.get(&id)?;
    upkeep::ready(&app, session.kind, session.assistant.as_deref())?;
    app.switch_account(&id, &request.account_id).await.map(axum::Json)
}

/// Message d'une session qui dirige une équipe, transmis par `relay-agent team`. Socket locale
/// seulement.
pub async fn team(
    State(app): Shared,
    axum::Json(call): axum::Json<TeamCall>,
) -> axum::Json<serde_json::Value> {
    axum::Json(team::answer(app, call).await)
}

/// Approbation automatique des dossiers.
#[utoipa::path(get, path = "/v1/folders/trust", responses((status = 200, body = TrustFolders)), security(("token" = [])))]
pub async fn trust(State(app): Shared) -> axum::Json<TrustFolders> {
    axum::Json(TrustFolders { enabled: app.config.get().trust_folders })
}

/// Active ou coupe l'approbation automatique des dossiers.
#[utoipa::path(put, path = "/v1/folders/trust", request_body = TrustFolders, responses((status = 200, body = TrustFolders)), security(("token" = [])))]
pub async fn set_trust(
    State(app): Shared,
    Json(request): Json<TrustFolders>,
) -> ApiResult<axum::Json<TrustFolders>> {
    app.config
        .update(|settings| settings.trust_folders = request.enabled)
        .map_err(|error| ApiError::internal("cannot save the settings", error))?;
    Ok(axum::Json(request))
}
