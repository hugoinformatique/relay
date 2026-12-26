//! Écritures d'un retour en arrière. Chaque dossier traversé est ouvert sans suivre les liens : rien
//! ne peut être écrit ni effacé hors du dépôt, même si un dossier devient un lien entre-temps.

use std::ffi::OsStr;
use std::io::{self, Write};
use std::os::fd::OwnedFd;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use rustix::fs::{AtFlags, Mode, OFlags, fchmod, mkdirat, openat, renameat, statat, symlinkat};
use rustix::io::Errno;

use crate::git::points::{EXECUTABLE, LINK, Stamp};
use crate::util::random_hex;

/// Racine du dossier de travail.
pub struct Root<'a> {
    top: &'a Path,
}

/// Ce qui occupe un chemin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Found {
    Nothing,
    Folder,
    /// Fichier, lien ou fichier spécial.
    File,
}

const FOLDER: OFlags =
    OFlags::DIRECTORY.union(OFlags::NOFOLLOW).union(OFlags::RDONLY).union(OFlags::CLOEXEC);

fn names(path: &[u8]) -> io::Result<Vec<&OsStr>> {
    let parts: Vec<&[u8]> = path.split(|byte| *byte == b'/').collect();
    let wrong =
        |part: &&[u8]| matches!(*part, b"" | b"." | b"..") || part.eq_ignore_ascii_case(b".git");
    if parts.iter().any(wrong) {
        return Err(io::Error::other("this path cannot be restored"));
    }
    Ok(parts.into_iter().map(OsStr::from_bytes).collect())
}

impl<'a> Root<'a> {
    pub fn new(top: &'a Path) -> Self {
        Self { top }
    }

    /// Dossier qui contient le chemin, et son dernier nom. `create` : les dossiers manquants sont
    /// créés.
    fn parent<'b>(&self, path: &'b [u8], create: bool) -> io::Result<(OwnedFd, &'b OsStr)> {
        let mut names = names(path)?;
        let last = names.pop().ok_or_else(|| io::Error::other("empty path"))?;
        let mut folder = rustix::fs::open(self.top, FOLDER, Mode::empty())?;
        for name in names {
            folder = match openat(&folder, name, FOLDER, Mode::empty()) {
                Err(Errno::NOENT) if create => {
                    mkdirat(&folder, name, Mode::from_raw_mode(0o777))?;
                    openat(&folder, name, FOLDER, Mode::empty())?
                }
                other => other?,
            };
            // Un autre dépôt posé là garde ses fichiers.
            if statat(&folder, ".git", AtFlags::SYMLINK_NOFOLLOW).is_ok() {
                return Err(io::Error::other("another repository is in the way"));
            }
        }
        Ok((folder, last))
    }

    /// Ce qui est au bout du chemin. Une erreur si un fichier ou un lien barre la route.
    pub fn find(&self, path: &[u8]) -> io::Result<(Found, Option<Stamp>)> {
        match self.parent(path, false) {
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok((Found::Nothing, None));
            }
            Err(error) => return Err(error),
        }
        match self.top.join(OsStr::from_bytes(path)).symlink_metadata() {
            Ok(facts) if facts.is_dir() => Ok((Found::Folder, None)),
            Ok(facts) => Ok((Found::File, Some(Stamp::of(&facts)))),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok((Found::Nothing, None)),
            Err(error) => Err(error),
        }
    }

    /// Efface un fichier ou un lien ; le lien lui-même, jamais sa cible.
    pub fn remove(&self, path: &[u8]) -> io::Result<()> {
        let (folder, name) = self.parent(path, false)?;
        rustix::fs::unlinkat(&folder, name, AtFlags::empty())?;
        Ok(())
    }

    /// Retire les dossiers que l'effacement de ce chemin a vidés.
    pub fn prune(&self, path: &[u8]) {
        let mut path = path;
        while let Some(end) = path.iter().rposition(|byte| *byte == b'/') {
            path = &path[..end];
            let Ok((folder, name)) = self.parent(path, false) else { return };
            // Refusé par le système tant qu'il n'est pas vide.
            if rustix::fs::unlinkat(&folder, name, AtFlags::REMOVEDIR).is_err() {
                return;
            }
        }
    }

    /// Retire un dossier qui ne contient plus que des dossiers vides.
    pub fn clear(&self, path: &[u8]) -> io::Result<()> {
        for entry in std::fs::read_dir(self.top.join(OsStr::from_bytes(path)))? {
            let entry = entry?;
            let child = [path, b"/", entry.file_name().as_bytes()].concat();
            if !entry.file_type()?.is_dir() {
                return Err(io::Error::other("this folder is not empty"));
            }
            self.clear(&child)?;
        }
        let (folder, name) = self.parent(path, false)?;
        rustix::fs::unlinkat(&folder, name, AtFlags::REMOVEDIR)?;
        Ok(())
    }

    /// Écrit d'un seul coup : un fichier à côté, puis renommé sur l'ancien.
    pub fn write(&self, path: &[u8], mode: u32, content: &[u8]) -> io::Result<()> {
        let (folder, name) = self.parent(path, true)?;
        let beside = format!(".relay-retour-{}", random_hex(6)?);
        let result = (|| -> io::Result<()> {
            if mode == LINK {
                symlinkat(OsStr::from_bytes(content), &folder, &beside)?;
            } else {
                let executable = mode == EXECUTABLE;
                let flags = OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::CLOEXEC;
                let asked = Mode::from_raw_mode(if executable { 0o777 } else { 0o666 });
                let file = openat(&folder, &beside, flags, asked)?;
                // Les droits d'un fichier déjà là sont conservés, au droit d'exécution près.
                if let Ok(old) = statat(&folder, name, AtFlags::SYMLINK_NOFOLLOW)
                    && rustix::fs::FileType::from_raw_mode(old.st_mode)
                        == rustix::fs::FileType::RegularFile
                {
                    let kept = old.st_mode & 0o777;
                    let run = if executable { (kept & 0o444) >> 2 } else { 0 };
                    fchmod(&file, Mode::from_raw_mode((kept & !0o111) | run))?;
                }
                std::fs::File::from(file).write_all(content)?;
            }
            renameat(&folder, &beside, &folder, name)?;
            Ok(())
        })();
        if result.is_err() {
            let _ = rustix::fs::unlinkat(&folder, &beside, AtFlags::empty());
        }
        result
    }
}
