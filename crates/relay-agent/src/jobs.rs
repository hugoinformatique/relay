//! Opérations longues, exécutées en arrière-plan et suivies par les clients.

use std::collections::VecDeque;
use std::process::Stdio;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use relay_protocol::system::{Job, JobState};
use rustix::process::{Pid, Signal, kill_process_group};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::Command;
use tokio::sync::mpsc;

use crate::events::Events;
use crate::util::{now_ms, random_hex};

const KEPT_JOBS: usize = 50;
const KEPT_OUTPUT: usize = 64 * 1024;
const LIMIT: Duration = Duration::from_secs(20 * 60);
const PUBLISH_INTERVAL: Duration = Duration::from_millis(200);

#[derive(Debug, Clone)]
pub struct Jobs {
    jobs: Arc<Mutex<VecDeque<Job>>>,
    events: Events,
    limit: Duration,
}

impl Jobs {
    #[must_use]
    pub fn new(events: Events) -> Self {
        Self { jobs: Arc::default(), events, limit: LIMIT }
    }

    fn lock(&self) -> MutexGuard<'_, VecDeque<Job>> {
        self.jobs.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn get(&self, id: &str) -> Option<Job> {
        self.lock().iter().find(|job| job.id == id).cloned()
    }

    /// Une opération identique est-elle déjà en cours ?
    pub fn running(&self, subject: &str) -> Option<Job> {
        let jobs = self.lock();
        jobs.iter().find(|job| job.subject == subject && job.state == JobState::Running).cloned()
    }

    fn change(&self, id: &str, change: impl FnOnce(&mut Job)) {
        let job = self.lock().iter_mut().find(|job| job.id == id).map(|job| {
            change(job);
            job.clone()
        });
        if let Some(job) = job {
            self.events.job(job);
        }
    }

    /// Lance `command`. `verify` juge le résultat une fois la commande terminée sans erreur : un code
    /// de retour nul ne prouve pas que l'opération a eu l'effet voulu.
    pub fn start<F, V>(
        &self,
        kind: &str,
        subject: &str,
        shown: String,
        mut command: Command,
        verify: F,
    ) -> std::io::Result<Job>
    where
        F: FnOnce(bool) -> V + Send + 'static,
        V: Future<Output = Result<String, String>> + Send,
    {
        let job = Job {
            id: random_hex(8)?,
            kind: kind.to_owned(),
            subject: subject.to_owned(),
            command: shown,
            state: JobState::Running,
            started_at_ms: now_ms(),
            finished_at_ms: None,
            exit_code: None,
            output: String::new(),
        };
        let mut child = command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            // Un installeur lance curl, npm… : hors délai, tout le groupe doit s'arrêter.
            .process_group(0)
            .spawn()?;
        let group = child.id().and_then(|id| Pid::from_raw(i32::try_from(id).ok()?));
        {
            let mut jobs = self.lock();
            jobs.push_back(job.clone());
            if jobs.len() > KEPT_JOBS {
                let finished = jobs.iter().position(|job| job.state != JobState::Running);
                finished.map(|index| jobs.remove(index));
            }
        }
        self.events.job(job.clone());
        let (sender, chunks) = mpsc::channel(32);
        for stream in [
            child.stdout.take().map(|stream| Box::new(stream) as Box<dyn AsyncRead + Send + Unpin>),
            child.stderr.take().map(|stream| Box::new(stream) as Box<dyn AsyncRead + Send + Unpin>),
        ]
        .into_iter()
        .flatten()
        {
            tokio::spawn(pump(stream, sender.clone()));
        }
        drop(sender);
        let (jobs, id) = (self.clone(), job.id.clone());
        tokio::spawn(async move {
            let collected = jobs.collect(&id, chunks);
            let status = tokio::time::timeout(jobs.limit, async {
                let (status, ()) = tokio::join!(child.wait(), collected);
                status
            })
            .await;
            let (code, problem) = match status {
                Ok(Ok(status)) => (status.code(), None),
                Ok(Err(error)) => (None, Some(error.to_string())),
                Err(_) => {
                    if let Some(group) = group {
                        let _ = kill_process_group(group, Signal::KILL);
                    }
                    (None, Some("timed out".to_owned()))
                }
            };
            let verdict = verify(code == Some(0)).await;
            let state = if code == Some(0) && verdict.is_ok() {
                JobState::Succeeded
            } else {
                JobState::Failed
            };
            let note = problem.unwrap_or_else(|| verdict.unwrap_or_else(|reason| reason));
            jobs.change(&id, |job| {
                if !note.is_empty() {
                    append(&mut job.output, &format!("\n{note}\n"));
                }
                job.state = state;
                job.exit_code = code;
                job.finished_at_ms = Some(now_ms());
            });
        });
        Ok(job)
    }

    async fn collect(&self, id: &str, mut chunks: mpsc::Receiver<Vec<u8>>) {
        while let Some(mut data) = chunks.recv().await {
            // Regroupe les rafales : une barre de progression ne doit pas saturer les clients.
            tokio::time::sleep(PUBLISH_INTERVAL).await;
            while let Ok(more) = chunks.try_recv() {
                data.extend(more);
            }
            self.change(id, |job| append(&mut job.output, &String::from_utf8_lossy(&data)));
        }
    }
}

async fn pump(mut stream: impl AsyncRead + Unpin, sender: mpsc::Sender<Vec<u8>>) {
    let mut buffer = vec![0; 8192];
    while let Ok(read @ 1..) = stream.read(&mut buffer).await {
        if sender.send(buffer[..read].to_vec()).await.is_err() {
            return;
        }
    }
}

fn append(output: &mut String, text: &str) {
    output.push_str(text);
    if output.len() > KEPT_OUTPUT {
        let mut start = output.len() - KEPT_OUTPUT;
        while !output.is_char_boundary(start) {
            start += 1;
        }
        output.drain(..start);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn finished(jobs: &Jobs, id: &str) -> Job {
        for _ in 0..500 {
            if let Some(job) = jobs.get(id).filter(|job| job.state != JobState::Running) {
                return job;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("opération jamais terminée");
    }

    fn shell(script: &str) -> Command {
        let mut command = Command::new("sh");
        command.args(["-c", script]);
        command
    }

    #[tokio::test]
    async fn output_and_verdict_are_recorded() {
        let jobs = Jobs::new(Events::default());
        let run = |script: &str, verdict: Result<String, String>| {
            jobs.start("k", "s", script.into(), shell(script), |_| async { verdict }).unwrap()
        };
        let good = finished(&jobs, &run("echo un; echo deux >&2", Ok("vérifié".into())).id).await;
        assert_eq!(good.state, JobState::Succeeded);
        assert!(good.output.contains("un") && good.output.contains("deux"));
        assert!(good.output.contains("vérifié"));
        let bad = finished(&jobs, &run("exit 3", Ok(String::new())).id).await;
        assert_eq!((bad.state, bad.exit_code), (JobState::Failed, Some(3)));
        let useless = finished(&jobs, &run("true", Err("version inchangée".into())).id).await;
        assert_eq!((useless.state, useless.exit_code), (JobState::Failed, Some(0)));
    }

    #[tokio::test]
    async fn a_late_command_is_stopped_with_everything_it_started() {
        let dir = tempfile::tempdir().unwrap();
        let mark = dir.path().join("fini");
        let jobs = Jobs { limit: Duration::from_millis(200), ..Jobs::new(Events::default()) };
        // Le shell attend un enfant qui écrirait après le délai.
        let script = format!("(sleep 1; touch '{}') & wait", mark.display());
        let job = jobs
            .start("k", "s", String::new(), shell(&script), |_| async { Ok(String::new()) })
            .unwrap();
        let job = finished(&jobs, &job.id).await;
        assert_eq!((job.state, job.exit_code), (JobState::Failed, None));
        tokio::time::sleep(Duration::from_millis(1300)).await;
        assert!(!mark.exists());
    }

    #[test]
    fn output_is_bounded() {
        let mut output = String::new();
        append(&mut output, &"é".repeat(KEPT_OUTPUT));
        append(&mut output, "fin");
        assert!(output.len() <= KEPT_OUTPUT && output.ends_with("éfin"));
    }
}
