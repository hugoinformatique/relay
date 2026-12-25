//! Une app en développement, vue depuis un iPhone : une connexion TCP vers son port, portée par un
//! WebSocket. Chaque message binaire est un morceau du flux ; la fin de l'un ferme l'autre. Le Mac, lui,
//! passe par SSH.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use axum::Extension;
use axum::body::Bytes;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Response;
use futures_util::stream::{SplitSink, SplitStream};
use futures_util::{SinkExt, StreamExt};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::time::timeout;

use super::{Caller, Shared};
use crate::error::{ApiError, ApiResult};

const CHUNK: usize = 64 * 1024;
/// Un envoi de formulaire arrive en morceaux : aucun n'a besoin d'être plus gros.
const MAX_MESSAGE: usize = 4 << 20;
const CONNECT_LIMIT: Duration = Duration::from_secs(5);
/// Un iPhone rangé dans une poche ne ferme pas sa connexion : sans réponse, elle est abandonnée.
const PING_INTERVAL: Duration = Duration::from_secs(60);
/// Une vidéo en pause retient le flux sans que rien ne soit perdu.
const HOLD: Duration = Duration::from_secs(10 * 60);

/// Une connexion vers une app en développement, sur WebSocket. Seuls les ports rendus par `/v1/ports`
/// sont joignables.
#[utoipa::path(get, path = "/v1/ports/{port}/stream", params(("port" = u16, Path)), responses((status = 101, description = "WebSocket")), security(("token" = [])))]
pub async fn tunnel(
    State(app): Shared,
    Extension(caller): Extension<Caller>,
    Path(port): Path<u16>,
    upgrade: WebSocketUpgrade,
) -> ApiResult<Response> {
    let Some(address) = app.ports.address(port, app.known_projects().await).await else {
        return Err(ApiError::not_found("app_not_found", "no development app on this port"));
    };
    let gone = |cause: String| ApiError::new(StatusCode::BAD_GATEWAY, "app_unreachable", cause);
    let stream = timeout(CONNECT_LIMIT, TcpStream::connect(address))
        .await
        .map_err(|_| gone("the app does not accept the connection".to_owned()))?
        .map_err(|error| gone(error.to_string()))?;
    let _ = stream.set_nodelay(true);
    let upgrade = upgrade.max_message_size(MAX_MESSAGE);
    Ok(upgrade.on_upgrade(async move |socket| {
        let (sink, incoming) = socket.split();
        let (reader, writer) = stream.into_split();
        let alive = AtomicBool::new(true);
        tokio::select! {
            () = upload(incoming, writer, &alive) => {}
            () = download(reader, sink, &alive) => {}
            () = app.devices.revoked(caller.0.as_deref()) => {}
        }
    }))
}

async fn upload(
    mut incoming: SplitStream<WebSocket>,
    mut writer: OwnedWriteHalf,
    alive: &AtomicBool,
) {
    while let Some(Ok(message)) = incoming.next().await {
        alive.store(true, Ordering::Relaxed);
        match message {
            Message::Binary(data) => {
                if writer.write_all(&data).await.is_err() {
                    // L'app ne lit plus, mais sa réponse est peut-être encore en route.
                    return std::future::pending().await;
                }
            }
            Message::Close(_) => return,
            Message::Text(_) | Message::Ping(_) | Message::Pong(_) => {}
        }
    }
}

async fn download(
    mut reader: OwnedReadHalf,
    mut sink: SplitSink<WebSocket, Message>,
    alive: &AtomicBool,
) {
    let mut chunk = vec![0; CHUNK];
    let mut ping = tokio::time::interval(PING_INTERVAL);
    ping.reset();
    loop {
        let message = tokio::select! {
            read = reader.read(&mut chunk) => match read {
                Ok(read) if read > 0 => Message::Binary(Bytes::copy_from_slice(&chunk[..read])),
                _ => break,
            },
            _ = ping.tick() => {
                if !alive.swap(false, Ordering::Relaxed) {
                    return;
                }
                Message::Ping(Bytes::new())
            }
        };
        if !matches!(timeout(HOLD, sink.send(message)).await, Ok(Ok(()))) {
            return;
        }
    }
    let _ = timeout(Duration::from_secs(5), sink.close()).await;
}
