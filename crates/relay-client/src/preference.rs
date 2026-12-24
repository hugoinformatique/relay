//! Un réglage de l'app par fichier. Illisible, il reprend sa valeur d'origine : un choix de confort ne
//! doit pas empêcher l'app de s'ouvrir.

use std::path::Path;

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::failure::{Failure, Outcome};

pub fn load<T: DeserializeOwned + Default>(path: &Path) -> T {
    let read = std::fs::read(path).ok();
    read.and_then(|data| serde_json::from_slice(&data).ok()).unwrap_or_default()
}

pub fn save(path: &Path, value: &impl Serialize) -> Outcome<()> {
    let write = || -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, serde_json::to_vec(value)?)
    };
    write().map_err(|error| Failure::with("settings_not_saved", error))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appearance::Appearance;

    #[test]
    fn the_choice_is_kept_and_a_damaged_file_is_harmless() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("data/appearance.json");
        assert_eq!(load::<Appearance>(&path), Appearance::System);
        save(&path, &Appearance::Dark).unwrap();
        assert_eq!(load::<Appearance>(&path), Appearance::Dark);
        std::fs::write(&path, "{").unwrap();
        assert_eq!(load::<Appearance>(&path), Appearance::System);
    }
}
