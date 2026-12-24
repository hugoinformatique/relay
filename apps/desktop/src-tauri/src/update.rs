//! Mises à jour signées de l'app.
//!
//! L'adresse et la clé publique sont fixées à la compilation par `RELAY_UPDATE_URL` et
//! `RELAY_UPDATE_PUBKEY`. Sans elles, l'app ne cherche rien et ne contacte personne.

use std::sync::{Mutex, PoisonError};

use relay_client::failure::{Failure, Outcome};
use serde::Serialize;
use tauri::ipc::Channel;
use tauri::{AppHandle, State};
use tauri_plugin_updater::{Update, UpdaterExt};

const URL: Option<&str> = option_env!("RELAY_UPDATE_URL");
const PUBKEY: Option<&str> = option_env!("RELAY_UPDATE_PUBKEY");

/// Mise à jour trouvée, en attente de l'accord de l'utilisateur.
#[derive(Default)]
pub struct Pending(Mutex<Option<Update>>);

#[derive(Serialize)]
pub struct Available {
    version: String,
    notes: Option<String>,
}

fn failed(error: impl std::fmt::Display) -> Failure {
    Failure::with("update_failed", error)
}

fn unreachable(error: impl std::fmt::Display) -> Failure {
    Failure::with("update_check_failed", error)
}

#[tauri::command]
pub async fn update_check(
    app: AppHandle,
    pending: State<'_, Pending>,
) -> Outcome<Option<Available>> {
    let (Some(url), Some(key)) = (URL.filter(|url| !url.is_empty()), PUBKEY) else {
        return Err(Failure::new("updates_off"));
    };
    let endpoint = url.parse().map_err(unreachable)?;
    let updater =
        app.updater_builder().pubkey(key).endpoints(vec![endpoint]).map_err(unreachable)?;
    let update = updater.build().map_err(unreachable)?.check().await.map_err(unreachable)?;
    let available = update
        .as_ref()
        .map(|update| Available { version: update.version.clone(), notes: update.body.clone() });
    *pending.0.lock().unwrap_or_else(PoisonError::into_inner) = update;
    Ok(available)
}

/// Télécharge, vérifie la signature et remplace l'app. Sans `relaunch`, celle qui tourne continue et la
/// nouvelle s'ouvre au lancement suivant.
#[tauri::command]
pub async fn update_install(
    app: AppHandle,
    pending: State<'_, Pending>,
    progress: Channel<Option<f64>>,
    relaunch: bool,
) -> Outcome<()> {
    let update = pending.0.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let update = update.ok_or(Failure::new("update_failed"))?;
    let mut received = 0_usize;
    let advance = |size: usize, total: Option<u64>| {
        received += size;
        #[allow(clippy::cast_precision_loss)]
        let part = total.map(|total| received as f64 / total.max(1) as f64);
        let _ = progress.send(part);
    };
    update.download_and_install(advance, || {}).await.map_err(failed)?;
    if relaunch {
        app.restart()
    }
    Ok(())
}

#[tauri::command]
pub fn relaunch(app: AppHandle) {
    app.restart()
}
