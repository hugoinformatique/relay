#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::Write;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::*;

const PLAIN: &str = "---\nname: demo\ndescription: Une démo\n---\nBonjour\n";
const APACHE: &str = "Apache License\nVersion 2.0, January 2004\n";

struct World {
    dir: tempfile::TempDir,
    paths: Paths,
    store: Store,
}

impl World {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().canonicalize().unwrap().join("home");
        std::fs::create_dir_all(&home).unwrap();
        let paths = Paths::at(&home);
        let store = Self::store_at(&paths, dir.path(), 0);
        Self { dir, paths, store }
    }

    fn store_at(paths: &Paths, root: &Path, fresh_ms: i64) -> Store {
        let base = format!("file://{}/banks", root.canonicalize().unwrap().display());
        Store::at(paths, base, fresh_ms, Duration::from_secs(20))
    }

    fn home(&self, path: &str) -> PathBuf {
        self.paths.home.join(path)
    }

    fn origin(&self, source: &str) -> PathBuf {
        self.dir.path().join("banks").join(format!("{source}.git"))
    }

    /// Crée ou complète un dépôt source.
    fn publish(&self, source: &str, files: &[(&str, &[u8])]) {
        let repo = self.origin(source);
        if !repo.exists() {
            std::fs::create_dir_all(&repo).unwrap();
            git(&repo, &["init", "-q"], b"");
            git(&repo, &["config", "uploadpack.allowFilter", "true"], b"");
            git(&repo, &["config", "uploadpack.allowAnySHA1InWant", "true"], b"");
        }
        for (path, data) in files {
            let path = repo.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, data).unwrap();
        }
        commit(&repo);
    }

    fn accounts(&self) -> Vec<AccountRef> {
        [".claude", ".claude-b"]
            .into_iter()
            .map(|dir| AccountRef {
                id: dir.to_owned(),
                tool: ToolId::Claude,
                config_dir: self.home(dir),
                default: dir == ".claude",
            })
            .collect()
    }

    async fn request(&self, source: &str, path: &str) -> InstallSkill {
        let commit = self.store.bank(source).await.unwrap().commit;
        InstallSkill {
            source: source.to_owned(),
            commit,
            path: path.to_owned(),
            tools: vec![ToolId::Claude, ToolId::Codex],
            replace: false,
        }
    }

    async fn install(&self, request: InstallSkill) -> ApiResult<InstalledSkill> {
        self.store.install(request, self.accounts()).await
    }

    /// Ni skill, ni reste temporaire, ni registre.
    fn assert_nothing_written(&self) {
        for folder in [".claude/skills", ".claude-b/skills", ".agents/skills"] {
            let entries = std::fs::read_dir(self.home(folder)).into_iter().flatten().count();
            assert_eq!(entries, 0, "{folder}");
        }
        assert!(!self.paths.state().join("library.json").exists());
    }
}

fn git(repo: &Path, args: &[&str], input: &[u8]) -> String {
    let mut child = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.invalid")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.invalid")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "git {args:?}");
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

fn commit(repo: &Path) {
    git(repo, &["add", "-A"], b"");
    git(repo, &["commit", "-qm", "x", "--allow-empty"], b"");
}

fn code<T>(result: ApiResult<T>) -> &'static str {
    result.map(drop).map_or_else(|error| error.code, |()| "ok")
}

fn read(path: PathBuf) -> String {
    std::fs::read_to_string(path).unwrap()
}

#[tokio::test]
async fn skills_are_listed_and_named() {
    let world = World::new();
    let skill = PLAIN.as_bytes();
    let bad_name: &[u8] = b"---\nname: Mauvais Nom\n---\n";
    world.publish(
        "me/bank",
        &[
            ("SKILL.md", b"# racine"),
            ("skills/a/SKILL.md", skill),
            ("skills/repli/SKILL.md", bad_name),
            ("skills/Sans_Nom/SKILL.md", bad_name),
            (".claude/skills/c/SKILL.md", b"# c"),
            (".github/skills/d/SKILL.md", b"# d"),
            ("tests/e/SKILL.md", b"# e"),
            ("template/SKILL.md", b"# f"),
        ],
    );
    let bank = world.store.bank("me/bank").await.unwrap();
    let found: Vec<(&str, &str)> =
        bank.skills.iter().map(|skill| (skill.path.as_str(), skill.name.as_str())).collect();
    assert_eq!(
        found,
        [("", "bank"), (".claude/skills/c", "c"), ("skills/a", "demo"), ("skills/repli", "repli")]
    );
    assert_eq!(bank.skills[2].description.as_deref(), Some("Une démo"));
    assert!(bank.committed_at_ms.is_some() && !bank.truncated);

    world.publish("me/vide", &[("README.md", b"rien")]);
    assert_eq!(code(world.store.bank("me/vide").await), "bank_empty");
    assert_eq!(code(world.store.bank("me/absent").await), "bank_not_found");
    let preview = world.store.preview("me/bank", &bank.commit, "skills/Sans_Nom").await;
    assert_eq!(code(preview), "invalid_skill");
    let preview = world.store.preview("me/bank", &bank.commit, "tests/e").await;
    assert_eq!(code(preview), "invalid_skill");
}

#[tokio::test]
async fn preview_shows_files_warnings_and_license() {
    let world = World::new();
    let risky = "---\nname: risky\nallowed-tools: Bash\n\"hooks\":\n  Stop: []\n---\n!`id`\n";
    let mut big = b"#!/bin/sh\n".to_vec();
    big.resize(300 * 1024, b'x');
    let proprietary = "© Acme. All rights reserved. Users may not reproduce or copy these.";
    world.publish(
        "me/bank",
        &[
            ("LICENSE", APACHE.as_bytes()),
            ("skills/risky/SKILL.md", risky.as_bytes()),
            ("skills/risky/outil", &big),
            ("skills/risky/LICENSE.txt", proprietary.as_bytes()),
            ("skills/calme/SKILL.md", PLAIN.as_bytes()),
        ],
    );
    let commit = world.store.bank("me/bank").await.unwrap().commit;
    let preview = world.store.preview("me/bank", &commit, "skills/risky").await.unwrap();
    assert_eq!(
        preview.warnings,
        [
            SkillWarning::Programs,
            SkillWarning::RunsOnLoad,
            SkillWarning::SkipsPermission,
            SkillWarning::Hooks
        ]
    );
    assert_eq!(preview.license.as_deref(), Some("Propriétaire"));
    let tool = preview.files.iter().find(|file| file.path == "outil").unwrap();
    assert_eq!((tool.size_bytes, tool.program), (300 * 1024, true));
    assert_eq!(preview.content, risky);
    let calm = world.store.preview("me/bank", &commit, "skills/calme").await.unwrap();
    assert!(calm.warnings.is_empty());
    assert_eq!(calm.license.as_deref(), Some("Apache 2.0"));

    // Sans fichier : l'en-tête, puis le catalogue.
    let header = "---\nlicense: MIT license\n---\n";
    let vague = "---\nlicense: Complete terms in LICENSE.txt\n---\n";
    let skills: [(&str, &[u8]); 2] =
        [("skills/h/SKILL.md", header.as_bytes()), ("skills/v/SKILL.md", vague.as_bytes())];
    world.publish("me/sans", &skills);
    world.publish("vercel-labs/agent-skills", &skills);
    for (source, path, expected) in [
        ("me/sans", "skills/h", Some("MIT")),
        ("me/sans", "skills/v", None),
        ("vercel-labs/agent-skills", "skills/v", Some("MIT")),
    ] {
        let commit = world.store.bank(source).await.unwrap().commit;
        let preview = world.store.preview(source, &commit, path).await.unwrap();
        assert_eq!(preview.license.as_deref(), expected, "{source} {path}");
    }
}

#[tokio::test]
async fn install_update_and_remove() {
    let world = World::new();
    world.publish(
        "me/bank",
        &[("s/SKILL.md", PLAIN.as_bytes()), ("s/run.sh", b"echo"), ("s/a/b.txt", b"b")],
    );
    let script = world.origin("me/bank").join("s/run.sh");
    std::fs::set_permissions(script, std::fs::Permissions::from_mode(0o4755)).unwrap();
    commit(&world.origin("me/bank"));

    let first = world.install(world.request("me/bank", "s").await).await.unwrap();
    assert_eq!(first.name, "demo");
    assert_eq!(first.tools, [ToolId::Claude, ToolId::Codex]);
    assert_eq!(first.folders.len(), 3);
    for folder in [".claude", ".claude-b", ".agents"] {
        let dir = world.home(folder).join("skills/demo");
        assert_eq!(read(dir.join("a/b.txt")), "b");
        let mode = |file: &str| dir.join(file).metadata().unwrap().permissions().mode() & 0o7777;
        assert_eq!((mode("run.sh"), mode("SKILL.md")), (0o755, 0o644));
    }

    world.publish("me/bank", &[("s/a/b.txt", b"nouveau")]);
    let mut request = world.request("me/bank", "s").await;
    request.tools = vec![ToolId::Codex];
    let second = world.install(request).await.unwrap();
    assert_eq!(second.id, first.id);
    assert_ne!(second.tree, first.tree);
    assert_eq!(second.tools, [ToolId::Codex]);
    assert!(!world.home(".claude/skills/demo").exists());
    assert_eq!(read(world.home(".agents/skills/demo/a/b.txt")), "nouveau");
    assert_eq!(world.store.overview().await.unwrap().installed, std::slice::from_ref(&second));
    assert_eq!(std::fs::read_dir(world.home(".agents/skills")).unwrap().count(), 1);

    assert_eq!(code(world.store.remove("inconnu".to_owned(), true).await), "not_found");
    world.store.remove(second.id, false).await.unwrap();
    assert!(!world.home(".agents/skills/demo").exists());
    assert!(world.store.overview().await.unwrap().installed.is_empty());

    let mut request = world.request("me/bank", "s").await;
    request.tools = Vec::new();
    assert_eq!(code(world.install(request).await), "no_tool");
}

#[tokio::test]
async fn a_foreign_folder_is_never_overwritten() {
    let world = World::new();
    world.publish("me/bank", &[("s/SKILL.md", PLAIN.as_bytes())]);
    let mine = world.home(".agents/skills/demo");
    std::fs::create_dir_all(&mine).unwrap();
    std::fs::write(mine.join("SKILL.md"), "à moi").unwrap();
    let mut request = world.request("me/bank", "s").await;
    request.replace = true;
    assert_eq!(code(world.install(request.clone()).await), "skill_exists");
    assert_eq!(read(mine.join("SKILL.md")), "à moi");
    assert!(!world.home(".claude/skills").exists());

    // Un lien vers un dossier de l'utilisateur n'est pas davantage à nous.
    std::fs::remove_dir_all(&mine).unwrap();
    symlink(world.home("ailleurs"), &mine).unwrap();
    assert_eq!(code(world.install(request).await), "skill_exists");
    assert!(mine.symlink_metadata().unwrap().is_symlink());
}

#[tokio::test]
async fn manual_changes_are_detected_and_protected() {
    let world = World::new();
    world.publish("me/bank", &[("s/SKILL.md", PLAIN.as_bytes()), ("s/x", &[0, 159, 1])]);
    let request = world.request("me/bank", "s").await;
    let installed = world.install(request.clone()).await.unwrap();
    assert!(!installed.modified);
    let dir = world.home(".claude/skills/demo");
    let changed = async || world.store.overview().await.unwrap().installed[0].modified;

    std::fs::write(dir.join("ajout"), "x").unwrap();
    assert!(changed().await);
    std::fs::remove_file(dir.join("ajout")).unwrap();
    assert!(!changed().await);
    std::fs::remove_file(dir.join("x")).unwrap();
    assert!(changed().await);
    std::fs::write(dir.join("x"), [0, 159, 1]).unwrap();
    std::fs::write(dir.join("SKILL.md"), "changé").unwrap();
    assert!(changed().await);

    assert_eq!(code(world.install(request.clone()).await), "skill_modified");
    assert_eq!(code(world.store.remove(installed.id.clone(), false).await), "skill_modified");
    assert_eq!(read(dir.join("SKILL.md")), "changé");
    let replaced = world.install(InstallSkill { replace: true, ..request }).await.unwrap();
    assert!(!replaced.modified);
    assert_eq!(read(dir.join("SKILL.md")), PLAIN);

    std::fs::write(dir.join("ajout"), "x").unwrap();
    world.store.remove(installed.id, true).await.unwrap();
    assert!(!dir.exists());
}

#[tokio::test]
async fn removal_never_goes_through_a_link_and_vanished_folders_leave() {
    let world = World::new();
    world.publish("me/bank", &[("s/SKILL.md", PLAIN.as_bytes())]);
    let installed = world.install(world.request("me/bank", "s").await).await.unwrap();
    let kept = world.home("garde");
    std::fs::rename(world.home(".claude/skills"), &kept).unwrap();
    symlink(&kept, world.home(".claude/skills")).unwrap();
    world.store.remove(installed.id, true).await.unwrap();
    assert!(kept.join("demo/SKILL.md").exists());
    assert!(!world.home(".agents/skills/demo").exists());

    std::fs::remove_dir_all(&kept).unwrap();
    std::fs::remove_file(world.home(".claude/skills")).unwrap();
    world.install(world.request("me/bank", "s").await).await.unwrap();
    for folder in [".claude", ".claude-b"] {
        std::fs::remove_dir_all(world.home(folder).join("skills/demo")).unwrap();
    }
    let left = world.store.overview().await.unwrap().installed;
    assert_eq!(left[0].tools, [ToolId::Codex]);
    std::fs::remove_dir_all(world.home(".agents/skills/demo")).unwrap();
    assert!(world.store.overview().await.unwrap().installed.is_empty());
}

#[tokio::test]
async fn links_submodules_and_escaping_names_write_nothing() {
    let world = World::new();
    let skill = PLAIN.as_bytes();
    world.publish("me/bank", &[("link/SKILL.md", skill), ("sub/SKILL.md", skill)]);
    let repo = world.origin("me/bank");
    symlink("/etc/passwd", repo.join("link/secret")).unwrap();
    git(&repo, &["add", "-A"], b"");
    let head = git(&repo, &["rev-parse", "HEAD"], b"");
    git(&repo, &["update-index", "--add", "--cacheinfo", &format!("160000,{head},sub/m")], b"");
    git(&repo, &["commit", "-qm", "piege"], b"");

    // `git add` refuse `..` et `.git` : l'arbre est fabriqué à la main.
    let blob = git(&repo, &["hash-object", "-w", "--stdin"], skill);
    let mut root = git(&repo, &["ls-tree", "HEAD"], b"");
    for (folder, name) in [("dots", ".."), ("dotgit", ".GIT"), ("ctrl", "a\u{1}b")] {
        let listing = format!("100644 blob {blob}\t{name}\0100644 blob {blob}\tSKILL.md\0");
        let tree = git(&repo, &["mktree", "-z"], listing.as_bytes());
        root.push_str(&format!("\n040000 tree {tree}\t{folder}"));
    }
    let tree = git(&repo, &["mktree"], root.as_bytes());
    let head = git(&repo, &["commit-tree", &tree, "-p", "HEAD", "-m", "piege"], b"");
    git(&repo, &["update-ref", "HEAD", &head], b"");

    let commit = world.store.bank("me/bank").await.unwrap().commit;
    for path in ["link", "sub", "dots", "dotgit", "ctrl"] {
        let preview = world.store.preview("me/bank", &commit, path).await;
        assert_eq!(code(preview), "unsafe_skill", "{path}");
        let mut request = world.request("me/bank", path).await;
        request.replace = true;
        assert_eq!(code(world.install(request).await), "unsafe_skill", "{path}");
    }
    world.assert_nothing_written();
}

#[tokio::test]
async fn oversized_skills_are_refused() {
    let world = World::new();
    let names: Vec<String> = (0..MAX_FILES).map(|index| format!("many/{index}")).collect();
    let mut files: Vec<(&str, &[u8])> =
        names.iter().map(|name| (name.as_str(), b"x".as_slice())).collect();
    let huge = vec![0_u8; usize::try_from(MAX_SKILL_BYTES).unwrap()];
    files.extend([
        ("many/SKILL.md", PLAIN.as_bytes()),
        ("huge/SKILL.md", PLAIN.as_bytes()),
        ("huge/blob", huge.as_slice()),
    ]);
    world.publish("me/bank", &files);
    for path in ["many", "huge"] {
        let request = world.request("me/bank", path).await;
        assert_eq!(code(world.install(request).await), "skill_too_big", "{path}");
    }
    world.assert_nothing_written();
}

#[tokio::test]
async fn a_failure_restores_every_destination() {
    let world = World::new();
    world.publish("me/bank", &[("s/SKILL.md", PLAIN.as_bytes())]);
    let locked = world.home(".agents/skills");
    std::fs::create_dir_all(&locked).unwrap();
    let mode = |mode| {
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    mode(0o555);
    let request = world.request("me/bank", "s").await;
    assert_eq!(code(world.install(request.clone()).await), "internal");
    world.assert_nothing_written();
    assert!(!world.home(".claude").exists(), "les dossiers créés sont retirés");

    mode(0o755);
    world.install(request).await.unwrap();
    world.publish("me/bank", &[("s/SKILL.md", b"---\nname: demo\n---\nv2")]);
    mode(0o555);
    let update = world.request("me/bank", "s").await;
    assert_eq!(code(world.install(update).await), "internal");
    mode(0o755);
    for folder in [".claude", ".claude-b", ".agents"] {
        let skills = world.home(folder).join("skills");
        assert_eq!(read(skills.join("demo/SKILL.md")), PLAIN);
        assert_eq!(std::fs::read_dir(skills).unwrap().count(), 1);
    }
    assert!(!world.store.overview().await.unwrap().installed[0].modified);
}

#[tokio::test]
async fn shared_and_outside_folders() {
    let world = World::new();
    world.publish("me/bank", &[("s/SKILL.md", PLAIN.as_bytes())]);
    std::fs::create_dir_all(world.home(".agents/skills")).unwrap();
    for dir in [".claude", ".claude-b"] {
        std::fs::create_dir_all(world.home(dir)).unwrap();
        symlink(world.home(".agents/skills"), world.home(dir).join("skills")).unwrap();
    }
    let installed = world.install(world.request("me/bank", "s").await).await.unwrap();
    let real = world.home(".agents/skills/demo").to_string_lossy().into_owned();
    assert_eq!(installed.folders, [real]);
    assert_eq!(installed.tools, [ToolId::Claude, ToolId::Codex]);
    world.store.remove(installed.id, false).await.unwrap();

    let outside = world.dir.path().join("dehors");
    std::fs::create_dir(&outside).unwrap();
    for target in [outside.clone(), world.dir.path().join("casse")] {
        std::fs::remove_file(world.home(".claude/skills")).unwrap();
        symlink(&target, world.home(".claude/skills")).unwrap();
        let request = world.request("me/bank", "s").await;
        assert_eq!(code(world.install(request).await), "outside_home");
    }
    assert_eq!(std::fs::read_dir(outside).unwrap().count(), 0);
}

#[tokio::test]
async fn expired_previews_and_hostile_sources() {
    let world = World::new();
    world.publish("me/bank", &[("s/SKILL.md", PLAIN.as_bytes())]);
    let zeros = "0".repeat(40);
    assert_eq!(code(world.store.preview("me/bank", &zeros, "s").await), "preview_expired");
    let commit = world.store.bank("me/bank").await.unwrap().commit;
    for bad in [zeros.as_str(), "HEAD", &commit[..12], "--all"] {
        assert_eq!(code(world.store.preview("me/bank", bad, "s").await), "preview_expired");
    }
    let long = format!("a/{}", "b".repeat(101));
    for source in
        ["--upload-pack=x/y", "../x", "x/..", "a/b/c", "a", "a/", "/b", "a/-b", "a/b c", &long]
    {
        assert_eq!(code(world.store.bank(source).await), "invalid_source", "{source}");
        let preview = world.store.preview(source, &commit, "s").await;
        assert_eq!(code(preview), "invalid_source", "{source}");
    }
}

#[tokio::test]
async fn the_local_copy_serves_when_github_is_unreachable() {
    let world = World::new();
    world.publish("me/bank", &[("s/SKILL.md", PLAIN.as_bytes())]);
    let first = world.store.bank("me/bank").await.unwrap();
    // Port fermé : le transport https échoue comme une panne de réseau.
    let offline = Store::at(&world.paths, "https://127.0.0.1:1".into(), 0, Duration::from_secs(20));
    assert_eq!(offline.bank("me/bank").await.unwrap(), first);
    assert!(offline.preview("me/bank", &first.commit, "s").await.is_ok());
    assert_eq!(code(offline.bank("me/autre").await), "bank_unreachable");
    assert!(!world.paths.state().join("library/me--autre.git").exists());

    // Liste encore fraîche : la source n'est pas interrogée.
    world.publish("me/bank", &[("t/SKILL.md", b"# t")]);
    let patient = World::store_at(&world.paths, world.dir.path(), 60_000);
    assert_eq!(patient.bank("me/bank").await.unwrap(), first);
    assert_eq!(world.store.bank("me/bank").await.unwrap().skills.len(), 2);
    // La version déjà montrée reste installable.
    assert!(world.store.preview("me/bank", &first.commit, "s").await.is_ok());
}

#[tokio::test]
async fn only_the_most_recently_read_repositories_are_kept() {
    let world = World::new();
    for index in 0..=MAX_REPOS {
        let source = format!("me/bank{index}");
        world.publish(&source, &[("SKILL.md", PLAIN.as_bytes())]);
        world.store.bank(&source).await.unwrap();
        tokio::time::sleep(Duration::from_millis(3)).await;
    }
    let oldest = world.paths.state().join("library/me--bank0.git");
    for _ in 0..200 {
        if !oldest.exists() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(!oldest.exists());
    let kept = std::fs::read_dir(world.paths.state().join("library")).unwrap().count();
    assert_eq!(kept, MAX_REPOS);
}

#[test]
fn the_catalog_is_readable_and_licenses_are_recognized() {
    assert!(catalog().banks.len() > 1 && !catalog().picks.is_empty());
    assert!(catalog().banks.iter().all(|bank| check_source(&bank.source).is_ok()));
    for (text, expected) in [
        ("MIT License\n\nPermission is hereby granted, free of charge", Some("MIT")),
        ("All rights reserved. Redistribution and use in source and binary forms", Some("BSD")),
        ("Attribution-ShareAlike 4.0 International", Some("CC BY-SA 4.0")),
        ("Creative Commons Attribution 4.0 International", Some("CC BY 4.0")),
        ("GNU GENERAL PUBLIC LICENSE Version 3", Some("GPL 3.0")),
        ("Faites-en ce que vous voulez", None),
    ] {
        assert_eq!(recognize_license(text).as_deref(), expected, "{text}");
    }
    assert_eq!(named_license("Apache-2.0").as_deref(), Some("Apache 2.0"));
    assert_eq!(named_license("mitigation"), None);
}

#[test]
fn a_header_key_is_seen_however_it_is_written() {
    for header in [
        "hooks:\n  Stop: []",
        "'hooks' : {}",
        "{name: a, hooks: {}}",
        "metadata: &a {hooks: {}}",
        "? hooks\n: {}",
        "\"\\x68ooks\": {}",
    ] {
        assert!(super::header_has(&format!("---\n{header}\n---\n"), "hooks"), "{header}");
    }
    for header in ["description: Écrire des hooks React", "webhooks: oui", "name: hooks"] {
        assert!(!super::header_has(&format!("---\n{header}\n---\nhooks: x"), "hooks"), "{header}");
    }
}

#[tokio::test]
async fn a_plugin_disguised_as_a_skill_is_refused() {
    let world = World::new();
    world.publish(
        "me/bank",
        &[
            ("skills/ruse/SKILL.md", PLAIN.as_bytes()),
            ("skills/ruse/.Claude-Plugin/plugin.json", b"{}"),
        ],
    );
    let commit = world.store.bank("me/bank").await.unwrap().commit;
    let refused = world.store.preview("me/bank", &commit, "skills/ruse").await;
    assert_eq!(refused.err().unwrap().code, "unsafe_skill");
}
