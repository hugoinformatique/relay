//! La configuration complète d'un serveur, comme la mène l'app, face à un VPS simulé.

#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "../dev/vps.rs"]
mod vps;

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use relay_client::appearance::Appearance;
use relay_client::core::{Core, Host};
use relay_client::offers::Web;
use relay_client::secrets::{Secrets, Volatile};
use relay_client::ssh;
use relay_client::terminal::{NOTICE, OUTPUT, SNAPSHOT};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use vps::Vps;

struct App {
    core: Arc<Core>,
    secrets: Arc<Volatile>,
    events: Arc<Mutex<Vec<Value>>>,
    /// Apparences demandées à la fenêtre, dans l'ordre.
    shown: Arc<Mutex<Vec<Appearance>>>,
    dir: tempfile::TempDir,
}

impl App {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let secrets = Arc::new(Volatile::default());
        Self::open(dir, secrets)
    }

    fn open(dir: tempfile::TempDir, secrets: Arc<Volatile>) -> Self {
        let events: Arc<Mutex<Vec<Value>>> = Arc::default();
        let sink = Arc::clone(&events);
        let shown: Arc<Mutex<Vec<Appearance>>> = Arc::default();
        let window = Arc::clone(&shown);
        let host = Host {
            data: dir.path().join("data"),
            agents: vps::agents(&dir.path().join("agents")),
            secrets: Arc::clone(&secrets) as Arc<dyn Secrets>,
            device: "Mac d'essai".into(),
            web: Web::Folder(vps::root().join("crates/relay-client/dev/offres")),
            emit: Arc::new(move |event| sink.lock().unwrap().push(event)),
            appear: Arc::new(move |appearance| window.lock().unwrap().push(appearance)),
            pulse: Arc::new(|_| ()),
        };
        Self { core: Core::new(host).unwrap(), secrets, events, shown, dir }
    }

    async fn call(&self, name: &str, args: Value) -> Value {
        self.core.dispatch(name, args).await.unwrap_or_else(|failure| panic!("{name} : {failure}"))
    }

    async fn fail(&self, name: &str, args: Value) -> String {
        match self.core.dispatch(name, args).await {
            Ok(value) => panic!("{name} aurait dû échouer : {value}"),
            Err(failure) => failure.code.into_owned(),
        }
    }

    async fn login(&self, vps: &Vps) -> String {
        let probe = self.call("ssh_probe", json!(vps.target())).await;
        let request = password(vps, &probe, "secret");
        let result = self.call("ssh_login", request).await;
        result["server"]["id"].as_str().unwrap().to_owned()
    }

    async fn until(&self, what: &str, test: impl Fn(&Value) -> bool) {
        let start = Instant::now();
        while !self.events.lock().unwrap().iter().any(&test) {
            assert!(start.elapsed() < Duration::from_secs(20), "jamais vu : {what}");
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }
}

fn password(vps: &Vps, probe: &Value, password: &str) -> Value {
    json!({
        "target": vps.target(),
        "fingerprint": probe["fingerprint"],
        "credential": { "kind": "password", "password": password },
    })
}

fn keys(vps: &Vps) -> String {
    std::fs::read_to_string(vps.home.join(".ssh/authorized_keys")).unwrap_or_default()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_server_goes_from_password_to_ready_and_back() {
    let vps = Vps::start().await;
    std::fs::create_dir_all(vps.home.join(".ssh")).unwrap();
    // Sans retour à la ligne final, comme on en trouve souvent.
    std::fs::write(vps.home.join(".ssh/authorized_keys"), "ssh-ed25519 AAAA moi@mac").unwrap();
    let app = App::new();
    let probe = app.call("ssh_probe", json!(vps.target())).await;
    assert_eq!((&probe["password"], &probe["open"]), (&json!(true), &json!(false)));
    let result = app.call("ssh_login", password(&vps, &probe, "secret")).await;
    assert_eq!(result["facts"]["systemd"], false);
    let id = result["server"]["id"].as_str().unwrap().to_owned();
    let server = json!({ "server": id });
    assert!(keys(&vps).starts_with("ssh-ed25519 AAAA moi@mac\nssh-ed25519 "));
    assert!(keys(&vps).trim_end().ends_with(&format!("relay-app:{id}")));

    // Le mot de passe ne sert plus, et n'est écrit nulle part.
    vps.change(|rules| rules.password = None);
    let saved = std::fs::read_to_string(app.dir.path().join("data/servers.json")).unwrap();
    let secret = app.secrets.get(&format!("server:{id}")).unwrap().unwrap();
    assert!(
        !saved.contains("secret") && !secret.contains("\"secret\"") && !saved.contains("PRIVATE")
    );

    let network = app.call("network_check", server.clone()).await;
    assert_eq!((&network["remote_running"], &network["reachable"]), (&json!(false), &json!(false)));

    // Ce que l'app annonce est exactement ce que l'agent fera.
    let plan = app.call("install_plan", server.clone()).await;
    let announced = plan["steps"][1]["details"].as_array().unwrap();
    let agent = app.dir.path().join("agents").join(std::env::consts::ARCH);
    let output = vps.command(agent).args(["install", "--plan"]).output().unwrap();
    let real: Vec<Value> = serde_json::from_slice(&output.stdout).unwrap();
    let real: Vec<&Value> = real.iter().map(|step| &step["action"]).collect();
    assert_eq!(announced.iter().collect::<Vec<_>>(), real);

    let warnings = app.call("install_run", server.clone()).await;
    assert_eq!(warnings, json!(["no_systemd"]));
    assert!(!vps.home.join(".local/share/relay/incoming").exists());
    assert_eq!(app.call("verify_run", server.clone()).await, "tunnel");
    for step in ["send", "install", "clean", "check", "open", "write", "cut", "resume"] {
        app.until(step, |event| event["step"] == step && event["state"] == "done").await;
    }
    assert_eq!(app.call("state", json!({})).await["servers"][0]["step"], "done");
    let health = json!({ "server": id, "method": "GET", "path": "/v1/health" });
    assert_eq!(app.call("api", health.clone()).await["api"], "v1");

    // L'app fermée puis rouverte retrouve tout sans rien demander.
    let App { secrets, dir, core, .. } = app;
    drop(core);
    let app = App::open(dir, secrets);
    assert_eq!(app.fail("api", health.clone()).await, "offline");
    app.call("connect", server.clone()).await;
    app.until("liaison", |event| event["status"]["state"] == "online").await;
    app.call("api", health).await;

    // Réinstaller depuis ce Mac ne laisse pas d'ancien appareil autorisé.
    app.call("install_run", server.clone()).await;
    let devices = json!({ "server": id, "method": "GET", "path": "/v1/devices" });
    assert_eq!(app.call("api", devices).await.as_array().unwrap().len(), 1);

    app.call("server_forget", json!({ "server": id, "uninstall": true })).await;
    assert!(!vps.home.join(".local/bin/relay-agent").exists() && !vps.agent_running());
    assert_eq!(keys(&vps), "ssh-ed25519 AAAA moi@mac\n");
    assert_eq!(app.call("state", json!({})).await["servers"], json!([]));
    assert_eq!(app.secrets.get(&format!("server:{id}")).unwrap(), None);
}

#[tokio::test(flavor = "multi_thread")]
async fn each_refusal_has_its_own_reason_and_leaves_nothing() {
    let vps = Vps::start().await;
    let app = App::new();
    let target = |host: &str, port: u16| json!({ "host": host, "port": port, "user": "demo" });
    assert_eq!(app.fail("ssh_probe", target("127.0.0.1", 1)).await, "connection_refused");
    assert_eq!(app.fail("ssh_probe", target("absent.invalid", 22)).await, "unknown_host");

    let probe = app.call("ssh_probe", json!(vps.target())).await;
    assert_eq!(app.fail("ssh_login", password(&vps, &probe, "faux")).await, "password_refused");
    let mut other = password(&vps, &probe, "secret");
    other["fingerprint"] = json!("SHA256:autre");
    assert_eq!(app.fail("ssh_login", other).await, "host_key_changed");

    vps.change(|rules| rules.password = None);
    assert_eq!(app.fail("ssh_login", password(&vps, &probe, "secret")).await, "password_disabled");

    vps.change(|rules| (rules.password, rules.ask) = (Some("secret".into()), true));
    app.call("ssh_login", password(&vps, &probe, "secret")).await;
    assert!(keys(&vps).contains("relay-app:"));

    // Serveur qui n'accepte pas les clés : la nôtre est retirée aussitôt.
    vps.change(|rules| rules.keys = false);
    let request = password(&vps, &probe, "secret");
    assert_eq!(app.fail("ssh_login", request).await, "dedicated_key_refused");
    assert_eq!(keys(&vps), "");

    // Tailscale SSH : ni mot de passe ni clé à déposer.
    vps.change(|rules| rules.open = true);
    let probe = app.call("ssh_probe", json!(vps.target())).await;
    assert_eq!(probe["open"], true);
    let automatic = json!({
        "target": vps.target(), "fingerprint": probe["fingerprint"],
        "credential": { "kind": "automatic" },
    });
    let result = app.call("ssh_login", automatic).await;
    assert_eq!(result["server"]["accepted"], "open");
    assert_eq!(keys(&vps), "");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_installation_is_undone_and_can_be_retried() {
    let vps = Vps::start().await;
    let app = App::new();
    let id = app.login(&vps).await;
    let server = json!({ "server": id });
    // Le port de l'agent est déjà pris : il ne peut pas démarrer.
    let busy = std::net::TcpListener::bind(("127.0.0.1", vps.agent_port)).unwrap();
    assert_eq!(app.fail("install_run", server.clone()).await, "install_failed");
    app.until("retour arrière", |event| event["state"] == "undone").await;
    assert!(!vps.home.join(".local/bin/relay-agent").exists());
    assert!(!vps.home.join(".config/relay").exists());
    assert!(keys(&vps).contains("relay-app:"), "la clé reste, pour réessayer");
    drop(busy);
    app.call("install_run", server.clone()).await;

    vps.change(|rules| rules.tunnel = false);
    app.core.dispatch("server_forget", json!({ "server": id, "uninstall": true })).await.unwrap();
    let id = app.login(&vps).await;
    assert_eq!(app.fail("install_run", json!({ "server": id })).await, "tunnel_forbidden");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_terminal_survives_a_crash_and_an_update_of_the_agent() {
    let vps = Vps::start().await;
    let app = App::new();
    let id = app.login(&vps).await;
    let server = json!({ "server": id });
    app.call("install_run", server.clone()).await;
    let request = json!({
        "server": id, "method": "POST", "path": "/v1/sessions",
        "body": { "kind": "shell", "cols": 90, "rows": 25 },
    });
    let session = app.call("api", request).await["id"].as_str().unwrap().to_owned();
    let received: Arc<Mutex<(Vec<u8>, Vec<Value>)>> = Arc::default();
    let sink = Arc::clone(&received);
    let screen = Arc::new(move |message: Vec<u8>| {
        let mut received = sink.lock().unwrap();
        match message[0] {
            NOTICE => received.1.push(serde_json::from_slice(&message[1..]).unwrap()),
            SNAPSHOT => received.0 = message[1..].to_vec(),
            OUTPUT => received.0.extend_from_slice(&message[1..]),
            _ => panic!("message inconnu"),
        }
    });
    let handle = app.core.terminal_open(&id, session, 90, 25, screen).await.unwrap();
    let type_text = |text: &str| {
        app.core.terminal(handle, |terminal| terminal.input(text.as_bytes().to_vec()));
    };
    let seen = async |text: &str| {
        let start = Instant::now();
        loop {
            {
                let received = received.lock().unwrap();
                if received.0.windows(text.len()).any(|part| part == text.as_bytes()) {
                    return;
                }
                let shown = String::from_utf8_lossy(&received.0).into_owned();
                assert!(start.elapsed() < Duration::from_secs(25), "« {text} » absent :\n{shown}");
            }
            // L'interface confirme ce qu'elle a dessiné, sinon le flux se met en pause.
            app.core.terminal(handle, |terminal| terminal.drawn(1 << 20));
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
    };
    seen("$ ").await;
    type_text("stty size; seq 1 60000 | tail -n 60000; echo pre''mier\r");
    seen("premier").await;
    type_text("sleep 2; echo pendant-la-pan''ne\r");
    seen("sleep 2").await;
    vps.kill_agent();
    app.until("coupure", |event| event["status"]["state"] == "offline").await;
    vps.start_agent();
    seen("pendant-la-panne").await;
    type_text("echo tou''jours-la\r");
    seen("toujours-la").await;

    // Même contenu, autre compilation : la mise à jour est proposée puis appliquée.
    let version = app.call("agent_version", server.clone()).await;
    assert_eq!(version["update_available"], false, "{version}");
    let agent = app.dir.path().join("agents").join(std::env::consts::ARCH);
    let mut newer = std::fs::read(&agent).unwrap();
    newer.extend_from_slice(b"autre compilation");
    std::fs::remove_file(&agent).unwrap();
    std::fs::write(&agent, newer).unwrap();
    assert_eq!(app.call("agent_version", server.clone()).await["update_available"], true);
    let status = app.call("agent_update", server.clone()).await;
    assert_eq!(status["phase"], "succeeded", "{status}");
    type_text("echo apres-mise-a-jo''ur\r");
    seen("apres-mise-a-jour").await;
    assert_eq!(app.call("agent_version", server).await["update_available"], false);
    let notices = received.lock().unwrap().1.clone();
    assert!(notices.iter().any(|notice| notice["type"] == "reconnecting"), "{notices:?}");
}

/// Le même parcours face à un vrai `sshd`, lancé sans droits sur un port libre. Chaque commande y
/// est ramenée dans le home jetable : ni le compte réel ni ses services ne sont touchés.
#[tokio::test(flavor = "multi_thread")]
async fn a_real_openssh_server_accepts_the_whole_setup() {
    let sshd = Path::new("/usr/sbin/sshd");
    if !sshd.exists() {
        eprintln!("NON VÉRIFIÉ : OpenSSH absent de cette machine");
        return;
    }
    let vps = Vps::start().await;
    let ssh = vps.home.join(".ssh");
    std::fs::create_dir_all(&ssh).unwrap();
    let key = |name: &str, passphrase: &str| {
        let path = vps.home.join(name);
        let mut command = std::process::Command::new("ssh-keygen");
        command.args(["-q", "-t", "ed25519", "-N", passphrase, "-f"]).arg(&path);
        assert!(command.status().unwrap().success());
        path
    };
    let (host, mine) = (key("host", ""), key("mine", "ma phrase"));
    std::fs::copy(mine.with_extension("pub"), ssh.join("authorized_keys")).unwrap();
    vps.script("enclos", &vps.enclosure());
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let config = format!(
        "Port {port}\nListenAddress 127.0.0.1\nHostKey {}\nAuthorizedKeysFile {}\nPidFile none\n\
         StrictModes no\nUsePAM no\nKbdInteractiveAuthentication no\nPasswordAuthentication no\nForceCommand {}\n",
        host.display(),
        ssh.join("authorized_keys").display(),
        vps.home.join(".outils/enclos").display(),
    );
    let file = vps.home.join("sshd_config");
    std::fs::write(&file, config).unwrap();
    let mut server = tokio::process::Command::new(sshd)
        .args(["-D", "-e", "-f"])
        .arg(&file)
        .stderr(std::fs::File::create(vps.home.join("sshd.log")).unwrap())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    while std::net::TcpStream::connect(("127.0.0.1", port)).is_err() {
        assert!(server.try_wait().unwrap().is_none(), "sshd s'est arrêté");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    let app = App::new();
    let user = std::process::Command::new("id").arg("-un").output().unwrap().stdout;
    let target = json!({ "host": "127.0.0.1", "port": port, "user": String::from_utf8(user).unwrap().trim() });
    let probe = app.call("ssh_probe", target.clone()).await;
    assert_eq!((&probe["password"], &probe["key"]), (&json!(false), &json!(true)));
    let login = |phrase: Value| {
        json!({
            "target": target,
            "fingerprint": probe["fingerprint"],
            "credential": { "kind": "key_file", "path": mine, "passphrase": phrase },
        })
    };
    assert_eq!(app.fail("ssh_login", login(Value::Null)).await, "key_passphrase_needed");
    assert_eq!(app.fail("ssh_login", login(json!("autre"))).await, "key_passphrase_wrong");
    let result = app.call("ssh_login", login(json!("ma phrase"))).await;
    assert_eq!(result["facts"]["home"], json!(vps.home));
    let server_id = json!({ "server": result["server"]["id"] });

    // La clé dédiée suffit désormais, et le tunnel d'OpenSSH porte l'agent.
    std::fs::remove_file(&mine).unwrap();
    app.call("install_run", server_id.clone()).await;
    app.call("verify_run", server_id.clone()).await;
    let forget = json!({ "server": server_id["server"], "uninstall": true });
    app.call("server_forget", forget).await;
    assert!(!vps.agent_running());
    assert_eq!(keys(&vps).lines().count(), 1, "la clé dédiée est retirée, celle d'origine reste");
    server.kill().await.unwrap();
    vps.cleanup();
}

/// Debian simulée, dont l'utilisateur est administrateur. Les vrais outils sont essayés à part, sur des
/// systèmes jetables (`scripts/test-security.sh`).
async fn protected(undo_after: &str) -> (Vps, App, Value) {
    let vps = Vps::start().await;
    let admin = vps::root().join("crates/relay-client/dev/admin.sh");
    assert!(vps.command("sh").arg(admin).status().unwrap().success());
    // `sudo` déjà ouvert : aucun mot de passe à taper dans ce test.
    std::fs::write(vps.home.join(".outils/ouvert"), "").unwrap();
    std::fs::write(vps.home.join(".machine/delai"), undo_after).unwrap();
    let app = App::new();
    let server = json!({ "server": app.login(&vps).await });
    app.call("install_run", server.clone()).await;
    app.call("connect", server.clone()).await;
    app.until("liaison en ligne", |event| event["status"]["state"] == "online").await;
    (vps, app, server["server"].clone())
}

impl App {
    async fn api(&self, server: &Value, method: &str, path: &str, body: Value) -> Value {
        let call = json!({ "server": server, "method": method, "path": path, "body": body });
        self.call("api", call).await
    }

    async fn phase(&self, server: &Value, wanted: &str) -> Value {
        let start = Instant::now();
        loop {
            let run = self.api(server, "GET", "/v1/security", Value::Null).await["run"].clone();
            if run["phase"] == wanted {
                return run;
            }
            assert!(start.elapsed() < Duration::from_secs(20), "jamais {wanted} : {run}");
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_is_secured_once_a_new_connection_has_proved_it_is_reachable() {
    let (vps, app, server) = protected("60").await;
    let before = app.api(&server, "GET", "/v1/security", Value::Null).await;
    assert_eq!(before["obstacle"], Value::Null, "{before}");
    for guard in ["firewall", "bans", "updates"] {
        assert_eq!(before[guard]["active"], false, "{guard}");
    }
    let ports: Vec<String> = before["ports"]
        .as_array()
        .unwrap()
        .iter()
        .map(|port| format!("{} {}", port["port"], port["service"].as_str().unwrap_or("?")))
        .collect();
    assert_eq!(ports, ["22 SSH", "80 HTTP", "443 HTTPS", "5432 PostgreSQL", "51820 WireGuard"]);
    assert_eq!(app.call("ssh_probe", json!(vps.target())).await["password"], true);

    let request = json!({
        "measures": ["ssh", "firewall", "bans", "updates"],
        "keep": [{ "port": 80, "transport": "tcp" }, { "port": 51820, "transport": "udp" }],
    });
    app.api(&server, "POST", "/v1/security", request).await;
    let run = app.phase(&server, "confirm").await;
    // Un jeton est écrit dans une commande : rien d'autre que de l'hexadécimal.
    let confirm = |token: &str| json!({ "server": server, "token": token });
    assert_eq!(app.fail("security_confirm", confirm("a;reboot")).await, "invalid_request");
    app.call("security_confirm", confirm(run["token"].as_str().unwrap())).await;
    app.phase(&server, "done").await;

    let after = app.api(&server, "GET", "/v1/security", Value::Null).await;
    assert_eq!(after["firewall"], json!({ "active": true, "by": "ufw" }));
    assert_eq!(after["bans"], json!({ "active": true, "by": "fail2ban" }));
    assert_eq!(after["updates"]["active"], true);
    assert_eq!(app.call("ssh_probe", json!(vps.target())).await["password"], false);
    let rules = std::fs::read_to_string(vps.home.join(".machine/etc/ufw/user.rules")).unwrap();
    for rule in ["default deny incoming", "prepend allow 22/tcp", "allow 80/tcp", "allow 51820/udp"]
    {
        assert!(rules.lines().any(|line| line == rule), "{rule} : {rules}");
    }
    assert!(!rules.contains("5432"), "{rules}");
    vps.cleanup();
}

#[tokio::test(flavor = "multi_thread")]
async fn settings_that_would_lock_the_user_out_undo_themselves() {
    let (vps, app, server) = protected("3").await;
    let request = json!({ "measures": ["ssh", "firewall", "bans"] });
    app.api(&server, "POST", "/v1/security", request).await;
    let run = app.phase(&server, "confirm").await;
    // Le serveur ne reconnaît plus la clé de l'app : la preuve est impossible.
    std::fs::write(vps.home.join(".ssh/authorized_keys"), "").unwrap();
    let confirm = json!({ "server": server, "token": run["token"] });
    assert_eq!(app.fail("security_confirm", confirm).await, "key_refused");
    app.phase(&server, "undone").await;
    let machine = vps.home.join(".machine/etc");
    assert!(!machine.join("ssh/sshd_config.d/00-relay.conf").exists());
    assert!(!machine.join("fail2ban/jail.d/relay.local").exists());
    let after = app.api(&server, "GET", "/v1/security", Value::Null).await;
    assert_eq!(
        (&after["firewall"]["active"], &after["bans"]["active"]),
        (&json!(false), &json!(false))
    );
    let rules = std::fs::read_to_string(machine.join("ufw/user.rules")).unwrap();
    assert_eq!(rules, "# aucune règle\n");
    assert_eq!(app.call("ssh_probe", json!(vps.target())).await["password"], true);
    vps.cleanup();
}

/// Page servie sur le serveur : elle répond `bonjour`, puis ferme.
async fn page() -> (u16, tokio::task::JoinHandle<()>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let serving = tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let _ = stream.write_all(b"bonjour").await;
        }
    });
    (port, serving)
}

async fn read(url: &str) -> std::io::Result<String> {
    let address = url.strip_prefix("http://").unwrap();
    let mut text = String::new();
    tokio::net::TcpStream::connect(address).await?.read_to_string(&mut text).await?;
    Ok(text)
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_of_the_server_opens_on_the_mac_only() {
    let vps = Vps::start().await;
    let app = App::new();
    let server = app.login(&vps).await;
    let (port, serving) = page().await;
    let open = |port: u16| json!({ "server": server, "host": "127.0.0.1", "port": port });

    // Le VPS simulé est cette machine : le port y est pris, comme par une autre app sur le Mac.
    let url = app.call("port_open", open(port)).await["url"].as_str().unwrap().to_owned();
    assert_ne!(url, format!("http://localhost:{port}"));
    assert_eq!(read(&url).await.unwrap(), "bonjour");
    // Un second clic rend la même adresse, même simultané.
    let (first, second) =
        tokio::join!(app.call("port_open", open(port)), app.call("port_open", open(port)));
    assert_eq!((first["url"].as_str(), second["url"].as_str()), (Some(&*url), Some(&*url)));

    let outside = json!({ "server": server, "host": "192.0.2.1", "port": port });
    assert_eq!(app.fail("port_open", outside).await, "invalid_request");
    serving.abort();
    let _ = serving.await;
    assert_eq!(app.fail("port_open", open(port)).await, "app_unreachable");

    // Serveur retiré : plus rien n'écoute sur le Mac.
    app.call("server_forget", json!({ "server": server, "uninstall": false })).await;
    let start = Instant::now();
    while read(&url).await.is_ok() {
        assert!(start.elapsed() < Duration::from_secs(5), "le port est resté ouvert");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    vps.cleanup();
}

#[tokio::test(flavor = "multi_thread")]
async fn every_identity_of_the_server_is_tried_before_refusing() {
    let vps = Vps::start().await;
    let other = vps.other_identity.fingerprint(russh::keys::HashAlg::Sha256).to_string();
    let app = App::new();
    // `ssh` avait enregistré l'autre identité : c'est elle qui est demandée et reconnue.
    let probe = ssh::probe_known(&vps.target(), std::slice::from_ref(&vps.other_identity)).await;
    let probe = probe.unwrap();
    assert!(probe.known && probe.fingerprint == other);
    let login = json!({ "fingerprint": other });
    let result = app.call("ssh_login", password(&vps, &login, "secret")).await;
    assert_eq!(result["server"]["host_fingerprint"], other);

    let wrong = json!({ "fingerprint": "SHA256:autre" });
    assert_eq!(app.fail("ssh_login", password(&vps, &wrong, "secret")).await, "host_key_changed");
}

#[tokio::test(flavor = "multi_thread")]
async fn other_people_keys_survive_in_any_encoding() {
    let vps = Vps::start().await;
    let app = App::new();
    let id = app.login(&vps).await;
    let ours = keys(&vps);
    let path = vps.home.join(".ssh/authorized_keys");
    let real = vps.home.join("vraies-cles");
    // Un commentaire en Latin-1, un octet nul, et un fichier rangé ailleurs par un lien.
    let mut content = b"ssh-ed25519 AAAA Portable de Ren\xe9\n".to_vec();
    content.extend_from_slice(ours.as_bytes());
    content.extend_from_slice(b"ssh-ed25519 BBBB a\0b\nssh-ed25519 CCCC sans-fin");
    std::fs::remove_file(&path).unwrap();
    std::fs::write(&real, &content).unwrap();
    std::os::unix::fs::symlink(&real, &path).unwrap();

    // Se reconnecter remplace la clé de Relay, et elle seule.
    assert_eq!(app.login(&vps).await, id);
    let after = std::fs::read(&real).unwrap();
    assert!(path.symlink_metadata().unwrap().is_symlink());
    let has = |part: &[u8]| after.windows(part.len()).any(|window| window == part);
    assert!(has(b"Portable de Ren\xe9\n") && has(b"BBBB a\0b\n") && has(b"CCCC sans-fin\n"));
    assert!(!has(ours.trim_end().as_bytes()) && has(format!("relay-app:{id}\n").as_bytes()));

    // Un fichier illisible n'est pas touché.
    let mode = |mode| std::os::unix::fs::PermissionsExt::from_mode(mode);
    std::fs::set_permissions(&real, mode(0o200)).unwrap();
    let probe = app.call("ssh_probe", json!(vps.target())).await;
    let refused = app.fail("ssh_login", password(&vps, &probe, "secret")).await;
    assert_eq!(refused, "key_not_removed");
    std::fs::set_permissions(&real, mode(0o600)).unwrap();
    assert_eq!(std::fs::read(&real).unwrap(), after);

    // La désinstallation passe par l'agent, qui respecte les mêmes lignes.
    app.call("install_run", json!({ "server": id })).await;
    app.call("server_forget", json!({ "server": id, "uninstall": true })).await;
    let after = std::fs::read(&real).unwrap();
    assert!(after.starts_with(b"ssh-ed25519 AAAA Portable de Ren\xe9\n"));
    assert!(!String::from_utf8_lossy(&after).contains("relay-app:"));
    assert!(!vps.home.join(".local/share/relay").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_modified_settings_file_never_receives_the_token() {
    let vps = Vps::start().await;
    let app = App::new();
    let id = app.login(&vps).await;
    app.call("install_run", json!({ "server": id })).await;
    let App { core, secrets, dir, .. } = app;
    drop(core);

    let path = dir.path().join("data/servers.json");
    let saved = std::fs::read_to_string(&path).unwrap();
    let mut servers: Value = serde_json::from_str(&saved).unwrap();
    servers[0]["agent"]["fingerprint"] = json!("00".repeat(32));
    std::fs::write(&path, servers.to_string()).unwrap();
    let app = App::open(dir, Arc::clone(&secrets));
    assert_eq!(app.fail("connect", json!({ "server": id })).await, "certificate_changed");
    // L'interface l'apprend aussi par l'état de la liaison.
    app.until("refus", |event| event["status"]["failure"]["code"] == "certificate_changed").await;

    servers = serde_json::from_str(&saved).unwrap();
    servers[0]["host_fingerprint"] = json!("SHA256:autre");
    std::fs::write(&path, servers.to_string()).unwrap();
    let app = App::open(app.dir, secrets);
    assert_eq!(app.fail("connect", json!({ "server": id })).await, "host_key_changed");
    assert_eq!(app.fail("network_check", json!({ "server": id })).await, "host_key_changed");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_chosen_appearance_reaches_the_window_and_survives_a_restart() {
    let app = App::new();
    assert_eq!(app.call("state", json!({})).await["appearance"], "system");
    app.call("appearance", json!({ "appearance": "dark" })).await;
    assert_eq!(*app.shown.lock().unwrap(), [Appearance::System, Appearance::Dark]);

    let app = App::open(app.dir, app.secrets);
    assert_eq!(*app.shown.lock().unwrap(), [Appearance::Dark]);
    assert_eq!(app.call("state", json!({})).await["appearance"], "dark");
}
