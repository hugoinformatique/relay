//! Validation d'une demande de création de projet, avant toute écriture.

use std::ffi::OsString;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use relay_protocol::projects::CreateProject;

use crate::error::{ApiError, ApiResult};

const MAX_NAME: usize = 100;

/// Ce qu'il reste à faire : créer `destination`, ou lancer `git` avec `clone_args`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreatePlan {
    pub destination: PathBuf,
    pub clone_args: Option<Vec<OsString>>,
}

pub fn plan_create(request: &CreateProject, roots: &[PathBuf]) -> ApiResult<CreatePlan> {
    let root = roots
        .iter()
        .find(|root| root.as_path() == Path::new(&request.root))
        .ok_or_else(|| ApiError::invalid("invalid_root", "root is not a configured root"))?;
    let url = request.clone_url.as_deref();
    let url_path = url.map(check_url).transpose()?;
    let name = match (request.name.as_deref(), url_path) {
        (Some(name), _) => name,
        (None, Some(path)) => name_from(path),
        (None, None) => return Err(invalid_name("name is required")),
    };
    check_name(name)?;

    let destination = root.join(name);
    // `symlink_metadata` : un lien cassé occupe aussi la place.
    match destination.symlink_metadata() {
        Ok(_) => return Err(ApiError::conflict("project_exists", "destination already exists")),
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(ApiError::internal("cannot inspect destination", error)),
    }
    let clone_args = url.map(|url| {
        let mut args: Vec<OsString> =
            ["-c", "protocol.ext.allow=never", "clone", "--", url].map(OsString::from).into();
        args.push(destination.clone().into_os_string());
        args
    });
    Ok(CreatePlan { destination, clone_args })
}

fn invalid_name(message: &str) -> ApiError {
    ApiError::invalid("invalid_project_name", message)
}

fn check_name(name: &str) -> ApiResult<()> {
    if name.is_empty() || name.chars().count() > MAX_NAME {
        Err(invalid_name("name must be 1 to 100 characters long"))
    } else if name.starts_with(['-', '.']) {
        Err(invalid_name("name must not start with '-' or '.'"))
    } else if name.contains('/') || name.chars().any(char::is_control) {
        Err(invalid_name("name must not contain '/' or control characters"))
    } else {
        Ok(())
    }
}

fn name_from(path: &str) -> &str {
    let path = path.trim_end_matches('/');
    let last = path.rsplit('/').next().unwrap_or(path);
    last.strip_suffix(".git").unwrap_or(last)
}

fn invalid_url() -> ApiError {
    ApiError::invalid("invalid_clone_url", "only https, ssh and user@host:path URLs are accepted")
}

/// Vérifie l'adresse et rend la partie chemin, d'où se déduit le nom.
fn check_url(url: &str) -> ApiResult<&str> {
    if url.starts_with('-') || url.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(invalid_url());
    }
    if let Some(rest) = url.strip_prefix("https://") {
        let (authority, path) = rest.split_once('/').ok_or_else(invalid_url)?;
        if authority.contains('@') {
            return Err(credentials());
        }
        check_authority(authority)?;
        let path = &path[..path.find(['?', '#']).unwrap_or(path.len())];
        return non_empty(path);
    }
    if let Some(rest) = url.strip_prefix("ssh://") {
        let (authority, path) = rest.split_once('/').ok_or_else(invalid_url)?;
        let host = match authority.split_once('@') {
            Some((user, _)) if user.contains(':') => return Err(credentials()),
            Some((user, host)) => {
                check_word(user)?;
                host
            }
            None => authority,
        };
        check_authority(host)?;
        return non_empty(path);
    }
    // Forme scp. Tout le reste (chemins locaux, `ext::`, autres schémas) échoue ici.
    let (user, rest) = url.split_once('@').ok_or_else(invalid_url)?;
    let (host, path) = match rest.strip_prefix('[') {
        Some(rest) => rest.split_once("]:"),
        None => rest.split_once(':'),
    }
    .ok_or_else(invalid_url)?;
    check_word(user)?;
    if rest.starts_with('[') {
        check_word(&host.replace(':', ""))?;
    } else {
        check_word(host)?;
    }
    // `hôte::chemin` désignerait un assistant de transport.
    if path.starts_with(':') {
        return Err(invalid_url());
    }
    non_empty(path)
}

fn credentials() -> ApiError {
    ApiError::invalid(
        "credentials_in_url",
        "remove the credentials from the URL and use a credential helper or an SSH key",
    )
}

fn non_empty(path: &str) -> ApiResult<&str> {
    if path.trim_matches('/').is_empty() { Err(invalid_url()) } else { Ok(path) }
}

/// Utilisateur ou hôte : un `-` en tête serait lu par ssh comme une option.
fn check_word(word: &str) -> ApiResult<()> {
    let allowed = |c: char| c.is_alphanumeric() || matches!(c, '.' | '-' | '_');
    if word.is_empty() || word.starts_with('-') || !word.chars().all(allowed) {
        Err(invalid_url())
    } else {
        Ok(())
    }
}

/// `hôte`, `hôte:port` ou `[ipv6]:port`.
fn check_authority(authority: &str) -> ApiResult<()> {
    let (host, port) = match authority.strip_prefix('[') {
        Some(rest) => {
            let (host, port) = rest.split_once(']').ok_or_else(invalid_url)?;
            check_word(&host.replace(':', ""))?;
            (None, if port.is_empty() { None } else { Some(port.strip_prefix(':')) })
        }
        None => match authority.split_once(':') {
            Some((host, port)) => (Some(host), Some(Some(port))),
            None => (Some(authority), None),
        },
    };
    if let Some(host) = host {
        check_word(host)?;
    }
    match port {
        Some(Some(port)) if port.parse::<u16>().is_ok() => Ok(()),
        None => Ok(()),
        Some(_) => Err(invalid_url()),
    }
}
