use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use relay_protocol::sessions::Session;
use relay_protocol::system::{Job, Topic};
use relay_protocol::tools::{Accounts, AddAccount, AutoUpdate, Tool, ToolId};
use relay_protocol::usage::Usage;
use serde::Deserialize;

use super::{Json, Shared};
use crate::accounts;
use crate::error::{ApiError, ApiResult};
use crate::tools;
use crate::upkeep::{self, Target};

#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ToolsQuery {
    /// Interroge aussi le registre public pour connaître la dernière version.
    #[serde(default)]
    latest: bool,
}

/// CLI d'agents IA : présence, version, mise à jour disponible.
#[utoipa::path(get, path = "/v1/tools", params(ToolsQuery), responses((status = 200, body = Vec<Tool>)), security(("token" = [])))]
pub async fn list(State(app): Shared, Query(query): Query<ToolsQuery>) -> axum::Json<Vec<Tool>> {
    let latest = query.latest.then_some(&app.latest);
    let (claude, codex) = tokio::join!(
        tools::describe(ToolId::Claude, &app.paths.home, latest),
        tools::describe(ToolId::Codex, &app.paths.home, latest)
    );
    axum::Json(vec![claude, codex])
}

type Started = ApiResult<(StatusCode, axum::Json<Job>)>;

pub(super) fn started(job: ApiResult<Job>) -> Started {
    job.map(|job| (StatusCode::ACCEPTED, axum::Json(job)))
}

#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct UpdateQuery {
    /// Ferme les sessions qui se servent de l'outil, puis les rouvre. Sans cela, elles bloquent.
    #[serde(default)]
    pub(super) close_sessions: bool,
}

/// Installe une CLI dans le home, avec le script officiel de son éditeur.
#[utoipa::path(post, path = "/v1/tools/{tool}/install", params(("tool" = ToolId, Path)), responses((status = 202, body = Job)), security(("token" = [])))]
pub async fn install(State(app): Shared, Path(tool): Path<ToolId>) -> Started {
    started(upkeep::install(&app, Target::Tool(tool)))
}

/// Met à jour une CLI, par la méthode qui a servi à l'installer.
#[utoipa::path(post, path = "/v1/tools/{tool}/update", params(("tool" = ToolId, Path), UpdateQuery), responses((status = 202, body = Job)), security(("token" = [])))]
pub async fn update(
    State(app): Shared,
    Path(tool): Path<ToolId>,
    Query(query): Query<UpdateQuery>,
) -> Started {
    started(upkeep::update(&app, Target::Tool(tool), query.close_sessions).await)
}

/// Mise à jour des outils sans intervention.
#[utoipa::path(get, path = "/v1/tools/auto-update", responses((status = 200, body = AutoUpdate)), security(("token" = [])))]
pub async fn auto_update(State(app): Shared) -> axum::Json<AutoUpdate> {
    axum::Json(AutoUpdate { enabled: app.config.get().auto_update })
}

/// Active ou coupe la mise à jour des outils sans intervention.
#[utoipa::path(put, path = "/v1/tools/auto-update", request_body = AutoUpdate, responses((status = 200, body = AutoUpdate)), security(("token" = [])))]
pub async fn set_auto_update(
    State(app): Shared,
    Json(request): Json<AutoUpdate>,
) -> ApiResult<axum::Json<AutoUpdate>> {
    app.config
        .update(|settings| settings.auto_update = request.enabled)
        .map_err(|error| ApiError::internal("cannot save the settings", error))?;
    app.upkeep.notify_one();
    app.events.changed(Topic::Tools, None);
    Ok(axum::Json(request))
}

/// Comptes connus et dossiers de configuration repérés.
#[utoipa::path(get, path = "/v1/accounts", responses((status = 200, body = Accounts)), security(("token" = [])))]
pub async fn accounts(State(app): Shared) -> axum::Json<Accounts> {
    axum::Json(accounts::list(&app.config, &app.logins, &app.paths.home).await)
}

/// Ajoute un compte : un dossier existant, ou un nouveau.
#[utoipa::path(post, path = "/v1/accounts", request_body = AddAccount, responses((status = 201, body = Accounts)), security(("token" = [])))]
pub async fn add_account(
    State(app): Shared,
    Json(request): Json<AddAccount>,
) -> ApiResult<(StatusCode, axum::Json<Accounts>)> {
    accounts::add(&app.config, &app.paths.home, &request)?;
    app.events.changed(Topic::Accounts, None);
    Ok((StatusCode::CREATED, accounts(State(app)).await))
}

/// Oublie un compte. Son dossier reste sur le disque.
#[utoipa::path(delete, path = "/v1/accounts/{id}", params(("id" = String, Path)), responses((status = 204)), security(("token" = [])))]
pub async fn forget_account(State(app): Shared, Path(id): Path<String>) -> ApiResult<StatusCode> {
    accounts::forget(&app.config, &id)?;
    app.events.changed(Topic::Accounts, None);
    Ok(StatusCode::NO_CONTENT)
}

/// Ouvre un terminal sur la commande de connexion du compte.
#[utoipa::path(post, path = "/v1/accounts/{id}/login", params(("id" = String, Path)), responses((status = 201, body = Session)), security(("token" = [])))]
pub async fn login(
    State(app): Shared,
    Path(id): Path<String>,
) -> ApiResult<(StatusCode, axum::Json<Session>)> {
    let session = app.sessions.login(&app.account(&id)?).await?;
    app.logins.signing_in(&id);
    Ok((StatusCode::CREATED, axum::Json(session)))
}

#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct UsageQuery {
    /// Nombre de jours, 7 par défaut et 90 au plus.
    days: Option<u32>,
}

/// Consommation par compte et par terminal, avec la source et l'heure de chaque relevé.
#[utoipa::path(get, path = "/v1/usage", params(UsageQuery), responses((status = 200, body = Usage)), security(("token" = [])))]
pub async fn usage(State(app): Shared, Query(query): Query<UsageQuery>) -> axum::Json<Usage> {
    // La première lecture peut durer : la réponse part sans attendre et l'indique.
    let refresh = async { app.refresh_usage().await };
    let _ = tokio::time::timeout(std::time::Duration::from_secs(2), refresh).await;
    let days = query.days.unwrap_or(7);
    let projects = app.known_projects().await;
    axum::Json(app.usage.usage(days, &app.sessions.links(), &app.accounts(), &projects))
}
