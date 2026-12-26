//! Recherche dans toutes les conversations. Chaque ligne est d'abord repliée telle quelle ; seules
//! celles qui contiennent un des mots sont analysées.

use std::collections::HashMap;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use relay_protocol::history::{FoundConversation, SearchHit, SearchResults, Speaker};
use relay_protocol::tools::ToolId;

use super::fold::{Folded, fold, fold_json};
use super::{
    Conversation, NAME_LENGTH, Title, claude_folder, codex_titles, each_line, excerpt, kind, list,
    may_speak, message,
};
use crate::accounts::AccountRef;
use crate::app::App;
use crate::error::{ApiError, ApiResult};
use crate::usage::{known, locate};

const BUDGET: Duration = Duration::from_secs(3);
const DEFAULT_LIMIT: u32 = 30;
const MAX_LIMIT: u32 = 100;
const MIN_QUERY: usize = 2;
const MAX_QUERY: usize = 200;
/// Phrases montrées par conversation.
const HITS: usize = 3;
/// Caractères gardés de part et d'autre du mot trouvé.
const AROUND: usize = 80;

/// Les mots cherchés, repliés.
pub(super) fn words(query: &str) -> ApiResult<Vec<String>> {
    if query.chars().count() > MAX_QUERY {
        return Err(ApiError::invalid("query_too_long", "the search is limited to 200 characters"));
    }
    let mut words: Vec<String> = query.split_whitespace().map(fold).collect();
    words.retain(|word| !word.is_empty());
    words.sort();
    words.dedup();
    if words.iter().map(|word| word.chars().count()).sum::<usize>() < MIN_QUERY {
        return Err(ApiError::invalid("query_too_short", "type at least two characters"));
    }
    Ok(words)
}

/// Ce qu'une recherche s'autorise.
pub(super) struct Bounds<'a> {
    pub(super) limit: usize,
    pub(super) deadline: Instant,
    /// Levé quand une nouvelle recherche remplace celle-ci.
    pub(super) stop: &'a AtomicBool,
}

impl Bounds<'_> {
    fn over(&self) -> bool {
        self.stop.load(Ordering::Relaxed) || Instant::now() >= self.deadline
    }
}

pub(super) struct Found {
    pub(super) conversation: Conversation,
    /// Titre connu de l'outil, à défaut le début de la première demande.
    pub(super) name: Option<String>,
    pub(super) folder: Option<String>,
    pub(super) last_at_ms: Option<i64>,
    pub(super) hits: Vec<SearchHit>,
    pub(super) hits_total: u32,
}

/// Les conversations qui contiennent tous les mots, et s'il en reste qui n'ont pas été lues.
pub(super) fn scan(
    accounts: &[AccountRef],
    words: &[String],
    bounds: &Bounds<'_>,
) -> (Vec<Found>, bool) {
    let titles = codex_titles(accounts);
    let mut found = Vec::new();
    let mut partial = false;
    let mut buffer = String::new();
    for conversation in list(accounts) {
        if found.len() >= bounds.limit || bounds.over() {
            partial = true;
            break;
        }
        let (one, cut) = read(conversation, words, bounds, &titles, &mut buffer);
        found.extend(one);
        partial |= cut;
    }
    found.sort_by_key(|one| std::cmp::Reverse(one.last_at_ms));
    (found, partial)
}

/// Lit une conversation. Le booléen dit que le temps a manqué avant la fin.
fn read(
    conversation: Conversation,
    words: &[String],
    bounds: &Bounds<'_>,
    titles: &HashMap<String, String>,
    buffer: &mut String,
) -> (Option<Found>, bool) {
    let tool = conversation.tool;
    let mut present = vec![false; words.len()];
    let mut hits: Vec<SearchHit> = Vec::new();
    let mut total = 0_u32;
    let mut folder = conversation.folder.clone();
    let mut title = Title::default();
    let mut first = None;
    let mut last = String::new();
    let mut lines = 0_u32;
    let mut cut = false;
    let read = each_line(&conversation.journal, |line| {
        lines = lines.wrapping_add(1);
        if lines.is_multiple_of(64) && bounds.over() {
            cut = true;
            return ControlFlow::Break(());
        }
        if tool == ToolId::Claude {
            folder = folder.take().or_else(|| claude_folder(line));
            title.read(line);
        }
        if !may_speak(tool, line) {
            return ControlFlow::Continue(());
        }
        if let Some(at) = timestamp(line) {
            last.clear();
            last.push_str(at);
        }
        fold_json(line, buffer);
        let wanted = words.iter().any(|word| buffer.contains(word.as_str()));
        if !wanted && first.is_some() {
            return ControlFlow::Continue(());
        }
        let Some(said) = message(tool, line) else { return ControlFlow::Continue(()) };
        if first.is_none() && said.speaker == Speaker::User {
            first = excerpt(&said.text, NAME_LENGTH);
        }
        if wanted {
            let (mut more, count) = passages(&said.text, words, &mut present);
            total = total.saturating_add(count);
            for hit in &mut more {
                (hit.speaker, hit.at_ms) = (said.speaker, said.at_ms);
            }
            // Les messages les plus récents d'abord.
            more.append(&mut hits);
            more.truncate(HITS);
            hits = more;
        }
        ControlFlow::Continue(())
    });
    if read.is_err() || !present.iter().all(|seen| *seen) {
        return (None, cut);
    }
    let name = title.take().or_else(|| titles.get(&conversation.id).cloned()).or(first);
    let last_at_ms = last.parse::<jiff::Timestamp>().ok().map(jiff::Timestamp::as_millisecond);
    let found = Found { conversation, name, folder, last_at_ms, hits, hits_total: total };
    (Some(found), cut)
}

/// L'heure d'une ligne, sans l'analyser.
fn timestamp(line: &str) -> Option<&str> {
    let (_, rest) = line.rsplit_once("\"timestamp\":\"")?;
    rest.split_once('"').map(|(at, _)| at)
}

/// Les passages d'un message qui contiennent un des mots, `HITS` au plus, et leur nombre. Coche les
/// mots présents.
pub(super) fn passages(
    text: &str,
    words: &[String],
    present: &mut [bool],
) -> (Vec<SearchHit>, u32) {
    let folded = Folded::new(text);
    let mut next: Vec<Option<usize>> = words.iter().map(|word| folded.text.find(word)).collect();
    for (seen, at) in present.iter_mut().zip(&next) {
        *seen |= at.is_some();
    }
    let (mut hits, mut total, mut from) = (Vec::new(), 0_u32, 0);
    loop {
        for (word, at) in words.iter().zip(&mut next) {
            if at.is_some_and(|at| at < from) {
                *at = folded.text[from..].find(word).map(|found| from + found);
            }
        }
        // La première occurrence ; à égalité, le mot le plus long.
        let first = words.iter().zip(&next).filter_map(|(word, at)| Some(((*at)?, word.len())));
        let Some((at, length)) = first.min_by_key(|(at, length)| (*at, usize::MAX - length)) else {
            return (hits, total);
        };
        let (start, end) = folded.original(at, at + length);
        let (left, right) = (left(text, start), right(text, end));
        total = total.saturating_add(1);
        if hits.len() < HITS {
            hits.push(SearchHit {
                speaker: Speaker::User,
                at_ms: None,
                before: one_line(&text[left..start]).trim_start().to_owned(),
                matched: one_line(&text[start..end]),
                // Un extrait coupé se voit : sans cela, on le lirait comme la fin de la phrase.
                after: one_line(&text[end..right]).trim_end().to_owned()
                    + if text[right..].trim().is_empty() { "" } else { "…" },
            });
        }
        // Le passage suivant commence après celui-ci.
        from = folded.after(right).max(at + length);
    }
}

/// Début du contexte : `AROUND` caractères avant, sans commencer au milieu d'un mot.
fn left(text: &str, start: usize) -> usize {
    let Some((at, _)) = text[..start].char_indices().rev().nth(AROUND - 1) else { return 0 };
    if text[..at].ends_with(char::is_whitespace) {
        return at;
    }
    text[at..start].find(char::is_whitespace).map_or(at, |space| at + space)
}

/// Fin du contexte : `AROUND` caractères après, sans finir au milieu d'un mot.
fn right(text: &str, end: usize) -> usize {
    let Some((offset, next)) = text[end..].char_indices().nth(AROUND) else { return text.len() };
    let limit = end + offset;
    if next.is_whitespace() {
        return limit;
    }
    text[end..limit].rfind(char::is_whitespace).map_or(limit, |space| end + space)
}

/// Sur une seule ligne, en gardant les espaces des bords : les trois morceaux se lisent à la suite.
fn one_line(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if !c.is_whitespace() {
            out.push(c);
        } else if !out.ends_with(' ') {
            out.push(' ');
        }
    }
    out
}

/// `GET /v1/search`.
pub async fn search(
    app: &App,
    device: Option<String>,
    query: &str,
    limit: Option<u32>,
) -> ApiResult<SearchResults> {
    let words = words(query)?;
    let limit = limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT) as usize;
    let stop = app.history.replace_search(device);
    let accounts = app.accounts();
    let projects = app.known_projects().await;
    let task = tokio::task::spawn_blocking(move || {
        let bounds = Bounds { limit, deadline: Instant::now() + BUDGET, stop: &stop };
        let (found, partial) = scan(&accounts, &words, &bounds);
        let known = known(&projects);
        let project = |folder: &Option<String>| {
            let index = locate(&known, Path::new(folder.as_deref()?))?;
            Some(PathBuf::clone(known[index].1).to_string_lossy().into_owned())
        };
        let located = found.into_iter().map(|one| (project(&one.folder), one)).collect::<Vec<_>>();
        (located, partial)
    });
    let (found, partial) =
        task.await.map_err(|error| ApiError::internal("the search failed", error))?;
    let conversations = found
        .into_iter()
        .map(|(project_path, one)| {
            let kind = kind(one.conversation.tool);
            let session = app.sessions.on_conversation(kind, &one.conversation.id);
            let session = session.map(|(session, _)| session);
            FoundConversation {
                kind,
                account_id: Some(one.conversation.account.id),
                name: session.as_ref().map(|session| session.name.clone()).or(one.name),
                project_path: project_path
                    .or_else(|| session.as_ref().and_then(|session| session.project_path.clone())),
                session_id: session.map(|session| session.id),
                conversation_id: one.conversation.id,
                folder: one.folder,
                last_at_ms: one.last_at_ms,
                hits: one.hits,
                hits_total: one.hits_total,
            }
        })
        .collect();
    Ok(SearchResults { conversations, partial })
}
