//! Réouverture d'une conversation passée.

use std::ops::ControlFlow;
use std::path::PathBuf;

use relay_protocol::history::OpenConversation;
use relay_protocol::sessions::{Session, SessionKind};
use relay_protocol::tools::ToolId;

use super::{claude_folder, each_line, list};
use crate::app::App;
use crate::error::{ApiError, ApiResult};
use crate::upkeep;

fn unknown() -> ApiError {
    ApiError::not_found("conversation_not_found", "unknown conversation")
}

/// `POST /v1/conversations/open` : la session déjà ouverte sur la conversation, sinon une nouvelle
/// qui la reprend.
pub async fn open(app: &App, request: OpenConversation) -> ApiResult<Session> {
    let tool = match request.kind {
        SessionKind::Claude => ToolId::Claude,
        SessionKind::Codex => ToolId::Codex,
        SessionKind::Shell | SessionKind::Assistant => return Err(unknown()),
    };
    let _guard = app.history.opening.lock().await;
    let wanted = &request.conversation_id;
    if let Some((session, alive)) = app.sessions.on_conversation(request.kind, wanted) {
        if alive {
            return Ok(session);
        }
        upkeep::ready(app, request.kind, None)?;
        return app.reopen(&session.id).await;
    }

    let accounts = match request.account_id.as_deref() {
        Some(id) => vec![app.account(id)?],
        None => app.accounts(),
    };
    // Seul un identifiant lu dans un journal est transmis à l'outil.
    let wanted = wanted.clone();
    let task = tokio::task::spawn_blocking(move || {
        let mut conversation =
            list(&accounts).into_iter().find(|one| one.tool == tool && one.id == wanted)?;
        if tool == ToolId::Claude {
            let _ = each_line(&conversation.journal, |line| {
                conversation.folder = claude_folder(line);
                match conversation.folder {
                    Some(_) => ControlFlow::Break(()),
                    None => ControlFlow::Continue(()),
                }
            });
        }
        Some(conversation)
    });
    let found = task.await.map_err(|error| ApiError::internal("the search failed", error))?;
    let conversation = found.ok_or_else(unknown)?;
    let folder = conversation.folder.map(PathBuf::from);
    let folder =
        folder.filter(|folder| folder.is_absolute() && folder.is_dir()).ok_or_else(|| {
            ApiError::conflict("folder_missing", "the conversation folder no longer exists")
        })?;
    upkeep::ready(app, request.kind, None)?;
    app.sessions.resume(request.kind, conversation.account, conversation.id, folder).await
}
