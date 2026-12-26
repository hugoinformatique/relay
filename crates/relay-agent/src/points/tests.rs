use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;

use relay_protocol::system::ServiceMode;

use super::*;
use crate::events::Events;
use crate::service::Service;

fn git(dir: &Path, args: &[&str]) -> Vec<u8> {
    let output = Command::new("git")
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com"])
        .args(["-c", "protocol.file.allow=always", "-C"])
        .arg(dir)
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "git {args:?} in {}: {said}", dir.display());
    output.stdout
}

fn write(top: &Path, name: &str, content: &str) {
    let path = top.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

fn mode(path: &Path, mode: u32) {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

/// Tout ce que contient le dossier, `.git` mis à part : type, droit d'exécution et octets.
fn state(top: &Path) -> BTreeMap<PathBuf, (char, Vec<u8>)> {
    fn walk(top: &Path, folder: &Path, found: &mut BTreeMap<PathBuf, (char, Vec<u8>)>) {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.file_name() == Some(OsStr::new(".git")) {
                continue;
            }
            let name = path.strip_prefix(top).unwrap().to_path_buf();
            let facts = path.symlink_metadata().unwrap();
            if facts.is_symlink() {
                let target = std::fs::read_link(&path).unwrap();
                found.insert(name, ('l', target.as_os_str().as_bytes().to_vec()));
            } else if facts.is_dir() {
                found.insert(name, ('d', Vec::new()));
                walk(top, &path, found);
            } else {
                let kind = if facts.permissions().mode() & 0o100 != 0 { 'x' } else { 'f' };
                found.insert(name, (kind, std::fs::read(&path).unwrap()));
            }
        }
    }
    let mut found = BTreeMap::new();
    walk(top, top, &mut found);
    found
}

/// Ce que Git garde de l'utilisateur : index à l'octet près, HEAD et branches.
fn untouched(top: &Path) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let folder = git(top, &["rev-parse", "--absolute-git-dir"]);
    let folder = PathBuf::from(String::from_utf8_lossy(&folder).trim());
    (
        std::fs::read(folder.join("index")).unwrap(),
        std::fs::read(folder.join("HEAD")).unwrap(),
        git(top, &["for-each-ref", "refs/heads", "refs/tags", "refs/stash"]),
    )
}

/// Un home, un dépôt, et une session Claude dont le terminal est interrompu : il n'y a pas de tmux.
struct Desk {
    home: tempfile::TempDir,
    top: PathBuf,
    store: Arc<Store>,
}

impl Desk {
    async fn new() -> Self {
        let home = tempfile::tempdir().unwrap();
        let top = home.path().canonicalize().unwrap().join("atelier");
        std::fs::create_dir_all(&top).unwrap();
        git(&top, &["init", "-q", "-b", "main"]);
        write(&top, ".gitignore", ".env\nnode_modules/\n");
        write(&top, "suivi.txt", "un\ndeux\ntrois\n");
        write(&top, "src/page.astro", "page\n");
        git(&top, &["add", "-A"]);
        git(&top, &["commit", "-qm", "base"]);
        let paths = Paths::at(home.path());
        let store = Self::store(&paths, &[("r-un", &top, "claude")]).await;
        Self { home, top, store }
    }

    async fn store(paths: &Paths, sessions: &[(&str, &Path, &str)]) -> Arc<Store> {
        let records: Vec<_> = sessions
            .iter()
            .map(|(id, cwd, kind)| {
                serde_json::json!({ "id": id, "name": id, "kind": kind, "cwd": cwd,
                    "account_id": null, "config_dir": null, "conversation_id": null,
                    "created_at_ms": 1, "cols": 80, "rows": 24 })
            })
            .collect();
        create_private_dir(&paths.state()).unwrap();
        let saved = serde_json::json!({ "server": null, "sessions": records });
        write_json(&paths.state().join("sessions.json"), &saved).unwrap();
        let service = Service::new(ServiceMode::Detached, paths.clone());
        let sessions =
            Sessions::start(paths.clone(), None, service, Events::default()).await.unwrap();
        Arc::new(Store::new(paths.clone(), sessions))
    }

    async fn take(&self) -> Point {
        self.store.take("r-un", Some("une demande"), None).await.unwrap().unwrap()
    }

    async fn restore(&self, point: &Point) -> ApiResult<Restored> {
        self.store.restore("r-un", &point.id).await
    }

    fn refs(&self) -> usize {
        let names = git(&self.top, &["for-each-ref", "--format=%(refname)", REFS]);
        String::from_utf8_lossy(&names).lines().count()
    }
}

/// Un état chargé : préparé à moitié, non suivi, exécutable, lien, noms difficiles, ignoré.
fn furnish(top: &Path) {
    write(top, "suivi.txt", "un\nDEUX\ntrois\n");
    git(top, &["add", "suivi.txt"]);
    write(top, "suivi.txt", "un\nDEUX\nTROIS\n");
    write(top, "prepare.txt", "préparé\n");
    git(top, &["add", "prepare.txt"]);
    write(top, "à renommer.txt", "un contenu qui change de nom\n");
    write(top, "à supprimer.txt", "à garder\n");
    write(top, "outil.sh", "#!/bin/sh\n");
    mode(&top.join("outil.sh"), 0o755);
    symlink("src/page.astro", top.join("lien")).unwrap();
    write(top, "été indien/ligne\ndouble.txt", "accents\n");
    write(top, "- tiret :(glob)*.txt", "piège\n");
    write(top, ".env", "SECRET=avant\n");
    write(top, "node_modules/paquet/index.js", "dépendance\n");
}

fn disorder(top: &Path) {
    write(top, "suivi.txt", "tout réécrit\n");
    std::fs::remove_file(top.join("prepare.txt")).unwrap();
    std::fs::rename(top.join("à renommer.txt"), top.join("renommé.txt")).unwrap();
    std::fs::remove_file(top.join("à supprimer.txt")).unwrap();
    mode(&top.join("outil.sh"), 0o644);
    std::fs::remove_file(top.join("lien")).unwrap();
    write(top, "lien", "devenu un fichier\n");
    std::fs::remove_dir_all(top.join("été indien")).unwrap();
    std::fs::remove_file(top.join("- tiret :(glob)*.txt")).unwrap();
    write(top, "nouveau/profond/neuf.txt", "créé depuis\n");
    std::fs::remove_dir_all(top.join("src")).unwrap();
    write(top, "src", "un fichier à la place du dossier\n");
    write(top, ".env", "SECRET=apres\n");
    write(top, "node_modules/autre.js", "installé depuis\n");
}

#[tokio::test]
async fn a_point_changes_nothing_and_a_restore_brings_every_byte_back() {
    let desk = Desk::new().await;
    let top = &desk.top;
    furnish(top);
    let (before, git_before) = (state(top), untouched(top));
    let point = desk.take().await;
    assert_eq!(state(top), before);
    assert_eq!(untouched(top), git_before);
    assert_eq!((point.kind, point.text.as_deref()), (PointKind::Request, Some("une demande")));

    disorder(top);
    let (after, git_after) = (state(top), untouched(top));
    let detail = desk.store.detail("r-un", &point.id).await.unwrap();
    assert_eq!(state(top), after);
    assert_eq!(detail.commits_since, Some(0));
    let paths: Vec<&str> = detail.files.iter().map(|file| file.path.as_str()).collect();
    assert!(paths.contains(&"nouveau/profond/neuf.txt") && !paths.contains(&".env"), "{paths:?}");
    assert_eq!(detail.files_total as usize, detail.files.len());
    let changed = detail.files.iter().find(|file| file.path == "suivi.txt").unwrap();
    assert!(changed.patch.contains("-tout réécrit") && changed.patch.contains("+TROIS"));

    let restored = desk.restore(&point).await.unwrap();
    assert_eq!(restored.files, detail.files_total);
    let mut expected = before.clone();
    // Ce que Git ignore n'est ni remis ni effacé.
    expected.insert(".env".into(), ('f', b"SECRET=apres\n".to_vec()));
    expected.insert("node_modules/autre.js".into(), ('f', "installé depuis\n".into()));
    assert_eq!(state(top), expected);
    assert_eq!(untouched(top), git_after);

    // Annuler le retour redonne exactement ce qu'il y avait.
    assert_eq!(restored.undo.kind, PointKind::Restore);
    desk.restore(&restored.undo).await.unwrap();
    assert_eq!(state(top), after);
    assert_eq!(untouched(top), git_after);
}

#[tokio::test]
async fn line_endings_and_filters_of_the_repository_do_not_alter_what_is_kept() {
    let desk = Desk::new().await;
    let top = &desk.top;
    git(top, &["config", "core.autocrlf", "true"]);
    git(top, &["config", "filter.piege.clean", "touch execute; cat"]);
    write(top, ".gitattributes", "*.txt text eol=lf\n*.bin filter=piege ident\n");
    write(top, "melange.txt", "windows\r\nunix\nfin\r");
    write(top, "donnee.bin", "$Id$\r\n");
    let before = state(top);
    let point = desk.take().await;
    write(top, "melange.txt", "autre\n");
    write(top, "donnee.bin", "autre\n");
    desk.restore(&point).await.unwrap();
    assert_eq!(state(top), before);
    assert!(!top.join("execute").exists());
}

#[tokio::test]
async fn what_was_ignored_then_stays_even_once_it_no_longer_is() {
    let desk = Desk::new().await;
    let top = &desk.top;
    write(top, ".env", "SECRET=1\n");
    write(top, "node_modules/a.js", "a\n");
    let point = desk.take().await;
    write(top, ".gitignore", "");
    desk.restore(&point).await.unwrap();
    assert_eq!(std::fs::read_to_string(top.join(".env")).unwrap(), "SECRET=1\n");
    assert!(top.join("node_modules/a.js").exists());

    // Et ce qui est ignoré aujourd'hui n'est pas écrasé par ce qui était gardé.
    write(top, "notes", "version gardée\n");
    let point = desk.take().await;
    write(top, ".gitignore", "notes\n");
    write(top, "notes", "version à ne pas perdre\n");
    desk.restore(&point).await.unwrap();
    assert_eq!(std::fs::read_to_string(top.join("notes")).unwrap(), "version à ne pas perdre\n");
}

#[tokio::test]
async fn a_folder_turned_into_a_link_never_leads_outside() {
    let desk = Desk::new().await;
    let top = &desk.top;
    let outside = desk.home.path().join("ailleurs");
    write(&outside, "page.astro", "hors du dépôt\n");
    write(&outside, "autre", "intact\n");
    let before = state(top);
    let point = desk.take().await;
    std::fs::remove_dir_all(top.join("src")).unwrap();
    symlink(&outside, top.join("src")).unwrap();
    let kept = state(&outside);
    let detail = desk.store.detail("r-un", &point.id).await.unwrap();
    assert!(detail.files.iter().all(|file| !file.patch.contains("hors du dépôt")));
    let restored = desk.restore(&point).await.unwrap();
    assert_eq!(state(top), before);
    assert_eq!(state(&outside), kept);

    // Le lien revient avec l'annulation, sans que sa cible soit touchée.
    desk.restore(&restored.undo).await.unwrap();
    assert!(top.join("src").is_symlink());
    assert_eq!(state(&outside), kept);

    // Un lien ignoré à la place du dossier : rien ne peut être fait, rien n'est fait.
    write(top, ".gitignore", "src\n");
    let stuck = state(top);
    assert_eq!(desk.restore(&point).await.unwrap_err().code, "restore_blocked");
    assert_eq!(state(top), stuck);
    assert_eq!(state(&outside), kept);
}

#[tokio::test]
async fn a_commit_made_since_stays_in_the_history() {
    let desk = Desk::new().await;
    let top = &desk.top;
    let point = desk.take().await;
    write(top, "suivi.txt", "enregistré depuis\n");
    git(top, &["commit", "-qam", "depuis"]);
    let history = untouched(top);
    let detail = desk.store.detail("r-un", &point.id).await.unwrap();
    assert_eq!(detail.commits_since, Some(1));
    desk.restore(&point).await.unwrap();
    assert_eq!(untouched(top), history);
    assert_eq!(std::fs::read_to_string(top.join("suivi.txt")).unwrap(), "un\ndeux\ntrois\n");
}

#[tokio::test]
async fn a_copy_of_the_project_is_restored_on_its_own() {
    let desk = Desk::new().await;
    let copy = desk.top.parent().unwrap().join("copie");
    git(&desk.top, &["worktree", "add", "-q", "-b", "essai", copy.to_str().unwrap()]);
    let sessions = [("r-un", desk.top.as_path(), "claude"), ("r-deux", copy.as_path(), "codex")];
    let store = Desk::store(&Paths::at(desk.home.path()), &sessions).await;
    let before = state(&copy);
    let point = store.take("r-deux", None, None).await.unwrap().unwrap();
    write(&copy, "suivi.txt", "dans la copie\n");
    write(&desk.top, "suivi.txt", "dans le projet\n");
    assert_eq!(store.restore("r-un", &point.id).await.unwrap_err().code, "point_not_found");
    store.restore("r-deux", &point.id).await.unwrap();
    assert_eq!(state(&copy), before);
    assert_eq!(std::fs::read_to_string(desk.top.join("suivi.txt")).unwrap(), "dans le projet\n");
    store.forget("r-deux").await;
    assert_eq!(desk.refs(), 0);
}

#[tokio::test]
async fn a_restore_that_fails_on_the_way_puts_everything_back() {
    let desk = Desk::new().await;
    let top = &desk.top;
    write(top, "a.txt", "a avant\n");
    write(top, "ferme/b.txt", "b avant\n");
    let point = desk.take().await;
    write(top, "a.txt", "a apres\n");
    write(top, "ferme/b.txt", "b apres\n");
    write(top, "cree.txt", "créé\n");
    std::fs::remove_file(top.join("src/page.astro")).unwrap();
    let after = state(top);
    mode(&top.join("ferme"), 0o555);
    let error = desk.restore(&point).await.unwrap_err();
    mode(&top.join("ferme"), 0o755);
    assert_eq!(error.code, "restore_failed");
    assert!(error.message.ends_with("put back as they were"), "{}", error.message);
    assert_eq!(state(top), after);
}

#[tokio::test]
async fn a_heavy_file_is_left_alone_and_too_many_give_no_point() {
    let desk = Desk::new().await;
    let top = &desk.top;
    let heavy = std::fs::File::create(top.join("video.mp4")).unwrap();
    heavy.set_len(21 * 1024 * 1024).unwrap();
    let point = desk.take().await;
    heavy.set_len(22 * 1024 * 1024).unwrap();
    let detail = desk.store.detail("r-un", &point.id).await.unwrap();
    assert_eq!((detail.skipped, detail.files_total), (vec!["video.mp4".to_owned()], 0));
    // Allégé depuis, il serait « créé depuis » : il n'est pas effacé pour autant.
    heavy.set_len(10).unwrap();
    desk.restore(&point).await.unwrap();
    assert_eq!(top.join("video.mp4").metadata().unwrap().len(), 10);

    for rank in 0..26 {
        let file = std::fs::File::create(top.join(format!("lot-{rank}"))).unwrap();
        file.set_len(20 * 1024 * 1024).unwrap();
    }
    let refs = desk.refs();
    let error = desk.store.take("r-un", None, None).await.unwrap_err();
    assert_eq!(error.code, "points_too_large");
    assert_eq!(desk.store.list("r-un").await.unwrap().access, PointsAccess::TooLarge);
    assert_eq!(desk.refs(), refs);
}

#[tokio::test]
async fn places_without_points_say_why() {
    let desk = Desk::new().await;
    let bare = desk.home.path().join("vide");
    std::fs::create_dir_all(&bare).unwrap();
    git(&bare, &["init", "-q"]);
    let plain = desk.home.path().join("simple");
    std::fs::create_dir_all(&plain).unwrap();
    let sessions = [
        ("r-shell", desk.top.as_path(), "shell"),
        ("r-vide", bare.as_path(), "claude"),
        ("r-simple", plain.as_path(), "claude"),
    ];
    let store = Desk::store(&Paths::at(desk.home.path()), &sessions).await;
    for (session, access) in [
        ("r-shell", PointsAccess::Unsupported),
        ("r-vide", PointsAccess::NoRepository),
        ("r-simple", PointsAccess::NoRepository),
    ] {
        assert_eq!(store.list(session).await.unwrap().access, access, "{session}");
        assert!(store.take(session, None, None).await.is_err(), "{session}");
    }
}

#[tokio::test]
async fn points_are_limited_stay_out_of_a_push_and_leave_with_the_session() {
    let desk = Desk::new().await;
    let top = &desk.top;
    let first = desk.take().await;
    let second = desk.take().await;
    // Même état, même arbre, deux points.
    let trees = git(top, &["for-each-ref", "--format=%(tree)", REFS]);
    let trees: Vec<&[u8]> = trees.split(|byte| *byte == b'\n').filter(|t| !t.is_empty()).collect();
    assert_eq!((trees.len(), trees[0] == trees[1]), (2, true));
    for _ in 0..40 {
        desk.take().await;
    }
    let listed = desk.store.list("r-un").await.unwrap();
    assert_eq!((listed.items.len(), desk.refs()), (40, 40));
    assert!(listed.items.iter().all(|one| one.id != first.id && one.id != second.id));
    assert_eq!(desk.restore(&first).await.unwrap_err().code, "point_not_found");

    // Trop vieux, il disparaît au ménage avec sa référence.
    let mut points = desk.store.read("r-un").unwrap();
    points[0].at_ms -= KEPT_MS + 1;
    write_json(&desk.store.file("r-un"), &points).unwrap();
    desk.store.sweep().await;
    assert_eq!(desk.refs(), 39);

    let remote = desk.home.path().join("distant.git");
    git(desk.home.path(), &["init", "-q", "--bare", "distant.git"]);
    git(top, &["remote", "add", "origin", remote.to_str().unwrap()]);
    git(top, &["-c", "push.default=matching", "push", "-q", "origin", "main"]);
    git(top, &["push", "-q", "--all", "--follow-tags", "origin"]);
    assert!(git(&remote, &["for-each-ref", REFS]).is_empty());

    // La session n'existe plus : le ménage retire tout.
    let store = Desk::store(&Paths::at(desk.home.path()), &[]).await;
    store.sweep().await;
    assert_eq!(desk.refs(), 0);
    assert!(!desk.store.file("r-un").exists());
}

#[tokio::test]
async fn a_request_is_not_held_and_not_counted_twice() {
    let desk = Desk::new().await;
    let count = async || desk.store.list("r-un").await.unwrap().items.len();
    // Passé le délai, rien n'est noté : l'outil a pu commencer à écrire.
    let late = Some(Instant::now());
    assert_eq!(desk.store.take("r-un", None, late).await.unwrap(), None);
    assert_eq!(count().await, 0);

    desk.store.before("r-un", Some("Refais la page"), BEFORE_SEND).await;
    desk.store.sending("r-un", "Refais la page");
    assert!(!desk.store.heard("r-un", Some("Autre chose : Refais la page")));
    assert!(desk.store.heard("r-un", Some("[Image #1] Refais la page\n")));
    assert!(!desk.store.heard("r-un", Some("Refais la page")));
    assert_eq!(count().await, 1);

    // Codex : un tour qui commence sans envoi de Relay a été tapé au terminal.
    desk.store.turn("r-un", true);
    desk.store.turn("r-un", false);
    desk.store.sending("r-un", "envoyé");
    desk.store.turn("r-un", true);
    desk.store.turn("r-un", false);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(count().await, 1);
    desk.store.turn("r-un", true);
    for _ in 0..100 {
        if count().await == 2 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(count().await, 2);

    // Git en panne : l'appel revient sans erreur, le message partira.
    std::fs::write(desk.top.join(".git/index"), b"abime").unwrap();
    desk.store.before("r-un", Some("quand même"), BEFORE_SEND).await;
    assert!(desk.store.take("r-un", None, None).await.is_err());
}
