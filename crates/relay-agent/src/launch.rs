//! Construction des commandes lancées dans un terminal.

use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use rustix::termios::{QueueSelector, tcflush};
use tokio::signal::unix::{SignalKind, signal};

/// Shell de connexion de l'utilisateur, d'après `/etc/passwd` : un service n'a pas toujours `$SHELL`.
#[must_use]
pub fn login_shell() -> PathBuf {
    let uid = rustix::process::getuid().as_raw().to_string();
    let passwd = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
    shell_of(&passwd, &uid)
        .or_else(|| std::env::var_os("SHELL").map(PathBuf::from))
        .filter(|shell| shell.is_file())
        .unwrap_or_else(|| PathBuf::from("/bin/sh"))
}

fn shell_of(passwd: &str, uid: &str) -> Option<PathBuf> {
    let fields = passwd.lines().map(|line| line.split(':').collect::<Vec<_>>());
    let entry = fields.into_iter().find(|fields| fields.len() == 7 && fields[2] == uid)?;
    (!entry[6].is_empty()).then(|| PathBuf::from(entry[6]))
}

#[must_use]
pub fn shell(shell: &Path) -> Vec<String> {
    vec![text(shell), "-l".to_owned()]
}

/// Fin commune des textes ci-dessous. Tant qu'elle est dans la commande du processus de départ, le
/// programme n'a pas rendu la main.
const LEAVE: &str = r#"exec "$0" -l"#;
const RUN: &str = r#""$@"; exec "$0" -l"#;
const RUN_TOOL: &str = r#"__relay="$1"; shift; "$@"; [ -x "$__relay" ] && exec "$__relay" to-shell "$0"; exec "$0" -l"#;

/// Lance `program` avec l'environnement de connexion de l'utilisateur, puis rend la main à son
/// shell. Le texte interprété par le shell est constant ; programme et arguments sont transmis à
/// part, donc jamais interprétés.
#[must_use]
pub fn program(shell: &Path, program: &Path, args: &[String]) -> Vec<String> {
    launcher(shell, RUN, &[program], args)
}

/// Comme [`program`], pour un outil auquel le chat écrit : `agent` jette ce qui a été saisi pour
/// l'outil avant d'ouvrir le shell, qui l'exécuterait.
#[must_use]
pub fn tool(shell: &Path, agent: &Path, program: &Path, args: &[String]) -> Vec<String> {
    launcher(shell, RUN_TOOL, &[agent, program], args)
}

fn launcher(shell: &Path, run: &str, programs: &[&Path], args: &[String]) -> Vec<String> {
    let name = shell.file_name().unwrap_or_default().to_string_lossy();
    let compatible = matches!(&*name, "bash" | "zsh" | "sh" | "dash" | "ksh");
    let mut command = if compatible {
        vec![text(shell), "-l".into(), "-i".into(), "-c".into(), run.into()]
    } else {
        // fish et d'autres n'ont ni `$0` ni `$@` : un sh fait le relais.
        vec!["/bin/sh".into(), "-l".into(), "-c".into(), run.into()]
    };
    command.push(text(shell));
    command.extend(programs.iter().map(|program| text(program)));
    command.extend_from_slice(args);
    command
}

/// Ce mot d'une ligne de commande est-il celui d'un lanceur encore en place ?
#[must_use]
pub fn is_launcher(word: &[u8]) -> bool {
    word.ends_with(LEAVE.as_bytes())
}

/// Un message envoyé pendant que l'outil se ferme arrive dans ce délai, et est jeté.
const DRAIN: Duration = Duration::from_millis(250);

/// Remplace ce processus par le shell, une fois jetée la saisie destinée à l'outil.
pub fn to_shell(shell: &Path) -> ExitCode {
    if let Ok(runtime) = tokio::runtime::Builder::new_current_thread().enable_all().build() {
        runtime.block_on(async {
            // Un Ctrl+C de trop ne doit pas fermer la session. Ignorer ces signaux le ferait aussi
            // pour tout ce que le shell lancera ; un gestionnaire, lui, disparaît avec `exec`.
            let _held = [SignalKind::interrupt(), SignalKind::quit()].map(signal);
            let start = Instant::now();
            while start.elapsed() < DRAIN {
                let _ = tcflush(std::io::stdin(), QueueSelector::IFlush);
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        });
    }
    let error = std::process::Command::new(shell).arg("-l").exec();
    eprintln!("{}: {error}", shell.display());
    ExitCode::FAILURE
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_is_read_from_passwd() {
        let passwd =
            "root:x:0:0:root:/root:/bin/bash\nu:x:1000:1000:,,,:/home/u:/usr/bin/zsh\nn:x:1:1::/:";
        assert_eq!(shell_of(passwd, "1000"), Some("/usr/bin/zsh".into()));
        assert_eq!(shell_of(passwd, "1"), None);
        assert_eq!(shell_of(passwd, "7"), None);
    }

    #[test]
    fn arguments_are_never_interpreted() {
        let dir = tempfile::tempdir().unwrap();
        let hostile = "a b; touch INJECTE; $(touch INJECTE) `touch INJECTE` '\"";
        for shell in ["/bin/sh", "/bin/bash", "/usr/bin/fish"] {
            let printf = Path::new("/usr/bin/printf");
            let args = ["%s|".into(), hostile.into()];
            let absent = Path::new("/absent; touch INJECTE");
            for command in [
                program(Path::new(shell), printf, &args),
                tool(Path::new(shell), absent, printf, &args),
            ] {
                assert!(command.iter().any(|word| is_launcher(word.as_bytes())));
                // Sans rien à lire, le shell final se termine aussitôt.
                let output = std::process::Command::new(&command[0])
                    .args(&command[1..])
                    .current_dir(dir.path())
                    .env("HOME", dir.path())
                    .stdin(std::process::Stdio::null())
                    .output()
                    .unwrap();
                let shown = String::from_utf8_lossy(&output.stdout).into_owned();
                assert!(shown.contains(&format!("{hostile}|")), "{shell}: {shown:?}");
            }
        }
        assert!(!dir.path().join("INJECTE").exists());
    }
}
