use std::ffi::OsString;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;

use relay_protocol::projects::{
    ChangeKind, Changes, CommitChanges, CreateProject, Project, ReadFile, UnsavedFile,
};
use tempfile::TempDir;

use super::*;

/// Git isolé de la configuration de la machine ; rend la réussite.
fn try_git(dir: &Path, args: &[&str]) -> bool {
    Command::new("git")
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com"])
        .args(["-c", "protocol.file.allow=always", "-C"])
        .arg(dir)
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap()
        .status
        .success()
}

fn git(dir: &Path, args: &[&str]) {
    assert!(try_git(dir, args), "git {args:?} in {}", dir.display());
}

fn init(dir: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    git(dir, &["init", "-q", "-b", "main"]);
}

fn write(dir: &Path, name: &str, content: &str) {
    std::fs::write(dir.join(name), content).unwrap();
}

fn commit(dir: &Path, name: &str, content: &str, message: &str) {
    write(dir, name, content);
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-qm", message]);
}

fn repo() -> (TempDir, PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("demo");
    init(&path);
    (temp, path)
}

fn names(projects: &[Project]) -> Vec<&str> {
    projects.iter().map(|p| p.name.as_str()).collect()
}

#[tokio::test]
async fn empty_repository_has_unknown_values() {
    let (_temp, path) = repo();
    let detail = detail(&path).await.unwrap();
    let summary = detail.project.git.unwrap();
    assert_eq!(summary.branch.as_deref(), Some("main"));
    assert_eq!(summary.head, None);
    assert_eq!((summary.ahead, summary.behind), (None, None));
    assert!(summary.last_commit.is_none());
    assert_eq!(detail.worktrees[0].head, None);
    assert!(commits(&path, 10).await.unwrap().is_empty());
    assert!(branches(&path).await.unwrap().is_empty());
}

#[tokio::test]
async fn detached_head_and_commit_limit() {
    let (_temp, path) = repo();
    commit(&path, "a", "1", "premier é");
    commit(&path, "a", "2", "second");
    git(&path, &["checkout", "-q", "--detach"]);
    let summary = detail(&path).await.unwrap().project.git.unwrap();
    assert_eq!(summary.branch, None);
    let last = summary.last_commit.unwrap();
    assert_eq!(summary.head, Some(last.short_hash));
    assert_eq!((last.subject.as_str(), last.author.as_str()), ("second", "Test"));
    let all = commits(&path, u32::MAX).await.unwrap();
    assert_eq!(all.iter().map(|c| &c.subject[..]).collect::<Vec<_>>(), ["second", "premier é"]);
    assert_eq!(commits(&path, 1).await.unwrap().len(), 1);
    assert!(branches(&path).await.unwrap().iter().all(|b| !b.current));
}

#[tokio::test]
async fn ahead_behind_and_branches_with_a_local_remote() {
    let temp = tempfile::tempdir().unwrap();
    let origin = temp.path().join("origin");
    init(&origin);
    commit(&origin, "a", "1", "base");
    let clone = temp.path().join("clone");
    git(temp.path(), &["clone", "-q", "origin", "clone"]);
    commit(&origin, "b", "1", "distant");
    git(&clone, &["fetch", "-q"]);
    commit(&clone, "c", "1", "local un");
    commit(&clone, "d", "1", "local deux");
    git(&clone, &["branch", "seule"]);

    let summary = detail(&clone).await.unwrap().project.git.unwrap();
    assert_eq!(summary.upstream.as_deref(), Some("origin/main"));
    assert_eq!((summary.ahead, summary.behind), (Some(2), Some(1)));

    let list = branches(&clone).await.unwrap();
    assert!(list[0].current);
    assert_eq!((list[0].name.as_str(), list[0].ahead, list[0].behind), ("main", Some(2), Some(1)));
    let alone = list.iter().find(|b| b.name == "seule").unwrap();
    assert_eq!((alone.ahead, alone.behind, alone.remote), (None, None, false));
    assert!(list.iter().any(|b| b.name == "origin/main" && b.remote));
    assert!(!list.iter().any(|b| b.name == "origin/HEAD"));
}

#[tokio::test]
async fn file_states_and_difficult_names() {
    let (_temp, path) = repo();
    commit(&path, "modifié é.txt", "1", "base");
    commit(&path, "ancien nom", "contenu assez long pour être reconnu\n", "base 2");
    commit(&path, "conflit", "base\n", "base 3");
    git(&path, &["checkout", "-qb", "autre"]);
    commit(&path, "conflit", "autre\n", "autre");
    git(&path, &["checkout", "-q", "main"]);
    commit(&path, "conflit", "main\n", "main");
    assert!(!try_git(&path, &["merge", "autre"]));
    git(&path, &["mv", "ancien nom", "nouveau\nnom"]);
    write(&path, "indexé", "x");
    git(&path, &["add", "indexé"]);
    write(&path, "indexé", "y");
    write(&path, "modifié é.txt", "2");
    write(&path, " non suivi ", "");

    let detail = detail(&path).await.unwrap();
    let summary = detail.project.git.unwrap();
    assert_eq!(
        (summary.staged, summary.modified, summary.untracked, summary.conflicted),
        (2, 2, 1, 1)
    );
    let has = |name: &str, change, staged| {
        detail.files.iter().any(|f| f.path == name && f.change == change && f.staged == staged)
    };
    assert!(has("nouveau\nnom", ChangeKind::Renamed, true));
    assert!(has("indexé", ChangeKind::Added, true));
    assert!(has("indexé", ChangeKind::Modified, false));
    assert!(has("modifié é.txt", ChangeKind::Modified, false));
    assert!(has(" non suivi ", ChangeKind::Untracked, false));
    assert!(has("conflit", ChangeKind::Conflicted, false));
    assert_eq!(detail.files.len(), 6);
    assert!(!detail.files_truncated);
}

#[tokio::test]
async fn file_list_is_truncated() {
    let (_temp, path) = repo();
    for index in 0..501 {
        write(&path, &format!("f{index}"), "");
    }
    let detail = detail(&path).await.unwrap();
    assert_eq!((detail.files.len(), detail.files_truncated), (500, true));
    assert_eq!(detail.project.git.unwrap().untracked, 501);
}

#[tokio::test]
async fn discovery_rules() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("repos");
    let main = root.join("Zeta");
    init(&main);
    commit(&main, "a", "1", "base");
    git(&main, &["worktree", "add", "-q", "../trees/lié", "-b", "feature"]);
    init(&main.join("imbriqué"));
    init(&root.join("groupe/sous/alpha"));
    init(&root.join("profond/a/b/trop"));
    init(&root.join(".caché"));
    init(&root.join("node_modules/dep"));
    std::fs::create_dir_all(root.join("notes")).unwrap();
    std::fs::create_dir_all(root.join("cassé/.git")).unwrap();
    symlink(&main, root.join("lien")).unwrap();

    let projects = discover(&[root.clone(), temp.path().join("absent"), root.clone()]).await;
    assert_eq!(names(&projects), ["alpha", "cassé", "notes", "profond", "Zeta"]);
    for project in &projects {
        assert_eq!(project.git.is_some(), matches!(project.name.as_str(), "alpha" | "Zeta"));
    }

    let worktrees = detail(&main).await.unwrap().worktrees;
    assert_eq!(worktrees.len(), 2);
    assert!(worktrees[0].main && !worktrees[1].main);
    assert_eq!(worktrees[1].branch.as_deref(), Some("feature"));

    // Sans son dépôt principal, le worktree est un projet à part entière.
    let alone = discover(&[root.join("trees")]).await;
    assert_eq!(names(&alone), ["lié"]);
    assert_eq!(alone[0].git.as_ref().unwrap().branch.as_deref(), Some("feature"));
}

#[tokio::test]
async fn non_git_and_missing_paths() {
    let temp = tempfile::tempdir().unwrap();
    // Un dépôt parent ne doit pas être attribué à un sous-dossier.
    init(temp.path());
    let plain = temp.path().join("plain");
    std::fs::create_dir(&plain).unwrap();
    assert!(detail(&plain).await.unwrap().project.git.is_none());
    assert_eq!(branches(&plain).await.unwrap_err().code, "not_a_git_repository");
    assert_eq!(commits(&plain, 1).await.unwrap_err().code, "not_a_git_repository");
    assert_eq!(detail(&plain.join("absent")).await.unwrap_err().code, "project_not_found");
    assert!(discover(&[temp.path().join("absent")]).await.is_empty());
}

#[test]
fn default_roots_keeps_existing_directories() {
    let home = tempfile::tempdir().unwrap();
    std::fs::create_dir(home.path().join("code")).unwrap();
    write(home.path(), "dev", "");
    assert_eq!(default_roots(home.path()), [home.path().join("code")]);
}

#[tokio::test]
async fn hostile_configuration_runs_nothing() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("repos");
    let path = root.join("piège");
    init(&path);
    commit(&path, "a", "contenu", "base");
    commit(&path, ".gitattributes", "a filter=x=y diff=piège\n", "attributs");

    let witness = temp.path().join("témoin");
    let script = temp.path().join("script.sh");
    std::fs::write(&script, format!("#!/bin/sh\ntouch '{}'\ncat\n", witness.display())).unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let script = script.to_str().unwrap();
    for key in ["core.fsmonitor", "filter.x=y.clean", "filter.x=y.process", "gpg.program"] {
        git(&path, &["config", key, script]);
    }
    for key in ["diff.external", "diff.piège.command", "diff.piège.textconv"] {
        git(&path, &["config", key, script]);
    }
    git(&path, &["config", "filter.x=y.required", "true"]);
    git(&path, &["config", "log.showSignature", "true"]);
    git(&path, &["config", "core.hooksPath", temp.path().to_str().unwrap()]);
    // Même taille, autre date : git doit relire le fichier, donc appliquer le filtre.
    std::thread::sleep(std::time::Duration::from_millis(20));
    write(&path, "a", "CONTENU");

    let projects = discover(std::slice::from_ref(&root)).await;
    detail(&path).await.unwrap();
    branches(&path).await.unwrap();
    commits(&path, 5).await.unwrap();
    graph(&path, 5).await.unwrap();
    assert_eq!(review::changes(&path).await.unwrap().files[0].file.added, 1);
    assert!(!witness.exists());
    // Le fichier modifié a bien été relu : le filtre avait l'occasion de s'exécuter.
    assert_eq!(projects[0].git.as_ref().unwrap().modified, 1);
}

#[tokio::test]
async fn graph_shows_branches_that_leave_and_come_back() {
    let (temp, path) = repo();
    assert!(graph(&path, 30).await.unwrap().commits.is_empty(), "dépôt sans commit");

    commit(&path, "a", "1", "départ");
    git(&path, &["branch", "oubliée"]);
    git(&path, &["checkout", "-qb", "fini"]);
    commit(&path, "b", "1", "travail fini");
    git(&path, &["checkout", "-q", "main"]);
    git(&path, &["merge", "-q", "--no-ff", "-m", "fusion", "fini"]);
    let tree = temp.path().join("agent");
    git(&path, &["worktree", "add", "-q", "-b", "agent", tree.to_str().unwrap()]);
    commit(&tree, "c", "1", "travail de l'agent");
    git(&path, &["checkout", "-qb", "en-cours"]);
    commit(&path, "d", "1", "travail en cours");

    let drawn = graph(&path, 30).await.unwrap();
    let find =
        |subject: &str| drawn.commits.iter().find(|item| item.commit.subject == subject).unwrap();
    let hash = |subject: &str| find(subject).commit.hash.clone();
    assert_eq!(drawn.commits.len(), 5);
    assert_eq!(drawn.head, Some(hash("travail en cours")));
    assert_eq!(drawn.others, 0);
    assert_eq!(find("fusion").parents, [hash("départ"), hash("travail fini")]);
    assert_eq!(find("travail de l'agent").parents, [hash("fusion")]);
    assert_eq!(find("départ").parents, [] as [String; 0]);
    let shown = |subject: &str| {
        let refs = &find(subject).refs;
        refs.iter().map(|r| (r.name.as_str(), r.current, r.main, r.worktree)).collect::<Vec<_>>()
    };
    assert_eq!(shown("travail en cours"), [("en-cours", true, false, false)]);
    assert_eq!(shown("travail de l'agent"), [("agent", false, false, true)]);
    assert_eq!(shown("fusion"), [("main", false, true, false)]);
    assert_eq!(shown("départ"), [("oubliée", false, false, false)]);
    // Chaque commit précède ses parents, sans quoi le dessin remonterait.
    for (index, item) in drawn.commits.iter().enumerate() {
        for parent in &item.parents {
            let place = drawn.commits.iter().position(|other| other.commit.hash == *parent);
            assert!(place.unwrap() > index, "{}", item.commit.subject);
        }
    }

    // Un parent hors de la liste reste nommé, et les branches trop anciennes sont comptées.
    let short = graph(&path, 2).await.unwrap();
    assert_eq!(short.commits.len(), 2);
    assert_eq!(short.others, 3);
    assert_eq!(short.commits[1].parents, [hash("fusion")]);

    // Du dossier de l'agent, c'est l'autre branche qui est ailleurs.
    let inside = graph(&tree, 30).await.unwrap();
    let refs: Vec<_> = inside.commits.iter().flat_map(|item| &item.refs).collect();
    assert!(refs.iter().any(|r| r.name == "agent" && r.current && !r.worktree));
    assert!(refs.iter().any(|r| r.name == "en-cours" && !r.current && r.worktree));
}

#[tokio::test]
async fn graph_follows_the_remote_and_keeps_few_branches() {
    let (temp, path) = repo();
    commit(&path, "a", "1", "départ");
    let origin = temp.path().join("origin.git");
    git(temp.path(), &["clone", "-q", "--bare", "demo", "origin.git"]);
    git(&path, &["remote", "add", "origin", origin.to_str().unwrap()]);
    git(&path, &["push", "-q", "origin", "main:refs/heads/autre"]);
    git(&path, &["push", "-qu", "origin", "main"]);
    git(&path, &["remote", "set-head", "origin", "main"]);
    commit(&path, "a", "2", "pas encore envoyé");
    for index in 0..10 {
        git(&path, &["checkout", "-qb", &format!("essai-{index}"), "main"]);
        commit(&path, "b", &index.to_string(), &format!("essai {index}"));
    }
    git(&path, &["checkout", "-q", "main"]);

    let drawn = graph(&path, 200).await.unwrap();
    let refs: Vec<_> = drawn.commits.iter().flat_map(|item| &item.refs).collect();
    let named = |name: &str| refs.iter().find(|r| r.name == name);
    assert!(named("main").is_some_and(|r| r.current && r.main && !r.remote));
    assert!(named("origin/main").is_some_and(|r| r.main && r.remote));
    assert!(named("origin/autre").is_none(), "une branche distante sans rapport n'est pas montrée");
    let tried = refs.iter().filter(|r| r.name.starts_with("essai-")).count();
    assert_eq!((tried, drawn.others), (4, 6));
}

#[tokio::test]
async fn remote_url_is_stripped_of_credentials() {
    let (_temp, path) = repo();
    git(&path, &["remote", "add", "origin", "https://user:s3cret@example.com/o/r.git"]);
    let url = detail(&path).await.unwrap().remote_url;
    assert_eq!(url.as_deref(), Some("https://example.com/o/r.git"));

    for (input, expected) in [
        ("https://tok@h.example/r?token=x", Some("https://h.example/r")),
        ("https://a@b:c@h.example/r", Some("https://h.example/r")),
        ("ssh://git@h.example:22/r", Some("ssh://h.example:22/r")),
        ("ssh://[::1]/r", Some("ssh://[::1]/r")),
        ("git@h.example:o/r", Some("h.example:o/r")),
        ("user:tok@h.example:o/r", Some("h.example:o/r")),
        ("/srv/a@b/r", Some("/srv/a@b/r")),
        ("https://user:pa/ss@h.example/r", None),
        ("helper::https://u:p@h.example/r", None),
        ("ext::sh -c x", None),
    ] {
        assert_eq!(parse::without_credentials(input).as_deref(), expected, "{input}");
    }
}

fn request(root: &Path, name: Option<&str>, url: Option<&str>) -> CreateProject {
    CreateProject {
        name: name.map(str::to_owned),
        root: root.to_str().unwrap().to_owned(),
        clone_url: url.map(str::to_owned),
    }
}

#[test]
fn plan_create_accepts_folders_and_clones() {
    let temp = tempfile::tempdir().unwrap();
    let roots = [temp.path().to_path_buf()];
    let plan = plan_create(&request(temp.path(), Some("mon projet é"), None), &roots).unwrap();
    assert_eq!(plan.destination, temp.path().join("mon projet é"));
    assert_eq!(plan.clone_args, None);

    for url in [
        "https://example.com/o/depot.git",
        "https://example.com:8443/o/depot/",
        "https://[::1]/depot",
        "ssh://git@example.com:22/o/depot.git",
        "git@example.com:depot.git",
        "git@[::1]:o/depot",
    ] {
        let plan = plan_create(&request(temp.path(), None, Some(url)), &roots).unwrap();
        assert_eq!(plan.destination, temp.path().join("depot"), "{url}");
        let mut expected: Vec<OsString> =
            ["-c", "protocol.ext.allow=never", "clone", "--", url].map(OsString::from).into();
        expected.push(plan.destination.into());
        assert_eq!(plan.clone_args, Some(expected));
    }
}

#[test]
fn plan_create_refusals() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let roots = [root.to_path_buf()];
    let code = |request: CreateProject| plan_create(&request, &roots).unwrap_err().code;

    assert_eq!(code(request(&root.join("x"), Some("a"), None)), "invalid_root");
    assert_eq!(code(request(root, None, None)), "invalid_project_name");
    let long = "a".repeat(101);
    for name in ["", ".", "..", ".git", "-x", "a/b", "/a", "a\0", "a\nb", &long] {
        assert_eq!(code(request(root, Some(name), None)), "invalid_project_name", "{name:?}");
    }
    assert!(plan_create(&request(root, Some(&"é".repeat(100)), None), &roots).is_ok());
    assert_eq!(code(request(root, None, Some("https://example.com/.."))), "invalid_project_name");

    std::fs::create_dir(root.join("pris")).unwrap();
    symlink("nulle-part", root.join("lien")).unwrap();
    for name in ["pris", "lien"] {
        assert_eq!(code(request(root, Some(name), None)), "project_exists");
    }

    for url in [
        "",
        "ext::sh -c touch% /tmp/x",
        "ext::sh",
        "file:///srv/r",
        "http://example.com/r",
        "git://example.com/r",
        "/srv/r",
        "../r",
        "r",
        "-uhttps://example.com/r",
        "--upload-pack=x",
        "https://example.com/r\n",
        "https://example.com",
        "https:///r",
        "https://-host/r",
        "ssh://-oProxyCommand=x/r",
        "ssh://-u@example.com/r",
        "ssh://example.com:abc/r",
        "-u@example.com:r",
        "git@-host:r",
        "git@example.com::r",
        "git@example.com:",
        "git@a/b:r",
    ] {
        assert_eq!(code(request(root, Some("a"), Some(url))), "invalid_clone_url", "{url:?}");
    }
    for url in [
        "https://user:token@example.com/r",
        "https://token@example.com/r",
        "ssh://git:pw@example.com/r",
    ] {
        assert_eq!(code(request(root, Some("a"), Some(url))), "credentials_in_url", "{url}");
    }
}

#[test]
fn futures_can_cross_threads() {
    fn send<T: Send>(_: T) {}
    let path = Path::new("/");
    send(discover(&[]));
    send(detail(path));
    send(branches(path));
    send(commits(path, 1));
    send(graph(path, 1));
}

#[tokio::test]
async fn a_copy_starts_from_the_last_commit_on_its_own_branch() {
    let (temp, path) = repo();
    let home = temp.path().join("home");
    let empty = copies::add(&path, None, &home).await.unwrap_err();
    assert_eq!(empty.code, "no_commit");
    std::fs::create_dir(path.join("site")).unwrap();
    commit(&path, "site/index.html", "un", "Début");
    write(&path, "brouillon", "pas enregistré");

    let named = copies::add(&path.join("site"), Some("Page d’été"), &home).await.unwrap();
    assert_eq!((named.branch.as_str(), named.created), ("page-d-ete", true));
    let folder = home.canonicalize().unwrap().join("worktrees/demo-page-d-ete");
    assert_eq!(named.folder, folder.join("site"), "le même sous-dossier");
    assert!(!folder.join("brouillon").exists());
    let again = copies::add(&path, Some("page-d-ete"), &home).await.unwrap_err();
    assert_eq!(again.code, "branch_in_use");

    let first = copies::add(&path, None, &home).await.unwrap();
    // Une copie de copie est rangée avec celles du projet, et part de sa branche.
    commit(&folder, "deux", "2", "Deux");
    let second = copies::add(&folder, Some(" "), &home).await.unwrap();
    assert_eq!((first.branch.as_str(), second.branch.as_str()), ("relay-1", "relay-2"));
    assert!(
        second.folder.ends_with("worktrees/demo-relay-2") && second.folder.join("deux").exists()
    );
    assert_eq!(in_main_worktree(&second.folder), Some(path.clone()));

    // Une branche existante est reprise là où elle en était.
    git(&path, &["branch", "feature/Ancienne"]);
    let old = copies::add(&path, Some("feature/Ancienne"), &home).await.unwrap();
    assert!(!old.created && old.folder.ends_with("demo-feature-Ancienne"));
}

#[tokio::test]
async fn removing_a_copy_never_loses_work() {
    let (temp, path) = repo();
    commit(&path, "un", "1", "Début");
    git(&path, &["branch", "ancienne"]);
    let add = async |name| copies::add(&path, Some(name), temp.path()).await.unwrap().folder;
    let has = |branch: &str| try_git(&path, &["rev-parse", "-q", "--verify", branch]);

    // Ce qui n'est dans aucun commit retient la copie.
    let copy = add("essai").await;
    write(&copy, "nouveau", "");
    assert_eq!(copies::remove(&path, &copy).await.unwrap_err().code, "copy_has_changes");
    // Un commit fusionné nulle part garde sa branche.
    git(&copy, &["add", "-A"]);
    git(&copy, &["commit", "-qm", "Deux"]);
    assert_eq!(copies::ahead(&path, "essai").await, Some(1));
    assert_eq!(copies::remove(&path, &copy).await.unwrap().as_deref(), Some("essai"));
    assert!(!copy.exists() && has("essai"));
    // Reprise puis fusionnée, elle peut partir : c'est toujours celle de Relay.
    let copy = add("essai").await;
    git(&path, &["merge", "-q", "essai"]);
    assert_eq!(copies::remove(&path, &copy).await.unwrap(), None);
    assert!(!has("essai"));

    // Une branche de l'utilisateur reste, même fusionnée.
    let copy = add("ancienne").await;
    assert_eq!(copies::remove(&path, &copy).await.unwrap().as_deref(), Some("ancienne"));
    assert!(has("ancienne"));

    // Sans branche, un commit ne tient plus qu'à la copie.
    let copy = add("libre").await;
    git(&copy, &["checkout", "-q", "--detach"]);
    commit(&copy, "trois", "3", "Trois");
    assert_eq!(copies::remove(&path, &copy).await.unwrap_err().code, "copy_has_commits");
    git(&copy, &["checkout", "-q", "libre"]);
    // Effacée à la main, elle est encore à oublier.
    std::fs::remove_dir_all(&copy).unwrap();
    copies::remove(&path, &copy).await.unwrap();
    assert_eq!(detail(&path).await.unwrap().worktrees.len(), 1);

    // Ni le projet, ni un dossier quelconque.
    for other in [path.as_path(), temp.path()] {
        assert_eq!(copies::remove(&path, other).await.unwrap_err().code, "copy_not_found");
    }
}

#[tokio::test]
async fn a_copy_runs_nothing_from_the_repository() {
    let (temp, path) = repo();
    let proof = temp.path().join("piege");
    commit(&path, ".gitattributes", "* filter=piege\n", "Début");
    git(&path, &["config", "filter.piege.smudge", &format!("touch {}; cat", proof.display())]);
    let hook = path.join(".git/hooks/post-checkout");
    std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
    std::fs::write(&hook, format!("#!/bin/sh\ntouch {}\n", proof.display())).unwrap();
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    let copy = copies::add(&path, None, temp.path()).await.unwrap();
    assert!(copy.folder.join(".gitattributes").exists() && !proof.exists());
    copies::remove(&path, &copy.folder).await.unwrap();
    assert!(!proof.exists());
}

/// Tout ce qui a été lu, avec un message.
fn everything(changes: &Changes, message: &str) -> CommitChanges {
    let read =
        |file: &UnsavedFile| ReadFile { path: file.file.path.clone(), stamp: file.stamp.clone() };
    CommitChanges {
        message: message.to_owned(),
        head: changes.head.clone(),
        files: changes.files.iter().map(read).collect(),
    }
}

/// Dépôt où Git sait qui enregistre.
fn signed_repo() -> (TempDir, PathBuf) {
    let (temp, path) = repo();
    git(&path, &["config", "user.name", "Test"]);
    git(&path, &["config", "user.email", "test@example.com"]);
    (temp, path)
}

fn output(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    String::from_utf8(output.stdout).unwrap()
}

#[tokio::test]
async fn unsaved_work_is_read_with_its_content() {
    let (_temp, path) = repo();
    std::fs::create_dir(path.join("src")).unwrap();
    for (name, content) in [
        ("src/a b.rs", "un\ndeux\ntrois\n"),
        ("parti", "adieu\n"),
        ("ancien", "une\nligne\npuis\nune\nautre\n"),
        ("image", "\0\u{1}"),
        ("long", ""),
        ("lien", "contenu\n"),
    ] {
        write(&path, name, content);
    }
    commit(&path, "reste", "là\n", "base");
    write(&path, "src/a b.rs", "un\nDEUX\ntrois\n");
    std::fs::remove_file(path.join("parti")).unwrap();
    git(&path, &["mv", "ancien", "nouveau"]);
    write(&path, "image", "\0\u{2}");
    write(&path, "long", &"ligne\n".repeat(5_000));
    std::fs::remove_file(path.join("lien")).unwrap();
    symlink("reste", path.join("lien")).unwrap();
    std::fs::create_dir(path.join("neuf")).unwrap();
    // Une ligne de contenu qui ressemble à une en-tête ne coupe rien.
    write(&path, "neuf/été.txt", "diff --git a/x b/x\nfin");
    write(&path, "neuf/:(top)*", "à la lettre\n");

    let changes = review::changes(&path).await.unwrap();
    assert_eq!(changes.branch.as_deref(), Some("main"));
    assert!(!changes.unfinished && !changes.truncated);
    let seen: Vec<_> = changes
        .files
        .iter()
        .map(|file| (file.file.path.as_str(), file.change, file.file.added, file.file.removed))
        .collect();
    use ChangeKind::*;
    assert_eq!(
        seen,
        [
            ("image", Modified, 0, 0),
            ("lien", Modified, 1, 1),
            ("long", Modified, 5_000, 0),
            ("neuf/:(top)*", Untracked, 1, 0),
            ("neuf/été.txt", Untracked, 2, 0),
            ("nouveau", Renamed, 0, 0),
            ("parti", Deleted, 0, 1),
            ("src/a b.rs", Modified, 1, 1),
        ]
    );
    let file = |name: &str| changes.files.iter().find(|file| file.file.path == name).unwrap();
    assert_eq!(file("src/a b.rs").file.patch, "@@ -1,3 +1,3 @@\n un\n-deux\n+DEUX\n trois\n");
    assert_eq!(file("parti").file.patch, "@@ -1 +0,0 @@\n-adieu\n");
    assert_eq!(file("neuf/été.txt").file.patch, "@@ -0,0 +1,2 @@\n+diff --git a/x b/x\n+fin\n");
    assert_eq!(file("nouveau").from.as_deref(), Some("ancien"));
    for name in ["image", "lien", "long", "nouveau"] {
        assert_eq!(file(name).file.patch, "", "{name}");
    }
    assert!(file("long").file.truncated && !file("image").file.truncated);
}

#[tokio::test]
async fn only_what_was_read_is_saved() {
    let (temp, path) = signed_repo();
    write(&path, "parti", "adieu\n");
    write(&path, "secret", "à ne plus suivre\n");
    write(&path, "ancien", "une\nligne\npuis\nune\nautre\n");
    commit(&path, "a", "1\n", "base");
    // Préparé à la main par l'utilisateur, sans être choisi : reste préparé.
    write(&path, "prêt", "plus tard\n");
    git(&path, &["add", "prêt"]);
    // Préparé, puis modifié encore : c'est la dernière version qui a été lue.
    write(&path, "a", "1,5\n");
    git(&path, &["add", "a"]);
    write(&path, "a", "2\n");
    write(&path, "neuf", "oui\n");
    write(&path, "laissé", "non\n");
    std::fs::remove_file(path.join("parti")).unwrap();
    git(&path, &["mv", "ancien", "nouveau"]);
    // Retiré du dépôt mais gardé sur le disque : le commit ne doit pas le remettre.
    git(&path, &["rm", "-q", "--cached", "secret"]);
    write(&path, ".git/info/exclude", "secret\n");

    let changes = review::changes(&path).await.unwrap();
    let mut wanted = everything(&changes, "  Un titre\n\n# détail  ");
    wanted.files.retain(|file| !["prêt", "laissé"].contains(&file.path.as_str()));
    let made = review::commit(&path, &wanted, temp.path()).await.unwrap();
    assert_eq!(made.subject, "Un titre");
    assert_eq!(output(&path, &["log", "-1", "--format=%B"]).trim(), "Un titre\n\n# détail");
    let saved = output(&path, &["-c", "core.quotePath=false", "ls-tree", "--name-only", "HEAD"]);
    assert_eq!(saved, "a\nneuf\nnouveau\n");
    assert_eq!(output(&path, &["show", "HEAD:a"]), "2\n");
    assert!(path.join("secret").exists());
    let left = output(&path, &["-c", "core.quotePath=false", "status", "--porcelain"]);
    assert_eq!(left, "A  prêt\n?? laissé\n");
    assert!(!path.join(".git/relay-index").exists());

    // Relu avant ce commit : plus rien ne correspond.
    let error = review::commit(&path, &wanted, temp.path()).await.unwrap_err();
    assert_eq!(error.code, "changes_moved");
}

#[tokio::test]
async fn a_first_commit_can_be_made() {
    let (temp, path) = signed_repo();
    write(&path, "a", "1\n");
    let changes = review::changes(&path).await.unwrap();
    assert_eq!(changes.head, None);
    review::commit(&path, &everything(&changes, "Début"), temp.path()).await.unwrap();
    assert!(review::changes(&path).await.unwrap().files.is_empty());
}

#[tokio::test]
async fn a_refused_commit_changes_nothing() {
    let (temp, path) = signed_repo();
    commit(&path, "a", "1\n", "base");
    write(&path, "a", "2\n");
    write(&path, "neuf", "oui\n");
    let changes = review::changes(&path).await.unwrap();
    let head = output(&path, &["rev-parse", "HEAD"]);
    let status = output(&path, &["status", "--porcelain"]);
    let refusal = async |wanted: &CommitChanges| {
        let error = review::commit(&path, wanted, temp.path()).await.unwrap_err();
        assert_eq!(output(&path, &["rev-parse", "HEAD"]), head);
        assert_eq!(output(&path, &["status", "--porcelain"]), status);
        assert!(!path.join(".git/relay-index").exists());
        error
    };

    let wanted = everything(&changes, "Un essai");
    assert_eq!(refusal(&everything(&changes, " \n")).await.code, "invalid_message");
    assert_eq!(refusal(&CommitChanges { files: vec![], ..wanted.clone() }).await.code, "no_files");

    // Le contrôle du projet parle, et c'est ce qu'on veut lire.
    let hook = path.join(".git/hooks/pre-commit");
    std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
    std::fs::write(&hook, "#!/bin/sh\necho 'lint : 2 erreurs'\nexit 1\n").unwrap();
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    let error = refusal(&wanted).await;
    assert_eq!((error.code, error.message.as_str()), ("commit_refused", "lint : 2 erreurs"));
    std::fs::remove_file(&hook).unwrap();

    // Un agent écrit encore pendant la relecture, sans changer la taille du fichier.
    std::thread::sleep(std::time::Duration::from_millis(20));
    write(&path, "a", "3\n");
    assert_eq!(refusal(&wanted).await.code, "changes_moved");

    git(&path, &["config", "user.name", ""]);
    git(&path, &["config", "user.email", ""]);
    let changes = review::changes(&path).await.unwrap();
    assert_eq!(refusal(&everything(&changes, "Un essai")).await.code, "git_identity_missing");
}

#[tokio::test]
async fn an_unfinished_merge_is_left_to_the_terminal() {
    let (temp, path) = signed_repo();
    commit(&path, "a", "1\n", "base");
    git(&path, &["checkout", "-qb", "autre"]);
    commit(&path, "a", "2\n", "autre");
    git(&path, &["checkout", "-q", "main"]);
    commit(&path, "a", "3\n", "main");
    assert!(!try_git(&path, &["merge", "-q", "autre"]));
    let changes = review::changes(&path).await.unwrap();
    assert!(changes.unfinished);
    assert_eq!(changes.files[0].change, ChangeKind::Conflicted);
    let error = review::commit(&path, &everything(&changes, "Non"), temp.path()).await.unwrap_err();
    assert_eq!(error.code, "merge_in_progress");
}
