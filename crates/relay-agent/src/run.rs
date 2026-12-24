//! Lancement de programmes : toujours une liste d'arguments, toujours une durée maximale.

use std::ffi::OsStr;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use tokio::process::Command;

#[derive(Debug, Clone)]
pub struct Output {
    pub success: bool,
    pub code: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: String,
}

impl Output {
    #[must_use]
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.stdout).into_owned()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum RunError {
    #[error("{program} not found")]
    NotFound { program: String },
    #[error("{program} did not finish within {seconds} s")]
    Timeout { program: String, seconds: u64 },
    #[error("{program}: {source}")]
    Io { program: String, source: std::io::Error },
}

/// Prépare une commande sans entrée standard, tuée si l'appelant abandonne.
pub fn command(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(program);
    command.stdin(Stdio::null()).kill_on_drop(true);
    command
}

/// Retire les variables d'une session Claude Code dont l'agent aurait hérité : elles changeraient de
/// compte ou de comportement les programmes lancés ici.
pub fn forget_ai_session(command: &mut Command) {
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("CLAUDE") {
            command.env_remove(name);
        }
    }
}

/// Exécute une commande et collecte sa sortie.
pub async fn capture(command: &mut Command, limit: Duration) -> Result<Output, RunError> {
    let program = Path::new(command.as_std().get_program())
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    match tokio::time::timeout(limit, command.output()).await {
        Err(_) => Err(RunError::Timeout { program, seconds: limit.as_secs() }),
        Ok(Err(source)) if source.kind() == std::io::ErrorKind::NotFound => {
            Err(RunError::NotFound { program })
        }
        Ok(Err(source)) => Err(RunError::Io { program, source }),
        Ok(Ok(output)) => Ok(Output {
            success: output.status.success(),
            code: output.status.code(),
            stdout: output.stdout,
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        }),
    }
}
