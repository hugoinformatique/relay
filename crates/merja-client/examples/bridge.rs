//! Pont de développement : sert le cœur de l'app à une page web locale, face à un VPS simulé.
//!
//! `cargo run -p merja-client --example bridge -- [--home DOSSIER] [--port 1421] [--origin URL]`
//!
//! Avec `--demo`, le VPS contient des projets et de faux outils IA. Avec `--bare`, il lui manque curl et Git. Avec `--admin`, c'est une Debian dont l'utilisateur est administrateur. Avec `--second`, un deuxième VPS semblable. Avec `--web DOSSIER`, sert aussi l'interface compilée : c'est ce que font les tests.
//! Avec `MERJA_DEMO_LANGUAGE=en` ou `ar`, la démonstration parle cette langue, pour les captures : voir
//! `dev/en.json` et `dev/ar.json`.
//!
//! Écoute seulement sur la machine et refuse toute autre page que la sienne ou celle de `--origin`.
//! N'entre jamais dans une app livrée : c'est un exemple, compilé à part.

#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "../dev/vps.rs"]
mod vps;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use axum::Json;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{DefaultBodyLimit, Path, Query, Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::routing::{any, get, post};
use futures_util::{SinkExt, StreamExt};
use merja_client::core::{Core, Host};
use merja_client::pulse::Pulse;
use merja_client::secrets::Volatile;
use merja_client::web::Web;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::{broadcast, mpsc};
use vps::Vps;

struct App {
    core: Arc<Core>,
    events: broadcast::Sender<String>,
    vps: Vps,
    second: Option<Vps>,
    origin: String,
    web: Option<PathBuf>,
    agents: PathBuf,
    /// Réponses publiques servies à l'app, copiées pour pouvoir changer.
    pages: PathBuf,
    pulse: Arc<Mutex<Pulse>>,
    /// Sons joués depuis le début, dans l'ordre.
    heard: Arc<Mutex<Vec<Value>>>,
}

type Shared = State<Arc<App>>;

/// Les scripts du VPS simulé : ceux du dépôt, ou leur copie traduite par `dev/en.json`, par exemple. La copie garde
/// la même profondeur et voit `target` : `demo-usage.sh` y cherche l'agent.
fn scripts(language: Option<&str>) -> (PathBuf, Option<tempfile::TempDir>) {
    let source = vps::root().join("crates/merja-client/dev");
    let Some(language) = language else { return (source, None) };
    let table = std::fs::read_to_string(source.join(format!("{language}.json"))).unwrap();
    let table: BTreeMap<String, String> = serde_json::from_str(&table).unwrap();
    let mut table: Vec<_> = table.into_iter().collect();
    // Les plus longs d'abord : une phrase passe avant les mots qu'elle contient.
    table.sort_by_key(|(french, _)| std::cmp::Reverse(french.len()));
    let copy = tempfile::tempdir().unwrap();
    let target = copy.path().join("crates/merja-client/dev");
    std::fs::create_dir_all(&target).unwrap();
    std::os::unix::fs::symlink(vps::root().join("target"), copy.path().join("target")).unwrap();
    let mut missing: BTreeSet<&str> = table.iter().map(|(french, _)| french.as_str()).collect();
    for entry in std::fs::read_dir(source).unwrap().flatten() {
        let path = entry.path();
        if !path.extension().is_some_and(|extension| extension == "sh" || extension == "js") {
            continue;
        }
        let mut text = std::fs::read_to_string(&path).unwrap();
        missing.retain(|french| !text.contains(french));
        for (french, said) in &table {
            text = text.replace(french, said);
        }
        std::fs::write(target.join(entry.file_name()), text).unwrap();
    }
    assert!(missing.is_empty(), "dev/{language}.json : textes absents des scripts : {missing:#?}");
    (target, Some(copy))
}

fn option(name: &str) -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    args.iter().position(|arg| arg == name).and_then(|at| args.get(at + 1).cloned())
}

#[tokio::main]
async fn main() {
    let port = option("--port").unwrap_or_else(|| "1421".into());
    let listener = tokio::net::TcpListener::bind(format!("127.0.0.1:{port}")).await.unwrap();
    let web = option("--web").map(PathBuf::from);
    let origin = match &web {
        Some(_) => format!("http://{}", listener.local_addr().unwrap()),
        None => option("--origin").unwrap_or_else(|| "http://127.0.0.1:1420".into()),
    };
    let vps = match option("--home") {
        Some(home) => {
            std::fs::create_dir_all(&home).unwrap();
            Vps::start_in(PathBuf::from(home).canonicalize().unwrap(), None, 7).await
        }
        None => Vps::start().await,
    };
    let second = if std::env::args().any(|arg| arg == "--second") {
        let dir = tempfile::Builder::new().prefix("vps").tempdir().unwrap();
        Some(Vps::start_in(dir.path().canonicalize().unwrap(), Some(dir), 8).await)
    } else {
        None
    };
    let language = std::env::var("MERJA_DEMO_LANGUAGE").ok();
    // La copie traduite vit aussi longtemps que le pont.
    let (dev, _copy) = scripts(language.as_deref());
    for (option, scripts) in [
        ("--demo", &["demo.sh", "demo-usage.sh", "demo-skills.sh"][..]),
        ("--bare", &["bare.sh"]),
        ("--admin", &["admin.sh"]),
    ] {
        if std::env::args().any(|arg| arg == option) {
            for (script, vps) in scripts.iter().flat_map(|script| {
                std::iter::once(&vps).chain(&second).map(move |vps| (script, vps))
            }) {
                let script = dev.join(script);
                assert!(vps.command("sh").arg(&script).status().unwrap().success(), "{script:?}");
            }
        }
    }
    let data = tempfile::tempdir().unwrap();
    let agents = data.path().join("agents");
    let pages = data.path().join("pages");
    std::fs::create_dir(&pages).unwrap();
    serve_pages("", &pages);
    let (events, _) = broadcast::channel(1024);
    let sender = events.clone();
    let pulse = Arc::new(Mutex::new(Pulse::default()));
    let shown = Arc::clone(&pulse);
    let heard: Arc<Mutex<Vec<Value>>> = Arc::default();
    let speaker = Arc::clone(&heard);
    let host = Host {
        data: data.path().join("data"),
        agents: vps::agents(&agents),
        secrets: Arc::new(Volatile::default()),
        device: match language.as_deref() {
            None => "MacBook de démonstration",
            Some("ar") => "MacBook التجريبي",
            Some(_) => "Demo MacBook",
        }
        .into(),
        // Réponses enregistrées : les parcours ne touchent jamais le réseau.
        web: Web::Folder(pages.clone()),
        emit: Arc::new(move |event| drop(sender.send(event.to_string()))),
        // Un navigateur garde sa propre apparence : les parcours la changent eux-mêmes.
        appear: Arc::new(|_| ()),
        // Les parcours sont écrits en français ; l'un d'eux change de langue.
        locale: std::env::var("MERJA_LOCALE").unwrap_or_else(|_| "fr-FR".into()),
        speak: Arc::new(|_| ()),
        pulse: Arc::new(move |pulse| *shown.lock().unwrap() = pulse),
        play: Arc::new(move |cue| {
            speaker.lock().unwrap().push(json!({ "name": cue.name, "gain": cue.gain }));
        }),
    };
    let greeting = json!({
        "url": origin, "target": vps.target(), "home": vps.home, "password": "secret",
        "second": second.as_ref().map(Vps::target),
    });
    println!("{greeting}");
    let app = Arc::new(App {
        core: Core::new(host).unwrap(),
        events,
        vps,
        second,
        origin,
        web,
        agents,
        pages,
        pulse,
        heard,
    });
    let router = axum::Router::new()
        // Une image jointe au chat passe par ici, en base64.
        .route("/call/{name}", post(call).layer(DefaultBodyLimit::max(16 << 20)))
        .route("/events", any(follow))
        .route("/terminal", any(terminal))
        .route("/app-update", get(app_update))
        .route("/demo/pulse", get(current_pulse))
        .route("/demo/sounds", get(sounds_heard))
        .route("/demo/{action}", post(demo))
        .fallback(page)
        .layer(axum::middleware::from_fn_with_state(Arc::clone(&app), guard))
        .with_state(Arc::clone(&app));
    let stop = async {
        let mut terminate =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).unwrap();
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = terminate.recv() => {}
        }
    };
    tokio::select! {
        result = axum::serve(listener, router) => result.unwrap(),
        () = stop => {}
    }
    app.vps.cleanup();
    if let Some(second) = &app.second {
        second.cleanup();
    }
    // Des connexions encore ouvertes retiendraient le dossier temporaire au-delà de cette fonction.
    if option("--home").is_none() {
        let _ = std::fs::remove_dir_all(&app.vps.home);
    }
}

/// Seule la page de développement peut parler au pont.
async fn guard(State(app): Shared, request: Request, next: Next) -> Response {
    let origin = request.headers().get(header::ORIGIN).and_then(|value| value.to_str().ok());
    let path = request.uri().path();
    // Une page web annonce toujours son origine pour un appel, pas pour charger ses fichiers.
    let direct = ["/demo/", "/assets/"].iter().any(|start| path.starts_with(start)) || path == "/";
    let own = path == "/app-update" && app.web.is_some();
    if origin.map_or(!direct && !own, |origin| origin != app.origin) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let mut response = if request.method() == "OPTIONS" {
        StatusCode::NO_CONTENT.into_response()
    } else {
        next.run(request).await
    };
    let headers = response.headers_mut();
    headers.insert("access-control-allow-origin", HeaderValue::from_str(&app.origin).unwrap());
    headers.insert("access-control-allow-headers", HeaderValue::from_static("content-type"));
    response
}

async fn call(State(app): Shared, Path(name): Path<String>, Json(args): Json<Value>) -> Response {
    match app.core.dispatch(&name, args).await {
        Ok(value) => Json(value).into_response(),
        Err(failure) => (StatusCode::BAD_REQUEST, Json(failure)).into_response(),
    }
}

async fn follow(State(app): Shared, upgrade: WebSocketUpgrade) -> Response {
    let mut events = app.events.subscribe();
    upgrade.on_upgrade(async move |mut socket| {
        while let Ok(event) = events.recv().await {
            if socket.send(Message::Text(event.into())).await.is_err() {
                return;
            }
        }
    })
}

#[derive(Deserialize)]
struct Open {
    server: String,
    session: String,
    cols: u16,
    rows: u16,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Action {
    Resize(u16, u16),
    Theme(String, String),
    Drawn(usize),
}

async fn terminal(
    State(app): Shared,
    Query(open): Query<Open>,
    upgrade: WebSocketUpgrade,
) -> Response {
    upgrade.on_upgrade(async move |socket| drive(app, open, socket).await)
}

async fn drive(app: Arc<App>, open: Open, socket: WebSocket) {
    let (sender, mut messages) = mpsc::unbounded_channel();
    let sink = Arc::new(move |message: Vec<u8>| drop(sender.send(message)));
    let Open { server, session, cols, rows } = open;
    let opening = app.core.terminal_open(&server, session, cols, rows, sink);
    let Ok(handle) = opening.await else { return };
    let (mut output, mut input) = socket.split();
    loop {
        tokio::select! {
            message = messages.recv() => {
                let Some(message) = message else { break };
                if output.send(Message::Binary(message.into())).await.is_err() {
                    break;
                }
            }
            message = input.next() => match message {
                Some(Ok(Message::Binary(data))) => {
                    app.core.terminal(handle, |terminal| terminal.input(data.to_vec()));
                }
                Some(Ok(Message::Text(text))) => {
                    let Ok(action) = serde_json::from_str(&text) else { continue };
                    app.core.terminal(handle, |terminal| match action {
                        Action::Resize(cols, rows) => terminal.resize(cols, rows),
                        Action::Theme(front, back) => terminal.theme(front, back),
                        Action::Drawn(size) => terminal.drawn(size),
                    });
                }
                Some(Ok(_)) => {}
                _ => break,
            }
        }
    }
    app.core.terminal_close(handle);
}

/// Interface compilée, pour `--web`.
async fn page(State(app): Shared, uri: axum::http::Uri) -> Response {
    let Some(web) = &app.web else { return StatusCode::NOT_FOUND.into_response() };
    let name = match uri.path() {
        "/" => "index.html",
        path => path.trim_start_matches('/'),
    };
    let kind = match name.rsplit('.').next() {
        Some("html") => "text/html",
        Some("js") => "text/javascript",
        Some("css") => "text/css",
        _ => "application/octet-stream",
    };
    if name.contains("..") {
        return StatusCode::NOT_FOUND.into_response();
    }
    match tokio::fs::read(web.join(name)).await {
        Ok(data) => {
            let headers = [
                (header::CONTENT_TYPE, kind.to_owned()),
                (header::CONTENT_SECURITY_POLICY, policy()),
            ];
            (headers, data).into_response()
        }
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

/// Politique de l'app livrée, pour que les parcours la mettent à l'épreuve. Seul le transport change.
fn policy() -> String {
    let config = include_str!("../../../apps/desktop/src-tauri/tauri.conf.json");
    let config: Value = serde_json::from_str(config).unwrap();
    let policy = config["app"]["security"]["csp"].as_str().unwrap().to_owned();
    policy.replace("ipc: http://ipc.localhost", "'self'")
}

async fn app_update() -> Json<Value> {
    let available = std::env::var("MERJA_DEMO_UPDATE").ok();
    let notes = std::env::var("MERJA_DEMO_NOTES").ok();
    Json(available.map_or(Value::Null, |version| json!({ "version": version, "notes": notes })))
}

/// Ce que montrerait l'icône de la barre de menus.
async fn current_pulse(State(app): Shared) -> Json<Pulse> {
    Json(app.pulse.lock().unwrap().clone())
}

/// Un navigateur d'essai n'a pas de haut-parleur : ce que le Mac aurait joué.
async fn sounds_heard(State(app): Shared) -> Json<Vec<Value>> {
    Json(app.heard.lock().unwrap().clone())
}

/// Copie les réponses enregistrées de `folder`, un incident y étant toujours récent.
fn serve_pages(folder: &str, pages: &std::path::Path) {
    let ago = |minutes: u32| {
        let ago = format!("-{minutes} minutes");
        let output =
            std::process::Command::new("date").args(["-u", "-d", &ago, "+%FT%TZ"]).output();
        String::from_utf8(output.unwrap().stdout).unwrap().trim().to_owned()
    };
    let (start, last) = (ago(24), ago(6));
    let source = vps::root().join("crates/merja-client/dev/reponses").join(folder);
    for entry in std::fs::read_dir(source).unwrap().flatten() {
        if entry.path().extension().is_some_and(|extension| extension == "json") {
            let page = std::fs::read_to_string(entry.path()).unwrap();
            let page = page.replace("DEBUT", &start).replace("DERNIER", &last);
            std::fs::write(pages.join(entry.file_name()), page).unwrap();
        }
    }
}

/// Incidents provoqués pour regarder comment l'interface réagit.
async fn demo(State(app): Shared, Path(action): Path<String>) -> StatusCode {
    let vps = &app.vps;
    match action.as_str() {
        "kill-agent" => vps.kill_agent(),
        "start-agent" => vps.start_agent(),
        // Octets sans effet en fin de fichier : un agent identique, mais une autre compilation.
        "new-agent" => {
            let path = app.agents.join(std::env::consts::ARCH);
            let mut binary = std::fs::read(&path).unwrap();
            binary.extend_from_slice(b"nouvelle compilation");
            std::fs::remove_file(&path).unwrap();
            std::fs::write(&path, binary).unwrap();
        }
        "incident" => serve_pages("incident", &app.pages),
        "no-incident" => serve_pages("", &app.pages),
        "no-pages" => {
            for page in std::fs::read_dir(&app.pages).unwrap() {
                std::fs::remove_file(page.unwrap().path()).unwrap();
            }
        }
        "no-password" => vps.change(|rules| rules.password = None),
        "open" => vps.change(|rules| rules.open = true),
        "no-tunnel" => vps.change(|rules| rules.tunnel = false),
        "reset" => vps.change(|rules| {
            rules.password = Some("secret".into());
            (rules.open, rules.tunnel, rules.keys) = (false, true, true);
        }),
        _ => return StatusCode::NOT_FOUND,
    }
    StatusCode::NO_CONTENT
}
