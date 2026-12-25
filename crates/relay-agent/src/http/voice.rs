use axum::extract::State;
use relay_protocol::voice::{SetVoice, Transcript, VoiceStatus};

use super::system::LargeBody;
use super::{Json, Shared};
use crate::error::ApiResult;
use crate::voice::MAX_AUDIO;

/// Service de transcription choisi pour la dictée
#[utoipa::path(get, path = "/v1/voice", responses((status = 200, body = VoiceStatus)), security(("token" = [])))]
pub async fn status(State(app): Shared) -> axum::Json<VoiceStatus> {
    axum::Json(app.dictation.status())
}

/// Choisir le service. Il est essayé avant d'être enregistré.
#[utoipa::path(put, path = "/v1/voice", request_body = SetVoice, responses((status = 200, body = VoiceStatus)), security(("token" = [])))]
pub async fn set(
    State(app): Shared,
    Json(request): Json<SetVoice>,
) -> ApiResult<axum::Json<VoiceStatus>> {
    Ok(axum::Json(app.dictation.set(request).await?))
}

/// Oublier le service et sa clé
#[utoipa::path(delete, path = "/v1/voice", responses((status = 200, body = VoiceStatus)), security(("token" = [])))]
pub async fn clear(State(app): Shared) -> ApiResult<axum::Json<VoiceStatus>> {
    Ok(axum::Json(app.dictation.clear()?))
}

/// Transcrire un enregistrement : WAV mono, 16 bits, 16 kHz, six minutes au plus. Il n'est pas gardé.
#[utoipa::path(post, path = "/v1/voice/transcript", request_body(content = Vec<u8>, content_type = "application/octet-stream"), responses((status = 200, body = Transcript)), security(("token" = [])))]
pub async fn transcribe(
    State(app): Shared,
    LargeBody(audio): LargeBody<MAX_AUDIO>,
) -> ApiResult<axum::Json<Transcript>> {
    Ok(axum::Json(app.dictation.transcribe(&audio).await?))
}
