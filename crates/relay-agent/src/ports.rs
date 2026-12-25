//! Apps en développement : les ports ouverts par les programmes de l'utilisateur, rattachés au projet
//! d'où ils ont été lancés. Lecture de `/proc`, puis une seule question en HTTP par port trouvé.

use std::collections::{BTreeMap, HashMap};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use futures_util::future::join_all;
use relay_protocol::ports::Port;
use relay_protocol::security::Transport;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;

use crate::git;
use crate::sockets::{self, Listener};
use crate::util::path_id;

/// Un serveur de développement compile parfois avant de répondre : il est redemandé plus tard.
const ANSWER_LIMIT: Duration = Duration::from_millis(1500);
/// Muet après autant d'essais, un port ne parle sans doute pas HTTP.
const TRIES: u8 = 8;
const HEAD_LIMIT: u64 = 8 * 1024;
/// Outils qui écoutent pour eux-mêmes, jamais pour montrer une page.
const OWN: [&str; 4] = ["claude", "codex", "relay-agent", "tmux"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Answer {
    Page,
    /// Du HTTP, sans page à l'accueil.
    Other,
    No,
    Silent(u8),
}

/// Un port, et la prise qui l'écoute : la même tant que l'app n'est pas relancée.
type Key = (u16, u64);

/// Une page ouvre ses connexions par dizaines : la même recherche leur sert à toutes.
const FRESH: Duration = Duration::from_secs(5);

/// Les apps trouvées.
#[derive(Debug, Default)]
pub struct Ports {
    /// Ce que chaque port a répondu.
    answers: Mutex<HashMap<Key, Answer>>,
    seen: tokio::sync::Mutex<Option<(Instant, HashMap<u16, IpAddr>)>>,
}

#[derive(Debug, PartialEq, Eq)]
struct App {
    host: IpAddr,
    program: String,
    project: PathBuf,
    /// Racine du projet ou du worktree.
    folder: PathBuf,
}

impl Ports {
    /// Les apps ouvertes depuis un de ces projets ou un de leurs worktrees, par numéro de port.
    pub async fn list(&self, projects: Vec<PathBuf>) -> Vec<Port> {
        let search = tokio::task::spawn_blocking(move || search(&projects)).await;
        let found = search.unwrap_or_default();
        self.ask(&found).await;
        let answers = self.lock();
        let shown = found.into_iter().filter_map(|(key, app)| {
            let page = match answers.get(&key)? {
                Answer::Page => true,
                Answer::Other => false,
                Answer::No | Answer::Silent(_) => return None,
            };
            Some(Port {
                port: key.0,
                host: app.host.to_string(),
                program: app.program,
                project_id: path_id(&app.project),
                branch: git::branch_at(&app.folder),
                folder: app.folder.to_string_lossy().into_owned(),
                page,
            })
        });
        shown.collect()
    }

    /// Où joindre l'app de ce port. `None` si aucun projet ne l'a ouverte.
    pub async fn address(&self, port: u16, projects: Vec<PathBuf>) -> Option<SocketAddr> {
        let mut seen = self.seen.lock().await;
        let known = match &*seen {
            Some((at, hosts)) if at.elapsed() < FRESH => hosts.get(&port).copied(),
            _ => None,
        };
        let host = match known {
            Some(host) => host,
            // Inconnue : elle vient peut-être de démarrer.
            None => {
                let list = self.list(projects).await;
                let hosts = list.iter().filter_map(|app| Some((app.port, app.host.parse().ok()?)));
                let (_, hosts) = seen.insert((Instant::now(), hosts.collect()));
                *hosts.get(&port)?
            }
        };
        Some(SocketAddr::new(host, port))
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<Key, Answer>> {
        self.answers.lock().unwrap_or_else(PoisonError::into_inner)
    }

    async fn ask(&self, found: &BTreeMap<Key, App>) {
        let unknown: Vec<(Key, IpAddr, u8)> = {
            let mut answers = self.lock();
            answers.retain(|key, _| found.contains_key(key));
            let tries = |key| match answers.get(key) {
                None => Some(0),
                Some(Answer::Silent(tries)) if *tries < TRIES => Some(*tries),
                Some(_) => None,
            };
            found.iter().filter_map(|(key, app)| Some((*key, app.host, tries(key)?))).collect()
        };
        let asked = unknown.into_iter().map(|(key, host, tries)| async move {
            let answer = timeout(ANSWER_LIMIT, answer(SocketAddr::new(host, key.0))).await;
            (key, answer.unwrap_or(Answer::Silent(tries + 1)))
        });
        let answered = join_all(asked).await;
        self.lock().extend(answered);
    }
}

/// Demande l'accueil comme un navigateur, et ne lit que les en-têtes.
async fn answer(address: SocketAddr) -> Answer {
    let request = format!(
        "GET / HTTP/1.1\r\nHost: localhost:{}\r\nAccept: text/html,*/*;q=0.8\r\nUser-Agent: Relay\r\nConnection: close\r\n\r\n",
        address.port()
    );
    let Ok(mut stream) = TcpStream::connect(address).await else { return Answer::Silent(TRIES) };
    if stream.write_all(request.as_bytes()).await.is_err() {
        return Answer::No;
    }
    let mut head = Vec::new();
    let mut stream = stream.take(HEAD_LIMIT);
    while !head.windows(4).any(|end| end == b"\r\n\r\n") {
        match stream.read_buf(&mut head).await {
            Ok(read) if read > 0 => {}
            _ => break,
        }
    }
    read_head(&String::from_utf8_lossy(&head))
}

fn read_head(head: &str) -> Answer {
    let head = head.split("\r\n\r\n").next().unwrap_or(head).to_ascii_lowercase();
    let mut lines = head.lines();
    let status = lines
        .next()
        .and_then(|line| line.strip_prefix("http/1."))
        .and_then(|line| line.split(' ').nth(1)?.parse::<u16>().ok());
    match status {
        // Prise WebSocket ou débogueur, qui refuse une lecture ordinaire.
        None | Some(400 | 426) => Answer::No,
        Some(300..=399) => Answer::Page,
        Some(_) => {
            let html = lines
                .filter_map(|line| line.strip_prefix("content-type:"))
                .any(|kind| kind.trim_start().starts_with("text/html"));
            if html { Answer::Page } else { Answer::Other }
        }
    }
}

fn search(projects: &[PathBuf]) -> BTreeMap<Key, App> {
    let mut listeners = sockets::listening(Transport::Tcp, |table| PathBuf::from(table));
    listeners.retain(|listener| local(listener.ip).is_some());
    let mut found: BTreeMap<Key, App> = BTreeMap::new();
    for (process, held) in sockets::holders(&listeners) {
        let Some((program, project, folder)) = origin(&process, projects) else { continue };
        for Listener { ip, port, inode, .. } in held {
            let Some(host) = local(ip) else { continue };
            // Écouté en IPv4 et en IPv6 par deux prises : une seule app.
            let twin = found.range((port, 0)..=(port, u64::MAX)).next().map(|(key, _)| *key);
            match twin {
                Some(key) if key.1 == inode || host.is_ipv6() => continue,
                Some(key) => found.remove(&key),
                None => None,
            };
            let (program, project, folder) = (program.clone(), project.clone(), folder.clone());
            found.insert((port, inode), App { host, program, project, folder });
        }
    }
    found
}

/// Adresse par laquelle le serveur se joint lui-même. `None` si l'app n'écoute qu'ailleurs.
fn local(ip: IpAddr) -> Option<IpAddr> {
    if !ip.is_unspecified() && !ip.is_loopback() {
        return None;
    }
    Some(if ip.is_ipv4() { Ipv4Addr::LOCALHOST.into() } else { Ipv6Addr::LOCALHOST.into() })
}

/// Programme et dossier de départ, si c'est un projet.
fn origin(process: &Path, projects: &[PathBuf]) -> Option<(String, PathBuf, PathBuf)> {
    let name = sockets::program(process)?;
    if OWN.contains(&name.as_str()) {
        return None;
    }
    let (project, folder) = place(&std::fs::read_link(process.join("cwd")).ok()?, projects)?;
    Some((name, project, folder))
}

/// Projet d'un dossier, et la racine du worktree où il se trouve.
fn place(folder: &Path, projects: &[PathBuf]) -> Option<(PathBuf, PathBuf)> {
    let linked = git::in_main_worktree(folder);
    let seat = linked.as_deref().unwrap_or(folder);
    let depth = |project: &&PathBuf| project.components().count();
    let project = projects.iter().filter(|project| seat.starts_with(project)).max_by_key(depth)?;
    let root = linked.is_some().then(|| git::top(folder)).flatten().unwrap_or(project);
    Some((project.clone(), root.to_path_buf()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_app_is_reached_from_the_server_itself() {
        let seen = |ip: &str| local(ip.parse().unwrap()).map(|ip| ip.to_string());
        assert_eq!(seen("0.0.0.0").as_deref(), Some("127.0.0.1"));
        assert_eq!(seen("127.0.0.1").as_deref(), Some("127.0.0.1"));
        assert_eq!(seen("::").as_deref(), Some("::1"));
        assert_eq!(seen("192.0.2.10"), None);
    }

    #[test]
    fn a_page_is_told_apart_from_an_api_and_from_the_rest() {
        let html = "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\n\r\n<html>";
        assert_eq!(read_head(html), Answer::Page);
        assert_eq!(read_head("HTTP/1.1 307 Temporary\r\nLocation: /fr\r\n\r\n"), Answer::Page);
        assert_eq!(
            read_head("HTTP/1.1 404 Not Found\r\nContent-Type: application/json\r\n\r\n"),
            Answer::Other
        );
        // Le type annoncé dans le corps ne compte pas.
        assert_eq!(read_head("HTTP/1.0 200 OK\r\n\r\ncontent-type: text/html"), Answer::Other);
        assert_eq!(read_head("HTTP/1.1 426 Upgrade Required\r\n\r\n"), Answer::No);
        assert_eq!(read_head("-ERR unknown command\r\n"), Answer::No);
        assert_eq!(read_head(""), Answer::No);
    }

    #[test]
    fn a_worktree_belongs_to_its_project() {
        let root = tempfile::tempdir().unwrap();
        let root = root.path().canonicalize().unwrap();
        let (main, tree) = (root.join("site"), root.join("ailleurs/site-menu"));
        std::fs::create_dir_all(main.join(".git/worktrees/site-menu")).unwrap();
        std::fs::create_dir_all(main.join("apps/web")).unwrap();
        std::fs::create_dir_all(tree.join("apps/web")).unwrap();
        let git_dir = main.join(".git/worktrees/site-menu");
        std::fs::write(tree.join(".git"), format!("gitdir: {}\n", git_dir.display())).unwrap();
        std::fs::write(git_dir.join("HEAD"), "ref: refs/heads/menu/hiver\n").unwrap();
        std::fs::write(main.join(".git/HEAD"), "0123456789abcdef\n").unwrap();
        let projects = [main.clone(), root.join("autre")];

        assert_eq!(place(&main.join("apps/web"), &projects), Some((main.clone(), main.clone())));
        assert_eq!(place(&tree.join("apps/web"), &projects), Some((main.clone(), tree.clone())));
        assert_eq!(place(&root, &projects), None);
        assert_eq!(git::branch_at(&tree).as_deref(), Some("menu/hiver"));
        assert_eq!(git::branch_at(&main), None);
    }
}
