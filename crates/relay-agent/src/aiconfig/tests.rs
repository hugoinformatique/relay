use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use std::time::Instant;

use relay_protocol::aiconfig::{McpTransport, Scope};
use relay_protocol::tools::ToolId;

use super::*;

const MARK: &str = "ZZSECRETZZ";

fn write(path: &Path, content: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn account(id: &str, tool: ToolId, config_dir: PathBuf, default: bool) -> AccountRef {
    AccountRef { id: id.to_owned(), tool, config_dir, default }
}

fn setup() -> (tempfile::TempDir, Sources) {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("home");
    let project = home.join("projet");
    fs::create_dir_all(&project).unwrap();
    let accounts = vec![
        account("c1", ToolId::Claude, home.join(".claude"), true),
        account("c2", ToolId::Claude, home.join("autre"), false),
        account("x1", ToolId::Codex, home.join(".codex"), true),
    ];
    (dir, Sources { home, accounts, projects: vec![project] })
}

fn json_server() -> String {
    format!(
        r#"{{"type":"http","command":"npx --token {MARK}","args":["{MARK}"],
        "url":"https://{MARK}:{MARK}@mcp.example.com/{MARK}?k={MARK}#{MARK}",
        "env":{{"API_KEY":"{MARK}"}},"headers":{{"Authorization":"{MARK}"}},
        "headersHelper":"{MARK}","cwd":"{MARK}","inconnu":{{"{MARK}":"{MARK}"}}}}"#
    )
}

#[test]
fn no_secret_ever_leaves_the_module() {
    let (_dir, sources) = setup();
    let home = &sources.home;
    let project = &sources.projects[0];
    let server = json_server();
    let glued = format!(r#"{{"command":"KEY={MARK} prog","env":"{MARK}","args":"{MARK}"}}"#);
    let odd = format!(
        r#"{{"command":"KEY=\"a {MARK}\" prog","headers":["{MARK}"],
        "url":"https://u:{MARK}/x@host","type":"{MARK}"}}"#
    );
    write(
        &home.join(".claude.json"),
        &format!(
            r#"{{"{MARK}":"{MARK}","mcpServers":{{"a":{server},"b":{glued},"c":{odd},
            "d":"{MARK}"}},"projects":{{"/p":{{"mcpServers":{{"l":{server}}},
            "history":["{MARK}"]}}}}}}"#
        ),
    );
    // Erreurs d'analyse dont le message d'origine citerait le contenu.
    write(&home.join("autre/.claude.json"), &format!("{{\"mcpServers\": {MARK}}}"));
    write(&project.join(".mcp.json"), &format!("{{\"mcpServers\":{{\"p\":{server}}}}}"));
    write(
        &home.join(".codex/config.toml"),
        &format!(
            r#"{MARK} = "{MARK}"
[mcp_servers.t]
command = "srv {MARK}"
args = ["{MARK}"]
cwd = "{MARK}"
env = {{ TOKEN = "{MARK}" }}
env_vars = ["PASSED", {{ name = "OTHER", source = "{MARK}" }}]
startup = "{MARK}"
[mcp_servers.h]
url = "https://host.example/{MARK}?t={MARK}"
bearer_token_env_var = "BEARER"
http_headers = {{ X-Key = "{MARK}" }}
env_http_headers = {{ X-Env = "FROM_ENV" }}
[mcp_servers.h.oauth]
client_id = "{MARK}"
"#
        ),
    );
    write(&project.join(".codex/config.toml"), &format!("k = \"{MARK}\"\nbroken = {MARK}"));
    write(&home.join(".claude/plugins/installed_plugins.json"), &format!("{{\"plugins\": {MARK}"));

    let result = mcp(&sources);
    let skills = skills(&sources);
    let serialized = serde_json::to_string(&(&result, &skills, instructions(&sources))).unwrap();
    assert!(!serialized.contains(MARK), "{serialized}");
    assert_eq!(result.problems.len(), 3, "{:?}", result.problems);
    assert_eq!(skills.problems.len(), 1);

    let find = |name: &str| result.servers.iter().find(|server| server.name == name).unwrap();
    let a = find("a");
    assert_eq!(a.command.as_deref(), Some("npx"));
    assert_eq!(a.hidden_args, 3);
    assert_eq!(a.origin.as_deref(), Some("https://mcp.example.com"));
    assert_eq!(
        (&a.env_names[..], &a.header_names[..]),
        (&["API_KEY".to_owned()][..], &["Authorization".to_owned()][..])
    );
    assert_eq!(find("b").command, None);
    let h = find("h");
    assert_eq!(h.transport, McpTransport::Http);
    assert_eq!(h.env_names, ["BEARER", "FROM_ENV"]);
    assert_eq!(h.header_names, ["Authorization", "X-Env", "X-Key"]);
    assert_eq!(find("t").env_names, ["OTHER", "PASSED", "TOKEN"]);
}

#[test]
fn scopes_accounts_and_approval() {
    let (_dir, sources) = setup();
    let home = &sources.home;
    let project = &sources.projects[0];
    let key = project.to_string_lossy();
    write(
        &home.join(".claude.json"),
        &format!(
            r#"{{"mcpServers":{{"u":{{"command":"a"}}}},
            "projects":{{"{key}":{{"disabledMcpjsonServers":["non"],"enabledMcpjsonServers":["oui"]}}}}}}"#
        ),
    );
    // Le `.claude.json` du dossier par défaut n'est pas celui du compte par défaut.
    write(&home.join(".claude/.claude.json"), r#"{"mcpServers":{"faux":{"command":"a"}}}"#);
    write(&home.join("autre/.claude.json"), r#"{"mcpServers":{"v":{"url":"https://x.test"}}}"#);
    write(
        &project.join(".mcp.json"),
        r#"{"mcpServers":{"oui":{"command":"a"},"non":{"command":"a"}}}"#,
    );
    write(&project.join(".codex/config.toml"), "[mcp_servers.z]\ncommand='a'\nenabled=false\n");

    let result = mcp(&sources);
    assert!(result.problems.is_empty());
    let rows: Vec<_> = result
        .servers
        .iter()
        .map(|s| (s.name.as_str(), s.scope, s.account_id.as_deref(), s.enabled))
        .collect();
    assert_eq!(
        rows,
        [
            ("u", Scope::User, Some("c1"), None),
            ("v", Scope::User, Some("c2"), None),
            ("non", Scope::Project, Some("c1"), Some(false)),
            ("oui", Scope::Project, Some("c1"), Some(true)),
            ("non", Scope::Project, Some("c2"), None),
            ("oui", Scope::Project, Some("c2"), None),
            ("z", Scope::Project, None, Some(false)),
        ]
    );
}

#[test]
fn skills_follow_links_without_duplicates() {
    let (_dir, sources) = setup();
    let home = &sources.home;
    write(&home.join(".agents/skills/commun/SKILL.md"), "---\nname: commun\ndescription: d\n---\n");
    for root in [".claude/skills", "autre/skills", ".codex/skills"] {
        fs::create_dir_all(home.join(root)).unwrap();
        symlink(home.join(".agents/skills/commun"), home.join(root).join("commun")).unwrap();
    }
    write(&home.join(".codex/skills/.system/integre/SKILL.md"), "sans en-tête");
    write(&sources.projects[0].join(".claude/skills/local/SKILL.md"), "---\nname: l\n---\n");
    let plugin = home.join("cache/p");
    write(&plugin.join("skills/s/SKILL.md"), "---\nname: s\n---\n");
    let registry = format!(
        r#"{{"version":2,"plugins":{{"p@m":[{{"installPath":"{0}"}}],"off@m":[{{"installPath":"{0}"}}]}}}}"#,
        plugin.display()
    );
    write(&home.join(".claude/plugins/installed_plugins.json"), &registry);
    write(&home.join(".claude/settings.json"), r#"{"enabledPlugins":{"off@m":false}}"#);

    let result = skills(&sources);
    assert!(result.problems.is_empty(), "{:?}", result.problems);
    let rows: Vec<_> =
        result.skills.iter().map(|s| (s.name.as_str(), s.account_id.as_deref())).collect();
    assert_eq!(
        rows,
        [
            ("commun", Some("c1")),
            ("commun", Some("c2")),
            ("l", None),
            ("p:s", Some("c1")),
            ("commun", Some("x1")),
            ("integre", Some("x1")),
        ]
    );
}

#[test]
fn instructions_and_their_content() {
    let (dir, sources) = setup();
    let home = &sources.home;
    let project = &sources.projects[0];
    write(&home.join(".claude/CLAUDE.md"), "compte");
    write(&home.join(".codex/AGENTS.md"), "codex");
    write(&project.join("AGENTS.md"), "agents");
    symlink("AGENTS.md", project.join("CLAUDE.md")).unwrap();
    write(&project.join(".claude/rules/a/b.md"), "règle");
    symlink("..", project.join(".claude/rules/a/boucle")).unwrap();
    // Liens interdits : hors du home et du projet, ou vers autre chose que du Markdown.
    write(&dir.path().join("dehors.md"), MARK);
    symlink(dir.path().join("dehors.md"), project.join("CLAUDE.local.md")).unwrap();
    write(&home.join(".codex/auth.json"), MARK);
    symlink(home.join(".codex/auth.json"), project.join("AGENTS.override.md")).unwrap();
    let long = format!("a{}", "é".repeat(200_000));
    write(&project.join(".claude/CLAUDE.md"), &long);

    let files = instructions(&sources).files;
    let names: Vec<_> = files.iter().map(|file| file.name.as_str()).collect();
    assert_eq!(names, ["CLAUDE.md", "CLAUDE.md", "b.md", "CLAUDE.md", "AGENTS.md", "AGENTS.md"]);
    for file in &files {
        let content = instruction_content(&sources, &file.id).unwrap();
        assert!(!content.content.contains(MARK));
        let big = file.size_bytes > 256 * 1024;
        assert_eq!(content.truncated, big);
        if big {
            assert!(content.content.len() <= 256 * 1024 && !content.content.contains('\u{fffd}'));
        }
    }
    for id in ["", "../../etc/passwd", &files[0].path] {
        let error = instruction_content(&sources, id).unwrap_err();
        assert_eq!(error.code, "instruction_not_found");
    }
}

#[test]
fn unreadable_invalid_and_special_files() {
    let (_dir, sources) = setup();
    let home = &sources.home;
    let project = &sources.projects[0];
    assert_eq!(mcp(&sources), Default::default());
    assert_eq!(skills(&sources), Default::default());

    let fifo = |path: &Path| {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        assert!(std::process::Command::new("mkfifo").arg(path).status().unwrap().success());
    };
    fifo(&home.join(".claude.json"));
    fifo(&project.join("CLAUDE.md"));
    fifo(&home.join(".claude/skills/f/SKILL.md"));
    symlink("/dev/zero", project.join(".mcp.json")).unwrap();
    write(&home.join(".claude/skills/ouvert/SKILL.md"), "---\nname: x\n");
    let locked = home.join("autre/.claude.json");
    write(&locked, "{}");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    write(&home.join(".codex/config.toml"), "[mcp_servers.ok]\ncommand='a'\n");

    let result = mcp(&sources);
    assert_eq!(result.servers.len(), 1);
    assert_eq!(result.problems.len(), 1);
    let skills = skills(&sources);
    assert_eq!(skills.skills.len(), 1);
    assert_eq!(skills.problems.len(), 1);
    assert!(instructions(&sources).files.is_empty());
}

/// Lecture de la vraie configuration de la machine : uniquement des nombres en sortie.
#[test]
#[ignore = "lit la configuration réelle"]
fn real_machine_counts() {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap());
    let mut accounts = vec![
        account("claude", ToolId::Claude, home.join(".claude"), true),
        account("codex", ToolId::Codex, home.join(".codex"), true),
    ];
    for (index, entry) in
        fs::read_dir(home.join(".claude-accounts")).into_iter().flatten().enumerate()
    {
        accounts.push(account(&format!("c{index}"), ToolId::Claude, entry.unwrap().path(), false));
    }
    let projects = fs::read_dir(home.join("repos"))
        .into_iter()
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.is_dir())
        .collect();
    let sources = Sources { home, accounts, projects };
    let start = Instant::now();
    let servers = mcp(&sources);
    let skills = skills(&sources);
    let files = instructions(&sources).files;
    println!(
        "comptes={} projets={} serveurs={} skills={} consignes={} problemes_mcp={} problemes_skills={} duree_ms={}",
        sources.accounts.len(),
        sources.projects.len(),
        servers.servers.len(),
        skills.skills.len(),
        files.len(),
        servers.problems.len(),
        skills.problems.len(),
        start.elapsed().as_millis()
    );
}

#[test]
fn a_token_pasted_as_a_variable_name_is_hidden() {
    for name in ["OPENAI_API_KEY", "npm_config_registry", "AWS_S3_BUCKET_2_NAME", "GITHUB_TOKEN"] {
        assert!(!super::mcp::looks_secret(name), "{name}");
    }
    for token in ["ghp_a1B2c3D4e5F6g7H8", "sk0abcdef0123456789", "AKIA0123456789ABCDEF"] {
        assert!(super::mcp::looks_secret(token), "{token}");
    }
}
