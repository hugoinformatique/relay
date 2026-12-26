//! Répartition de la consommation par projet, d'après les dossiers de travail des journaux.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use relay_protocol::tools::ToolId;
use relay_protocol::usage::{DailyUsage, ProjectUsage, TokenUsage, ToolUsage};

use super::moves::Share;
use super::{add, weight};
use crate::accounts::AccountRef;
use crate::{git, util};

#[derive(Default)]
pub(super) struct Sum {
    daily: BTreeMap<String, TokenUsage>,
    tools: Vec<ToolUsage>,
    last_used_at_ms: i64,
}

impl Sum {
    fn add_tool(&mut self, tool: ToolId, tokens: &TokenUsage) {
        match self.tools.iter_mut().find(|known| known.tool == tool) {
            Some(known) => add(&mut known.tokens, tokens),
            None => self.tools.push(ToolUsage { tool, tokens: tokens.clone() }),
        }
    }

    fn merge(&mut self, other: Self) {
        for (date, tokens) in other.daily {
            add(self.daily.entry(date).or_default(), &tokens);
        }
        for used in other.tools {
            self.add_tool(used.tool, &used.tokens);
        }
        self.last_used_at_ms = self.last_used_at_ms.max(other.last_used_at_ms);
    }
}

/// Additionne par dossier les journaux des comptes connus, comme le font les totaux par compte.
pub(super) fn by_folder(
    accounts: &[AccountRef],
    shares: &[Share<'_>],
    first_day: &str,
) -> HashMap<String, Sum> {
    let mut folders: HashMap<String, Sum> = HashMap::new();
    for account in accounts {
        for share in shares.iter().filter(|share| share.is_of(account)) {
            for (path, folder) in &*share.folders {
                for (date, tokens) in folder.days.range(first_day.to_owned()..) {
                    let sum = folders.entry(path.clone()).or_default();
                    add(sum.daily.entry(date.clone()).or_default(), tokens);
                    sum.add_tool(share.tool, tokens);
                    sum.last_used_at_ms = sum.last_used_at_ms.max(folder.last_used_at_ms);
                }
            }
        }
    }
    folders
}

fn real(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

/// Les projets connus, avec leur chemin réel.
pub(crate) fn known(projects: &[PathBuf]) -> Vec<(PathBuf, &PathBuf)> {
    projects.iter().map(|path| (real(path), path)).collect()
}

/// Projet connu d'un dossier de travail. Un worktree lié revient à son dépôt, même rangé dans un
/// autre projet.
pub(crate) fn locate(known: &[(PathBuf, &PathBuf)], folder: &Path) -> Option<usize> {
    let folder = real(folder);
    git::in_main_worktree(&folder)
        .and_then(|main| containing(known, &main))
        .or_else(|| containing(known, &folder))
}

/// Le projet le plus profond qui contient le dossier.
fn containing(projects: &[(PathBuf, &PathBuf)], folder: &Path) -> Option<usize> {
    projects
        .iter()
        .enumerate()
        .filter(|(_, (real, shown))| folder.starts_with(real) || folder.starts_with(shown))
        .max_by_key(|(_, (real, _))| real.components().count())
        .map(|(index, _)| index)
}

/// Rattache chaque dossier à un projet connu ; le reste va dans une entrée sans projet.
pub(super) fn group(folders: HashMap<String, Sum>, projects: &[PathBuf]) -> Vec<ProjectUsage> {
    let known = self::known(projects);
    let mut sums: BTreeMap<Option<usize>, Sum> = BTreeMap::new();
    for (folder, sum) in folders {
        let project = (!folder.is_empty()).then(|| locate(&known, Path::new(&folder))).flatten();
        sums.entry(project).or_default().merge(sum);
    }

    let mut usage: Vec<ProjectUsage> = sums
        .into_iter()
        .map(|(project, mut sum)| {
            let path = project.map(|index| known[index].1);
            let mut tokens = TokenUsage::default();
            sum.daily.values().for_each(|day| add(&mut tokens, day));
            sum.tools.sort_by_key(|used| std::cmp::Reverse(weight(&used.tokens)));
            ProjectUsage {
                project_id: path.map(|path| util::path_id(path)),
                name: path
                    .and_then(|path| path.file_name())
                    .map(|name| name.to_string_lossy().into_owned()),
                tokens,
                daily: sum
                    .daily
                    .into_iter()
                    .map(|(date, tokens)| DailyUsage { date, tokens, habits: None })
                    .collect(),
                tools: sum.tools,
                last_used_at_ms: (sum.last_used_at_ms > 0).then_some(sum.last_used_at_ms),
            }
        })
        .collect();
    usage.sort_by(|a, b| {
        weight(&b.tokens).cmp(&weight(&a.tokens)).then_with(|| a.name.cmp(&b.name))
    });
    usage
}
