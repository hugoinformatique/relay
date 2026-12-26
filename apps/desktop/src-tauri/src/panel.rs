//! Le panneau de la barre de menus : la page du panneau, sous l'icône, sans activer Relay.
//!
//! Sur macOS, une fenêtre ordinaire ramènerait Relay au premier plan dès qu'elle prend le clavier. La
//! page est donc déplacée dans un `NSPanel` « non activating » ; la fenêtre créée par Tauri reste vide
//! et jamais montrée. Ailleurs, pour les compilations de vérification, la fenêtre reste ordinaire.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use relay_client::panel::PANEL;
use serde_json::{Value, json};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

use crate::{Listener, tray};

const WIDTH: f64 = 400.0;
const HEIGHT: f64 = 580.0;
/// Sert à retrouver la fenêtre parmi celles d'`AppKit`. Elle n'est affichée nulle part.
const TITLE: &str = "relay-panel";

/// Ce qu'on sait du panneau.
#[derive(Default)]
pub struct Panel(Mutex<State>);

#[derive(Default)]
struct State {
    shown: bool,
    /// Change à chaque ouverture : la surveillance d'une ouverture passée s'arrête.
    opening: u64,
    /// Fermé parce qu'il perdait le clavier. Le même clic sur l'icône ne doit pas le rouvrir.
    lost: Option<Instant>,
}

impl Panel {
    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn shown(&self) -> bool {
        self.lock().shown
    }
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let builder = WebviewWindowBuilder::new(app, PANEL, WebviewUrl::default())
        .title(TITLE)
        .inner_size(WIDTH, HEIGHT)
        .visible(false)
        .focused(false)
        .resizable(false)
        .skip_taskbar(true)
        .accept_first_mouse(true)
        // Comme la grande fenêtre : les images déposées arrivent à la page.
        .disable_drag_drop_handler();
    #[cfg(target_os = "macos")]
    let builder = builder.transparent(true).effects(
        tauri::window::EffectsBuilder::new()
            .effect(tauri::window::Effect::Popover)
            .state(tauri::window::EffectState::Active)
            .build(),
    );
    builder.build()?;
    native::adopt(app);
    #[cfg(debug_assertions)]
    rehearse(app);
    Ok(())
}

fn tell(app: &AppHandle, shown: bool) {
    let event: Value = json!({ "type": "panel", "shown": shown });
    app.state::<Arc<Listener>>().send(&event);
}

/// Clic sur l'icône.
pub fn toggle(app: &AppHandle) {
    let panel = app.state::<Panel>();
    let mut state = panel.lock();
    if state.shown {
        drop(state);
        hide(app);
        return;
    }
    if state.lost.is_some_and(|at| at.elapsed().as_millis() < 300) {
        return;
    }
    state.shown = true;
    state.opening += 1;
    let opening = state.opening;
    drop(state);
    native::show(app, opening);
    tell(app, true);
}

pub fn hide(app: &AppHandle) {
    let panel = app.state::<Panel>();
    if !std::mem::take(&mut panel.lock().shown) {
        return;
    }
    native::hide(app);
    tell(app, false);
}

#[tauri::command]
pub fn panel_hide(app: AppHandle) {
    hide(&app);
}

/// Passe à la grande fenêtre, sur la même conversation. Le brouillon du panneau la suit.
#[tauri::command]
pub fn panel_open(
    app: AppHandle,
    server: Option<String>,
    session: Option<String>,
    draft: Option<String>,
    mode: Option<String>,
) {
    hide(&app);
    tray::show(&app);
    if let (Some(server), Some(session)) = (server, session) {
        let event = json!({
            "type": "open", "server": server, "session": session, "draft": draft, "mode": mode,
        });
        app.state::<Arc<Listener>>().send(&event);
    }
}

/// Compilations de débogage seulement : `RELAY_PANEL_AT=8,20` ouvre ou ferme le panneau à ces
/// secondes, pour les essais sur un Mac sans main.
#[cfg(debug_assertions)]
fn rehearse(app: &AppHandle) {
    let Ok(at) = std::env::var("RELAY_PANEL_AT") else { return };
    for seconds in at.split(',').filter_map(|part| part.trim().parse::<u64>().ok()) {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_secs(seconds)).await;
            let main = app.clone();
            let _ = app.run_on_main_thread(move || toggle(&main));
        });
    }
}

#[cfg(target_os = "macos")]
mod native {
    use std::cell::RefCell;
    use std::time::{Duration, Instant};

    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::{MainThreadMarker, MainThreadOnly};
    use objc2_app_kit::{
        NSApplication, NSBackingStoreType, NSColor, NSPanel, NSStatusWindowLevel, NSView,
        NSWindowAnimationBehavior, NSWindowButton, NSWindowCollectionBehavior, NSWindowStyleMask,
        NSWindowTitleVisibility,
    };
    use objc2_foundation::{NSPoint, NSRect, NSSize};
    use relay_client::panel::{Frame, place};
    use tauri::{AppHandle, Manager};

    use super::{HEIGHT, Panel, TITLE, WIDTH};

    thread_local! {
        /// Les objets d'`AppKit` ne quittent pas le fil principal.
        static NATIVE: RefCell<Option<Retained<NSPanel>>> = const { RefCell::new(None) };
    }

    fn on_main(app: &AppHandle, work: impl FnOnce(&AppHandle, MainThreadMarker) + Send + 'static) {
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            if let Some(mtm) = MainThreadMarker::new() {
                work(&handle, mtm);
            }
        });
    }

    fn with(work: impl FnOnce(&NSPanel)) {
        NATIVE.with_borrow(|panel| {
            if let Some(panel) = panel {
                work(panel);
            }
        });
    }

    /// Crée le `NSPanel` et y déplace la page.
    pub fn adopt(app: &AppHandle) {
        on_main(app, |_, mtm| {
            let windows = NSApplication::sharedApplication(mtm).windows();
            let Some(window) = windows.iter().find(|window| window.title().to_string() == TITLE)
            else {
                tracing::warn!("menu bar panel window not found");
                return;
            };
            let Some(content) = window.contentView() else { return };
            // Titré pour recevoir le clavier et garder les coins de macOS, sans barre de titre visible.
            let style = NSWindowStyleMask::Titled
                | NSWindowStyleMask::FullSizeContentView
                | NSWindowStyleMask::NonactivatingPanel;
            let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
                NSPanel::alloc(mtm),
                NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(WIDTH, HEIGHT)),
                style,
                NSBackingStoreType::Buffered,
                false,
            );
            panel.setTitleVisibility(NSWindowTitleVisibility::Hidden);
            panel.setTitlebarAppearsTransparent(true);
            for button in [
                NSWindowButton::CloseButton,
                NSWindowButton::MiniaturizeButton,
                NSWindowButton::ZoomButton,
            ] {
                if let Some(button) = panel.standardWindowButton(button) {
                    button.setHidden(true);
                }
            }
            panel.setMovable(false);
            panel.setOpaque(false);
            panel.setBackgroundColor(Some(&NSColor::clearColor()));
            panel.setFloatingPanel(true);
            panel.setBecomesKeyOnlyIfNeeded(false);
            // Relay n'est jamais l'app active : un panneau se cacherait aussitôt.
            panel.setHidesOnDeactivate(false);
            panel.setLevel(NSStatusWindowLevel);
            panel.setCollectionBehavior(
                NSWindowCollectionBehavior::CanJoinAllSpaces
                    | NSWindowCollectionBehavior::FullScreenAuxiliary
                    | NSWindowCollectionBehavior::IgnoresCycle,
            );
            panel.setAnimationBehavior(NSWindowAnimationBehavior::None);
            window.setContentView(Some(&NSView::new(mtm)));
            panel.setContentView(Some(&content));
            NATIVE.set(Some(panel));
        });
    }

    /// Où se trouve l'icône, et la partie visible de son écran.
    fn anchor(app: &AppHandle) -> Option<(Frame, Frame)> {
        let frame = |rect: NSRect| Frame {
            x: rect.origin.x,
            y: rect.origin.y,
            width: rect.size.width,
            height: rect.size.height,
        };
        let tray = app.tray_by_id(crate::tray::ID)?;
        tray.with_inner_tray_icon(move |tray| {
            let mtm = MainThreadMarker::new()?;
            let window = tray.ns_status_item()?.button(mtm)?.window()?;
            Some((frame(window.frame()), frame(window.screen()?.visibleFrame())))
        })
        .ok()
        .flatten()
    }

    /// La page, pour lui donner le clavier.
    fn page(view: &NSView) -> Option<Retained<NSView>> {
        for child in view.subviews() {
            let object: &AnyObject = child.as_ref();
            if object.class().name().to_bytes() == b"WryWebView" {
                return Some(child);
            }
            if let Some(found) = page(&child) {
                return Some(found);
            }
        }
        None
    }

    pub fn show(app: &AppHandle, opening: u64) {
        let place_on = anchor(app);
        on_main(app, move |_, mtm| {
            // L'état de Relay avant l'ouverture : c'est le changement qui trahirait une activation.
            #[cfg(debug_assertions)]
            eprintln!(
                "panel opening app_active={}",
                NSApplication::sharedApplication(mtm).isActive()
            );
            #[cfg(not(debug_assertions))]
            let _ = mtm;
            with(|panel| {
                if let Some((icon, visible)) = place_on {
                    let at = place(icon, visible, WIDTH, HEIGHT);
                    let origin = NSPoint::new(at.x, at.y);
                    let size = NSSize::new(at.width, at.height);
                    panel.setFrame_display(NSRect::new(origin, size), true);
                }
                // Ne passe pas par `NSApp.activate` : l'app au premier plan le reste.
                panel.makeKeyAndOrderFront(None);
                if let Some(page) = panel.contentView().and_then(|view| page(&view)) {
                    panel.makeFirstResponder(Some(&page));
                }
            });
        });
        watch(app.clone(), opening);
    }

    pub fn hide(app: &AppHandle) {
        on_main(app, |_, _| {
            with(|panel| panel.orderOut(None));
            #[cfg(debug_assertions)]
            eprintln!("panel hidden");
        });
    }

    /// Un clic ailleurs retire le clavier au panneau, qui se ferme. Un simple relevé pendant qu'il est
    /// ouvert évite un observateur, qui demanderait du code `unsafe`.
    fn watch(app: AppHandle, opening: u64) {
        tauri::async_runtime::spawn(async move {
            let (sender, mut receiver) = tauri::async_runtime::channel(1);
            let mut held = false;
            #[cfg(debug_assertions)]
            let mut told = false;
            loop {
                tokio::time::sleep(Duration::from_millis(100)).await;
                let state = app.state::<Panel>();
                let current = {
                    let state = state.lock();
                    state.shown && state.opening == opening
                };
                if !current {
                    return;
                }
                let sender = sender.clone();
                on_main(&app, move |_, mtm| {
                    let relay = NSApplication::sharedApplication(mtm);
                    with(|panel| {
                        // Le choix d'une image passe par une fenêtre du système : rester ouvert.
                        let busy = relay.modalWindow().is_some() || panel.attachedSheet().is_some();
                        let _ = sender.try_send((panel.isKeyWindow(), busy, relay.isActive()));
                    });
                });
                let Some((key, busy, active)) = receiver.recv().await else { return };
                #[cfg(debug_assertions)]
                if !std::mem::replace(&mut told, true) {
                    eprintln!("panel shown key={key} app_active={active}");
                }
                #[cfg(not(debug_assertions))]
                let _ = active;
                held |= key;
                if held && !key && !busy {
                    state.lock().lost = Some(Instant::now());
                    let main = app.clone();
                    let _ = app.run_on_main_thread(move || super::hide(&main));
                    return;
                }
            }
        });
    }
}

#[cfg(not(target_os = "macos"))]
mod native {
    use relay_client::panel::PANEL;
    use tauri::{AppHandle, Manager};

    pub fn adopt(_: &AppHandle) {}

    pub fn show(app: &AppHandle, _: u64) {
        if let Some(window) = app.get_webview_window(PANEL) {
            let _ = window.show();
            let _ = window.set_focus();
        }
    }

    pub fn hide(app: &AppHandle) {
        if let Some(window) = app.get_webview_window(PANEL) {
            let _ = window.hide();
        }
    }
}
