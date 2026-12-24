//! Conversations passées d'un compte à un autre. Leur journal a été recopié : sans cette note, tout ce
//! qu'il contient serait compté au dernier compte, et ses limites passeraient pour les siennes.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use relay_protocol::tools::ToolId;
use relay_protocol::usage::Habits;
use serde::{Deserialize, Serialize};

use super::{FileState, Folder, Index, Limits, habits, less, weight};
use crate::accounts::AccountRef;
use crate::util;

const FILE: &str = "moves.json";

type Folders = BTreeMap<String, Folder>;
type Days = BTreeMap<String, Habits>;

/// Ce qu'un journal contenait au moment du passage.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Counted {
    folders: Folders,
    habits: Days,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Move {
    tool: ToolId,
    conversation_id: String,
    from: PathBuf,
    to: PathBuf,
    at_ms: i64,
    /// Par nom de journal : la conversation, et ses sous-agents.
    counted: BTreeMap<String, Counted>,
    /// Dernières limites de l'ancien compte lues dans ce journal, qu'un retour écraserait.
    #[serde(default)]
    limits: Option<Limits>,
    #[serde(default)]
    plan: Option<String>,
}

/// La part d'un journal qui revient à un compte.
pub(super) struct Share<'a> {
    pub(super) tool: ToolId,
    pub(super) config_dir: &'a Path,
    pub(super) folders: Cow<'a, Folders>,
    pub(super) habits: Cow<'a, Days>,
}

impl Share<'_> {
    pub(super) fn is_of(&self, account: &AccountRef) -> bool {
        self.tool == account.tool && self.config_dir == account.config_dir
    }
}

pub(super) fn load(state_dir: &Path) -> Vec<Move> {
    util::read_json(&state_dir.join(FILE)).ok().flatten().unwrap_or_default()
}

pub(super) fn save(state_dir: &Path, moves: &[Move]) -> std::io::Result<()> {
    util::write_json(&state_dir.join(FILE), &moves)
}

pub(super) fn name(path: &str) -> &str {
    Path::new(path).file_name().and_then(|name| name.to_str()).unwrap_or(path)
}

impl Move {
    /// L'état d'une conversation au moment de la quitter.
    pub(super) fn new(
        index: &Index,
        moves: &[Self],
        tool: ToolId,
        conversation: &str,
        from: &Path,
        to: &Path,
    ) -> Self {
        let own = index.files.iter().filter(|(_, file)| {
            file.tool == tool
                && file.config_dir == from
                && file.data.conversation_id.as_deref() == Some(conversation)
        });
        let mut counted = BTreeMap::new();
        let mut last: Option<(&Limits, &FileState)> = None;
        for (path, file) in own {
            let data = &file.data;
            let (folders, habits) = (data.folders.clone(), data.habits.clone());
            counted.insert(name(path).to_owned(), Counted { folders, habits });
            if let Some(limits) = own_limits(file, moves)
                && last.is_none_or(|(known, _)| limits.observed_at_ms > known.observed_at_ms)
            {
                last = Some((limits, file));
            }
        }
        Self {
            tool,
            conversation_id: conversation.to_owned(),
            from: from.to_owned(),
            to: to.to_owned(),
            at_ms: util::now_ms(),
            counted,
            limits: last.map(|(limits, _)| limits.clone()),
            plan: last.and_then(|(_, file)| file.data.plan.clone()),
        }
    }

    pub(super) fn at_ms(&self) -> i64 {
        self.at_ms
    }

    fn concerns(&self, file: &FileState) -> bool {
        self.tool == file.tool
            && Some(&*self.conversation_id) == file.data.conversation_id.as_deref()
    }
}

/// Les limites lues dans un journal, si elles sont bien celles du compte où il se trouve.
fn own_limits<'a>(file: &'a FileState, moves: &[Move]) -> Option<&'a Limits> {
    let limits = file.data.limits.as_ref()?;
    let copied = moves.iter().any(|gone| {
        gone.concerns(file) && gone.to == file.config_dir && limits.observed_at_ms <= gone.at_ms
    });
    (!copied).then_some(limits)
}

/// Dernières limites et dernier abonnement Codex connus d'un compte.
pub(super) fn latest_limits<'a>(
    index: &'a Index,
    moves: &'a [Move],
    config_dir: &Path,
) -> Option<(&'a Limits, Option<&'a str>)> {
    let read = index
        .files
        .values()
        .filter(|file| file.tool == ToolId::Codex && file.config_dir == config_dir)
        .filter_map(|file| Some((own_limits(file, moves)?, file.data.plan.as_deref())));
    let left = moves
        .iter()
        .filter(|gone| gone.tool == ToolId::Codex && gone.from == config_dir)
        .filter_map(|gone| Some((gone.limits.as_ref()?, gone.plan.as_deref())));
    read.chain(left).max_by_key(|(limits, _)| limits.observed_at_ms)
}

/// Répartit chaque journal entre les comptes où sa conversation s'est déroulée.
pub(super) fn shares<'a>(files: &[(&'a str, &'a FileState)], moves: &'a [Move]) -> Vec<Share<'a>> {
    let mut shares = Vec::with_capacity(files.len());
    for &(name, file) in files {
        let (tool, data) = (file.tool, &file.data);
        // Du plus ancien au plus récent : ils sont notés dans cet ordre.
        let gone = moves.iter().filter(|gone| gone.concerns(file));
        let mut before: Option<(&Move, &Counted)> = None;
        for (gone, counted) in gone.filter_map(|gone| Some((gone, gone.counted.get(name)?))) {
            shares.push(Share {
                tool,
                config_dir: &gone.from,
                folders: Cow::Owned(folders_since(&counted.folders, before.map(|(_, old)| old))),
                habits: Cow::Owned(habits_since(&counted.habits, before.map(|(_, old)| old))),
            });
            before = Some((gone, counted));
        }
        shares.push(match before {
            None => Share {
                tool,
                config_dir: &file.config_dir,
                folders: Cow::Borrowed(&data.folders),
                habits: Cow::Borrowed(&data.habits),
            },
            Some((gone, counted)) => Share {
                tool,
                config_dir: &gone.to,
                folders: Cow::Owned(folders_since(&data.folders, Some(counted))),
                habits: Cow::Owned(habits_since(&data.habits, Some(counted))),
            },
        });
    }
    shares
}

fn folders_since(now: &Folders, before: Option<&Counted>) -> Folders {
    let mut folders = now.clone();
    let Some(before) = before else { return folders };
    for (path, folder) in &mut folders {
        let Some(old) = before.folders.get(path) else { continue };
        for (day, tokens) in &mut folder.days {
            if let Some(old) = old.days.get(day) {
                *tokens = less(tokens, old);
            }
        }
        folder.days.retain(|_, tokens| weight(tokens) > 0);
    }
    folders.retain(|_, folder| !folder.days.is_empty());
    folders
}

fn habits_since(now: &Days, before: Option<&Counted>) -> Days {
    let mut days = now.clone();
    let Some(before) = before else { return days };
    for (day, habits) in &mut days {
        if let Some(old) = before.habits.get(day) {
            *habits = habits::less(habits, old);
        }
    }
    days.retain(|_, habits| habits.replies > 0);
    days
}
