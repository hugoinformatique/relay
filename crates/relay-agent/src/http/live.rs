use axum::Extension;
use axum::extract::State;
use axum::http::StatusCode;
use relay_protocol::live::Live;
use relay_protocol::push::{PushActivity, PushDevice, PushKey, PushOutcome, PushStatus};

use super::{Caller, Json, Shared};
use crate::error::{ApiError, ApiResult};

/// L'inscription appartient à l'appareil qui appelle : aucun autre ne peut la lire ni la changer.
fn device(caller: Caller) -> ApiResult<String> {
    caller.0.ok_or_else(|| ApiError::invalid("no_device", "only a paired device can do this"))
}

/// Ce que font les agents, en bref
#[utoipa::path(get, path = "/v1/live", responses((status = 200, body = Live)), security(("token" = [])))]
pub async fn live(State(app): Shared) -> axum::Json<Live> {
    axum::Json(app.live.read(&app).await.live)
}

/// État des notifications de cet appareil
#[utoipa::path(get, path = "/v1/push", responses((status = 200, body = PushStatus)), security(("token" = [])))]
pub async fn status(
    State(app): Shared,
    Extension(caller): Extension<Caller>,
) -> ApiResult<axum::Json<PushStatus>> {
    Ok(axum::Json(app.push.status(&device(caller)?)))
}

/// Enregistrer la clé APNs du compte développeur
#[utoipa::path(put, path = "/v1/push/key", request_body = PushKey, responses((status = 204)), security(("token" = [])))]
pub async fn set_key(State(app): Shared, Json(request): Json<PushKey>) -> ApiResult<StatusCode> {
    app.push.set_key(request).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Oublier la clé APNs
#[utoipa::path(delete, path = "/v1/push/key", responses((status = 204)), security(("token" = [])))]
pub async fn remove_key(State(app): Shared) -> ApiResult<StatusCode> {
    app.push.remove_key().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Inscrire cet appareil
#[utoipa::path(put, path = "/v1/push/device", request_body = PushDevice, responses((status = 204)), security(("token" = [])))]
pub async fn register(
    State(app): Shared,
    Extension(caller): Extension<Caller>,
    Json(request): Json<PushDevice>,
) -> ApiResult<StatusCode> {
    app.push.register(&device(caller)?, request)?;
    Ok(StatusCode::NO_CONTENT)
}

/// Ne plus rien envoyer à cet appareil
#[utoipa::path(delete, path = "/v1/push/device", responses((status = 204)), security(("token" = [])))]
pub async fn unregister(
    State(app): Shared,
    Extension(caller): Extension<Caller>,
) -> ApiResult<StatusCode> {
    app.push.forget(&device(caller)?)?;
    Ok(StatusCode::NO_CONTENT)
}

/// Annoncer l'activité en direct affichée par cet appareil
#[utoipa::path(put, path = "/v1/push/activity", request_body = PushActivity, responses((status = 204)), security(("token" = [])))]
pub async fn activity(
    State(app): Shared,
    Extension(caller): Extension<Caller>,
    Json(request): Json<PushActivity>,
) -> ApiResult<StatusCode> {
    app.push.show_activity(&device(caller)?, request)?;
    Ok(StatusCode::NO_CONTENT)
}

/// Envoyer une notification d'essai à cet appareil
#[utoipa::path(post, path = "/v1/push/test", responses((status = 200, body = PushOutcome)), security(("token" = [])))]
pub async fn test(
    State(app): Shared,
    Extension(caller): Extension<Caller>,
) -> ApiResult<axum::Json<PushOutcome>> {
    app.push.test(&device(caller)?).await.map(axum::Json)
}
