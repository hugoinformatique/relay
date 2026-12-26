//! Demandes enregistrées : les phrases qui reviennent, les mêmes sur tous les appareils.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use relay_protocol::prompts::{PromptSettings, SavedPrompt};
use relay_protocol::system::Topic;

use crate::chat::pasteable;
use crate::error::{ApiError, ApiResult};
use crate::events::Events;
use crate::paths::Paths;
use crate::util::{create_private_dir, now_ms, random_hex, read_json, write_json};

const MAX_PROMPTS: usize = 200;
const MAX_NAME: usize = 80;

#[derive(Debug)]
pub struct Prompts {
    paths: Paths,
    events: Events,
    saved: Mutex<Vec<SavedPrompt>>,
}

fn file(paths: &Paths) -> PathBuf {
    paths.state().join("prompts.json")
}

fn unknown() -> ApiError {
    ApiError::not_found("prompt_not_found", "unknown prompt")
}

/// La demande telle qu'elle sera rangée.
fn checked(mut settings: PromptSettings) -> ApiResult<PromptSettings> {
    let name: String = settings.name.chars().filter(|one| !one.is_control()).collect();
    name.trim().clone_into(&mut settings.name);
    if settings.name.is_empty() || settings.name.chars().count() > MAX_NAME {
        return Err(ApiError::invalid("invalid_name", "the name is empty or too long"));
    }
    settings.text = pasteable(&settings.text)?;
    // Le projet a pu être déplacé depuis : seule la forme du chemin est vérifiée.
    if settings.project_path.as_deref().is_some_and(|path| !Path::new(path).is_absolute()) {
        return Err(ApiError::invalid("invalid_project_path", "the project path is not absolute"));
    }
    Ok(settings)
}

impl Prompts {
    pub fn load(paths: &Paths, events: Events) -> std::io::Result<Self> {
        let saved = Mutex::new(read_json(&file(paths))?.unwrap_or_default());
        Ok(Self { paths: paths.clone(), events, saved })
    }

    fn lock(&self) -> MutexGuard<'_, Vec<SavedPrompt>> {
        self.saved.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Par nom.
    #[must_use]
    pub fn list(&self) -> Vec<SavedPrompt> {
        let mut saved = self.lock().clone();
        saved.sort_by_cached_key(|one| (one.settings.name.to_lowercase(), one.id.clone()));
        saved
    }

    /// Ne garde le changement que s'il a pu être enregistré.
    fn change<T>(
        &self,
        id: &str,
        with: impl FnOnce(&mut Vec<SavedPrompt>) -> ApiResult<T>,
    ) -> ApiResult<T> {
        let mut saved = self.lock();
        let mut next = saved.clone();
        let result = with(&mut next)?;
        let state = self.paths.state();
        create_private_dir(&state)
            .and_then(|()| write_json(&file(&self.paths), &next))
            .map_err(|error| ApiError::internal("prompts not saved", error))?;
        *saved = next;
        drop(saved);
        self.events.changed(Topic::Prompts, Some(id.to_owned()));
        Ok(result)
    }

    pub fn create(&self, settings: PromptSettings) -> ApiResult<SavedPrompt> {
        let settings = checked(settings)?;
        let id = random_hex(8).map_err(|error| ApiError::internal("no random numbers", error))?;
        let prompt = SavedPrompt { id: id.clone(), settings, created_at_ms: now_ms() };
        self.change(&id, |saved| {
            if saved.len() >= MAX_PROMPTS {
                return Err(ApiError::conflict("too_many_prompts", "there are too many prompts"));
            }
            saved.push(prompt.clone());
            Ok(prompt)
        })
    }

    pub fn update(&self, id: &str, settings: PromptSettings) -> ApiResult<SavedPrompt> {
        let settings = checked(settings)?;
        self.change(id, |saved| {
            let prompt = saved.iter_mut().find(|one| one.id == id).ok_or_else(unknown)?;
            prompt.settings = settings;
            Ok(prompt.clone())
        })
    }

    pub fn remove(&self, id: &str) -> ApiResult<()> {
        self.change(id, |saved| {
            let index = saved.iter().position(|one| one.id == id).ok_or_else(unknown)?;
            saved.remove(index);
            Ok(())
        })
    }
}
