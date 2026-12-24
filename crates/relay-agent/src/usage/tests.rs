use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime};

use serde_json::{Value, json};

use super::statusline::respond;
use super::*;

fn account(dir: &Path, tool: ToolId) -> AccountRef {
    AccountRef { id: format!("{tool:?}"), tool, config_dir: dir.to_path_buf(), default: true }
}

fn iso(days_ago: i64) -> String {
    let at = Timestamp::now().as_second() - days_ago * 86_400;
    Timestamp::from_second(at).unwrap().to_string()
}

fn append(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut file = std::fs::OpenOptions::new().create(true).append(true).open(path).unwrap();
    file.write_all(text.as_bytes()).unwrap();
}

fn line(value: &Value) -> String {
    format!("{value}\n")
}

fn reply(id: &str, input: u64, output: u64) -> String {
    line(&json!({
        "type": "assistant", "timestamp": iso(0), "sessionId": "conv-1", "requestId": "r",
        "message": {"id": id, "model": "claude-test", "usage": {
            "input_tokens": input, "cache_creation_input_tokens": 3,
            "cache_read_input_tokens": 5, "output_tokens": output}}
    }))
}

fn tokens(input: u64, cache_read: u64, cache_write: u64, output: u64) -> TokenUsage {
    TokenUsage { input, cache_read, cache_write, output }
}

fn link(conversation: &str) -> SessionLink {
    SessionLink {
        session_id: "term".into(),
        conversation_id: conversation.into(),
        account_id: "Claude".into(),
    }
}

struct Fixture {
    root: tempfile::TempDir,
    index: UsageIndex,
    accounts: Vec<AccountRef>,
}

impl Fixture {
    fn new(tool: ToolId) -> Self {
        let root = tempfile::tempdir().unwrap();
        let index = UsageIndex::new(root.path().join("state"));
        let accounts = vec![account(&root.path().join("config"), tool)];
        Self { root, index, accounts }
    }

    fn claude_file(&self) -> PathBuf {
        self.accounts[0].config_dir.join("projects/p/conv-1.jsonl")
    }

    async fn read(&self) -> AccountUsage {
        self.index.refresh(&self.accounts).await;
        self.index.usage(30, &[], &self.accounts, &[]).accounts.remove(0)
    }
}

#[tokio::test]
async fn claude_deduplicates_across_reads_and_waits_for_whole_lines() {
    let f = Fixture::new(ToolId::Claude);
    let path = f.claude_file();
    append(&path, &reply("m1", 10, 1));
    append(&path, &reply("m1", 10, 2));
    assert_eq!(f.read().await.tokens, Some(tokens(10, 5, 3, 2)));

    // Même réponse réécrite à la lecture suivante, puis une ligne inachevée.
    append(&path, &reply("m1", 10, 7));
    let second = reply("m2", 100, 200);
    let (start, end) = second.split_at(40);
    append(&path, start);
    assert_eq!(f.read().await.tokens, Some(tokens(10, 5, 3, 7)));
    append(&path, end);
    assert_eq!(f.read().await.tokens, Some(tokens(110, 10, 6, 207)));
    assert!(!f.index.refresh(&f.accounts).await);

    // Des lignes sans intérêt ne changent rien.
    append(&path, "{\"type\":\"user\"}\n");
    assert!(!f.index.refresh(&f.accounts).await);
}

#[tokio::test]
async fn truncated_or_rewritten_file_is_read_again() {
    let f = Fixture::new(ToolId::Claude);
    let path = f.claude_file();
    append(&path, &(reply("m1", 10, 1) + &reply("m2", 10, 1)));
    f.read().await;
    std::fs::write(&path, reply("m3", 4, 4)).unwrap();
    assert_eq!(f.read().await.tokens, Some(tokens(4, 5, 3, 4)));
    // Réécrit sur place en plus long.
    std::fs::write(&path, reply("m4", 1, 1) + &reply("m5", 1, 1)).unwrap();
    assert_eq!(f.read().await.tokens, Some(tokens(2, 10, 6, 2)));
}

#[tokio::test]
async fn invalid_lines_and_missing_fields_are_ignored() {
    let f = Fixture::new(ToolId::Claude);
    assert_eq!(f.read().await.tokens, None);
    let path = f.claude_file();
    append(&path, "{\"type\":\"assistant\",\"usage\" cassé\n");
    append(&path, "{\"type\":\"assistant\",\"message\":{\"usage\":{\"input_tokens\":\"x\"}}}\n");
    append(&path, "{\"type\":\"assistant\",\"message\":{\"usage\":{}},\"timestamp\":12}\n");
    assert_eq!(f.read().await.tokens, None);
    let usage = f.index.usage(1000, &[link("conv-1")], &f.accounts, &[]);
    assert_eq!(usage.days, 90);
    assert_eq!(usage.sessions[0].tokens, None);
    assert_eq!(usage.sessions[0].model, None);
    assert!(!usage.indexing);
}

#[tokio::test]
async fn copies_are_counted_once_and_subagents_join_their_conversation() {
    let f = Fixture::new(ToolId::Claude);
    let projects = f.accounts[0].config_dir.join("projects");
    append(&projects.join("p/conv-1.jsonl"), &reply("m1", 10, 1));
    append(&projects.join("q/conv-1.jsonl"), &(reply("m1", 10, 1) + &reply("m2", 10, 1)));
    append(&projects.join("p/conv-1/subagents/agent-a.jsonl"), &reply("s1", 1, 1));
    assert_eq!(f.read().await.tokens, Some(tokens(21, 15, 9, 3)));
    let usage = f.index.usage(1, &[link("conv-1")], &f.accounts, &[]);
    assert_eq!(usage.sessions[0].tokens, Some(tokens(21, 15, 9, 3)));
    assert_eq!(usage.sessions[0].model.as_deref(), Some("claude-test"));
}

/// Deux comptes et une conversation qui passe de l'un à l'autre, journal recopié compris.
struct Pair {
    fixture: Fixture,
    journal: &'static str,
}

impl Pair {
    fn new(tool: ToolId, journal: &'static str) -> Self {
        let mut fixture = Fixture::new(tool);
        let other = fixture.root.path().join("autre");
        fixture.accounts.push(AccountRef { id: "autre".into(), ..account(&other, tool) });
        Self { fixture, journal }
    }

    fn append(&self, account: usize, text: &str) {
        append(&self.fixture.accounts[account].config_dir.join(self.journal), text);
    }

    async fn go(&self, from: usize, to: usize, conversation: &str) {
        let Fixture { index, accounts, .. } = &self.fixture;
        index.refresh(accounts).await;
        let (from, to) = (&accounts[from], &accounts[to]);
        assert_eq!(index.journals(from, conversation), [from.config_dir.join(self.journal)]);
        let gone = index.leaving(from, to, conversation);
        let target = to.config_dir.join(self.journal);
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::copy(from.config_dir.join(self.journal), target).unwrap();
        index.moved(gone).unwrap();
    }

    async fn read(&self) -> Vec<AccountUsage> {
        // Un agent relancé doit retrouver la même répartition.
        let index = UsageIndex::new(self.fixture.root.path().join("state"));
        self.fixture.index.refresh(&self.fixture.accounts).await;
        index.refresh(&self.fixture.accounts).await;
        let read = |index: &UsageIndex| index.usage(30, &[], &self.fixture.accounts, &[]).accounts;
        assert_eq!(read(&index), read(&self.fixture.index));
        read(&index)
    }
}

#[tokio::test]
async fn each_account_counts_its_own_part_of_a_moved_conversation() {
    let f = Pair::new(ToolId::Claude, "projects/p/conv-1.jsonl");
    f.append(0, &reply("m1", 100, 1));
    f.go(0, 1, "conv-1").await;
    let used = |accounts: &[AccountUsage]| -> Vec<Option<u64>> {
        accounts.iter().map(|a| a.tokens.as_ref().map(|tokens| tokens.input)).collect()
    };
    assert_eq!(used(&f.read().await), [Some(100), None]);
    f.append(1, &reply("m2", 20, 1));
    assert_eq!(used(&f.read().await), [Some(100), Some(20)]);

    f.go(1, 0, "conv-1").await;
    f.append(0, &reply("m3", 3, 1));
    let accounts = f.read().await;
    assert_eq!(used(&accounts), [Some(103), Some(20)]);
    let replies =
        |a: &AccountUsage| a.daily.iter().filter_map(|d| Some(d.habits.as_ref()?.replies)).sum();
    let replies: Vec<u64> = accounts.iter().map(replies).collect();
    assert_eq!(replies, [2, 1]);
    // La conversation, elle, garde tout.
    let usage = f.fixture.index.usage(30, &[link("conv-1")], &f.fixture.accounts, &[]);
    assert_eq!(usage.sessions[0].tokens.as_ref().unwrap().input, 123);
}

#[tokio::test]
async fn the_limits_in_a_copied_journal_stay_those_of_their_account() {
    let f = Pair::new(ToolId::Codex, "sessions/2026/01/02/rollout-x.jsonl");
    let rates = |used: f64, plan: &str| {
        let reset = Timestamp::now().as_second() + 3600;
        json!({"limit_id": "codex", "plan_type": plan,
            "primary": {"used_percent": used, "window_minutes": 300, "resets_at": reset}})
    };
    let known = |accounts: &[AccountUsage]| -> Vec<Option<(f64, String)>> {
        let known = |a: &AccountUsage| {
            Some((a.rate_limits.as_ref()?.limits[0].used_percent, a.plan.clone()?))
        };
        accounts.iter().map(known).collect()
    };
    let meta = json!({"type": "session_meta", "timestamp": iso(0), "payload": {"id": "cx-1"}});
    f.append(0, &(line(&meta) + &count(0, [100, 0, 1], [100, 0, 1], rates(100.0, "plus"))));
    f.go(0, 1, "cx-1").await;
    let first = Some((100.0, "plus".to_owned()));
    assert_eq!(known(&f.read().await), [first.clone(), None]);

    // Les relevés portent la seconde : le suivant doit être postérieur au passage.
    tokio::time::sleep(Duration::from_millis(1100)).await;
    f.append(1, &count(0, [130, 0, 1], [30, 0, 0], rates(4.0, "pro")));
    let second = Some((4.0, "pro".to_owned()));
    assert_eq!(known(&f.read().await), [first.clone(), second.clone()]);
    f.go(1, 0, "cx-1").await;
    assert_eq!(known(&f.read().await), [first, second]);
}

#[tokio::test]
async fn index_survives_restart_and_deleted_journals() {
    let f = Fixture::new(ToolId::Claude);
    append(&f.claude_file(), &reply("m1", 10, 1));
    f.read().await;
    let restarted = UsageIndex::new(f.root.path().join("state"));
    assert!(restarted.usage(1, &[], &f.accounts, &[]).indexing);
    assert!(!restarted.refresh(&f.accounts).await);
    append(&f.claude_file(), &reply("m1", 10, 9));
    assert!(restarted.refresh(&f.accounts).await);
    let expected = Some(tokens(10, 5, 3, 9));
    assert_eq!(restarted.usage(1, &[], &f.accounts, &[]).accounts[0].tokens, expected);
    std::fs::remove_file(f.claude_file()).unwrap();
    restarted.refresh(&f.accounts).await;
    assert_eq!(restarted.usage(1, &[], &f.accounts, &[]).accounts[0].tokens, expected);
}

#[tokio::test]
async fn old_files_are_not_read() {
    let f = Fixture::new(ToolId::Claude);
    append(&f.claude_file(), &reply("m1", 10, 1));
    let old = SystemTime::now() - Duration::from_secs(91 * 86_400);
    std::fs::File::options().write(true).open(f.claude_file()).unwrap().set_modified(old).unwrap();
    assert_eq!(f.read().await.tokens, None);
}

fn count(days_ago: i64, total: [u64; 3], last: [u64; 3], rates: Value) -> String {
    let usage = |[input, cached, output]: [u64; 3]| {
        json!({"input_tokens": input, "cached_input_tokens": cached, "output_tokens": output,
               "total_tokens": input + output})
    };
    line(&json!({"type": "event_msg", "timestamp": iso(days_ago), "payload": {
        "type": "token_count",
        "info": {"total_token_usage": usage(total), "last_token_usage": usage(last)},
        "rate_limits": rates}}))
}

#[tokio::test]
async fn codex_cumulative_totals_become_daily_usage_without_cache_in_input() {
    let f = Fixture::new(ToolId::Codex);
    let path = f.accounts[0].config_dir.join("sessions/2026/01/02/rollout-x.jsonl");
    let future = Timestamp::now().as_second() + 3600;
    let rates = json!({"limit_id": "codex", "plan_type": "plus",
        "primary": {"used_percent": 12.5, "window_minutes": 300, "resets_at": 1000},
        "secondary": {"used_percent": 40.0, "window_minutes": 10080, "resets_at": future}});
    let meta = json!({"type": "session_meta", "timestamp": iso(2),
        "payload": {"id": "cx-1"}});
    append(&path, &line(&meta));
    append(&path, &count(2, [100, 60, 10], [100, 60, 10], Value::Null));
    append(&path, "{\"payload\":{\"type\":\"token_count\",\"info\":null}}\n");
    f.read().await;
    append(&path, &count(0, [300, 160, 30], [200, 100, 20], rates));
    append(&path, &count(0, [300, 160, 30], [200, 100, 20], Value::Null));
    let usage = f.read().await;

    assert_eq!(usage.tokens, Some(tokens(140, 160, 0, 30)));
    let daily: Vec<&TokenUsage> = usage.daily.iter().map(|d| &d.tokens).collect();
    assert_eq!(daily, [&tokens(40, 60, 0, 10), &tokens(100, 100, 0, 20)]);
    assert_eq!(usage.plan.as_deref(), Some("plus"));
    let limits = usage.rate_limits.unwrap();
    assert_eq!(limits.limits.len(), 1);
    assert_eq!(limits.limits[0].window_minutes, 10080);
    assert_eq!(limits.limits[0].resets_at_ms, Some(future * 1000));
    assert_eq!(usage.renewed_minutes, [300]);
    assert_eq!(f.index.usage(1, &[], &f.accounts, &[]).accounts[0].daily.len(), 1);
    let session = f.index.usage(1, &[link("cx-1")], &f.accounts, &[]).sessions.remove(0);
    assert_eq!(session.tokens, Some(tokens(140, 160, 0, 30)));
}

fn status(session: &str, reset: i64) -> Vec<u8> {
    json!({"session_id": session, "transcript_path": "/secret", "model": {"id": "claude-test",
        "display_name": "Test"}, "cost": {"total_cost_usd": 1.5},
        "context_window": {"used_percentage": 42},
        "rate_limits": {"five_hour": {"used_percentage": 10, "resets_at": 1},
                        "seven_day": {"used_percentage": 20, "resets_at": reset}}})
    .to_string()
    .into_bytes()
}

#[tokio::test]
async fn statusline_is_recorded_without_leaving_its_directory() {
    let f = Fixture::new(ToolId::Claude);
    let state = f.root.path().join("state");
    let config = &f.accounts[0].config_dir;
    let reset = Timestamp::now().as_second() + 3600;
    record_statusline(&state, config, &status("../../x", reset)).unwrap();
    assert!(record_statusline(&state, config, b"{").is_err());

    let names: Vec<_> = std::fs::read_dir(state.join("statusline")).unwrap().collect();
    assert_eq!(names.len(), 2);
    assert!(!f.root.path().join("x").exists() && !f.root.path().join("x.json").exists());
    for entry in names {
        let text = std::fs::read_to_string(entry.unwrap().path()).unwrap();
        assert!(!text.contains("/secret"));
    }

    // Une fenêtre absente du relevé suivant est conservée.
    record_statusline(&state, config, br#"{"rate_limits":{"five_hour":{}}}"#).unwrap();
    assert!(f.index.refresh(&f.accounts).await);
    let usage = f.index.usage(1, &[link("../../x")], &f.accounts, &[]);
    let limits = usage.accounts[0].rate_limits.as_ref().unwrap();
    assert_eq!(limits.source, UsageSource::Statusline);
    assert_eq!(limits.limits.len(), 1);
    assert_eq!(limits.limits[0].window_minutes, 10080);
    assert_eq!(usage.accounts[0].renewed_minutes, [300]);
    let session = &usage.sessions[0];
    assert_eq!(session.context_used_percent, Some(42.0));
    assert_eq!(session.cost_usd, Some(1.5));
    assert_eq!(session.model.as_deref(), Some("claude-test"));
}

#[tokio::test]
async fn existing_statusline_is_chained() {
    let f = Fixture::new(ToolId::Claude);
    let state = f.root.path().join("state");
    let config = f.accounts[0].config_dir.clone();
    std::fs::create_dir_all(&config).unwrap();
    let set = |command: &str| {
        let settings = json!({"statusLine": {"type": "command", "command": command}});
        std::fs::write(config.join("settings.json"), settings.to_string()).unwrap();
    };
    let input = status("conv-1", 2);
    let short = "Test · contexte 42 %\n".as_bytes();

    assert_eq!(respond(&state, &config, &input, false).await, short);
    set("cat");
    assert_eq!(respond(&state, &config, &input, false).await, input);
    assert_eq!(respond(&state, &config, &input, true).await, short);
    set("/usr/bin/relay-agent statusline");
    assert_eq!(respond(&state, &config, &input, false).await, short);
    set("exit 1");
    assert_eq!(respond(&state, &config, &input, false).await, short);
    set("sleep 30 | cat");
    let started = Instant::now();
    assert_eq!(respond(&state, &config, &input, false).await, short);
    assert!(started.elapsed() < Duration::from_secs(10));
    // Un dossier d'état inutilisable n'empêche pas l'affichage.
    set("printf ok");
    let blocked = config.join("settings.json");
    assert_eq!(respond(&blocked, &config, &input, false).await, b"ok");
}

/// `RELAY_USAGE_DIRS="claude:/chemin,codex:/chemin"`. N'affiche que des mesures et des totaux.
#[tokio::test]
#[ignore = "lit les vrais journaux de la machine"]
async fn index_real_journals() {
    let dirs = std::env::var("RELAY_USAGE_DIRS").expect("RELAY_USAGE_DIRS");
    let accounts: Vec<AccountRef> = dirs
        .split(',')
        .enumerate()
        .map(|(number, entry)| {
            let (tool, dir) = entry.split_once(':').expect("outil:chemin");
            let tool = if tool == "codex" { ToolId::Codex } else { ToolId::Claude };
            AccountRef { id: number.to_string(), ..account(Path::new(dir), tool) }
        })
        .collect();
    let state = tempfile::tempdir().unwrap();
    let index = UsageIndex::new(state.path().to_path_buf());
    for pass in 1..=2 {
        let started = Instant::now();
        let changed = index.refresh(&accounts).await;
        println!("passage {pass} : {:?}, changement {changed}", started.elapsed());
    }
    let restarted = UsageIndex::new(state.path().to_path_buf());
    let started = Instant::now();
    restarted.refresh(&accounts).await;
    println!("redémarrage : {:?}", started.elapsed());
    println!("fichiers : {}", index.inner.lock().index.files.len());
    let size = std::fs::metadata(state.path().join(INDEX_FILE)).map_or(0, |meta| meta.len());
    println!("index : {size} octets");
    for account in index.usage(90, &[], &accounts, &[]).accounts {
        println!("compte {} {:?} : {:?}", account.account_id, account.tool, account.tokens);
    }
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    status.lines().filter(|line| line.starts_with("VmHWM")).for_each(|line| println!("{line}"));
}

fn reply_in(cwd: Option<&Path>, id: &str, input: u64) -> String {
    let mut value: Value = serde_json::from_str(&reply(id, input, 1)).unwrap();
    if let Some(cwd) = cwd {
        value["cwd"] = json!(cwd);
    }
    line(&value)
}

#[tokio::test]
async fn projects_split_the_same_tokens_as_accounts() {
    let claude = Fixture::new(ToolId::Claude);
    let root = claude.root.path().canonicalize().unwrap();
    let (outer, inner, linked) = (root.join("code"), root.join("code/site"), root.join("wt"));
    std::fs::create_dir_all(inner.join(".git/worktrees/wt")).unwrap();
    std::fs::create_dir_all(linked.join("src")).unwrap();
    let pointer = format!("gitdir: {}\n", inner.join(".git/worktrees/wt").display());
    std::fs::write(linked.join(".git"), pointer).unwrap();

    let mut accounts = claude.accounts.clone();
    accounts.push(account(&root.join("codex"), ToolId::Codex));
    append(
        &claude.claude_file(),
        &(reply_in(Some(&inner.join("src")), "m1", 100)
            + &reply_in(Some(&linked.join("src")), "m2", 10)
            + &reply_in(Some(&outer), "m3", 20)
            + &reply_in(Some(&root.join("ailleurs")), "m4", 1)
            + &reply_in(None, "m5", 2)),
    );
    let rollout = accounts[1].config_dir.join("sessions/2026/01/02/rollout-x.jsonl");
    let meta = json!({"type": "session_meta", "timestamp": iso(0),
        "payload": {"id": "cx-1", "cwd": outer}});
    let turn = json!({"type": "turn_context", "timestamp": iso(0), "payload": {"cwd": inner}});
    append(&rollout, &(line(&meta) + &count(0, [50, 0, 5], [50, 0, 5], Value::Null)));
    append(&rollout, &(line(&turn) + &count(0, [70, 0, 9], [20, 0, 4], Value::Null)));
    claude.index.refresh(&accounts).await;

    let projects = [outer.clone(), inner.clone()];
    let usage = claude.index.usage(7, &[], &accounts, &projects);
    let named: Vec<(Option<&str>, u64)> =
        usage.projects.iter().map(|p| (p.name.as_deref(), p.tokens.input)).collect();
    assert_eq!(named, [(Some("site"), 130), (Some("code"), 70), (None, 3)]);
    assert_eq!(usage.projects[0].project_id, Some(util::path_id(&inner)));
    let tools: Vec<ToolId> = usage.projects[0].tools.iter().map(|used| used.tool).collect();
    assert_eq!(tools, [ToolId::Claude, ToolId::Codex]);
    assert!(usage.projects[0].last_used_at_ms.is_some());

    let sum = |all: Vec<&TokenUsage>| {
        all.into_iter().fold(TokenUsage::default(), |mut total, tokens| {
            add(&mut total, tokens);
            total
        })
    };
    let by_account = sum(usage.accounts.iter().filter_map(|a| a.tokens.as_ref()).collect());
    assert_eq!(sum(usage.projects.iter().map(|p| &p.tokens).collect()), by_account);
    let days = usage.projects.iter().flat_map(|p| p.daily.iter().map(|d| &d.tokens));
    assert_eq!(sum(days.collect()), by_account);
}

#[tokio::test]
async fn an_index_of_the_previous_version_is_read_again_without_losing_anything() {
    let f = Fixture::new(ToolId::Claude);
    let cwd = f.root.path().join("projet");
    append(&f.claude_file(), &reply_in(Some(&cwd), "m1", 10));
    f.read().await;
    // Remet l'index au format 1, avec en plus un journal que la CLI a effacé depuis.
    let path = f.root.path().join("state").join(INDEX_FILE);
    let mut index: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    let file = index["files"].as_object().unwrap().values().next().unwrap().clone();
    let day = file["data"]["folders"][cwd.to_str().unwrap()]["days"].clone();
    index["version"] = json!(1);
    for file in index["files"].as_object_mut().unwrap().values_mut() {
        file["data"]["days"] = day.clone();
        file["data"].as_object_mut().unwrap().remove("folders");
    }
    let mut gone = file;
    gone["data"]["conversation_id"] = json!("conv-2");
    gone["data"]["days"] = day;
    gone["data"].as_object_mut().unwrap().remove("folders");
    index["files"]["/disparu/conv-2.jsonl"] = gone;
    std::fs::write(&path, index.to_string()).unwrap();

    let restarted = UsageIndex::new(f.root.path().join("state"));
    restarted.refresh(&f.accounts).await;
    let usage = restarted.usage(1, &[], &f.accounts, std::slice::from_ref(&cwd));
    assert_eq!(usage.accounts[0].tokens, Some(tokens(20, 10, 6, 2)));
    let split: Vec<(bool, u64)> =
        usage.projects.iter().map(|p| (p.project_id.is_some(), p.tokens.input)).collect();
    assert_eq!(split, [(false, 10), (true, 10)]);
}

/// Réponse à une minute donnée, avec un cache d'une heure.
fn reply_at(id: &str, minute: i64, model: &str, [read, write]: [u64; 2]) -> String {
    let start = Timestamp::now().as_second() - 6 * 3600;
    let at = Timestamp::from_second(start + minute * 60).unwrap().to_string();
    line(&json!({
        "type": "assistant", "timestamp": at, "sessionId": "conv-1",
        "message": {"id": id, "model": model, "usage": {
            "input_tokens": 2, "output_tokens": 9, "cache_read_input_tokens": read,
            "cache_creation_input_tokens": write,
            "cache_creation": {"ephemeral_1h_input_tokens": write, "ephemeral_5m_input_tokens": 0}}}
    }))
}

#[tokio::test]
async fn cold_restarts_are_told_apart_from_normal_replies() {
    let f = Fixture::new(ToolId::Claude);
    let mut side: Value = serde_json::from_str(&reply_at("s1", 3, "petit", [0, 50_000])).unwrap();
    side["isSidechain"] = json!(true);
    append(
        &f.claude_file(),
        &(reply_at("m1", 0, "grand", [0, 100_000])
            // Même réponse, écrite en deux lignes : une seule relecture.
            + &reply_at("m1", 0, "grand", [0, 100_000])
            + &line(&side)
            + &reply_at("m2", 5, "grand", [100_000, 1_000])
            // Pause de plus d'une heure : tout est relu sans cache.
            + &reply_at("m3", 70, "grand", [0, 102_000])
            + &reply_at("m4", 75, "autre", [10_000, 93_000])
            // Conversation résumée : elle repart petite, rien n'est perdu.
            + &reply_at("m5", 80, "autre", [0, 30_000])),
    );
    f.index.refresh(&f.accounts).await;
    let usage = f.index.usage(2, &[link("conv-1")], &f.accounts, &[]);
    let mut total = Habits::default();
    for day in &usage.accounts[0].daily {
        habits::add(&mut total, day.habits.as_ref().unwrap());
    }
    assert_eq!(
        total,
        Habits {
            replies: 5,
            context_tokens: 100_002 + 101_002 + 102_002 + 103_002 + 30_002,
            cold_resumes: 1,
            cold_resume_tokens: 102_002,
            model_switches: 1,
            model_switch_tokens: 93_002,
        }
    );
    let session = &usage.sessions[0];
    assert_eq!(session.context_tokens, Some(30_002));
    let left = session.cache_expires_at_ms.unwrap() - session.observed_at_ms.unwrap();
    assert_eq!(left, 3_600_000);
}

#[tokio::test]
async fn a_summarised_conversation_forgets_its_former_weight() {
    let f = Fixture::new(ToolId::Claude);
    let boundary =
        json!({ "type": "system", "subtype": "compact_boundary", "sessionId": "conv-1" });
    append(&f.claude_file(), &reply_at("m1", 0, "grand", [0, 180_000]));
    f.index.refresh(&f.accounts).await;
    let session = || f.index.usage(2, &[link("conv-1")], &f.accounts, &[]).sessions.remove(0);
    assert_eq!(session().context_tokens, Some(180_002));
    append(&f.claude_file(), &line(&boundary));
    f.index.refresh(&f.accounts).await;
    assert_eq!((session().context_tokens, session().cache_expires_at_ms), (None, None));
    append(&f.claude_file(), &reply_at("m2", 5, "grand", [0, 20_000]));
    f.index.refresh(&f.accounts).await;
    assert_eq!(session().context_tokens, Some(20_002));
}

#[tokio::test]
async fn an_index_without_habits_is_completed_from_the_journals() {
    let f = Fixture::new(ToolId::Claude);
    append(&f.claude_file(), &reply("m1", 10, 1));
    f.read().await;
    let path = f.root.path().join("state").join(INDEX_FILE);
    let mut index: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    index["version"] = json!(2);
    for file in index["files"].as_object_mut().unwrap().values_mut() {
        file["data"].as_object_mut().unwrap().remove("habits");
    }
    std::fs::write(&path, index.to_string()).unwrap();
    let restarted = UsageIndex::new(f.root.path().join("state"));
    restarted.refresh(&f.accounts).await;
    let account = restarted.usage(1, &[], &f.accounts, &[]).accounts.remove(0);
    assert_eq!(account.tokens, Some(tokens(10, 5, 3, 1)));
    assert_eq!(account.daily[0].habits.as_ref().unwrap().replies, 1);
}
