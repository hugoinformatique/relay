//! Passage d'une conversation d'un compte à un autre du même outil : son journal est recopié là où
//! l'outil le cherchera. L'original reste en place, et rien d'autre du compte n'est lu ni copié.

use std::fs::{DirBuilder, File, Metadata};
use std::io::{self, BufReader, Read};
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::path::{Path, PathBuf};

use relay_protocol::tools::ToolId;

use crate::chat::{claude, codex::bridge};

/// Profondeur des dossiers qui accompagnent une conversation.
const MAX_DEPTH: u8 = 8;

#[derive(Debug)]
pub enum Failure {
    /// L'autre compte a une suite que celui-ci n'a pas : l'écraser la perdrait.
    Diverged,
    Io(io::Error),
}

impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// Journal principal d'une conversation, s'il existe : sans message, il n'y en a pas.
#[must_use]
pub fn journal(tool: ToolId, config_dir: &Path, id: &str) -> Option<PathBuf> {
    match tool {
        ToolId::Claude => claude::transcript(config_dir, id),
        ToolId::Codex => bridge::journal(config_dir, id),
    }
}

/// Recopie une conversation. `others` : ses autres journaux connus, ceux des sous-agents de Codex.
pub fn copy(
    tool: ToolId,
    id: &str,
    from: &Path,
    to: &Path,
    others: &[PathBuf],
) -> Result<(), Failure> {
    let Some(journal) = journal(tool, from, id) else { return Ok(()) };
    let target = moved(&journal, from, to)?;
    if same(&journal, &target) {
        // Les deux comptes partagent déjà leurs conversations.
        return Ok(());
    }
    if target.exists() && !continues(&journal, &target)? {
        return Err(Failure::Diverged);
    }

    // Le journal principal vient en dernier : tant qu'il manque, l'autre compte ignore la
    // conversation. Ce qui l'accompagne y est au plus aussi récent qu'ici.
    match tool {
        ToolId::Claude => {
            let companions = [
                journal.with_extension(""),
                from.join("file-history").join(id),
                from.join("tasks").join(id),
            ];
            for companion in companions {
                tree(&companion, &moved(&companion, from, to)?, MAX_DEPTH)?;
            }
        }
        ToolId::Codex => {
            for other in others.iter().filter(|other| **other != journal) {
                file(other, &moved(other, from, to)?)?;
            }
        }
    }
    file(&journal, &target)?;
    Ok(())
}

/// Le même chemin, sous l'autre compte.
fn moved(path: &Path, from: &Path, to: &Path) -> io::Result<PathBuf> {
    path.strip_prefix(from).map(|rest| to.join(rest)).map_err(io::Error::other)
}

fn same(left: &Path, right: &Path) -> bool {
    let identity = |data: Metadata| (data.dev(), data.ino());
    let read = |path: &Path| std::fs::metadata(path).ok().map(identity);
    read(left).is_some_and(|left| read(right) == Some(left))
}

/// `journal` commence par tout ce que contient `older`.
fn continues(journal: &Path, older: &Path) -> io::Result<bool> {
    let (journal, older) = (File::open(journal)?, File::open(older)?);
    if older.metadata()?.len() > journal.metadata()?.len() {
        return Ok(false);
    }
    let mut journal = BufReader::new(journal);
    let mut older = BufReader::new(older);
    let (mut left, mut right) = (vec![0; 64 * 1024], vec![0; 64 * 1024]);
    loop {
        let read = older.read(&mut right)?;
        if read == 0 {
            return Ok(true);
        }
        journal.read_exact(&mut left[..read])?;
        if left[..read] != right[..read] {
            return Ok(false);
        }
    }
}

fn tree(source: &Path, target: &Path, depth: u8) -> io::Result<()> {
    let entries = match std::fs::read_dir(source) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    for entry in entries {
        let entry = entry?;
        // Un lien symbolique n'est ni suivi ni recopié : il pourrait mener hors de la conversation.
        let kind = entry.file_type()?;
        let target = target.join(entry.file_name());
        if kind.is_dir() && depth > 0 {
            tree(&entry.path(), &target, depth - 1)?;
        } else if kind.is_file() {
            file(&entry.path(), &target)?;
        }
    }
    Ok(())
}

/// Copie avec les mêmes droits. L'outil ne voit jamais un fichier à moitié écrit.
fn file(source: &Path, target: &Path) -> io::Result<()> {
    if same(source, target) {
        return Ok(());
    }
    let (Some(parent), Some(name)) = (target.parent(), target.file_name()) else {
        return Err(io::ErrorKind::InvalidInput.into());
    };
    DirBuilder::new().recursive(true).mode(0o700).create(parent)?;
    let partial = parent.join(format!(".{}.relay", name.to_string_lossy()));
    let copied = std::fs::copy(source, &partial).and_then(|_| std::fs::rename(&partial, target));
    if copied.is_err() {
        let _ = std::fs::remove_file(&partial);
    }
    copied
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    const ID: &str = "736bb687-4510-4d13-9e3c-17acdf92473e";

    struct Accounts {
        _root: tempfile::TempDir,
        from: PathBuf,
        to: PathBuf,
    }

    fn accounts() -> Accounts {
        let root = tempfile::tempdir().unwrap();
        let (from, to) = (root.path().join("un"), root.path().join("deux"));
        for dir in [&from, &to] {
            std::fs::create_dir(dir).unwrap();
        }
        Accounts { _root: root, from, to }
    }

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn read(path: &Path) -> String {
        std::fs::read_to_string(path).unwrap()
    }

    fn claude(accounts: &Accounts) -> Result<(), Failure> {
        copy(ToolId::Claude, ID, &accounts.from, &accounts.to, &[])
    }

    #[test]
    fn a_claude_conversation_goes_with_its_files_and_nothing_else() {
        let a = accounts();
        let journal = format!("projects/-p/{ID}.jsonl");
        write(&a.from.join(&journal), "un\ndeux\n");
        std::fs::set_permissions(a.from.join(&journal), PermissionsExt::from_mode(0o600)).unwrap();
        write(&a.from.join(format!("projects/-p/{ID}/subagents/agent-1.jsonl")), "agent");
        write(&a.from.join(format!("file-history/{ID}/a@v1")), "avant");
        write(&a.from.join(format!("tasks/{ID}/1.json")), "{}");
        write(&a.from.join("projects/-p/autre.jsonl"), "autre");
        write(&a.from.join(".credentials.json"), "secret");
        let outside = a.from.join("dehors");
        write(&outside, "dehors");
        std::os::unix::fs::symlink(&outside, a.from.join(format!("projects/-p/{ID}/lien")))
            .unwrap();

        claude(&a).unwrap();
        assert_eq!(read(&a.to.join(&journal)), "un\ndeux\n");
        let mode = std::fs::metadata(a.to.join(&journal)).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        assert_eq!(read(&a.to.join(format!("projects/-p/{ID}/subagents/agent-1.jsonl"))), "agent");
        assert_eq!(read(&a.to.join(format!("file-history/{ID}/a@v1"))), "avant");
        assert_eq!(read(&a.to.join(format!("tasks/{ID}/1.json"))), "{}");
        for absent in ["projects/-p/autre.jsonl", ".credentials.json"] {
            assert!(!a.to.join(absent).exists());
        }
        assert!(!a.to.join(format!("projects/-p/{ID}/lien")).exists());
        // L'original reste, et aucun fichier provisoire ne traîne.
        assert_eq!(read(&a.from.join(&journal)), "un\ndeux\n");
        assert_eq!(std::fs::read_dir(a.to.join("projects/-p")).unwrap().count(), 2);
    }

    #[test]
    fn coming_back_brings_the_rest_but_never_loses_a_different_one() {
        let a = accounts();
        let journal = format!("projects/-p/{ID}.jsonl");
        write(&a.from.join(&journal), "un\ndeux\ntrois\n");
        write(&a.to.join(&journal), "un\ndeux\n");
        claude(&a).unwrap();
        assert_eq!(read(&a.to.join(&journal)), "un\ndeux\ntrois\n");

        for other in ["un\nautre\n", "un\ndeux\ntrois\nquatre\n"] {
            write(&a.to.join(&journal), other);
            assert!(matches!(claude(&a), Err(Failure::Diverged)));
            assert_eq!(read(&a.to.join(&journal)), other);
        }
    }

    #[test]
    fn shared_folders_and_empty_conversations_need_no_copy() {
        let a = accounts();
        claude(&a).unwrap();
        assert_eq!(std::fs::read_dir(&a.to).unwrap().count(), 0);

        let journal = a.from.join(format!("projects/-p/{ID}.jsonl"));
        write(&journal, "un\n");
        std::os::unix::fs::symlink(a.from.join("projects"), a.to.join("projects")).unwrap();
        claude(&a).unwrap();
        assert_eq!(read(&journal), "un\n");
    }

    #[test]
    fn a_codex_conversation_keeps_its_place_and_its_agents() {
        let a = accounts();
        let day = "sessions/2026/12/24";
        let main = format!("{day}/rollout-2026-12-24T08-03-02-{ID}.jsonl");
        let agent =
            format!("{day}/rollout-2026-12-24T08-04-00-01a2a6dc-4229-7073-b8d3-61d1cde04e72.jsonl");
        write(&a.from.join(&main), "un\n");
        write(&a.from.join(&agent), "agent\n");
        let others = [a.from.join(&main), a.from.join(&agent)];
        copy(ToolId::Codex, ID, &a.from, &a.to, &others).unwrap();
        assert_eq!(
            (read(&a.to.join(main)), read(&a.to.join(agent))),
            ("un\n".into(), "agent\n".into())
        );
    }
}
