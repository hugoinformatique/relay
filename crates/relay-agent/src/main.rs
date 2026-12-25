use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use clap::{Parser, Subcommand};
use relay_agent::app::{App, VERSION};
use relay_agent::chat::codex::bridge;
use relay_agent::chat::hook;
use relay_agent::paths::Paths;
use relay_agent::service::Service;
use relay_agent::update::{self, SelfCheck};
use relay_agent::util::create_private_dir;
use relay_agent::{http, install, launch, pair, serve, team, tls, usage};
use relay_protocol::system::{ServiceMode, UpdatePhase};
use tokio::signal::unix::{SignalKind, signal};
use tokio_rustls::TlsAcceptor;

#[derive(Parser)]
#[command(version, about = "Relay agent: runs without root, inside the user's home")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Run the agent in the foreground
    Run {
        /// Started without systemd
        #[arg(long)]
        detached: bool,
    },
    /// Install the agent for this user and authorize a device
    Install {
        /// Name of the device that will use the printed token
        #[arg(long, default_value = "Mac")]
        device: String,
        /// Print what would be done, and do nothing
        #[arg(long)]
        plan: bool,
        /// Use a detached process even if systemd is available
        #[arg(long)]
        no_systemd: bool,
    },
    /// Remove the agent and everything it wrote
    Uninstall {
        /// Also close terminals that are still running
        #[arg(long)]
        force: bool,
        /// Leave Relay's SSH keys in place, to retry a failed installation
        #[arg(long)]
        keep_keys: bool,
    },
    /// Show the running agent
    Status,
    /// Show a single-use QR code that links an iPhone to this server
    Pair,
    /// Print the version and API, to validate a binary before using it
    SelfCheck,
    /// Print the OpenAPI description of the API
    Openapi,
    /// Record what Claude Code sends to its status line
    #[command(hide = true)]
    Statusline,
    /// Forward what Claude Code asks and announces to the running agent
    #[command(hide = true)]
    Hook,
    /// Run Codex in a terminal and note which conversation it shows
    #[command(hide = true, name = bridge::COMMAND)]
    CodexBridge {
        #[arg(long)]
        state: PathBuf,
        #[arg(long)]
        session: String,
        /// Codex, then its arguments
        #[arg(last = true, required = true)]
        program: Vec<String>,
    },
    /// Give the tools of a team to the session that leads it (MCP server)
    #[command(hide = true, name = team::COMMAND)]
    Team {
        #[arg(long)]
        socket: PathBuf,
        #[arg(long)]
        session: String,
    },
    /// Hand a terminal over to the shell once its tool has left
    #[command(hide = true)]
    ToShell { shell: PathBuf },
    /// Switch to another version, and back if it fails
    #[command(hide = true)]
    SuperviseUpdate {
        target: PathBuf,
        #[arg(long)]
        detached: bool,
    },
}

fn main() -> ExitCode {
    let command = Cli::parse().command;
    // Appelé à chaque message affiché : ni journal ni moteur asynchrone.
    if matches!(command, Command::Hook) {
        hook::run();
        return ExitCode::SUCCESS;
    }
    // Le terminal est à Codex : aucun journal.
    if let Command::CodexBridge { state, session, program } = &command {
        return bridge::run(state, session, program);
    }
    if let Command::Team { socket, session } = &command {
        return team::run(socket, session);
    }
    if let Command::ToShell { shell } = &command {
        return launch::to_shell(shell);
    }
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_env("RELAY_LOG")
                .unwrap_or_else(|_| "info".into()),
        )
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .without_time()
        .init();
    let runtime =
        tokio::runtime::Builder::new_multi_thread().worker_threads(4).enable_all().build();
    let result = match runtime {
        Ok(runtime) => runtime.block_on(execute(command)),
        Err(error) => Err(error.to_string()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("relay-agent: {error}");
            ExitCode::FAILURE
        }
    }
}

async fn execute(command: Command) -> Result<(), String> {
    let paths = Paths::from_env().map_err(|error| error.to_string())?;
    match command {
        Command::Run { detached } => run(paths, detached).await.map_err(|error| error.to_string()),
        Command::Install { plan: true, no_systemd, .. } => {
            print(&install::plan(&paths, !no_systemd).await)
        }
        Command::Install { device, no_systemd, .. } => {
            print(&install::install(&paths, &device, !no_systemd).await?)
        }
        Command::Uninstall { force, keep_keys } => {
            print(&install::uninstall(&paths, force, keep_keys).await?)
        }
        Command::Status => {
            let state = update::admin_state(&paths).await.ok_or("the agent is not running")?;
            print(&state)
        }
        Command::Pair => pair::show(&pair::link(&paths).await?),
        Command::SelfCheck => print(&SelfCheck {
            version: VERSION.to_owned(),
            api: relay_protocol::API_VERSION.to_owned(),
        }),
        Command::Openapi => print(&http::openapi()),
        // Traité avant tout le reste.
        Command::Hook
        | Command::CodexBridge { .. }
        | Command::Team { .. }
        | Command::ToShell { .. } => Ok(()),
        Command::Statusline => {
            let directory = std::env::var_os("CLAUDE_CONFIG_DIR")
                .map_or_else(|| paths.home.join(".claude"), PathBuf::from);
            let shown = usage::run_statusline(paths.state(), directory).await;
            shown.map_err(|error| error.to_string())
        }
        Command::SuperviseUpdate { target, detached } => {
            let service = Service::new(service_mode(detached), paths.clone());
            match update::supervise(&paths, &service, &target).await {
                UpdatePhase::Succeeded => Ok(()),
                phase => Err(format!("update ended as {phase:?}")),
            }
        }
    }
}

fn print(value: &impl serde::Serialize) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value).map_err(|error| error.to_string())?;
    println!("{text}");
    Ok(())
}

/// systemd donne cette variable à tout ce qu'il lance.
fn service_mode(detached: bool) -> ServiceMode {
    if !detached && std::env::var_os("INVOCATION_ID").is_some() {
        ServiceMode::Systemd
    } else {
        ServiceMode::Detached
    }
}

async fn run(paths: Paths, detached: bool) -> std::io::Result<()> {
    create_private_dir(&paths.state())?;
    create_private_dir(&paths.config())?;
    let identity = tls::identity(&paths)?;
    let app = App::start(paths, service_mode(detached)).await?;
    if app.service.mode == ServiceMode::Systemd {
        // Une mise à jour peut apporter d'autres unités : elles serviront au prochain démarrage.
        if let Err(error) = app.service.write_units(app.sessions.tmux()).await {
            tracing::warn!(error, "the systemd units could not be refreshed");
        }
    }
    serve::admin(&app, http::admin(Arc::clone(&app)))?;
    let acceptor = TlsAcceptor::from(identity.config);
    let listening = serve::run(Arc::clone(&app), acceptor, http::network(Arc::clone(&app)));
    let mut terminate = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    tracing::info!(version = VERSION, build = app.build_id, "agent started");
    let result = tokio::select! {
        result = listening => result,
        _ = terminate.recv() => Ok(()),
        _ = interrupt.recv() => Ok(()),
    };
    app.sessions.checkpoint();
    let _ = std::fs::remove_file(app.paths.admin_socket());
    result
}
