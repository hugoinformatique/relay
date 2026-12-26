//! Routes de l'API `/v1`.

mod assistants;
mod chat;
mod config;
mod history;
mod issues;
mod library;
mod live;
mod points;
mod projects;
mod prompts;
mod pulls;
mod queue;
mod routines;
mod sessions;
mod stream;
mod system;
mod tools;
mod tunnel;
mod voice;

use std::net::IpAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::extract::rejection::JsonRejection;
use axum::extract::{DefaultBodyLimit, FromRequest, Request, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::Response;
use axum::routing::{get, post};
use utoipa::OpenApi;
use utoipa::openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::app::App;
use crate::chat::hook;
use crate::error::{ApiError, ApiResult};
use crate::team;

type Shared = State<Arc<App>>;

const OPEN_LIMIT: Duration = Duration::from_secs(10);

/// Appareil à l'origine de la requête. Absent sur la socket d'administration.
#[derive(Debug, Clone)]
pub struct Caller(pub Option<String>);

/// Adresse du client.
#[derive(Debug, Clone, Copy)]
pub struct Peer(pub IpAddr);

/// Corps JSON, dont les erreurs suivent le format de l'API.
pub struct Json<T>(pub T);

impl<T: serde::de::DeserializeOwned, S: Send + Sync> FromRequest<S> for Json<T> {
    type Rejection = ApiError;

    async fn from_request(request: Request, state: &S) -> Result<Self, ApiError> {
        match axum::Json::<T>::from_request(request, state).await {
            Ok(axum::Json(value)) => Ok(Self(value)),
            Err(JsonRejection::JsonDataError(error)) => {
                Err(ApiError::invalid("invalid_body", error.body_text()))
            }
            Err(error) => Err(ApiError::new(error.status(), "invalid_body", error.body_text())),
        }
    }
}

#[derive(OpenApi)]
#[openapi(
    info(title = "Relay agent", description = "API stable de l'agent Relay."),
    components(schemas(
        relay_protocol::error::ErrorBody,
        relay_protocol::system::Event,
        relay_protocol::stream::ServerMessage,
        relay_protocol::stream::ClientMessage
    ))
)]
struct Document;

fn routes() -> OpenApiRouter<Arc<App>> {
    OpenApiRouter::with_openapi(Document::openapi())
        .routes(routes!(system::health))
        .routes(routes!(system::needs))
        .routes(routes!(system::fix_needs))
        .routes(routes!(system::security, system::secure))
        .routes(routes!(system::events))
        .routes(routes!(system::job))
        .routes(routes!(system::devices))
        .routes(routes!(system::revoke_device))
        .routes(routes!(system::open_pairing))
        .routes(routes!(system::phones))
        .routes(routes!(system::update_status, system::update))
        .routes(routes!(live::live))
        .routes(routes!(live::status))
        .routes(routes!(live::set_key, live::remove_key))
        .routes(routes!(live::register, live::unregister))
        .routes(routes!(live::activity))
        .routes(routes!(live::test))
        .routes(routes!(sessions::list, sessions::create))
        .routes(routes!(sessions::get, sessions::rename, sessions::close))
        .routes(routes!(sessions::reopen))
        .routes(routes!(sessions::switch_account))
        .routes(routes!(sessions::trust, sessions::set_trust))
        .routes(routes!(chat::read))
        .routes(routes!(chat::agent))
        .routes(routes!(chat::send))
        .routes(routes!(chat::add_image))
        .routes(routes!(chat::interrupt))
        .routes(routes!(chat::reply))
        .routes(routes!(chat::commands))
        .routes(routes!(queue::read, queue::add, queue::set))
        .routes(routes!(queue::remove))
        .routes(routes!(stream::stream))
        .routes(routes!(projects::roots, projects::set_roots))
        .routes(routes!(projects::list, projects::create))
        .routes(routes!(projects::get))
        .routes(routes!(projects::remove_copy))
        .routes(routes!(projects::changes))
        .routes(routes!(projects::commit))
        .routes(routes!(projects::branches))
        .routes(routes!(projects::commits))
        .routes(routes!(projects::graph))
        .routes(routes!(projects::ports))
        .routes(routes!(tunnel::tunnel))
        .routes(routes!(pulls::list))
        .routes(routes!(pulls::get))
        .routes(routes!(pulls::review))
        .routes(routes!(pulls::merge))
        .routes(routes!(pulls::install))
        .routes(routes!(pulls::login))
        .routes(routes!(tools::list))
        .routes(routes!(tools::auto_update, tools::set_auto_update))
        .routes(routes!(tools::install))
        .routes(routes!(tools::update))
        .routes(routes!(assistants::list))
        .routes(routes!(assistants::install))
        .routes(routes!(assistants::update))
        .routes(routes!(tools::accounts, tools::add_account))
        .routes(routes!(tools::forget_account))
        .routes(routes!(tools::login))
        .routes(routes!(tools::usage))
        .routes(routes!(config::mcp))
        .routes(routes!(config::mcp_health, config::check_mcp))
        .routes(routes!(config::mcp_login))
        .routes(routes!(config::skills))
        .routes(routes!(config::instructions))
        .routes(routes!(config::instruction))
        .routes(routes!(config::advice))
        .routes(routes!(config::fix_advice))
        .routes(routes!(library::library))
        .routes(routes!(library::bank))
        .routes(routes!(library::skill))
        .routes(routes!(library::install))
        .routes(routes!(library::remove))
        .routes(routes!(voice::status, voice::set, voice::clear))
        .routes(routes!(voice::transcribe))
        .routes(routes!(routines::list, routines::create))
        .routes(routes!(routines::update, routines::remove))
        .routes(routes!(routines::run))
        .routes(routes!(prompts::list, prompts::create))
        .routes(routes!(prompts::update, prompts::remove))
        .routes(routes!(points::list))
        .routes(routes!(points::get))
        .routes(routes!(points::restore))
        .routes(routes!(history::search))
        .routes(routes!(history::open))
        .routes(routes!(history::digest))
        .routes(routes!(issues::list))
        .routes(routes!(issues::get))
        .routes(routes!(issues::start))
}

fn open_routes() -> OpenApiRouter<Arc<App>> {
    OpenApiRouter::new().routes(routes!(system::claim_pairing))
}

/// Description OpenAPI du contrat, source des clients générés.
#[must_use]
pub fn openapi() -> utoipa::openapi::OpenApi {
    let mut document = routes().merge(open_routes()).split_for_parts().1;
    let bearer = SecurityScheme::Http(HttpBuilder::new().scheme(HttpAuthScheme::Bearer).build());
    let components = document.components.get_or_insert_default();
    components.security_schemes.insert("token".to_owned(), bearer.into());
    // La version du contrat est `v1` ; celle du binaire changerait ce fichier sans raison.
    document.info.version = relay_protocol::API_VERSION.to_owned();
    name_operations(&mut document);
    document
}

/// Un nom unique par opération, tiré de la route : `get_projects_id_branches`. Les noms de fonctions
/// se répètent d'un module à l'autre et rendraient les clients générés invalides.
fn name_operations(document: &mut utoipa::openapi::OpenApi) {
    for (path, item) in &mut document.paths.paths {
        let words: Vec<&str> = path
            .split(['/', '{', '}'])
            .filter(|word| !word.is_empty() && *word != relay_protocol::API_VERSION)
            .collect();
        for (method, operation) in [
            ("get", &mut item.get),
            ("put", &mut item.put),
            ("post", &mut item.post),
            ("patch", &mut item.patch),
            ("delete", &mut item.delete),
        ] {
            if let Some(operation) = operation {
                operation.operation_id = Some(format!("{method}_{}", words.join("_")));
            }
        }
    }
}

/// Routes servies sur le réseau : jeton obligatoire, sauf pour l'appairage.
pub fn network(app: Arc<App>) -> Router {
    let (protected, _) = routes().split_for_parts();
    let (open, _) = open_routes().split_for_parts();
    protected
        .layer(middleware::from_fn_with_state(Arc::clone(&app), authenticate))
        .merge(open.layer(middleware::from_fn(hurry)))
        .fallback(unknown)
        .method_not_allowed_fallback(not_allowed)
        .layer(middleware::from_fn(refuse_browsers))
        .with_state(app)
}

/// Routes servies sur la socket locale, dont l'accès est réservé à l'utilisateur.
pub fn admin(app: Arc<App>) -> Router {
    let (all, _) = routes().split_for_parts();
    all.route("/admin/state", get(system::admin_state))
        .route(hook::ROUTE, post(chat::hook).layer(DefaultBodyLimit::max(2 * hook::MAX_INPUT)))
        .route(team::ROUTE, post(sessions::team))
        .layer(middleware::from_fn(|mut request: Request, next: Next| async {
            request.extensions_mut().insert(Caller(None));
            next.run(request).await
        }))
        .fallback(unknown)
        .with_state(app)
}

async fn unknown() -> ApiError {
    ApiError::not_found("route_not_found", "unknown route")
}

async fn not_allowed() -> ApiError {
    ApiError::new(StatusCode::METHOD_NOT_ALLOWED, "method_not_allowed", "method not allowed")
}

/// Un navigateur joint toujours `Origin` à une requête vers un autre site. L'app n'en envoie pas :
/// une page web malveillante est donc écartée avant tout examen.
async fn refuse_browsers(request: Request, next: Next) -> ApiResult<Response> {
    if request.headers().contains_key(header::ORIGIN) {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "browser_refused",
            "requests from web pages are refused",
        ));
    }
    Ok(next.run(request).await)
}

/// Sans jeton, personne ne peut retenir une connexion en envoyant sa requête au compte-gouttes.
async fn hurry(request: Request, next: Next) -> ApiResult<Response> {
    tokio::time::timeout(OPEN_LIMIT, next.run(request)).await.map_err(|_| {
        ApiError::new(StatusCode::REQUEST_TIMEOUT, "too_slow", "the request took too long")
    })
}

async fn authenticate(State(app): Shared, mut request: Request, next: Next) -> ApiResult<Response> {
    let device = bearer(request.headers()).and_then(|token| app.devices.verify(token));
    let device = device.ok_or_else(ApiError::unauthorized)?;
    if let Some(Peer(peer)) = request.extensions().get() {
        app.phones.seen(&device, *peer);
    }
    request.extensions_mut().insert(Caller(Some(device.clone())));
    // Une requête commencée avant la révocation ne doit pas aboutir après. L'ordre compte : un
    // appareil qui se révoque lui-même reçoit sa réponse.
    tokio::select! {
        biased;
        response = next.run(request) => Ok(response),
        () = app.devices.revoked(Some(&device)) => Err(ApiError::unauthorized()),
    }
}

fn bearer(headers: &HeaderMap) -> Option<&str> {
    headers.get(header::AUTHORIZATION)?.to_str().ok()?.strip_prefix("Bearer ")
}

/// Exécute une lecture de fichiers hors des tâches réseau.
async fn blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> ApiResult<T> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| ApiError::internal("the operation stopped", error))
}
