//! Recherche dans `/proc`, limitée aux processus de l'utilisateur.

use std::collections::HashMap;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use crate::launch;

/// Le programme lancé par [`launch::program`] dans ce terminal a-t-il rendu la main au shell ?
/// `None` si rien ne permet de le dire : processus disparu, ou pas encore remplacé par sa commande.
#[must_use]
pub fn tool_left(root: u32) -> Option<bool> {
    let line = std::fs::read(format!("/proc/{root}/cmdline")).ok()?;
    let mut words = line.split(|byte| *byte == 0);
    let program = words.next().filter(|word| !word.is_empty())?;
    if words.any(launch::is_launcher) {
        return Some(false);
    }
    let name = program.rsplit(|byte| *byte == b'/').next().unwrap_or(program);
    (!name.starts_with(b"tmux")).then_some(true)
}

/// Un programme de ce nom tourne-t-il, dans Relay ou ailleurs ? Un outil écrit en JavaScript ou en
/// Python se présente derrière son interpréteur et les options de celui-ci.
#[must_use]
pub fn in_use(program: &str) -> bool {
    let user = rustix::process::getuid().as_raw();
    let entries = std::fs::read_dir("/proc").into_iter().flatten().flatten();
    entries
        .filter(|entry| entry.file_name().to_str().is_some_and(|name| name.parse::<u32>().is_ok()))
        // `/proc` montre aussi les processus des autres utilisateurs du serveur.
        .filter(|entry| entry.metadata().is_ok_and(|data| data.uid() == user))
        .filter_map(|entry| std::fs::read(entry.path().join("cmdline")).ok())
        .any(|line| {
            let mut words = line.split(|byte| *byte == 0);
            let first = words.next();
            let script = words.find(|word| !word.starts_with(b"-"));
            let named =
                |word: &[u8]| word.rsplit(|byte| *byte == b'/').next() == Some(program.as_bytes());
            first.into_iter().chain(script).any(named)
        })
}

/// Rien d'autre ne tourne dans ce terminal que son processus de départ.
#[must_use]
pub fn is_alone(root: u32) -> bool {
    descendants(root).len() == 1
}

/// Conversation Codex ouverte par un descendant de `root`. Codex garde son journal ouvert tant que la
/// conversation dure : le lien est donc certain, contrairement à une déduction par date ou dossier.
#[must_use]
pub fn codex_conversation(root: u32, sessions: &Path) -> Option<String> {
    let sessions = sessions.canonicalize().ok()?;
    descendants(root).into_iter().find_map(|pid| {
        let files = std::fs::read_dir(format!("/proc/{pid}/fd")).ok()?;
        files.flatten().find_map(|file| {
            let target = std::fs::read_link(file.path()).ok()?;
            target.starts_with(&sessions).then(|| rollout_id(&target))?
        })
    })
}

/// `rollout-2026-12-22T10-00-00-<uuid>.jsonl`.
fn rollout_id(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_str()?.strip_prefix("rollout-")?.strip_suffix(".jsonl")?;
    let id = name.get(name.len().checked_sub(36)?..)?;
    let valid = id.bytes().all(|byte| byte.is_ascii_hexdigit() || byte == b'-');
    (valid && id.matches('-').count() == 4).then(|| id.to_owned())
}

/// Les processus que la fermeture de ce terminal arrête. Un service lancé à part lui survit.
#[must_use]
pub fn attached(root: u32) -> Vec<u32> {
    let mut found = descendants(root);
    found.retain(|pid| stat(*pid, 3) == Some(root));
    found
}

fn descendants(root: u32) -> Vec<u32> {
    let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
    let entries = std::fs::read_dir("/proc").into_iter().flatten().flatten();
    for pid in entries.filter_map(|entry| entry.file_name().to_str()?.parse().ok()) {
        if let Some(parent) = parent(pid) {
            children.entry(parent).or_default().push(pid);
        }
    }
    let mut found = vec![root];
    let mut index = 0;
    while let Some(pid) = found.get(index) {
        // Un parcours de `/proc` n'est pas instantané : un cycle apparent ne doit pas boucler.
        let next = children.remove(pid).unwrap_or_default();
        found.extend(next);
        index += 1;
    }
    found
}

fn parent(pid: u32) -> Option<u32> {
    stat(pid, 1)
}

/// Un champ de `/proc/<pid>/stat`, compté après le nom : 1 pour le parent, 3 pour la session.
fn stat(pid: u32, field: usize) -> Option<u32> {
    let stat = std::fs::read_to_string(PathBuf::from(format!("/proc/{pid}/stat"))).ok()?;
    // Le nom du programme est entre parenthèses et peut lui-même en contenir.
    stat.rsplit_once(") ")?.1.split(' ').nth(field)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tool_that_leaves_is_noticed() {
        use std::io::{BufRead, BufReader, Write};
        // Comme dans un terminal : l'outil, puis le shell de l'utilisateur à sa place.
        let command = launch::program(
            Path::new("/bin/sh"),
            Path::new("/bin/sh"),
            &["-c".into(), "echo la; read suite".into()],
        );
        let home = tempfile::tempdir().unwrap();
        let mut child = std::process::Command::new(&command[0])
            .args(&command[1..])
            .env("HOME", home.path())
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let mut output = BufReader::new(child.stdout.take().unwrap());
        let mut line = String::new();
        output.read_line(&mut line).unwrap();
        assert!(line.ends_with("la\n"), "{line}");
        assert_eq!(tool_left(child.id()), Some(false));
        assert!(!is_alone(child.id()));
        let mut input = child.stdin.take().unwrap();
        input.write_all(b"\necho fini\n").unwrap();
        while !line.ends_with("fini\n") {
            line.clear();
            assert_ne!(output.read_line(&mut line).unwrap(), 0);
        }
        assert_eq!(tool_left(child.id()), Some(true));
        assert!(is_alone(child.id()));
        drop(input);
        child.wait().unwrap();
        assert_eq!(tool_left(child.id()), None);
    }

    #[test]
    fn a_program_is_seen_running_even_behind_its_interpreter() {
        let dir = tempfile::tempdir().unwrap();
        let name = format!("outil-{}", std::process::id());
        let script = dir.path().join(&name);
        std::fs::write(&script, "echo; read suite").unwrap();
        assert!(!in_use(&name));
        let mut child = std::process::Command::new("sh")
            .arg("-u")
            .arg(&script)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let mut ready = [0_u8; 1];
        std::io::Read::read_exact(child.stdout.as_mut().unwrap(), &mut ready).unwrap();
        assert!(in_use(&name));
        drop(child.stdin.take());
        child.wait().unwrap();
        assert!(!in_use(&name));
    }

    #[test]
    fn rollout_names() {
        let id = "019a1b2c-3d4e-7f50-8a6b-0123456789ab";
        let path = format!("/x/rollout-2026-12-22T10-00-00-{id}.jsonl");
        assert_eq!(rollout_id(Path::new(&path)).as_deref(), Some(id));
        assert_eq!(rollout_id(Path::new("/x/rollout-court.jsonl")), None);
        assert_eq!(rollout_id(Path::new("/x/autre.jsonl")), None);
    }

    #[test]
    fn an_open_journal_is_found_through_descendants() {
        let dir = tempfile::tempdir().unwrap();
        let id = "019a1b2c-3d4e-7f50-8a6b-0123456789ab";
        let path = dir.path().join(format!("rollout-2026-12-22T10-00-00-{id}.jsonl"));
        std::fs::write(&path, "").unwrap();
        let mut child = std::process::Command::new("sh")
            .args(["-c", "sh -c 'exec 5>>\"$0\"; echo; sleep 30' \"$0\"; :"])
            .arg(&path)
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let mut ready = [0_u8; 1];
        std::io::Read::read_exact(child.stdout.as_mut().unwrap(), &mut ready).unwrap();
        assert_eq!(codex_conversation(std::process::id(), dir.path()).as_deref(), Some(id));
        for pid in descendants(child.id()).into_iter().rev() {
            let _ = std::process::Command::new("kill").arg(pid.to_string()).status();
        }
        let _ = child.wait();
    }
}
