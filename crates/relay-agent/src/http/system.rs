use std::time::Duration;

use axum::Extension;
use axum::body::Bytes;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use relay_protocol::security::{Secure, Security};
use relay_protocol::sessions::Session;
use relay_protocol::system::{
    ClaimPairing, Device, DeviceCredentials, Event, Health, Job, Needs, PairingCode, PhoneOffer,
    Topic, UpdateStatus,
};
use serde::Deserialize;
use tokio::sync::broadcast::error::RecvError;

use super::{Caller, Json, Peer, Shared};
use crate::app::App;
use crate::auth::PairingError;
use crate::error::{ApiError, ApiResult};
use crate::phones;
use crate::security;
use crate::update::AdminState;

const PING_INTERVAL: Duration = Duration::from_secs(20);
const SEND_LIMIT: Duration = Duration::from_secs(15);
pub const MAX_BINARY: usize = 64 << 20;

/// État de l'agent et de la machine.
#[utoipa::path(get, path = "/v1/health", responses((status = 200, body = Health)), security(("token" = [])))]
pub async fn health(State(app): Shared) -> axum::Json<Health> {
    axum::Json(app.health().await)
}

/// Ce qui manque au serveur et demande un administrateur, avec la commande qui le règle.
#[utoipa::path(get, path = "/v1/needs", responses((status = 200, body = Needs)), security(("token" = [])))]
pub async fn needs(State(app): Shared) -> axum::Json<Needs> {
    axum::Json(app.needs().await)
}

/// Ouvre un terminal sur cette commande. Le mot de passe se tape dedans, l'app ne le voit pas.
#[utoipa::path(post, path = "/v1/needs/terminal", responses((status = 201, body = Session)), security(("token" = [])))]
pub async fn fix_needs(State(app): Shared) -> ApiResult<(StatusCode, axum::Json<Session>)> {
    let command = app.needs().await.command;
    let command = command
        .ok_or_else(|| ApiError::conflict("nothing_to_fix", "nothing can be fixed this way"))?;
    Ok((StatusCode::CREATED, axum::Json(app.sessions.run(&command).await?)))
}

/// Protection du serveur, et ports visibles de l'extérieur.
#[utoipa::path(get, path = "/v1/security", responses((status = 200, body = Security)), security(("token" = [])))]
pub async fn security() -> axum::Json<Security> {
    axum::Json(security::read().await)
}

/// Ouvre un terminal qui applique ces réglages. Sans la preuve d'une nouvelle connexion dans les trois
/// minutes, ceux qui touchent à SSH ou au pare-feu s'annulent.
#[utoipa::path(post, path = "/v1/security", request_body = Secure, responses((status = 201, body = Session)), security(("token" = [])))]
pub async fn secure(
    State(app): Shared,
    Json(request): Json<Secure>,
) -> ApiResult<(StatusCode, axum::Json<Session>)> {
    if request.measures.is_empty()
        || request.keep.len() > security::MAX_PORTS
        || request.keep.iter().any(|kept| kept.port == 0)
    {
        return Err(ApiError::invalid("invalid_request", "choose at least one measure"));
    }
    if security::read().await.obstacle.is_some() {
        return Err(ApiError::conflict("security_unavailable", "these settings cannot be applied"));
    }
    let arguments = security::arguments(&app.paths, &request)
        .await
        .map_err(|error| ApiError::internal("cannot prepare the security script", error))?;
    Ok((StatusCode::CREATED, axum::Json(app.sessions.run_shell(&arguments).await?)))
}

/// Changements en direct, sur WebSocket. Chaque message est un `Event`.
#[utoipa::path(get, path = "/v1/events", responses((status = 101, description = "WebSocket")), security(("token" = [])))]
pub async fn events(
    State(app): Shared,
    Extension(caller): Extension<Caller>,
    upgrade: WebSocketUpgrade,
) -> Response {
    upgrade.on_upgrade(async move |socket| {
        tokio::select! {
            () = relay_events(&app, socket) => {}
            () = app.devices.revoked(caller.0.as_deref()) => {}
        }
    })
}

async fn relay_events(app: &App, mut socket: WebSocket) {
    let mut events = app.events.subscribe();
    let mut next = Some(Event::Resync);
    let mut ping = tokio::time::interval(PING_INTERVAL);
    let mut answered = true;
    loop {
        if let Some(event) = next.take() {
            let Ok(text) = serde_json::to_string(&event) else { return };
            if !send(&mut socket, Message::Text(text.into())).await {
                return;
            }
        }
        tokio::select! {
            event = events.recv() => match event {
                Ok(event) => next = Some(event),
                // Trop de retard : le client recharge tout plutôt que de rater un changement.
                Err(RecvError::Lagged(_)) => next = Some(Event::Resync),
                Err(RecvError::Closed) => return,
            },
            message = socket.recv() => match message {
                Some(Ok(Message::Close(_)) | Err(_)) | None => return,
                Some(Ok(_)) => answered = true,
            },
            _ = ping.tick() => {
                if !answered || !send(&mut socket, Message::Ping(Bytes::new())).await {
                    return;
                }
                answered = false;
            }
        }
    }
}

pub async fn send(socket: &mut WebSocket, message: Message) -> bool {
    matches!(tokio::time::timeout(SEND_LIMIT, socket.send(message)).await, Ok(Ok(())))
}

/// Suivi d'une opération longue.
#[utoipa::path(get, path = "/v1/jobs/{id}", params(("id" = String, Path)), responses((status = 200, body = Job)), security(("token" = [])))]
pub async fn job(State(app): Shared, Path(id): Path<String>) -> ApiResult<axum::Json<Job>> {
    let job = app.jobs.get(&id);
    job.map(axum::Json).ok_or_else(|| ApiError::not_found("job_not_found", "unknown job"))
}

/// Appareils autorisés.
#[utoipa::path(get, path = "/v1/devices", responses((status = 200, body = Vec<Device>)), security(("token" = [])))]
pub async fn devices(
    State(app): Shared,
    Extension(caller): Extension<Caller>,
) -> axum::Json<Vec<Device>> {
    axum::Json(app.devices.list(caller.0.as_deref()))
}

/// Retire un appareil. Ses connexions ouvertes sont coupées.
#[utoipa::path(delete, path = "/v1/devices/{id}", params(("id" = String, Path)), responses((status = 204)), security(("token" = [])))]
pub async fn revoke_device(State(app): Shared, Path(id): Path<String>) -> ApiResult<StatusCode> {
    let removed = app
        .devices
        .revoke(&id)
        .map_err(|error| ApiError::internal("the device list could not be saved", error))?;
    if !removed {
        return Err(ApiError::not_found("device_not_found", "unknown device"));
    }
    app.push.forget(&id)?;
    app.events.changed(Topic::Devices, Some(id));
    Ok(StatusCode::NO_CONTENT)
}

/// Crée un code à usage unique pour autoriser un nouvel appareil.
#[utoipa::path(post, path = "/v1/pairing", responses((status = 201, body = PairingCode)), security(("token" = [])))]
pub async fn open_pairing(State(app): Shared) -> ApiResult<(StatusCode, axum::Json<PairingCode>)> {
    let code = app
        .devices
        .open_pairing()
        .map_err(|error| ApiError::internal("no random numbers available", error))?;
    app.phones.seek();
    Ok((StatusCode::CREATED, axum::Json(code)))
}

/// iPhone à qui proposer ce serveur. L'app Mac leur remet le lien quand l'agent ne peut pas les joindre.
#[utoipa::path(get, path = "/v1/pairing/phones", responses((status = 200, body = Vec<PhoneOffer>)), security(("token" = [])))]
pub async fn phones(State(app): Shared) -> axum::Json<Vec<PhoneOffer>> {
    axum::Json(phones::offers(&app).await)
}

/// Échange un code contre un jeton. Seule route accessible sans jeton.
#[utoipa::path(post, path = "/v1/pairing/claim", request_body = ClaimPairing, responses((status = 201, body = DeviceCredentials)))]
pub async fn claim_pairing(
    State(app): Shared,
    Extension(Peer(peer)): Extension<Peer>,
    Json(request): Json<ClaimPairing>,
) -> ApiResult<(StatusCode, axum::Json<DeviceCredentials>)> {
    app.devices.check_pairing(&request.code, peer).map_err(|error| {
        // Même réponse dans les deux cas : inutile d'apprendre à un inconnu qu'un code existe.
        tracing::warn!(?error, "pairing refused");
        let (PairingError::Unavailable | PairingError::Wrong) = error;
        ApiError::new(StatusCode::FORBIDDEN, "pairing_refused", "wrong or expired code")
    })?;
    let credentials = app
        .devices
        .add(&request.device_name)
        .map_err(|error| ApiError::internal("the device list could not be saved", error))?;
    app.phones.rest();
    app.events.changed(Topic::Devices, Some(credentials.device_id.clone()));
    Ok((StatusCode::CREATED, axum::Json(credentials)))
}

/// Dernière mise à jour de l'agent.
#[utoipa::path(get, path = "/v1/agent/update", responses((status = 200, body = UpdateStatus)), security(("token" = [])))]
pub async fn update_status(State(app): Shared) -> axum::Json<UpdateStatus> {
    axum::Json(app.updates.status())
}

#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct UpdateQuery {
    /// Empreinte SHA-256 du binaire envoyé, en hexadécimal.
    sha256: String,
}

/// Envoie un nouveau binaire. L'agent redémarre, et revient en arrière si l'essai échoue.
#[utoipa::path(post, path = "/v1/agent/update", params(UpdateQuery), request_body(content = Vec<u8>, content_type = "application/octet-stream"), responses((status = 202, body = UpdateStatus)), security(("token" = [])))]
pub async fn update(
    State(app): Shared,
    Query(query): Query<UpdateQuery>,
    LargeBody(binary): LargeBody<MAX_BINARY>,
) -> ApiResult<(StatusCode, axum::Json<UpdateStatus>)> {
    let status = app.updates.receive(&app.paths, &app.service, &binary, &query.sha256).await?;
    app.events.changed(Topic::Update, None);
    Ok((StatusCode::ACCEPTED, axum::Json(status)))
}

/// Corps volumineux, pour les seules routes qui en reçoivent un.
pub struct LargeBody<const LIMIT: usize>(pub Bytes);

impl<const LIMIT: usize, S: Send + Sync> axum::extract::FromRequest<S> for LargeBody<LIMIT> {
    type Rejection = ApiError;

    async fn from_request(mut request: axum::extract::Request, state: &S) -> ApiResult<Self> {
        DefaultBodyLimit::max(LIMIT).apply(&mut request);
        Bytes::from_request(request, state)
            .await
            .map(Self)
            .map_err(|error| ApiError::new(error.status(), "invalid_body", error.body_text()))
    }
}

/// État interne, pour le superviseur de mise à jour et la ligne de commande.
pub async fn admin_state(State(app): Shared) -> axum::Json<AdminState> {
    let health = app.health().await;
    axum::Json(AdminState {
        pid: std::process::id(),
        build_id: health.build_id,
        sessions: app.sessions.running(),
        tmux: health.tmux.running,
        listening: health.listening,
    })
}
