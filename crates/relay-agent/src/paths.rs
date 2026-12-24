//! Emplacements de Relay. Tout est sous le home de l'utilisateur.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Paths {
    pub home: PathBuf,
}

impl Paths {
    /// Emplacements réels, d'après `$HOME`.
    pub fn from_env() -> std::io::Result<Self> {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .filter(|home| home.is_absolute())
            .map(|home| Self { home })
            .ok_or_else(|| std::io::Error::other("HOME is not set to an absolute path"))
    }

    #[must_use]
    pub fn at(home: impl AsRef<Path>) -> Self {
        Self { home: home.as_ref().to_path_buf() }
    }

    #[must_use]
    pub fn config(&self) -> PathBuf {
        self.home.join(".config/relay")
    }

    #[must_use]
    pub fn state(&self) -> PathBuf {
        self.home.join(".local/state/relay")
    }

    #[must_use]
    pub fn data(&self) -> PathBuf {
        self.home.join(".local/share/relay")
    }

    #[must_use]
    pub fn versions(&self) -> PathBuf {
        self.data().join("versions")
    }

    /// Lien vers la version active.
    #[must_use]
    pub fn binary(&self) -> PathBuf {
        self.home.join(".local/bin/relay-agent")
    }

    #[must_use]
    pub fn bundled_tmux(&self) -> PathBuf {
        self.data().join("bin/tmux")
    }

    #[must_use]
    pub fn units(&self) -> PathBuf {
        self.home.join(".config/systemd/user")
    }

    /// Socket tmux propre à Relay, hors de `/tmp`.
    #[must_use]
    pub fn tmux_socket(&self) -> PathBuf {
        self.state().join("tmux.sock")
    }

    /// Socket d'administration locale, réservée à l'utilisateur.
    #[must_use]
    pub fn admin_socket(&self) -> PathBuf {
        self.state().join("agent.sock")
    }
}
