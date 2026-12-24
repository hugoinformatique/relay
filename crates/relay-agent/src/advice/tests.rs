use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};

use super::*;
use crate::accounts::AccountRef;

fn write(path: &Path, content: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn setup() -> (tempfile::TempDir, Sources) {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("home");
    let project = home.join("site");
    fs::create_dir_all(&project).unwrap();
    let account = AccountRef {
        id: "c1".into(),
        tool: ToolId::Claude,
        config_dir: home.join(".claude"),
        default: true,
    };
    (dir, Sources { home, accounts: vec![account], projects: vec![project] })
}

fn found(sources: &Sources) -> Vec<(FindingKind, Option<String>, bool)> {
    let found = advice(sources).findings.into_iter();
    found.map(|finding| (finding.kind, finding.setting, finding.fixable)).collect()
}

#[test]
fn original_settings_raise_nothing() {
    let (_dir, sources) = setup();
    assert_eq!(found(&sources), []);
    let settings = sources.home.join(".claude/settings.json");
    write(
        &settings,
        r#"{"env":{"DISABLE_PROMPT_CACHING":"0","FORCE_PROMPT_CACHING_5M":"","ENABLE_TOOL_SEARCH":"auto"},
        "promptCacheTtl":"1h","autoCompactEnabled":true}"#,
    );
    write(&sources.home.join(".bashrc"), "# export DISABLE_PROMPT_CACHING=1\n");
    write(&sources.home.join(".claude/CLAUDE.md"), &"ligne\n".repeat(200));
    assert_eq!(found(&sources), []);
    write(&settings, "{");
    assert_eq!(found(&sources), []);
}

#[test]
fn a_fix_removes_one_setting_and_leaves_the_rest_as_it_was() {
    let (_dir, sources) = setup();
    let shared = sources.home.join("partage/settings.json");
    write(
        &shared,
        r#"{"zeta":1,"env":{"SECRET":"x","DISABLE_PROMPT_CACHING":"1"},"alpha":{"b":[1],"a":2},
        "promptCacheTtl":"5m"}"#,
    );
    fs::set_permissions(&shared, fs::Permissions::from_mode(0o640)).unwrap();
    let linked = sources.home.join(".claude/settings.json");
    fs::create_dir_all(linked.parent().unwrap()).unwrap();
    symlink(&shared, &linked).unwrap();

    let findings = advice(&sources).findings;
    assert_eq!(
        found(&sources),
        [
            (FindingKind::CacheOff, Some("env.DISABLE_PROMPT_CACHING".into()), true),
            (FindingKind::CacheShort, Some("promptCacheTtl".into()), true),
        ]
    );
    // Rien de ce que contient le fichier ne sort, sauf le nom du réglage.
    assert!(!serde_json::to_string(&findings).unwrap().contains("SECRET"));

    fix(&sources, &findings[0].id).unwrap();
    let after = fs::read_to_string(&shared).unwrap();
    let expected = "{\n  \"zeta\": 1,\n  \"env\": {\n    \"SECRET\": \"x\"\n  },\n  \"alpha\": {\n    \
                    \"b\": [\n      1\n    ],\n    \"a\": 2\n  },\n  \"promptCacheTtl\": \"5m\"\n}\n";
    assert_eq!(after, expected);
    assert!(linked.symlink_metadata().unwrap().is_symlink());
    assert_eq!(fs::metadata(&shared).unwrap().permissions().mode() & 0o777, 0o640);
    assert_eq!(fix(&sources, &findings[0].id).unwrap_err().code, "finding_not_found");
}

#[test]
fn what_is_not_ours_is_shown_but_never_changed() {
    let (dir, sources) = setup();
    write(&sources.home.join(".bashrc"), "alias a=b\n  export DISABLE_PROMPT_CACHING='1' # test\n");
    let outside = dir.path().join("ailleurs.json");
    write(&outside, r#"{"autoCompactEnabled":false}"#);
    let project = sources.projects[0].join(".claude/settings.json");
    fs::create_dir_all(project.parent().unwrap()).unwrap();
    symlink(&outside, &project).unwrap();
    write(&sources.projects[0].join("CLAUDE.md"), &"ligne\n".repeat(201));

    let findings = advice(&sources).findings;
    let seen: Vec<_> = findings.iter().map(|f| (f.kind, f.lines, f.fixable)).collect();
    assert_eq!(
        seen,
        [
            (FindingKind::CompactionOff, None, false),
            (FindingKind::CacheOff, Some(2), false),
            (FindingKind::LongInstructions, Some(201), false),
        ]
    );
    for finding in &findings {
        assert_eq!(fix(&sources, &finding.id).unwrap_err().code, "finding_not_fixable");
    }
    assert_eq!(fs::read_to_string(&outside).unwrap(), r#"{"autoCompactEnabled":false}"#);
}

#[test]
fn tools_loaded_upfront_only_matter_with_mcp_servers() {
    let (_dir, sources) = setup();
    write(&sources.home.join(".claude/settings.json"), r#"{"env":{"ENABLE_TOOL_SEARCH":"false"}}"#);
    assert_eq!(found(&sources), []);
    write(&sources.home.join(".claude.json"), r#"{"mcpServers":{"a":{"command":"prog"}}}"#);
    assert_eq!(found(&sources).len(), 1);
}
