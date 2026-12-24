//! Terminaux relayés face au vrai tmux. Le juge est un émulateur indépendant (`vt100`) : un
//! instantané prolongé par le direct doit donner le même écran que le flux complet.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use relay_agent::paths::Paths;
use relay_agent::tmux::filter::Tracked;
use relay_agent::tmux::hub::{Ended, Hub, Notice, Snapshot, Start};
use relay_agent::tmux::server::{NewSession, Tmux};
use tokio::sync::mpsc;

const NAME: &str = "r-test";

struct Bench {
    dir: tempfile::TempDir,
    tmux: Tmux,
    hub: Arc<Hub>,
    notices: mpsc::UnboundedReceiver<(String, Notice)>,
}

impl Bench {
    /// Ouvre un terminal qui exécute `script` avec bash, dans un serveur tmux jetable.
    async fn run(script: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::at(dir.path());
        std::fs::create_dir_all(paths.state()).unwrap();
        let tmux = Tmux::locate(&paths).await.expect("tmux 3.2 ou plus récent requis");
        tmux.write_config().unwrap();
        tmux.start_detached().await.unwrap();
        // Le script attend le feu vert, pour que le relais voie tout depuis le premier octet.
        let gate = dir.path().join("go");
        let script = format!("while [ ! -e '{}' ]; do sleep .02; done; {script}", gate.display());
        let command: Vec<String> =
            ["bash", "--norc", "--noprofile", "-c", &script].map(str::to_owned).into();
        let session = NewSession {
            name: NAME,
            cwd: dir.path(),
            cols: 80,
            rows: 24,
            env: &[],
            command: &command,
        };
        tmux.create(&session).await.unwrap();
        let (hub, notices) = connect(&tmux, Tracked::default());
        hub.snapshot().await.unwrap();
        std::fs::write(&gate, "").unwrap();
        Self { dir, tmux, hub, notices }
    }

    fn all(&self) -> Vec<u8> {
        self.hub.read(0, usize::MAX).unwrap()
    }

    async fn until(&self, needle: &str) {
        let start = Instant::now();
        while !contains(&self.all(), needle.as_bytes()) {
            assert!(start.elapsed() < Duration::from_secs(20), "jamais vu : {needle}");
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }

    async fn ended(&mut self) -> Ended {
        loop {
            let notice = tokio::time::timeout(Duration::from_secs(10), self.notices.recv());
            if let (_, Notice::Ended(ended)) = notice.await.unwrap().unwrap() {
                return ended;
            }
        }
    }

    fn path(&self) -> &Path {
        self.dir.path()
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        let mut command = self.tmux.command();
        let _ = command.arg("kill-server").as_std_mut().status();
    }
}

fn connect(tmux: &Tmux, tracked: Tracked) -> (Arc<Hub>, mpsc::UnboundedReceiver<(String, Notice)>) {
    let (sender, notices) = mpsc::unbounded_channel();
    let start = Start { name: NAME.into(), epoch: "e".into(), cols: 80, rows: 24, tracked };
    (Hub::start(tmux.clone(), start, sender), notices)
}

fn contains(data: &[u8], needle: &[u8]) -> bool {
    data.windows(needle.len()).any(|window| window == needle)
}

fn emulator(snapshot: Option<&Snapshot>, live: &[u8]) -> vt100::Parser {
    let mut parser = vt100::Parser::new(24.try_into().unwrap(), 80.try_into().unwrap(), 20_000);
    if let Some(snapshot) = snapshot {
        parser.process(&snapshot.data);
    }
    parser.process(live);
    parser
}

/// Texte affiché, sans les espaces de fin de ligne, que rien ne distingue du vide.
fn text(screen: &vt100::Screen) -> String {
    let contents = screen.contents();
    let lines: Vec<&str> = contents.lines().map(str::trim_end).collect();
    lines.join("\n").trim_end().to_owned()
}

/// Ce qu'on voit d'une case. Jamais écrite ou remplie d'une espace, elle a le même aspect.
fn visible(cell: Option<&vt100::Cell>) -> String {
    let cell = cell.unwrap();
    let text = if cell.has_contents() { cell.contents() } else { " " };
    format!(
        "{text:?} {:?} {:?} gras={} italique={} souligné={} inversé={} large={}",
        cell.fgcolor(),
        cell.bgcolor(),
        cell.bold(),
        cell.italic(),
        cell.underline(),
        cell.inverse(),
        cell.is_wide()
    )
}

/// Écran, styles, curseur et modes ; puis le texte de l'historique.
fn assert_same(expected: &mut vt100::Parser, actual: &mut vt100::Parser, context: &str) {
    let (left, right) = (expected.screen(), actual.screen());
    assert_eq!(text(left), text(right), "texte, {context}");
    assert_eq!(left.cursor_position(), right.cursor_position(), "curseur, {context}");
    for row in 0..24 {
        for col in 0..80 {
            let (left, right) = (left.cell(row, col), right.cell(row, col));
            assert_eq!(visible(left), visible(right), "case {row},{col}, {context}");
        }
    }
    assert_eq!(left.input_mode_formatted(), right.input_mode_formatted(), "modes, {context}");
    assert_eq!(left.attributes_formatted(), right.attributes_formatted(), "style, {context}");
    assert_eq!(left.hide_cursor(), right.hide_cursor(), "curseur visible, {context}");
    assert_eq!(left.alternate_screen(), right.alternate_screen(), "écran, {context}");
    for offset in [24, 200, 1000] {
        expected.screen_mut().set_scrollback(offset);
        actual.screen_mut().set_scrollback(offset);
        let (left, right) = (expected.screen(), actual.screen());
        assert_eq!(text(left), text(right), "historique {offset}, {context}");
        expected.screen_mut().set_scrollback(0);
        actual.screen_mut().set_scrollback(0);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn snapshots_taken_mid_stream_continue_exactly() {
    let bench = Bench::run(
        r#"for i in $(seq 1 6000); do
             printf '\033[3%dmligne %d \033[1mé日🎉\033[0m %*s\n' $((i%8)) $i $((i%90)) x
             ((i%60)) || sleep .02
           done; printf '\033[44mFIN\033[0m$ '; sleep 60"#,
    )
    .await;
    let mut snapshots = Vec::new();
    while !contains(&bench.all(), b"FIN") {
        snapshots.push(bench.hub.snapshot().await.unwrap());
        tokio::time::sleep(Duration::from_millis(40)).await;
    }
    bench.until("FIN\x1b[0m$ ").await;
    let all = bench.all();
    let middle = snapshots.iter().filter(|snapshot| snapshot.seq > 0).count();
    assert!(middle >= 15, "seulement {middle} instantanés en plein flux");
    let mut expected = emulator(None, &all);
    for snapshot in &snapshots {
        let live = bench.hub.read(snapshot.seq, usize::MAX).unwrap();
        let mut actual = emulator(Some(snapshot), &live);
        assert_same(&mut expected, &mut actual, &format!("instantané à {}", snapshot.seq));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn full_screen_programs_are_restored_with_the_screen_beneath() {
    let bench = Bench::run(
        r#"for i in $(seq 1 60); do echo "avant $i"; done; printf 'invite> '
           printf '\033[?1049h\033[?2004h\033[?1h\033[?1000h\033[?1006h\033[?25l\033[2;20r'
           for i in $(seq 1 24); do printf '\033[%d;3H\033[4%dmrangée %d' $i $((i%8)) $i; done
           printf '\033[1;35m\033[10;12HPRET'; read -r _
           printf 'suite\033[r\033[0m\033[?25h\033[?1000l\033[?1049lapres'; sleep 60"#,
    )
    .await;
    bench.until("PRET").await;
    let snapshot = bench.hub.snapshot().await.unwrap();
    assert_same(
        &mut emulator(None, &bench.hub.read(0, usize::MAX).unwrap()),
        &mut emulator(Some(&snapshot), &bench.hub.read(snapshot.seq, usize::MAX).unwrap()),
        "programme plein écran",
    );
    bench.hub.input(b"\r".to_vec()).await.unwrap();
    bench.until("apres").await;
    assert_same(
        &mut emulator(None, &bench.all()),
        &mut emulator(Some(&snapshot), &bench.hub.read(snapshot.seq, usize::MAX).unwrap()),
        "après sa fermeture",
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_full_line_still_wraps_after_a_snapshot() {
    let bench = Bench::run(r"printf 'haut\n%080d' 7; read -r -s _; printf 'SUITE'; sleep 60").await;
    bench.until("00007").await;
    let snapshot = bench.hub.snapshot().await.unwrap();
    bench.hub.input(b"\r".to_vec()).await.unwrap();
    bench.until("SUITE").await;
    assert_same(
        &mut emulator(None, &bench.all()),
        &mut emulator(Some(&snapshot), &bench.hub.read(snapshot.seq, usize::MAX).unwrap()),
        "ligne pleine",
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restarted_agent_finds_the_same_screen() {
    let bench = Bench::run(
        r"printf '\033[?2004h'; for i in $(seq 1 90); do echo ligne $i; done; printf '$ '; sleep 60",
    )
    .await;
    bench.until("ligne 90\r\n$ ").await;
    let (again, _notices) = connect(&bench.tmux, bench.hub.tracked());
    let snapshot = again.snapshot().await.unwrap();
    assert_same(
        &mut emulator(None, &bench.all()),
        &mut emulator(Some(&snapshot), b""),
        "agent redémarré",
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn large_input_arrives_intact() {
    let bench = Bench::run("stty raw -echo; echo PRET; head -c 300000 | sha256sum; sleep 60").await;
    bench.until("PRET").await;
    let data: Vec<u8> = (0..300_000_u32).map(|index| (index * 7 % 256) as u8).collect();
    let expected = relay_agent::util::sha256_hex(&data);
    bench.hub.input(data).await.unwrap();
    bench.until(&expected).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn terminal_queries_get_one_answer_and_stay_hidden_from_clients() {
    let bench = Bench::run(
        r"stty raw -echo; printf 'A\033[c\033[6nB'; sleep .5; dd bs=1 count=200 iflag=nonblock 2>/dev/null \
          | od -An -c | tr -d ' \n'; echo FINI; sleep 60",
    )
    .await;
    bench.until("FINI").await;
    let all = String::from_utf8(bench.all()).unwrap();
    assert!(all.contains("AB"), "{all:?}");
    assert_eq!(all.matches("033[?").count(), 1, "une seule identification : {all:?}");
    assert_eq!(all.matches("033[1;2R").count(), 1, "une seule position : {all:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn resizing_reaches_the_program() {
    let bench = Bench::run("while read -r _; do stty size; done").await;
    bench.hub.resize(132, 43).await.unwrap();
    tokio::time::sleep(Duration::from_millis(400)).await;
    bench.hub.input(b"\r".to_vec()).await.unwrap();
    bench.until("43 132").await;
    let snapshot = bench.hub.snapshot().await.unwrap();
    assert_eq!((snapshot.cols, snapshot.rows), (132, 43));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_finished_program_closes_the_session() {
    let mut bench = Bench::run("echo fini").await;
    assert_eq!(bench.ended().await, Ended::Closed);
    assert!(bench.hub.snapshot().await.is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_lost_server_interrupts_the_session() {
    let mut bench = Bench::run("sleep 60").await;
    bench.tmux.stop().await.unwrap();
    assert_eq!(bench.ended().await, Ended::Interrupted);
    assert!(bench.path().exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_detached_client_reconnects_and_forces_a_new_snapshot() {
    let bench = Bench::run("echo avant; read -r _; echo apres; sleep 60").await;
    bench.until("avant").await;
    let before = bench.hub.position();
    let status = bench.tmux.command().args(["detach-client", "-s", NAME]).status().await.unwrap();
    assert!(status.success());
    let snapshot = bench.hub.snapshot().await.unwrap();
    assert!(snapshot.seq > before, "la position doit avancer après une sortie manquée");
    assert!(bench.hub.read(before, 1).is_err());
    assert!(contains(&snapshot.data, b"avant"));
    assert_eq!(bench.hub.ended(), None);
}

/// Vrais programmes plein écran, à lancer à la main : `cargo test -- --ignored real_ai`.
/// Rien n'est envoyé à un modèle ; seul l'écran d'accueil est affiché, dans un home vide.
async fn restores(program: &str) {
    let found = std::process::Command::new("sh")
        .args(["-c", &format!("readlink -f \"$(command -v {program})\"")])
        .output()
        .unwrap();
    let binary = String::from_utf8(found.stdout).unwrap();
    let script = format!(
        "export HOME=$PWD CODEX_HOME=$PWD/.codex; mkdir -p .codex; unset CLAUDE_CONFIG_DIR \
         CLAUDECODE; '{}'; sleep 60",
        binary.trim()
    );
    let bench = Bench::run(&script).await;
    tokio::time::sleep(Duration::from_secs(6)).await;
    let mut captured = Vec::new();
    for key in [&b""[..], b"\x1b[B", b"\x1b[A", b"\x1b[B"] {
        bench.hub.input(key.to_vec()).await.unwrap();
        tokio::time::sleep(Duration::from_millis(120)).await;
        captured.push(bench.hub.snapshot().await.unwrap());
    }
    tokio::time::sleep(Duration::from_secs(1)).await;
    let all = bench.all();
    let mut expected = emulator(None, &all);
    let shown = text(expected.screen());
    println!("{program} : {} octets, {} lignes à l'écran", all.len(), shown.lines().count());
    assert!(shown.lines().filter(|line| !line.is_empty()).count() > 3, "{shown}");
    for snapshot in &captured {
        let live = bench.hub.read(snapshot.seq, usize::MAX).unwrap();
        assert_same(&mut expected, &mut emulator(Some(snapshot), &live), program);
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "demande Claude Code installé"]
async fn real_ai_claude_is_restored() {
    restores("claude").await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "demande Codex installé"]
async fn real_ai_codex_is_restored() {
    restores("codex").await;
}
