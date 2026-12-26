//! Icône de la barre de menus : ce que font les agents, même fenêtre fermée.

use std::process::Command;
use std::time::Duration;

use relay_client::glyph;
use relay_client::panel::MAIN;
use relay_client::pulse::{Mood, Pulse};
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};
use tokio::sync::watch;

use crate::panel;

pub const ID: &str = "activity";
pub const SHOW: &str = "show";
pub const QUIT: &str = "quit";

/// « Réduire les animations », dans les réglages d'accessibilité du Mac.
fn still() -> bool {
    Command::new("/usr/bin/defaults")
        .args(["read", "com.apple.universalaccess", "reduceMotion"])
        .output()
        .is_ok_and(|output| output.stdout.starts_with(b"1"))
}

/// Le clic droit, pour qui ne veut que la fenêtre ou quitter.
fn menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, SHOW, "Ouvrir Relay", true, None::<&str>)?,
            &MenuItem::with_id(app, QUIT, "Quitter Relay", true, None::<&str>)?,
        ],
    )
}

/// ctrl-clic vaut clic droit : le menu s'ouvre, pas le panneau.
fn control_held() -> bool {
    #[cfg(target_os = "macos")]
    {
        use objc2_app_kit::{NSEvent, NSEventModifierFlags};
        NSEvent::modifierFlags_class().contains(NSEventModifierFlags::Control)
    }
    #[cfg(not(target_os = "macos"))]
    false
}

fn clicked(tray: &TrayIcon<Wry>, event: &TrayIconEvent) {
    let TrayIconEvent::Click { button, button_state: MouseButtonState::Down, .. } = event else {
        return;
    };
    match button {
        MouseButton::Left if !control_held() => panel::toggle(tray.app_handle()),
        _ => panel::hide(tray.app_handle()),
    }
}

fn hint(pulse: &Pulse) -> String {
    let count = |mood| pulse.lines.iter().filter(|line| line.mood == mood).count();
    match (count(Mood::Asking), count(Mood::Working), count(Mood::Done)) {
        (0, 0, 0) => "Relay".to_owned(),
        (0, 0, _) => "Relay : travail terminé".to_owned(),
        (0, 1, _) => "Relay : un agent au travail".to_owned(),
        (0, working, _) => format!("Relay : {working} agents au travail"),
        (1, ..) => "Relay : une réponse attendue".to_owned(),
        (asking, ..) => format!("Relay : {asking} réponses attendues"),
    }
}

/// Pose l'icône et la tient à jour. Une erreur d'affichage ne doit pas gêner l'app.
pub fn start(app: &AppHandle, pulses: watch::Receiver<Pulse>) -> tauri::Result<()> {
    let (frames, _) = glyph::frames(Mood::Idle, true);
    let tray = TrayIconBuilder::with_id(ID)
        .icon_templated(image(&frames[0]))
        .tooltip("Relay")
        .menu(&menu(app)?)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| clicked(tray, &event))
        .build(app)?;
    tauri::async_runtime::spawn(live(tray, pulses));
    Ok(())
}

fn image(pixels: &[u8]) -> Image<'_> {
    Image::new(pixels, glyph::WIDTH, glyph::HEIGHT)
}

async fn live(tray: TrayIcon<Wry>, mut pulses: watch::Receiver<Pulse>) {
    let mut mood = Mood::Idle;
    let mut shown = Vec::new();
    let (mut frames, mut back) = glyph::frames(mood, true);
    let mut at = 0;
    loop {
        let moving = frames.len() > 1 && at < frames.len();
        tokio::select! {
            changed = pulses.changed() => {
                if changed.is_err() {
                    return;
                }
                let pulse = pulses.borrow_and_update().clone();
                let _ = tray.set_tooltip(Some(hint(&pulse)));
                if pulse.mood == mood {
                    continue;
                }
                mood = pulse.mood;
                (frames, back) = glyph::frames(mood, still());
                at = 0;
            }
            () = tokio::time::sleep(Duration::from_millis(glyph::BEAT_MS)), if moving => {}
        }
        let Some(frame) = frames.get(at) else { continue };
        // Une image identique ne vaut pas un nouvel affichage.
        if shown != *frame {
            let _ = tray.set_icon_templated(Some(image(frame)));
            shown.clone_from(frame);
        }
        at += 1;
        // Une animation qui reprend à sa dernière image est finie.
        if at == frames.len() && back + 1 < frames.len() {
            at = back;
        }
    }
}

/// Ramène la fenêtre, fermée ou cachée derrière d'autres.
pub fn show(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN) {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}
