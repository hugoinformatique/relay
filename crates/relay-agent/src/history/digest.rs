//! Résumé d'une journée, au fuseau de l'appareil.

use std::collections::{BTreeMap, HashMap};
use std::ops::ControlFlow;
use std::path::PathBuf;

use futures_util::stream::{self, StreamExt};
use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan};
use relay_protocol::history::{
    Digest, DigestAccount, DigestConversation, DigestProject, DigestState, Speaker,
};
use relay_protocol::sessions::Session;
use relay_protocol::tools::ToolId;

use super::{
    Conversation, NAME_LENGTH, Title, claude_folder, codex_titles, each_line, excerpt, kind, list,
    may_speak, message,
};
use crate::accounts::AccountRef;
use crate::app::App;
use crate::error::{ApiError, ApiResult};
use crate::git;
use crate::usage::{known, locate};

/// Début d'une demande ou d'une réponse.
const EXCERPT: usize = 300;
const MAX_COMMITS: u32 = 50;
const GIT_AT_ONCE: usize = 8;

/// Une journée : ses bornes, qui ne sont pas toujours à vingt-quatre heures l'une de l'autre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Day {
    pub(super) name: String,
    pub(super) start_ms: i64,
    /// Exclue.
    pub(super) end_ms: i64,
}

impl Day {
    pub(super) fn new(day: Option<&str>, timezone: &str) -> ApiResult<Self> {
        let zone = TimeZone::get(timezone)
            .map_err(|_| ApiError::invalid("invalid_timezone", "unknown time zone"))?;
        let invalid = || ApiError::invalid("invalid_day", "the day must be written YYYY-MM-DD");
        let date: Date = match day {
            Some(day) => day.parse().ok().filter(|date: &Date| date.to_string() == day),
            None => Some(Timestamp::now().to_zoned_datetime(zone.clone()).date()),
        }
        .ok_or_else(invalid)?;
        // Minuit peut ne pas exister : la journée commence alors à la première heure qui existe.
        let start = |date: Date| {
            date.to_zoned_datetime(zone.clone()).map(|at| at.timestamp().as_millisecond())
        };
        let next = date.checked_add(1.day()).map_err(|_| invalid())?;
        Ok(Self {
            name: date.to_string(),
            start_ms: start(date).map_err(|_| invalid())?,
            end_ms: start(next).map_err(|_| invalid())?,
        })
    }

    fn holds(&self, at_ms: i64) -> bool {
        (self.start_ms..self.end_ms).contains(&at_ms)
    }

    /// Les dates universelles que la journée touche, telles que les journaux les écrivent.
    fn marks(&self) -> Vec<String> {
        let date = |ms: i64| {
            let at = Timestamp::from_millisecond(ms).ok()?;
            Some(format!("\"timestamp\":\"{}T", at.to_zoned_datetime(TimeZone::UTC).date()))
        };
        let mut marks: Vec<String> =
            [self.start_ms, self.end_ms - 1].into_iter().filter_map(date).collect();
        marks.dedup();
        marks
    }
}

/// Ce qu'une conversation a fait dans la journée.
pub(super) struct Activity {
    pub(super) conversation: Conversation,
    pub(super) name: Option<String>,
    pub(super) folder: Option<String>,
    pub(super) requests: u32,
    pub(super) asked: Option<String>,
    pub(super) answered: Option<String>,
    pub(super) last_at_ms: i64,
}

/// Les conversations où quelque chose a été écrit ce jour-là.
pub(super) fn scan(accounts: &[AccountRef], day: &Day) -> Vec<Activity> {
    let titles = codex_titles(accounts);
    let marks = day.marks();
    let conversations = list(accounts).into_iter();
    // Un journal que rien n'a touché depuis le début du jour n'en dit rien.
    conversations
        .filter(|one| one.modified_ms >= day.start_ms)
        .filter_map(|one| activity(one, day, &marks, &titles))
        .collect()
}

fn activity(
    conversation: Conversation,
    day: &Day,
    marks: &[String],
    titles: &HashMap<String, String>,
) -> Option<Activity> {
    let tool = conversation.tool;
    let mut folder = conversation.folder.clone();
    let mut title = Title::default();
    let mut first = None;
    let (mut requests, mut asked, mut answered, mut last_at) = (0_u32, None, None, None);
    each_line(&conversation.journal, |line| {
        if tool == ToolId::Claude {
            folder = folder.take().or_else(|| claude_folder(line));
            title.read(line);
        }
        let today = marks.iter().any(|mark| line.contains(mark.as_str()));
        if !may_speak(tool, line) || !(today || first.is_none()) {
            return ControlFlow::Continue(());
        }
        let Some(said) = message(tool, line) else { return ControlFlow::Continue(()) };
        if first.is_none() && said.speaker == Speaker::User {
            first = excerpt(&said.text, NAME_LENGTH);
        }
        let Some(at) = said.at_ms.filter(|at| day.holds(*at)) else {
            return ControlFlow::Continue(());
        };
        last_at = last_at.max(Some(at));
        match said.speaker {
            Speaker::User => {
                requests = requests.saturating_add(1);
                asked = excerpt(&said.text, EXCERPT);
            }
            // Une réponse faite de code seul ne remplace pas la précédente.
            Speaker::Assistant => answered = excerpt(&said.text, EXCERPT).or(answered.take()),
        }
        ControlFlow::Continue(())
    })
    .ok()?;
    let name = title.take().or_else(|| titles.get(&conversation.id).cloned()).or(first);
    Some(Activity { last_at_ms: last_at?, conversation, name, folder, requests, asked, answered })
}

fn state(session: Option<&Session>) -> DigestState {
    match session {
        Some(session) if session.waiting => DigestState::Waiting,
        Some(session) if session.limited => DigestState::Limited,
        Some(session) if session.working == Some(true) => DigestState::Working,
        _ => DigestState::Done,
    }
}

/// `GET /v1/digest`.
pub async fn digest(app: &App, day: Option<&str>, timezone: &str) -> ApiResult<Digest> {
    let day = Day::new(day, timezone)?;
    app.refresh_usage().await;
    let accounts = app.accounts();
    let spent = app.usage.day(&accounts, &day.name);
    let mut projects = app.known_projects().await;
    projects.sort();

    let (wanted, searched) = (day.clone(), accounts);
    let activities = tokio::task::spawn_blocking(move || scan(&searched, &wanted))
        .await
        .map_err(|error| ApiError::internal("the digest failed", error))?;

    let listed: Vec<(PathBuf, DigestConversation)> = activities
        .into_iter()
        .map(|one| {
            let kind = kind(one.conversation.tool);
            let session = app.sessions.on_conversation(kind, &one.conversation.id);
            let session = session.map(|(session, _)| session);
            // Une copie disparue se retrouve par le projet noté à l'ouverture de la session.
            let folder = session.as_ref().and_then(|session| session.project_path.clone());
            let folder = folder.or(one.folder).unwrap_or_default();
            let conversation = DigestConversation {
                kind,
                account_id: Some(one.conversation.account.id),
                name: session.as_ref().map(|session| session.name.clone()).or(one.name),
                state: state(session.as_ref()),
                session_id: session.map(|session| session.id),
                conversation_id: one.conversation.id,
                requests: one.requests,
                asked: one.asked,
                answered: one.answered,
                last_at_ms: Some(one.last_at_ms),
            };
            (PathBuf::from(folder), conversation)
        })
        .collect();

    let known = known(&projects);
    let mut grouped: BTreeMap<usize, (Vec<DigestConversation>, i64)> = BTreeMap::new();
    let mut elsewhere = Vec::new();
    for (folder, conversation) in listed {
        let index = (!folder.as_os_str().is_empty()).then(|| locate(&known, &folder)).flatten();
        match index {
            Some(index) => {
                let (conversations, last) = grouped.entry(index).or_default();
                *last = (*last).max(conversation.last_at_ms.unwrap_or_default());
                conversations.push(conversation);
            }
            None => elsewhere.push(conversation),
        }
    }

    // Les commits d'une copie sont déjà ceux de son dépôt.
    let repositories = (0..known.len()).filter(|index| {
        let main = git::in_main_worktree(known[*index].1);
        main.is_none_or(|main| !projects.contains(&main))
    });
    // `--until` comprend la seconde donnée.
    let (since, until) = (day.start_ms / 1000, day.end_ms / 1000 - 1);
    let paths: Vec<(usize, PathBuf)> =
        repositories.map(|index| (index, known[index].1.clone())).collect();
    let commits: Vec<_> = stream::iter(paths)
        .map(|(index, path)| async move {
            (index, git::commits_between(&path, since, until, MAX_COMMITS).await)
        })
        .buffer_unordered(GIT_AT_ONCE)
        .collect()
        .await;
    let mut commits: HashMap<usize, _> = commits.into_iter().collect();
    for (index, (found, _)) in &commits {
        if let Some(newest) = found.iter().map(|commit| commit.committed_at_ms).max() {
            let (_, last) = grouped.entry(*index).or_default();
            *last = (*last).max(newest);
        }
    }

    let mut touched: Vec<_> = grouped.into_iter().collect();
    touched.sort_by_key(|(_, (_, last))| std::cmp::Reverse(*last));
    let projects = touched
        .into_iter()
        .map(|(index, (mut conversations, _))| {
            conversations.sort_by_key(|one| std::cmp::Reverse(one.last_at_ms));
            let path = known[index].1;
            let (commits, commits_total) = commits.remove(&index).unwrap_or_default();
            DigestProject {
                name: path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
                path: path.to_string_lossy().into_owned(),
                conversations,
                commits,
                commits_total,
            }
        })
        .collect();
    elsewhere.sort_by_key(|one| std::cmp::Reverse(one.last_at_ms));
    Ok(Digest {
        day: day.name,
        projects,
        elsewhere,
        // Les tâches programmées ont leur propre module : le raccord se fait à l'assemblage.
        routines: Vec::new(),
        accounts: spent
            .into_iter()
            .map(|(account_id, usage)| DigestAccount { account_id, usage })
            .collect(),
    })
}
