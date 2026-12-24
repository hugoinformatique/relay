//! Outils IA d'autres éditeurs : un catalogue, l'installation officielle de chacun, un terminal.
//!
//! Relay ne lit ni leurs conversations ni leurs comptes. Ceux que npm distribue reçoivent un Node à
//! part, dans `~/.local/share/relay-tools` : ce dossier survit à la désinstallation de Relay.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use futures_util::future::join_all;
use relay_protocol::assistants::Assistant;
use serde::Deserialize;

use crate::tools::{self, Found, Plan};

const NPM_INSTALL: &str = include_str!("install.sh");
const NPM_ROOT: &str = ".local/share/relay-tools/npm";

#[derive(Debug, Deserialize)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub vendor: String,
    /// Programme lancé dans le terminal.
    pub program: String,
    /// Conçu pour les modèles de plusieurs éditeurs.
    #[serde(default)]
    pub open: bool,
    pub homepage: String,
    install: Install,
    /// Dossiers du home où l'installateur pose le programme, quand il a le sien.
    #[serde(default)]
    folders: Vec<String>,
    /// Arguments qui mettent le programme à jour. Sans eux, l'installation est rejouée.
    #[serde(default)]
    update: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Install {
    /// Commande officielle de l'éditeur.
    Script(String),
    /// Paquet npm.
    Npm(String),
}

#[must_use]
pub fn catalog() -> &'static [Entry] {
    static CATALOG: OnceLock<Vec<Entry>> = OnceLock::new();
    CATALOG.get_or_init(|| {
        serde_json::from_str(include_str!("catalog.json")).unwrap_or_else(|error| {
            tracing::error!(%error, "invalid assistant catalog");
            Vec::new()
        })
    })
}

#[must_use]
pub fn entry(id: &str) -> Option<&'static Entry> {
    catalog().iter().find(|entry| entry.id == id)
}

impl Entry {
    #[must_use]
    pub fn find(&self, home: &Path) -> Option<Found> {
        tools::find_program(&self.program, home, &self.folders)
    }

    /// Paquet npm, dont le registre public donne la dernière version.
    #[must_use]
    pub fn package(&self) -> Option<&str> {
        match &self.install {
            Install::Npm(package) => Some(package),
            Install::Script(_) => None,
        }
    }

    /// L'outil a sa propre commande de mise à jour.
    #[must_use]
    pub fn updates_itself(&self) -> bool {
        !self.update.is_empty()
    }

    #[must_use]
    pub fn install_plan(&self) -> Plan {
        let (script, shown) = match &self.install {
            // Sans `pipefail`, un téléchargement raté passerait pour une réussite.
            Install::Script(script) => (format!("set -o pipefail; {script}"), script.clone()),
            Install::Npm(package) => {
                (NPM_INSTALL.to_owned(), format!("npm install -g {package}@latest"))
            }
        };
        let mut args = vec!["-c".to_owned(), script, "relay".to_owned()];
        if let Install::Npm(package) = &self.install {
            args.extend([package.clone(), self.program.clone()]);
        }
        Plan { program: "bash".into(), args, shown }
    }

    /// `None` pour une copie npm que l'utilisateur a posée lui-même : c'est à lui de la suivre.
    #[must_use]
    pub fn update_plan(&self, found: &Found, home: &Path) -> Option<Plan> {
        match &self.install {
            Install::Npm(_) => {
                let own = home.join(NPM_ROOT).join(&self.program).is_dir()
                    && found.path == home.join(".local/bin").join(&self.program);
                own.then(|| self.install_plan())
            }
            Install::Script(_) if !found.writable => None,
            Install::Script(_) if self.update.is_empty() => Some(self.install_plan()),
            Install::Script(_) => Some(Plan {
                program: found.path.clone().into(),
                args: self.update.clone(),
                shown: format!("{} {}", self.program, self.update.join(" ")),
            }),
        }
    }
}

/// Un outil peut se mettre à jour seul derrière un lanceur qui, lui, ne change pas.
const VERSION_LIFETIME: Duration = Duration::from_secs(10 * 60);

#[derive(Debug, Clone)]
struct Known {
    changed: SystemTime,
    read: Instant,
    version: Option<String>,
}

/// Versions déjà lues : certains de ces outils mettent plus d'une seconde à donner la leur.
#[derive(Debug, Default)]
pub struct Versions(Mutex<Cache>);

#[derive(Debug, Default)]
struct Cache {
    known: HashMap<PathBuf, Known>,
    /// Change à chaque oubli : une lecture commencée avant ne doit pas revenir après.
    round: u64,
}

impl Versions {
    pub fn forget(&self) {
        let mut cache = self.lock();
        cache.known.clear();
        cache.round += 1;
    }

    fn lock(&self) -> MutexGuard<'_, Cache> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    async fn read(&self, path: &Path) -> Option<String> {
        let changed = path.metadata().and_then(|data| data.modified()).ok()?;
        let (known, round) = {
            let cache = self.lock();
            (cache.known.get(path).cloned(), cache.round)
        };
        let valid =
            |known: &Known| known.changed == changed && known.read.elapsed() < VERSION_LIFETIME;
        if let Some(known) = known.filter(valid) {
            return known.version;
        }
        let version = tools::version(path).await;
        let mut cache = self.lock();
        if cache.round == round {
            let known = Known { changed, read: Instant::now(), version: version.clone() };
            cache.known.insert(path.to_owned(), known);
        }
        version
    }
}

pub async fn list(home: &Path, versions: &Versions) -> Vec<Assistant> {
    join_all(catalog().iter().map(async |entry| {
        let found = entry.find(home);
        let version = match &found {
            Some(found) => versions.read(&found.path).await,
            None => None,
        };
        let update = found.as_ref().and_then(|found| entry.update_plan(found, home));
        Assistant {
            id: entry.id.clone(),
            name: entry.name.clone(),
            vendor: entry.vendor.clone(),
            open: entry.open,
            homepage: entry.homepage.clone(),
            installed: found.is_some(),
            version,
            path: found.map(|found| found.path.to_string_lossy().into_owned()),
            install_command: entry.install_plan().shown,
            update_command: update.map(|plan| plan.shown),
        }
    }))
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use std::os::unix::fs::PermissionsExt;

    fn executable(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    fn the_catalog_is_well_formed() {
        let catalog = catalog();
        assert!(catalog.len() >= 15);
        let ids: HashSet<_> = catalog.iter().map(|entry| &entry.id).collect();
        let programs: HashSet<_> = catalog.iter().map(|entry| &entry.program).collect();
        assert_eq!((ids.len(), programs.len()), (catalog.len(), catalog.len()));
        let plain =
            |text: &str| text.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
        for entry in catalog {
            assert!(plain(&entry.id) && plain(&entry.program), "{}", entry.id);
            assert!(entry.homepage.starts_with("https://"), "{}", entry.id);
            assert!(entry.folders.iter().all(|folder| !folder.starts_with('/')), "{}", entry.id);
            match &entry.install {
                // Jamais de root, jamais de téléchargement en clair.
                Install::Script(script) => {
                    assert!(script.contains("https://"), "{}", entry.id);
                    assert!(
                        !script.contains("sudo") && !script.contains("http://"),
                        "{}",
                        entry.id
                    );
                }
                Install::Npm(package) => {
                    assert!(!package.contains([' ', ';', '&', '|', '$', '`']), "{}", entry.id);
                }
            }
        }
        assert!(!programs.iter().any(|program| ["claude", "codex"].contains(&program.as_str())));
    }

    fn sample(install: Install, update: &[&str]) -> Entry {
        Entry {
            id: "demo".into(),
            name: "Demo".into(),
            vendor: "Exemple".into(),
            program: "demo".into(),
            open: false,
            homepage: "https://example.test".into(),
            install,
            folders: vec![".demo/bin".into()],
            update: update.iter().map(|word| (*word).to_owned()).collect(),
        }
    }

    #[test]
    fn a_program_is_found_in_its_own_folder_and_updated_its_own_way() {
        let home = tempfile::tempdir().unwrap();
        let script = || Install::Script("curl -fsSL https://example.test/i.sh | bash".into());
        let entry = sample(script(), &["self", "update"]);
        assert!(entry.find(home.path()).is_none());
        executable(&home.path().join(".demo/bin/demo"), "#!/bin/sh\n");
        let found = entry.find(home.path()).unwrap();
        assert_eq!(entry.update_plan(&found, home.path()).unwrap().shown, "demo self update");
        let plan = sample(script(), &[]).update_plan(&found, home.path()).unwrap();
        assert_eq!(plan.shown, "curl -fsSL https://example.test/i.sh | bash");
    }

    #[test]
    fn only_an_npm_copy_installed_by_relay_is_updated() {
        let home = tempfile::tempdir().unwrap();
        let entry = sample(Install::Npm("@exemple/demo".into()), &[]);
        executable(&home.path().join(".local/bin/demo"), "#!/bin/sh\n");
        let found = entry.find(home.path()).unwrap();
        assert_eq!(entry.update_plan(&found, home.path()), None);
        std::fs::create_dir_all(home.path().join(NPM_ROOT).join("demo")).unwrap();
        let plan = entry.update_plan(&found, home.path()).unwrap();
        assert_eq!(plan.shown, "npm install -g @exemple/demo@latest");
        assert_eq!(plan.args[2..], ["relay", "@exemple/demo", "demo"]);
    }

    #[tokio::test]
    async fn a_version_is_read_once_per_copy() {
        let dir = tempfile::tempdir().unwrap();
        let (path, count) = (dir.path().join("demo"), dir.path().join("count"));
        let text = format!("#!/bin/sh\necho x >> '{}'\necho demo 1.2.3\n", count.display());
        executable(&path, &text);
        let versions = Versions::default();
        for _ in 0..3 {
            assert_eq!(versions.read(&path).await.as_deref(), Some("1.2.3"));
        }
        assert_eq!(std::fs::read_to_string(count).unwrap(), "x\n");
    }

    #[tokio::test]
    async fn a_version_read_before_an_update_is_not_kept_after_it() {
        let dir = tempfile::tempdir().unwrap();
        let (path, number) = (dir.path().join("demo"), dir.path().join("number"));
        // Le lanceur ne change pas : seul ce fichier dit la version, lue avant d'être rendue.
        let text = format!("#!/bin/sh\nn=$(cat '{}'); sleep 0.5; echo demo $n\n", number.display());
        executable(&path, &text);
        std::fs::write(&number, "1.0.0").unwrap();
        let versions = Versions::default();
        let update = async {
            tokio::time::sleep(Duration::from_millis(250)).await;
            std::fs::write(&number, "1.1.0").unwrap();
            versions.forget();
        };
        let (old, ()) = tokio::join!(versions.read(&path), update);
        assert_eq!(old.as_deref(), Some("1.0.0"));
        assert_eq!(versions.read(&path).await.as_deref(), Some("1.1.0"));
    }
}
