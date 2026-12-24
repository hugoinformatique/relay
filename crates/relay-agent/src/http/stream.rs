//! Flux d'un terminal. Le format des trames est décrit dans `relay_protocol::stream`.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use axum::Extension;
use axum::body::Bytes;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, Query, State};
use axum::response::Response;
use futures_util::stream::{SplitSink, SplitStream};
use futures_util::{SinkExt, StreamExt};
use relay_protocol::stream::{
    ClientMessage, FRAME_OUTPUT, FRAME_SNAPSHOT, ServerMessage, encode_frame,
};
use relay_protocol::system::Topic;
use serde::Deserialize;

use super::{Caller, Shared};
use crate::error::ApiResult;
use crate::tmux::hub::{Ended, Hub};

const CHUNK: usize = 64 * 1024;
const MAX_INPUT: usize = 1 << 20;
const PING_INTERVAL: Duration = Duration::from_secs(20);
const SEND_LIMIT: Duration = Duration::from_secs(30);

#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct StreamQuery {
    /// Position à partir de laquelle reprendre. À donner avec `epoch`.
    since: Option<u64>,
    /// Numérotation reçue dans le dernier `hello`.
    epoch: Option<String>,
    cols: Option<u16>,
    rows: Option<u16>,
}

/// Terminal en direct, sur WebSocket.
#[utoipa::path(get, path = "/v1/sessions/{id}/stream", params(("id" = String, Path), StreamQuery), responses((status = 101, description = "WebSocket")), security(("token" = [])))]
pub async fn stream(
    State(app): Shared,
    Extension(caller): Extension<Caller>,
    Path(id): Path<String>,
    Query(query): Query<StreamQuery>,
    upgrade: WebSocketUpgrade,
) -> ApiResult<Response> {
    let hub = app.sessions.hub(&id)?;
    let upgrade = upgrade.max_message_size(MAX_INPUT);
    Ok(upgrade.on_upgrade(async move |socket| {
        app.events.changed(Topic::Sessions, Some(id.clone()));
        let viewer = hub.view();
        let (sink, incoming) = socket.split();
        let alive = Arc::new(AtomicBool::new(true));
        // Saisie et affichage sont indépendants : un client lent à afficher doit pouvoir taper Ctrl-C.
        tokio::select! {
            () = receive(&hub, incoming, &alive) => {}
            () = show(&hub, &query, sink, &alive) => {}
            () = app.devices.revoked(caller.0.as_deref()) => {}
        }
        drop(viewer);
        app.events.changed(Topic::Sessions, Some(id));
    }))
}

async fn receive(hub: &Hub, mut incoming: SplitStream<WebSocket>, alive: &AtomicBool) {
    while let Some(Ok(message)) = incoming.next().await {
        alive.store(true, Ordering::Relaxed);
        let sent = match message {
            Message::Binary(data) => hub.input(data.to_vec()).await,
            Message::Text(text) => match serde_json::from_str(&text) {
                Ok(ClientMessage::Resize { cols, rows }) => hub.resize(cols, rows).await,
                Ok(ClientMessage::Theme { foreground, background }) => {
                    hub.theme(foreground, background).await
                }
                // Message d'une app plus récente : ignoré.
                Err(_) => Ok(()),
            },
            Message::Close(_) => return,
            Message::Ping(_) | Message::Pong(_) => Ok(()),
        };
        if sent.is_err() {
            // Le terminal est terminé : l'affichage a encore ses derniers octets à envoyer.
            return std::future::pending().await;
        }
    }
}

struct Output {
    sink: SplitSink<WebSocket, Message>,
}

/// Le client ne lit plus, ou est parti.
struct Lost;

impl Output {
    async fn send(&mut self, message: Message) -> Result<(), Lost> {
        match tokio::time::timeout(SEND_LIMIT, self.sink.send(message)).await {
            Ok(Ok(())) => Ok(()),
            _ => Err(Lost),
        }
    }

    async fn control(&mut self, message: &ServerMessage) -> Result<(), Lost> {
        let text = serde_json::to_string(message).map_err(|_| Lost)?;
        self.send(Message::Text(text.into())).await
    }

    async fn frame(&mut self, kind: u8, seq: u64, data: &[u8]) -> Result<(), Lost> {
        self.send(Message::Binary(encode_frame(kind, seq, data).into())).await
    }
}

async fn show(
    hub: &Hub,
    query: &StreamQuery,
    sink: SplitSink<WebSocket, Message>,
    alive: &AtomicBool,
) {
    let mut output = Output { sink };
    let _ = follow(hub, query, &mut output, alive).await;
    let _ = tokio::time::timeout(Duration::from_secs(1), output.sink.close()).await;
}

async fn follow(
    hub: &Hub,
    query: &StreamQuery,
    output: &mut Output,
    alive: &AtomicBool,
) -> Result<(), Lost> {
    let mut changed = hub.subscribe();
    let mut ping = tokio::time::interval(PING_INTERVAL);
    ping.reset();
    if let (Some(cols), Some(rows)) = (query.cols, query.rows) {
        let _ = hub.resize(cols, rows).await;
    }
    let since = query
        .since
        .filter(|since| query.epoch.as_ref() == Some(&hub.epoch) && hub.read(*since, 0).is_ok());
    let mut size = hub.size();
    output
        .control(&ServerMessage::Hello {
            session_id: hub.name.clone(),
            epoch: hub.epoch.clone(),
            resumed: since.is_some(),
            cols: size.0,
            rows: size.1,
        })
        .await?;
    let mut position = since;
    loop {
        // Tout ce qui est disponible, avant d'attendre du nouveau.
        loop {
            let data = position.map(|position| hub.read(position, CHUNK));
            match (position, data) {
                (Some(_), Some(Ok(data))) if data.is_empty() => break,
                (Some(current), Some(Ok(data))) => {
                    output.frame(FRAME_OUTPUT, current, &data).await?;
                    position = Some(current + data.len() as u64);
                }
                // Première connexion, ou client trop en retard : un instantané remplace le flux.
                _ => match hub.snapshot().await {
                    Ok(snapshot) => {
                        size = (snapshot.cols, snapshot.rows);
                        let (cols, rows) = size;
                        output.control(&ServerMessage::Snapshot { cols, rows }).await?;
                        output.frame(FRAME_SNAPSHOT, snapshot.seq, &snapshot.data).await?;
                        position = Some(snapshot.seq);
                    }
                    Err(_) => break,
                },
            }
        }
        if hub.size() != size {
            size = hub.size();
            output.control(&ServerMessage::Resized { cols: size.0, rows: size.1 }).await?;
        }
        if let Some(ended) = hub.ended() {
            let interrupted = ended == Ended::Interrupted;
            return output.control(&ServerMessage::Ended { interrupted }).await;
        }
        tokio::select! {
            result = changed.changed() => result.map_err(|_| Lost)?,
            _ = ping.tick() => {
                // Un Mac endormi ne ferme pas sa connexion : sans réponse, elle est abandonnée.
                if !alive.swap(false, Ordering::Relaxed) {
                    return Err(Lost);
                }
                output.send(Message::Ping(Bytes::new())).await?;
            }
        }
    }
}
