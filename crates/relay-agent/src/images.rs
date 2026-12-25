//! Images jointes à un message. L'app les dépose ici, puis l'outil les lit comme un fichier du serveur.
//!
//! Claude Code et Codex en gardent leur propre copie dès l'envoi : ces fichiers ne servent qu'un moment.

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use relay_protocol::chat::SavedImage;

use crate::error::{ApiError, ApiResult};
use crate::paths::Paths;
use crate::util::{create_private_dir, random_hex, write_atomic};

/// Limite d'une image pour les modèles. Les apps réduisent les leurs bien avant.
pub const MAX_IMAGE: usize = 5 << 20;
pub const MAX_PER_MESSAGE: usize = 10;
const KEPT: Duration = Duration::from_secs(7 * 24 * 3600);

/// Le type se lit dans le contenu : l'extension décide de ce que l'outil fera du fichier.
fn extension(data: &[u8]) -> Option<&'static str> {
    match data {
        [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1A, b'\n', ..] => Some("png"),
        [0xFF, 0xD8, 0xFF, ..] => Some("jpg"),
        [b'G', b'I', b'F', b'8', b'7' | b'9', b'a', ..] => Some("gif"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("webp"),
        _ => None,
    }
}

fn root(paths: &Paths) -> PathBuf {
    paths.state().join("images")
}

/// `session` vient d'une session connue : elle ne sort pas du dossier.
pub fn save(paths: &Paths, session: &str, data: &[u8]) -> ApiResult<SavedImage> {
    let kind = extension(data).ok_or_else(|| {
        ApiError::invalid("invalid_image", "only PNG, JPEG, GIF and WebP images are accepted")
    })?;
    let failed = |error| ApiError::internal("the image could not be saved", error);
    let folder = root(paths).join(session);
    create_private_dir(&folder).map_err(failed)?;
    let id = format!("{}.{kind}", random_hex(16).map_err(failed)?);
    let path = folder.join(&id);
    write_atomic(&path, data).map_err(failed)?;
    Ok(SavedImage { id, path: path.to_string_lossy().into_owned() })
}

/// Fichiers d'un message. Un identifiant inconnu, ou qui vise un autre dossier, est refusé.
pub fn find(paths: &Paths, session: &str, ids: &[String]) -> ApiResult<Vec<String>> {
    if ids.len() > MAX_PER_MESSAGE {
        return Err(ApiError::invalid("too_many_images", "too many images in one message"));
    }
    let folder = root(paths).join(session);
    ids.iter()
        .map(|id| {
            let plain = id.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'.');
            let path = folder.join(id);
            if !plain || id.starts_with('.') || !path.is_file() {
                return Err(ApiError::not_found("image_not_found", "this image is no longer here"));
            }
            Ok(path.to_string_lossy().into_owned())
        })
        .collect()
}

pub fn forget(paths: &Paths, session: &str) {
    let _ = std::fs::remove_dir_all(root(paths).join(session));
}

/// Efface les images anciennes, puis les dossiers restés vides.
pub fn sweep(paths: &Paths) {
    let Ok(sessions) = std::fs::read_dir(root(paths)) else { return };
    let limit = SystemTime::now() - KEPT;
    for folder in sessions.flatten().map(|entry| entry.path()) {
        for file in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            let old = file.metadata().and_then(|data| data.modified()).is_ok_and(|at| at < limit);
            if old {
                let _ = std::fs::remove_file(file.path());
            }
        }
        let _ = std::fs::remove_dir(folder);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n....";

    #[test]
    fn an_image_is_kept_for_its_session_only() {
        let home = tempfile::tempdir().unwrap();
        let paths = Paths::at(home.path());
        let saved = save(&paths, "s1", PNG).unwrap();
        assert!(saved.path.ends_with(".png"));
        assert_eq!(find(&paths, "s1", std::slice::from_ref(&saved.id)).unwrap(), [saved.path]);
        for (session, id) in [
            ("s2", saved.id.as_str()),
            ("s1", "../s1/x.png"),
            ("s1", ".."),
            ("s1", ""),
            ("s1", "/etc/passwd"),
        ] {
            let code = find(&paths, session, &[id.to_owned()]).unwrap_err().code;
            assert_eq!(code, "image_not_found", "{id}");
        }
        forget(&paths, "s1");
        assert!(find(&paths, "s1", &[saved.id]).is_err());
    }

    #[test]
    fn only_real_images_are_accepted() {
        let home = tempfile::tempdir().unwrap();
        let paths = Paths::at(home.path());
        for data in [&b""[..], b"#!/bin/sh\n", b"<svg xmlns=''>", b"RIFF....WAVE", b"\x89PNG"] {
            assert_eq!(save(&paths, "s1", data).unwrap_err().code, "invalid_image");
        }
        for (data, end) in
            [(&b"\xFF\xD8\xFF\xE0"[..], "jpg"), (b"GIF89a", "gif"), (b"RIFF....WEBPVP8 ", "webp")]
        {
            assert!(save(&paths, "s1", data).unwrap().id.ends_with(end));
        }
        let many = vec!["a.png".to_owned(); MAX_PER_MESSAGE + 1];
        assert_eq!(find(&paths, "s1", &many).unwrap_err().code, "too_many_images");
    }

    #[test]
    fn old_images_are_swept() {
        let home = tempfile::tempdir().unwrap();
        let paths = Paths::at(home.path());
        let (old, new) = (save(&paths, "s1", PNG).unwrap(), save(&paths, "s2", PNG).unwrap());
        let file = std::fs::File::options().write(true).open(&old.path).unwrap();
        file.set_modified(SystemTime::now() - KEPT - Duration::from_secs(60)).unwrap();
        sweep(&paths);
        assert!(!std::path::Path::new(&old.path).exists());
        assert!(!root(&paths).join("s1").exists());
        assert!(std::path::Path::new(&new.path).exists());
    }
}
