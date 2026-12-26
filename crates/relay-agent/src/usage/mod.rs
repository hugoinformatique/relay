//! Consommation de jetons par compte et par conversation, d'après les journaux locaux de Claude
//! Code et de Codex, et les données que Claude Code transmet à sa ligne d'état.
//!
//! Limite connue du dédoublonnage : des copies d'un même journal (même conversation, même nom de
//! fichier) ne sont comptées qu'une fois. Une bifurcation qui recopie l'historique sous un nouvel
//! identifiant de conversation est comptée deux fois : la reconnaître demanderait de garder
//! l'identifiant de tous les messages.

mod claude;
mod codex;
mod habits;
mod moves;
mod projects;
mod scan;
mod statusline;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan};
use relay_protocol::tools::ToolId;
use relay_protocol::usage::{
    AccountUsage, DailyUsage, Habits, RateLimit, RateLimits, SessionUsage, TokenUsage, Usage,
    UsageSource,
};
use serde::{Deserialize, Serialize};

use crate::accounts::AccountRef;
use crate::util;
use moves::Share;

pub use moves::Move;
pub(crate) use projects::{known, locate};
pub(crate) use scan::{journals, next_line};
pub use statusline::{
    SESSION_VARIABLE, forget_link, linked_conversation, record_statusline, run_statusline,
};

const INDEX_VERSION: u32 = 3;
const INDEX_FILE: &str = "usage-index.json";
/// Ancienneté au-delà de laquelle un journal n'est plus lu ni gardé.
const RETENTION_DAYS: u32 = 90;
const RETENTION_MS: i64 = RETENTION_DAYS as i64 * 86_400_000;
/// Dossiers de travail distincts gardés par journal ; au-delà, ils sont comptés sans dossier.
const MAX_FOLDERS: usize = 64;
const MAX_FOLDER_PATH: usize = 1024;

/// Terminal Relay relié à une conversation d'une CLI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionLink {
    /// Identifiant du terminal Relay.
    pub session_id: String,
    pub conversation_id: String,
    pub account_id: String,
}

/// Ce qu'on retient d'un journal : des agrégats, jamais la liste des messages.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct FileData {
    conversation_id: Option<String>,
    /// Jetons par dossier de travail ; `""` quand il est inconnu.
    folders: BTreeMap<String, Folder>,
    /// Index de la version 1, qui ne notait pas les dossiers.
    #[serde(skip_serializing)]
    days: BTreeMap<String, TokenUsage>,
    /// Dossier courant d'une conversation Codex.
    cwd: Option<String>,
    model: Option<String>,
    observed_at_ms: Option<i64>,
    limits: Option<Limits>,
    plan: Option<String>,
    /// Relecture de la conversation principale, par jour. Claude seulement.
    habits: BTreeMap<String, Habits>,
    last: Option<habits::Last>,
    /// Dernières réponses Claude vues, pour ne compter chacune qu'une fois.
    recent: Vec<claude::Seen>,
    /// Dernier cumul Codex lu.
    codex_total: Option<codex::Counters>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Folder {
    days: BTreeMap<String, TokenUsage>,
    last_used_at_ms: i64,
}

impl FileData {
    /// Le dossier sous lequel compter, borné en nombre et en longueur.
    fn folder_key(&self, cwd: Option<&str>) -> String {
        let cwd = cwd.filter(|cwd| cwd.len() <= MAX_FOLDER_PATH).unwrap_or_default();
        let room = self.folders.len() < MAX_FOLDERS || self.folders.contains_key(cwd);
        if room { cwd.to_owned() } else { String::new() }
    }

    fn count(&mut self, folder: &str, day: String, at: i64, tokens: &TokenUsage) {
        let folder = self.folders.entry(folder.to_owned()).or_default();
        folder.last_used_at_ms = folder.last_used_at_ms.max(at);
        add(folder.days.entry(day).or_default(), tokens);
    }
}

fn tokens_since<'a>(
    folders: &'a BTreeMap<String, Folder>,
    first_day: &str,
) -> impl Iterator<Item = (&'a str, &'a TokenUsage)> {
    let first_day = first_day.to_owned();
    folders
        .values()
        .flat_map(move |folder| folder.days.range(first_day.clone()..))
        .map(|(day, tokens)| (day.as_str(), tokens))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Limits {
    limits: Vec<RateLimit>,
    observed_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct FileState {
    tool: ToolId,
    config_dir: PathBuf,
    cursor: scan::Cursor,
    data: FileData,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Index {
    version: u32,
    files: BTreeMap<String, FileState>,
}

#[derive(Default)]
struct State {
    loaded: bool,
    index: Index,
    statusline: statusline::Snapshot,
    /// Du plus ancien au plus récent.
    moves: Vec<Move>,
}

struct Inner {
    state_dir: PathBuf,
    state: Mutex<State>,
    ready: AtomicBool,
}

pub struct UsageIndex {
    inner: Arc<Inner>,
    /// Une seule lecture à la fois.
    refreshing: Arc<tokio::sync::Mutex<()>>,
}

impl Inner {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn load(&self) {
        if self.lock().loaded {
            return;
        }
        // Un index illisible ou d'un autre format est reconstruit, pas une erreur.
        let mut index = util::read_json::<Index>(&self.state_dir.join(INDEX_FILE))
            .ok()
            .flatten()
            .filter(|index| (1..=INDEX_VERSION).contains(&index.version))
            .unwrap_or_default();
        if index.version < INDEX_VERSION && index.version > 0 {
            upgrade(&mut index);
        }
        let moves = moves::load(&self.state_dir);
        let mut state = self.lock();
        (state.index, state.moves) = (index, moves);
        state.loaded = true;
    }

    fn refresh(&self, accounts: &[AccountRef]) -> bool {
        self.load();
        let cutoff = util::now_ms() - RETENTION_MS;
        let tz = TimeZone::system();
        let mut changed = false;
        let mut dirty = false;

        for account in accounts {
            for path in scan::journals(account) {
                let Some(key) = path.to_str().map(str::to_owned) else { continue };
                let prior =
                    self.lock().index.files.get(&key).map(|file| {
                        (file.cursor.clone(), file.data.clone(), file.config_dir.clone())
                    });
                let (cursor, data, moved) = match &prior {
                    Some((cursor, data, dir)) => {
                        (Some(cursor), Some(data), *dir != account.config_dir)
                    }
                    None => (None, None, false),
                };
                let update = match scan::read(&path, account.tool, cursor, data, cutoff, &tz) {
                    Ok(update) => update,
                    Err(error) => {
                        tracing::debug!(%error, "journal illisible");
                        continue;
                    }
                };
                let (cursor, data) = match update {
                    Some((cursor, data)) => (cursor, data),
                    None => match (moved, prior.as_ref()) {
                        (true, Some((cursor, data, _))) => (cursor.clone(), data.clone()),
                        _ => continue,
                    },
                };
                changed |= moved || prior.as_ref().is_none_or(|(_, old, _)| *old != data);
                dirty = true;
                let file = FileState {
                    tool: account.tool,
                    config_dir: account.config_dir.clone(),
                    cursor,
                    data,
                };
                self.lock().index.files.insert(key, file);
            }
        }

        let snapshot = statusline::load(&self.state_dir, cutoff);
        let serialized = {
            let mut state = self.lock();
            // Un journal effacé par la CLI reste compté jusqu'à sortir de la période.
            let before = state.index.files.len();
            state.index.files.retain(|_, file| file.cursor.mtime_ms >= cutoff);
            let removed = before != state.index.files.len();
            // Un passage sorti de la période ne concerne plus aucun chiffre affiché.
            state.moves.retain(|gone| gone.at_ms() >= cutoff);
            changed |= removed || state.statusline != snapshot;
            dirty |= removed;
            state.statusline = snapshot;
            state.index.version = INDEX_VERSION;
            dirty.then(|| serde_json::to_vec(&state.index))
        };
        // L'écriture se fait hors verrou : `usage` ne doit pas attendre le disque.
        if let Some(serialized) = serialized {
            let path = self.state_dir.join(INDEX_FILE);
            let written = serialized
                .map_err(std::io::Error::other)
                .and_then(|bytes| util::write_atomic(&path, &bytes));
            if let Err(error) = written {
                tracing::warn!(%error, "index de consommation non enregistré");
            }
        }
        self.ready.store(true, Ordering::Release);
        changed
    }
}

impl UsageIndex {
    #[must_use]
    pub fn new(state_dir: PathBuf) -> Self {
        Self {
            inner: Arc::new(Inner {
                state_dir,
                state: Mutex::new(State::default()),
                ready: AtomicBool::new(false),
            }),
            refreshing: Arc::default(),
        }
    }

    /// Lit ce qui a été ajouté aux journaux. `true` si quelque chose a changé.
    pub async fn refresh(&self, accounts: &[AccountRef]) -> bool {
        // Le verrou part avec la tâche : abandonner l'appel ne lance pas une seconde lecture.
        let guard = Arc::clone(&self.refreshing).lock_owned().await;
        let inner = Arc::clone(&self.inner);
        let accounts = accounts.to_vec();
        let task = tokio::task::spawn_blocking(move || {
            let _guard = guard;
            inner.refresh(&accounts)
        });
        task.await.unwrap_or_else(|error| {
            tracing::warn!(%error, "lecture de la consommation interrompue");
            false
        })
    }

    /// État d'une conversation sur le point de changer de compte, à enregistrer une fois que c'est fait.
    #[must_use]
    pub fn leaving(&self, from: &AccountRef, to: &AccountRef, conversation: &str) -> Move {
        let state = self.inner.lock();
        let (from_dir, to_dir) = (&from.config_dir, &to.config_dir);
        Move::new(&state.index, &state.moves, from.tool, conversation, from_dir, to_dir)
    }

    pub fn moved(&self, gone: Move) -> std::io::Result<()> {
        let mut state = self.inner.lock();
        state.moves.push(gone);
        moves::save(&self.inner.state_dir, &state.moves)
    }

    /// Journaux d'une conversation sous un compte, sous-agents compris.
    #[must_use]
    pub fn journals(&self, account: &AccountRef, conversation: &str) -> Vec<PathBuf> {
        let state = self.inner.lock();
        let own = state.index.files.iter().filter(|(_, file)| {
            file.tool == account.tool
                && file.config_dir == account.config_dir
                && file.data.conversation_id.as_deref() == Some(conversation)
        });
        own.map(|(path, _)| PathBuf::from(path)).collect()
    }

    #[must_use]
    pub fn usage(
        &self,
        days: u32,
        sessions: &[SessionLink],
        accounts: &[AccountRef],
        projects: &[PathBuf],
    ) -> Usage {
        let days = days.clamp(1, RETENTION_DAYS);
        let now = util::now_ms();
        let today = Timestamp::now().to_zoned_datetime(TimeZone::system()).date();
        let first_day = today.saturating_sub(i64::from(days - 1).days()).to_string();
        let state = self.inner.lock();
        let files = distinct(&state.index);

        let shares = moves::shares(&files, &state.moves);

        let folders = projects::by_folder(accounts, &shares, &first_day);
        let accounts = accounts
            .iter()
            .map(|account| account_usage(account, &state, &shares, &first_day, now))
            .collect();
        let sessions = sessions.iter().map(|link| session_usage(link, &state, &files)).collect();
        let indexing = !self.inner.ready.load(Ordering::Acquire);
        drop((shares, files));
        // Le rattachement lit le disque : hors verrou.
        drop(state);
        let projects = projects::group(folders, projects);
        Usage { days, indexing, accounts, sessions, projects }
    }

    /// Consommation d'un jour (au fuseau du VPS), pour les seuls comptes dont un journal en parle.
    #[must_use]
    pub fn day(&self, accounts: &[AccountRef], day: &str) -> Vec<(String, TokenUsage)> {
        let state = self.inner.lock();
        let files = distinct(&state.index);
        let shares = moves::shares(&files, &state.moves);
        let spent = |account: &AccountRef| {
            let mut total: Option<TokenUsage> = None;
            for share in shares.iter().filter(|share| share.is_of(account)) {
                for (date, tokens) in tokens_since(&share.folders, day) {
                    if date == day {
                        add(total.get_or_insert_default(), tokens);
                    }
                }
            }
            total.map(|total| (account.id.clone(), total))
        };
        accounts.iter().filter_map(spent).collect()
    }

    /// Limites en cours d'un compte, sans recompter sa consommation.
    #[must_use]
    pub fn limits(&self, account: &AccountRef) -> Vec<RateLimit> {
        let state = self.inner.lock();
        let (limits, ..) = limits_of(account, &state, util::now_ms());
        limits.map(|limits| limits.limits).unwrap_or_default()
    }
}

/// Reprend un index d'une version précédente, sans dossiers ou sans relectures : les journaux encore là sont relus, les totaux et les limites de
/// ceux que la CLI a effacés sont conservés.
fn upgrade(index: &mut Index) {
    for file in index.files.values_mut() {
        let days = std::mem::take(&mut file.data.days);
        if !days.is_empty() {
            let last_used_at_ms = file.data.observed_at_ms.unwrap_or(0);
            file.data.folders.insert(String::new(), Folder { days, last_used_at_ms });
        }
        file.cursor = file.cursor.rewound();
    }
    index.version = INDEX_VERSION;
}

fn weight(tokens: &TokenUsage) -> u64 {
    [tokens.input, tokens.cache_read, tokens.cache_write, tokens.output]
        .into_iter()
        .fold(0, u64::saturating_add)
}

fn add(total: &mut TokenUsage, more: &TokenUsage) {
    total.input = total.input.saturating_add(more.input);
    total.cache_read = total.cache_read.saturating_add(more.cache_read);
    total.cache_write = total.cache_write.saturating_add(more.cache_write);
    total.output = total.output.saturating_add(more.output);
}

fn less(total: &TokenUsage, before: &TokenUsage) -> TokenUsage {
    TokenUsage {
        input: total.input.saturating_sub(before.input),
        cache_read: total.cache_read.saturating_sub(before.cache_read),
        cache_write: total.cache_write.saturating_sub(before.cache_write),
        output: total.output.saturating_sub(before.output),
    }
}

/// Les journaux à compter, par nom : parmi les copies d'un même fichier, seule la plus complète.
fn distinct(index: &Index) -> Vec<(&str, &FileState)> {
    let mut best: HashMap<(ToolId, &str, &str), (u64, &FileState)> = HashMap::new();
    for (path, file) in &index.files {
        let name = moves::name(path);
        let conversation = file.data.conversation_id.as_deref().unwrap_or(path);
        let size = tokens_since(&file.data.folders, "")
            .map(|(_, tokens)| weight(tokens))
            .fold(0, u64::saturating_add);
        let entry = best.entry((file.tool, conversation, name)).or_insert((size, file));
        if size > entry.0 {
            *entry = (size, file);
        }
    }
    best.into_iter().map(|((_, _, name), (_, file))| (name, file)).collect()
}

fn account_usage(
    account: &AccountRef,
    state: &State,
    shares: &[Share<'_>],
    first_day: &str,
    now: i64,
) -> AccountUsage {
    let mut daily: BTreeMap<&str, TokenUsage> = BTreeMap::new();
    let mut habits: BTreeMap<&str, Habits> = BTreeMap::new();
    for share in shares.iter().filter(|share| share.is_of(account)) {
        for (date, tokens) in tokens_since(&share.folders, first_day) {
            add(daily.entry(date).or_default(), tokens);
        }
        for (date, more) in share.habits.range(first_day.to_owned()..) {
            habits::add(habits.entry(date).or_default(), more);
        }
    }
    let tokens = (!daily.is_empty()).then(|| {
        daily.values().fold(TokenUsage::default(), |mut total, day| {
            add(&mut total, day);
            total
        })
    });

    let (rate_limits, renewed_minutes, plan) = limits_of(account, state, now);

    AccountUsage {
        account_id: account.id.clone(),
        tool: account.tool,
        tokens,
        daily: daily
            .into_iter()
            .map(|(date, tokens)| DailyUsage {
                date: date.to_owned(),
                tokens,
                habits: habits.remove(date),
            })
            .collect(),
        rate_limits,
        renewed_minutes,
        plan,
    }
}

/// Fenêtres en cours, durées de celles qui sont arrivées à échéance, abonnement.
fn limits_of(
    account: &AccountRef,
    state: &State,
    now: i64,
) -> (Option<RateLimits>, Vec<u32>, Option<String>) {
    match account.tool {
        ToolId::Claude => {
            let (limits, renewed) =
                statusline::account_limits(&state.statusline, &account.config_dir, now);
            (limits, renewed, None)
        }
        ToolId::Codex => {
            match moves::latest_limits(&state.index, &state.moves, &account.config_dir) {
                Some((limits, plan)) => {
                    let (limits, renewed) = current(limits, UsageSource::Transcript, now);
                    (limits, renewed, plan.map(str::to_owned))
                }
                None => (None, Vec::new(), None),
            }
        }
    }
}

/// Sépare les fenêtres en cours de celles déjà réinitialisées.
fn current(limits: &Limits, source: UsageSource, now: i64) -> (Option<RateLimits>, Vec<u32>) {
    let (open, renewed): (Vec<RateLimit>, Vec<RateLimit>) = limits
        .limits
        .iter()
        .cloned()
        .partition(|limit| limit.resets_at_ms.is_none_or(|reset| reset > now));
    let open = (!open.is_empty()).then_some(RateLimits {
        limits: open,
        source,
        observed_at_ms: limits.observed_at_ms,
    });
    (open, renewed.into_iter().map(|limit| limit.window_minutes).collect())
}

fn session_usage(link: &SessionLink, state: &State, files: &[(&str, &FileState)]) -> SessionUsage {
    let mut tokens: Option<TokenUsage> = None;
    let mut model: Option<(i64, &str)> = None;
    let mut observed_at_ms = None;
    let mut last: Option<&habits::Last> = None;
    let own = files
        .iter()
        .map(|(_, file)| file)
        .filter(|file| file.data.conversation_id.as_deref() == Some(&link.conversation_id));
    for file in own {
        for (_, day) in tokens_since(&file.data.folders, "") {
            add(tokens.get_or_insert_default(), day);
        }
        observed_at_ms = observed_at_ms.max(file.data.observed_at_ms);
        last = last.into_iter().chain(&file.data.last).max_by_key(|last| last.at_ms);
        let seen = file.data.observed_at_ms.unwrap_or(0);
        if let Some(name) = &file.data.model
            && model.is_none_or(|(at, _)| seen > at)
        {
            model = Some((seen, name));
        }
    }

    let live = state.statusline.session(&link.conversation_id);
    if let Some(live) = live {
        observed_at_ms = observed_at_ms.max(Some(live.observed_at_ms));
        if let Some(name) = &live.model
            && model.is_none_or(|(at, _)| live.observed_at_ms >= at)
        {
            model = Some((live.observed_at_ms, name));
        }
    }

    SessionUsage {
        session_id: link.session_id.clone(),
        conversation_id: link.conversation_id.clone(),
        tokens,
        model: model.map(|(_, name)| name.to_owned()),
        context_used_percent: live.and_then(|live| live.context_used_percent),
        cost_usd: live.and_then(|live| live.cost_usd),
        context_tokens: last.map(|last| last.context),
        cache_expires_at_ms: last.map(habits::Last::expires_at_ms),
        observed_at_ms,
    }
}
