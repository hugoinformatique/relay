use relay_protocol::system::{Event, Job, Topic};
use tokio::sync::broadcast;

/// Diffusion des changements vers `/v1/events`.
#[derive(Debug, Clone)]
pub struct Events(broadcast::Sender<Event>);

impl Default for Events {
    fn default() -> Self {
        Self(broadcast::channel(256).0)
    }
}

impl Events {
    pub fn changed(&self, topic: Topic, id: Option<String>) {
        let _ = self.0.send(Event::Changed { topic, id });
    }

    /// Quelqu'un écoute-t-il ?
    #[must_use]
    pub fn has_listeners(&self) -> bool {
        self.0.receiver_count() > 0
    }

    pub fn job(&self, job: Job) {
        let _ = self.0.send(Event::Job { job });
    }

    #[must_use]
    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.0.subscribe()
    }
}
