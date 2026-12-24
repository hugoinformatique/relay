//! Notifications et activités en direct des iPhone reliés à ce serveur.
//!
//! L'agent observe, `plan` décide, `seal` chiffre, `apns` envoie. Sans clé APNs ou sans appareil
//! inscrit, rien ne tourne et aucun fil de conversation n'est ouvert.

mod apns;
mod plan;
mod seal;

use std::collections::HashMap;
use std::io;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;

use relay_protocol::live::Live;
use relay_protocol::push::{
    PushActivity, PushDevice, PushEnvironment, PushKey, PushKeyInfo, PushOutcome, PushPreferences,
    PushStatus,
};
use relay_protocol::system::Event;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::Notify;
use tokio::sync::broadcast::error::RecvError;

use self::apns::{Apns, Kind, Message, Refusal, Signer};
use self::plan::{DISMISS_MS, Memory, Note, Reach, STALE_MS, Step};
use crate::app::App;
use crate::error::{ApiError, ApiResult};
use crate::live::Reading;
use crate::paths::Paths;
use crate::util::{now_ms, read_json, write_json};

/// Les changements d'un même instant partent ensemble.
const SETTLE: Duration = Duration::from_millis(400);
const TICK: Duration = Duration::from_secs(2);
const TOKEN_LIMIT: usize = 512;
const PEM_LIMIT: usize = 4096;
/// Une question reste utile une heure à un téléphone éteint, pas le lendemain.
const ALERT_KEPT_MS: i64 = 3_600_000;

/// Un iPhone inscrit, tel qu'il est gardé sur le disque.
#[derive(Clone, Serialize, Deserialize)]
struct Saved {
    environment: PushEnvironment,
    bundle: String,
    seal_key: String,
    alert_token: Option<String>,
    start_token: Option<String>,
    preferences: PushPreferences,
    #[serde(default)]
    activity: Option<Shown>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Shown {
    token: String,
    started_at_ms: i64,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Book {
    key: Option<PushKey>,
    devices: HashMap<String, Saved>,
}

/// Ce qui ne survit pas à un redémarrage.
#[derive(Default)]
struct Track {
    memory: Memory,
    last: Option<PushOutcome>,
    /// Heure du dernier envoi à l'activité : iOS ignore ce qui n'est pas plus récent.
    stamp: i64,
}

pub struct Push {
    path: std::path::PathBuf,
    book: Mutex<Book>,
    tracks: Mutex<HashMap<String, Track>>,
    apns: Option<Apns>,
    changed: Notify,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn unregistered() -> ApiError {
    ApiError::conflict("push_not_registered", "this device is not registered for notifications")
}

fn hexadecimal(token: &str) -> bool {
    !token.is_empty()
        && token.len() <= TOKEN_LIMIT
        && token.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn bundle_id(text: &str) -> bool {
    let allowed = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'.' || byte == b'-';
    (3..=155).contains(&text.len()) && text.bytes().all(allowed)
}

impl Push {
    pub fn load(paths: &Paths) -> io::Result<Self> {
        let path = paths.config().join("push.json");
        let book: Book = read_json(&path)?.unwrap_or_default();
        let apns = Apns::new(book.key.as_ref().and_then(Signer::new));
        Ok(Self::with(path, book, apns))
    }

    fn with(path: std::path::PathBuf, book: Book, apns: Option<Apns>) -> Self {
        let (book, tracks) = (Mutex::new(book), Mutex::default());
        Self { path, book, tracks, apns, changed: Notify::new() }
    }

    /// Modifie et enregistre ; un échec d'écriture laisse tout en l'état sur le disque.
    fn change<T>(&self, change: impl FnOnce(&mut Book) -> T) -> ApiResult<T> {
        let mut book = lock(&self.book);
        let result = change(&mut book);
        write_json(&self.path, &*book)
            .map_err(|error| ApiError::internal("the registration could not be saved", error))?;
        drop(book);
        self.changed.notify_one();
        Ok(result)
    }

    pub fn status(&self, device: &str) -> PushStatus {
        let book = lock(&self.book);
        let info = |key: &PushKey| PushKeyInfo {
            key_id: key.key_id.clone(),
            team_id: key.team_id.clone(),
        };
        let saved = book.devices.get(device);
        PushStatus {
            key: book.key.as_ref().map(info),
            registered: saved.is_some(),
            activity: saved.is_some_and(|saved| saved.activity.is_some()),
            last: lock(&self.tracks).get(device).and_then(|track| track.last.clone()),
        }
    }

    pub async fn set_key(&self, key: PushKey) -> ApiResult<()> {
        let refused = || ApiError::invalid("bad_push_key", "this is not an APNs key");
        if key.pem.len() > PEM_LIMIT {
            return Err(refused());
        }
        let signer = Signer::new(&key).ok_or_else(refused)?;
        self.change(|book| book.key = Some(key))?;
        if let Some(apns) = &self.apns {
            apns.set_signer(Some(signer)).await;
        }
        Ok(())
    }

    pub async fn remove_key(&self) -> ApiResult<()> {
        self.change(|book| book.key = None)?;
        if let Some(apns) = &self.apns {
            apns.set_signer(None).await;
        }
        Ok(())
    }

    pub fn register(&self, device: &str, request: PushDevice) -> ApiResult<()> {
        let tokens = [&request.alert_token, &request.start_token];
        if !bundle_id(&request.bundle)
            || seal::key(&request.seal_key).is_none()
            || tokens.into_iter().flatten().any(|token| !hexadecimal(token))
        {
            return Err(ApiError::invalid("bad_push_device", "malformed registration"));
        }
        self.change(|book| {
            let before = book.devices.remove(device);
            // La même app, avec un jeton renouvelé : son activité est toujours à l'écran.
            let same = before.filter(|before| {
                before.environment == request.environment
                    && before.bundle == request.bundle
                    && before.seal_key == request.seal_key
            });
            let saved = Saved {
                environment: request.environment,
                bundle: request.bundle,
                seal_key: request.seal_key,
                alert_token: request.alert_token,
                start_token: request.start_token,
                preferences: request.preferences,
                activity: same.and_then(|before| before.activity),
            };
            book.devices.insert(device.to_owned(), saved);
        })
    }

    pub fn show_activity(&self, device: &str, activity: PushActivity) -> ApiResult<()> {
        if activity.token.as_deref().is_some_and(|token| !hexadecimal(token)) {
            return Err(ApiError::invalid("bad_push_device", "malformed token"));
        }
        let shown = activity
            .token
            .map(|token| Shown { token, started_at_ms: activity.started_at_ms.min(now_ms()) });
        let known = self.change(|book| {
            let saved = book.devices.get_mut(device)?;
            let before = std::mem::replace(&mut saved.activity, shown);
            let token = |shown: &Option<Shown>| shown.as_ref().map(|shown| shown.token.clone());
            Some(token(&before) != token(&saved.activity))
        })?;
        if known.ok_or_else(unregistered)? {
            lock(&self.tracks).entry(device.to_owned()).or_default().memory.activity_known();
        }
        Ok(())
    }

    pub fn forget(&self, device: &str) -> ApiResult<()> {
        lock(&self.tracks).remove(device);
        if !lock(&self.book).devices.contains_key(device) {
            return Ok(());
        }
        self.change(|book| drop(book.devices.remove(device)))
    }

    /// Envoie une notification d'essai et rend la réponse d'Apple.
    pub async fn test(&self, device: &str) -> ApiResult<PushOutcome> {
        let saved = lock(&self.book).devices.get(device).cloned().ok_or_else(unregistered)?;
        let token = saved.alert_token.clone().ok_or_else(unregistered)?;
        let body = json!({
            "aps": {
                "alert": { "title-loc-key": "push.test.title", "loc-key": "push.test.body" },
                "sound": "default",
            },
            "link": device,
        });
        let message = saved.message(token, Kind::Alert, 10, now_ms() + ALERT_KEPT_MS, body);
        self.send(device, &message).await;
        lock(&self.tracks).get(device).and_then(|track| track.last.clone()).ok_or_else(unregistered)
    }

    async fn ready(&self) -> bool {
        let registered = !lock(&self.book).devices.is_empty();
        match &self.apns {
            Some(apns) if registered => apns.ready().await,
            _ => false,
        }
    }

    /// Envoie, retient l'issue et oublie un jeton dont Apple ne veut plus.
    async fn send(&self, device: &str, message: &Message) -> bool {
        let Some(apns) = &self.apns else { return false };
        let sent = apns.send(message).await;
        let reason = sent.as_ref().err().map(|refusal| refusal.reason().to_owned());
        if let Some(reason) = &reason {
            tracing::warn!(reason, kind = ?message.kind, "notification not delivered");
        }
        let accepted = sent.is_ok();
        lock(&self.tracks).entry(device.to_owned()).or_default().last =
            Some(PushOutcome { at_ms: now_ms(), accepted, reason });
        if let Err(Refusal::Gone(_)) = sent {
            let drop_token = |book: &mut Book| {
                let Some(saved) = book.devices.get_mut(device) else { return };
                let same = |token: &Option<String>| token.as_ref() == Some(&message.token);
                if same(&saved.alert_token) {
                    saved.alert_token = None;
                }
                if same(&saved.start_token) {
                    saved.start_token = None;
                }
                if saved.activity.as_ref().is_some_and(|shown| shown.token == message.token) {
                    saved.activity = None;
                }
            };
            // Déjà journalisé par `change` : l'envoi suivant échouera de la même façon.
            let _ = self.change(drop_token);
            if message.kind == Kind::Activity {
                self.track(device, |track| track.memory.forget_activity());
            }
        }
        accepted
    }

    fn track<T>(&self, device: &str, with: impl FnOnce(&mut Track) -> T) -> T {
        with(lock(&self.tracks).entry(device.to_owned()).or_default())
    }

    async fn deliver(&self, reading: &Reading, now: i64) {
        let devices: Vec<(String, Saved)> = {
            let book = lock(&self.book);
            book.devices.iter().map(|(id, saved)| (id.clone(), saved.clone())).collect()
        };
        for (id, saved) in devices {
            let steps = self.track(&id, |track| track.memory.next(reading, saved.reach(), now));
            for step in steps {
                let ends = matches!(step, Step::End { .. });
                let stamp = self.track(&id, |track| {
                    track.stamp = (track.stamp + 1).max(now / 1000);
                    track.stamp
                });
                match saved.compose(&id, &step, &reading.live, now, stamp) {
                    Ok(Some(message)) => drop(self.send(&id, &message).await),
                    Ok(None) => {}
                    Err(error) => tracing::error!(%error, "notification not prepared"),
                }
                if ends {
                    let end = |book: &mut Book| {
                        if let Some(saved) = book.devices.get_mut(&id) {
                            saved.activity = None;
                        }
                    };
                    let _ = self.change(end);
                }
            }
        }
    }

    /// Suit les agents tant qu'un iPhone est inscrit et qu'une clé permet de lui parler.
    pub async fn watch(app: Weak<App>) {
        let Some(mut events) = app.upgrade().map(|app| app.events.subscribe()) else { return };
        loop {
            let Some(running) = app.upgrade() else { return };
            let ready = running.push.ready().await;
            if ready {
                let reading = running.live.read(&running).await;
                running.push.deliver(&reading, now_ms()).await;
            }
            let changed = async {
                running.push.changed.notified().await;
            };
            tokio::select! {
                () = changed => {}
                () = tokio::time::sleep(TICK), if ready => {}
                () = moved(&mut events) => tokio::time::sleep(SETTLE).await,
            }
        }
    }
}

/// Attend un changement des sessions ou d'un fil.
async fn moved(events: &mut tokio::sync::broadcast::Receiver<Event>) {
    use relay_protocol::system::Topic;
    loop {
        match events.recv().await {
            Ok(Event::Changed { topic: Topic::Sessions | Topic::Chat, .. })
            | Err(RecvError::Lagged(_)) => return,
            Ok(_) => {}
            Err(RecvError::Closed) => return std::future::pending().await,
        }
    }
}

fn words(note: &Note) -> &'static str {
    match note {
        Note::Asks => "ask",
        Note::Done(_) => "done",
        Note::Limited(_) => "limit",
        Note::Working => "working",
    }
}

impl Saved {
    fn reach(&self) -> Reach {
        Reach {
            preferences: self.preferences,
            alerts: self.alert_token.is_some(),
            start: self.start_token.is_some(),
            activity: self.activity.as_ref().map(|shown| shown.started_at_ms),
        }
    }

    fn message(
        &self,
        token: String,
        kind: Kind,
        priority: u8,
        expires_at_ms: i64,
        body: Value,
    ) -> Message {
        Message {
            environment: self.environment,
            bundle: self.bundle.clone(),
            token,
            kind,
            priority,
            expires_at_ms,
            collapse: None,
            body,
        }
    }

    /// Le texte visible par Apple est toujours générique : l'app le traduit, puis l'extension de
    /// notification et l'activité lisent le détail chiffré.
    fn compose(
        &self,
        device: &str,
        step: &Step,
        live: &Live,
        now: i64,
        stamp: i64,
    ) -> io::Result<Option<Message>> {
        let key = seal::key(&self.seal_key).ok_or_else(|| io::Error::other("bad seal key"))?;
        let sealed = seal::seal(&key, &seal::fit(live))?;
        let state = || json!({ "link": device, "at": now / 1000, "sealed": sealed });
        let heading = |note: &Note| {
            let word = words(note);
            let mut alert = json!({
                "title": { "loc-key": format!("push.{word}.title") },
                "body": { "loc-key": format!("push.{word}.body") },
            });
            if *note != Note::Working {
                alert["sound"] = json!("default");
            }
            alert
        };
        let activity = |token: String, urgent: bool, aps: Value| {
            let priority = if urgent { 10 } else { 5 };
            let body = json!({ "aps": aps });
            self.message(token, Kind::Activity, priority, now + STALE_MS, body)
        };
        let shown = || self.activity.as_ref().map(|shown| shown.token.clone());
        let message = match step {
            Step::Start(note) => self.start_token.clone().map(|token| {
                let aps = json!({
                    "timestamp": stamp,
                    "event": "start",
                    "attributes-type": "AgentsAttributes",
                    "attributes": { "link": device },
                    "input-push-token": 1,
                    "content-state": state(),
                    "stale-date": (now + STALE_MS) / 1000,
                    "alert": heading(note),
                });
                activity(token, true, aps)
            }),
            Step::Update { urgent, note } => shown().map(|token| {
                let mut aps = json!({
                    "timestamp": stamp,
                    "event": "update",
                    "content-state": state(),
                    "stale-date": (now + STALE_MS) / 1000,
                });
                if let Some(note) = note {
                    aps["alert"] = heading(note);
                }
                activity(token, *urgent, aps)
            }),
            Step::End { dismiss_at_ms } => shown().map(|token| {
                let aps = json!({
                    "timestamp": stamp,
                    "event": "end",
                    "content-state": state(),
                    "dismissal-date": dismiss_at_ms.min(&(now + DISMISS_MS)) / 1000,
                });
                activity(token, true, aps)
            }),
            Step::Alert(note) => self.alert_token.clone().map(|token| {
                let word = words(note);
                let mut aps = json!({
                    "alert": {
                        "title-loc-key": format!("push.{word}.title"),
                        "loc-key": format!("push.{word}.body"),
                    },
                    "sound": "default",
                    "mutable-content": 1,
                    "thread-id": device,
                });
                if *note == Note::Asks {
                    aps["interruption-level"] = json!("time-sensitive");
                }
                let mut body =
                    json!({ "aps": aps, "link": device, "note": word, "sealed": sealed });
                if let Note::Done(name) | Note::Limited(name) = note {
                    let name = seal::seal(&key, name.as_bytes()).unwrap_or_default();
                    body["about"] = json!(name);
                }
                let mut message = self.message(token, Kind::Alert, 10, now + ALERT_KEPT_MS, body);
                message.collapse = (*note == Note::Asks).then(|| format!("ask-{device}"));
                message
            }),
            Step::Withdraw(requests) => self.alert_token.clone().map(|token| {
                let aps = json!({ "content-available": 1 });
                let body = json!({ "aps": aps, "link": device, "settled": requests });
                self.message(token, Kind::Background, 5, now + ALERT_KEPT_MS, body)
            }),
        };
        Ok(message)
    }
}

/// Lance la surveillance.
pub fn start(app: &Arc<App>) {
    tokio::spawn(Push::watch(Arc::downgrade(app)));
}

#[cfg(test)]
mod tests {
    use super::apns::fake::{Apple, key, start};
    use super::*;
    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;
    use relay_protocol::live::{LiveAsk, LiveAskContent, LiveLine, LiveMood};
    use relay_protocol::sessions::SessionKind;

    fn device() -> PushDevice {
        PushDevice {
            environment: PushEnvironment::Sandbox,
            bundle: "app.test".into(),
            seal_key: STANDARD.encode([7; 32]),
            alert_token: Some("aa".into()),
            start_token: Some("bb".into()),
            preferences: PushPreferences::default(),
        }
    }

    fn asking() -> Reading {
        let line = LiveLine {
            session: "s".into(),
            name: "Payer la facture secrète".into(),
            folder: None,
            kind: SessionKind::Claude,
            assistant: None,
            mood: LiveMood::Asking,
            since_ms: 0,
            step: None,
            tasks: None,
            agents: 0,
            worked_ms: None,
        };
        let ask = LiveAsk {
            session: "s".into(),
            request: "r".into(),
            at_ms: 0,
            content: LiveAskContent::Folder { path: "/secret".into(), choices: Vec::new() },
            others: 0,
        };
        let live = Live {
            at_ms: 0,
            server: "vps".into(),
            working: 0,
            waiting: 1,
            lines: vec![line],
            more: 0,
            ask: Some(ask.clone()),
        };
        Reading { live, asks: vec![ask] }
    }

    async fn push(apple: &Arc<Apple>) -> (tempfile::TempDir, Push) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("push.json");
        let push = Push::with(path, Book::default(), Some(start(Arc::clone(apple)).await));
        (dir, push)
    }

    #[tokio::test]
    async fn a_question_reaches_the_phone_and_apple_learns_nothing() {
        let apple = Arc::new(Apple::default());
        let (_dir, push) = push(&apple).await;
        push.register("phone", device()).unwrap();
        push.deliver(&asking(), 10_000).await;
        push.show_activity("phone", PushActivity { token: Some("cc".into()), started_at_ms: 0 })
            .unwrap();
        push.deliver(&asking(), 12_000).await;
        let received = apple.received.lock().unwrap().clone();
        let paths: Vec<&str> = received.iter().map(|one| one.path.as_str()).collect();
        assert_eq!(paths, ["/3/device/bb", "/3/device/cc"]);
        let aps = &received[0].body["aps"];
        assert_eq!((&aps["event"], &aps["input-push-token"]), (&json!("start"), &json!(1)));
        assert_eq!(aps["alert"]["title"]["loc-key"], "push.ask.title");
        assert_eq!(received[1].body["aps"]["event"], "update");
        for one in &received {
            let text = one.body.to_string();
            assert!(!text.contains("secr") && !text.contains("vps"), "{text}");
            assert!(text.len() < 4096);
        }
        assert!(push.status("phone").last.unwrap().accepted);
    }

    #[tokio::test]
    async fn a_dead_token_is_forgotten_and_alerts_take_over() {
        let apple = Arc::new(Apple::default());
        *apple.answers.lock().unwrap() = vec![(410, "ExpiredToken")];
        let (_dir, push) = push(&apple).await;
        push.register("phone", PushDevice { start_token: None, ..device() }).unwrap();
        push.show_activity("phone", PushActivity { token: Some("cc".into()), started_at_ms: 0 })
            .unwrap();
        push.deliver(&asking(), 1_000).await;
        let status = push.status("phone");
        assert!(status.registered && !status.activity);
        assert_eq!(status.last.unwrap().reason.as_deref(), Some("ExpiredToken"));
        push.deliver(&asking(), 5_000).await;
        let received = apple.received.lock().unwrap().clone();
        assert_eq!(received[1].path, "/3/device/aa");
        assert_eq!(received[1].body["aps"]["interruption-level"], "time-sensitive");
        assert_eq!(received[1].headers["apns-push-type"], "alert");
    }

    #[tokio::test]
    async fn registrations_are_checked_kept_and_removed() {
        let apple = Arc::new(Apple::default());
        let (dir, push) = push(&apple).await;
        let refused = |device: PushDevice| push.register("phone", device).is_err();
        assert!(refused(PushDevice { seal_key: "court".into(), ..device() }));
        assert!(refused(PushDevice { alert_token: Some("../x".into()), ..device() }));
        assert!(refused(PushDevice { bundle: "a b".into(), ..device() }));
        let activity = || PushActivity { token: Some("cc".into()), started_at_ms: 0 };
        assert!(push.show_activity("phone", activity()).is_err());

        push.set_key(key()).await.unwrap();
        assert!(push.set_key(PushKey { pem: "x".into(), ..key() }).await.is_err());
        push.register("phone", device()).unwrap();
        push.show_activity("phone", activity()).unwrap();
        // Un jeton d'alerte renouvelé garde l'activité ; une app réinstallée, non.
        push.register("phone", PushDevice { alert_token: Some("dd".into()), ..device() }).unwrap();
        assert!(push.status("phone").activity);

        let paths = dir.path().join("push.json");
        let book: Book = read_json(&paths).unwrap().unwrap();
        let again = Push::with(paths.clone(), book, None);
        assert!(again.status("phone").activity && again.status("phone").key.is_some());
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&paths).unwrap().permissions().mode() & 0o777, 0o600);

        push.register("phone", PushDevice { seal_key: STANDARD.encode([8; 32]), ..device() })
            .unwrap();
        assert!(!push.status("phone").activity);
        push.forget("phone").unwrap();
        assert!(!push.status("phone").registered);
        push.remove_key().await.unwrap();
        assert_eq!(push.status("phone").key, None);
    }
}
