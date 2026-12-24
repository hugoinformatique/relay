//! Barre de menus. Les entrées propres à Relay sont transmises à l'interface par leur identifiant.

use tauri::menu::{AboutMetadata, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Wry};

pub fn build(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let item =
        |id: &str, text: &str, keys: Option<&str>| MenuItem::with_id(app, id, text, true, keys);
    let line = || PredefinedMenuItem::separator(app);
    let about = AboutMetadata {
        version: Some(relay_client::core::VERSION.to_owned()),
        ..Default::default()
    };
    let relay = Submenu::with_items(
        app,
        "Relay",
        true,
        &[
            &PredefinedMenuItem::about(app, Some("À propos de Relay"), Some(about))?,
            &item("update", "Rechercher une mise à jour…", None)?,
            &line()?,
            &item("settings", "Réglages…", Some("Cmd+,"))?,
            &line()?,
            &PredefinedMenuItem::hide(app, Some("Masquer Relay"))?,
            &PredefinedMenuItem::hide_others(app, Some("Masquer les autres"))?,
            &PredefinedMenuItem::show_all(app, Some("Tout afficher"))?,
            &line()?,
            &PredefinedMenuItem::quit(app, Some("Quitter Relay"))?,
        ],
    )?;
    let session = Submenu::with_items(
        app,
        "Session",
        true,
        &[
            &item("session", "Nouvelle session…", Some("Cmd+N"))?,
            &item("terminal", "Nouveau terminal", Some("Cmd+T"))?,
            &line()?,
            &item("close", "Fermer l’onglet", Some("Cmd+W"))?,
        ],
    )?;
    let edit = Submenu::with_items(
        app,
        "Édition",
        true,
        &[
            &PredefinedMenuItem::undo(app, Some("Annuler"))?,
            &PredefinedMenuItem::redo(app, Some("Rétablir"))?,
            &line()?,
            &PredefinedMenuItem::cut(app, Some("Couper"))?,
            &PredefinedMenuItem::copy(app, Some("Copier"))?,
            &PredefinedMenuItem::paste(app, Some("Coller"))?,
            &PredefinedMenuItem::select_all(app, Some("Tout sélectionner"))?,
            &line()?,
            &item("find", "Rechercher dans la session", Some("Cmd+F"))?,
        ],
    )?;
    let view = Submenu::with_items(
        app,
        "Présentation",
        true,
        &[
            &item("palette", "Aller à…", Some("Cmd+K"))?,
            &line()?,
            &item("mode", "Passer du chat au terminal", Some("Cmd+J"))?,
            &item("sidebar", "Barre latérale", Some("Cmd+B"))?,
            &item("inspector", "Modifications du projet", Some("Cmd+I"))?,
            &line()?,
            &PredefinedMenuItem::fullscreen(app, Some("Plein écran"))?,
        ],
    )?;
    let window = Submenu::with_items(
        app,
        "Fenêtre",
        true,
        &[
            &PredefinedMenuItem::minimize(app, Some("Placer dans le Dock"))?,
            &PredefinedMenuItem::maximize(app, Some("Réduire ou agrandir"))?,
            &line()?,
            &item("previous", "Onglet précédent", None)?,
            &item("next", "Onglet suivant", None)?,
        ],
    )?;
    Menu::with_items(app, &[&relay, &session, &edit, &view, &window])
}
