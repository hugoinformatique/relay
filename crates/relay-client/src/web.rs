//! Lecture de pages publiques : prix des hébergeurs, état des fournisseurs d'IA.
//!
//! Les adresses sont toujours celles, fixes, des catalogues de l'app : rien sur l'utilisateur ne part.

use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// D'où viennent les réponses.
pub enum Web {
    /// Les vraies adresses, par le `curl` du système. Une redirection n'est jamais suivie.
    Live,
    /// Des réponses enregistrées, pour les tests et le pont de développement.
    Folder(PathBuf),
}

impl Web {
    pub(crate) async fn get(&self, url: &str, file: &str) -> Option<String> {
        match self {
            Self::Folder(folder) => tokio::fs::read_to_string(folder.join(file)).await.ok(),
            Self::Live => {
                let output = tokio::process::Command::new("/usr/bin/curl")
                    // `-q` doit rester en tête : il écarte `~/.curlrc`.
                    .args(["-q", "-fsS", "--proto", "=https", "--max-time", "8"])
                    .args(["--max-filesize", "20000000", "--compressed", "-A", "Relay", url])
                    .stdin(Stdio::null())
                    .stderr(Stdio::null())
                    .kill_on_drop(true)
                    .output()
                    .await
                    .ok()?;
                output.status.success().then(|| String::from_utf8(output.stdout).ok()).flatten()
            }
        }
    }
}

#[derive(Clone)]
pub struct Answer {
    pub body: Arc<str>,
    pub at_ms: i64,
}

/// Réponses reçues. Un échec n'est pas retenu : il sera retenté.
#[derive(Default)]
pub struct Cache(Mutex<HashMap<String, (Instant, Answer)>>);

impl Cache {
    /// Réponse de `url`, relue si celle qu'on a est plus vieille que `kept`. `file` est le nom de la
    /// réponse enregistrée qui en tient lieu dans les tests.
    pub async fn get(&self, web: &Web, url: &str, file: &str, kept: Duration) -> Option<Answer> {
        let known = self.lock().get(url).filter(|(since, _)| since.elapsed() < kept).cloned();
        if let Some((_, answer)) = known {
            return Some(answer);
        }
        let body = web.get(url, file).await?;
        let answer = Answer { body: body.into(), at_ms: now_ms() };
        self.lock().insert(url.to_owned(), (Instant::now(), answer.clone()));
        Some(answer)
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<String, (Instant, Answer)>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub fn now_ms() -> i64 {
    let elapsed = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
}
