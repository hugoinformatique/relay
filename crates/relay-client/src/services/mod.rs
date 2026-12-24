//! État des fournisseurs d'IA, lu sur leurs pages de statut officielles : quand un outil ne répond plus,
//! savoir si la panne vient de chez eux.
//!
//! Une page illisible rend un état inconnu, jamais « tout va bien ».

use std::collections::HashSet;
use std::time::Duration;

use futures_util::future::join_all;
use serde::{Deserialize, Serialize};

use crate::failure::{Failure, Outcome};
use crate::web::{Cache, Web, now_ms};

const CATALOG: &str = include_str!("catalog.json");
const KEPT: Duration = Duration::from_secs(60);
/// Une relecture demandée à la main ne répète pas celle qui vient d'avoir lieu.
const JUST_READ: Duration = Duration::from_secs(5);
/// Un message de fournisseur dépasse rarement cette taille ; la suite est sur sa page.
const MESSAGE_LIMIT: usize = 600;

#[derive(Deserialize)]
struct Known {
    id: String,
    name: String,
    vendor: String,
    /// Page à ouvrir dans le navigateur. Absente : ce fournisseur n'en publie pas.
    page: Option<String>,
    /// La même page, lisible par un programme (format Statuspage). Absente : on ne donne que le lien.
    feed: Option<String>,
    /// Services de la page dont dépend l'outil. Un incident ailleurs ne le concerne pas.
    #[serde(default)]
    watch: Vec<String>,
}

/// Du meilleur au pire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
enum Level {
    Operational,
    Maintenance,
    Degraded,
    PartialOutage,
    MajorOutage,
}

#[derive(Debug, Serialize)]
pub struct Service {
    id: String,
    name: String,
    vendor: String,
    page: Option<String>,
    /// La page se lit d'ici. Sinon, seul le lien peut être proposé.
    readable: bool,
    /// `None` : inconnu.
    level: Option<Level>,
    /// En cours, ceux qui touchent l'outil d'abord.
    incidents: Vec<Incident>,
    read_at_ms: Option<i64>,
}

#[derive(Debug, Serialize)]
struct Incident {
    name: String,
    phase: Phase,
    /// L'incident touche les services dont dépend l'outil. `None` : le fournisseur ne le dit pas.
    direct: Option<bool>,
    /// Dates telles que publiées, en ISO 8601.
    started_at: Option<String>,
    updated_at: Option<String>,
    /// Dernier message du fournisseur, dans sa langue.
    message: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Phase {
    Investigating,
    Identified,
    /// Correctif posé, sous surveillance.
    Monitoring,
    Maintenance,
    /// Étape que Relay ne connaît pas.
    Other,
}

#[derive(Deserialize)]
struct Summary {
    status: Indicator,
    components: Vec<Component>,
    /// Certaines pages les publient à part.
    incidents: Option<Vec<Published>>,
    #[serde(default)]
    scheduled_maintenances: Vec<Published>,
}

#[derive(Deserialize)]
struct Indicator {
    indicator: String,
}

#[derive(Deserialize)]
struct Component {
    id: String,
    name: String,
    status: String,
    group_id: Option<String>,
}

#[derive(Deserialize)]
struct Published {
    name: String,
    status: String,
    impact: Option<String>,
    started_at: Option<String>,
    created_at: Option<String>,
    updated_at: Option<String>,
    /// Du plus récent au plus ancien.
    #[serde(default)]
    incident_updates: Vec<Update>,
    components: Option<Vec<Component>>,
}

#[derive(Deserialize)]
struct Update {
    body: Option<String>,
}

#[derive(Deserialize)]
struct Incidents {
    incidents: Vec<Published>,
}

/// État des outils demandés, dans l'ordre demandé. Un outil inconnu est ignoré.
pub async fn read(web: &Web, cache: &Cache, ids: &[String], fresh: bool) -> Outcome<Vec<Service>> {
    let catalog: Vec<Known> =
        serde_json::from_str(CATALOG).map_err(|error| Failure::with("invalid_response", error))?;
    let kept = if fresh { JUST_READ } else { KEPT };
    let wanted = ids.iter().filter_map(|id| catalog.iter().find(|known| known.id == *id));
    Ok(join_all(wanted.map(|known| service(known, web, cache, kept))).await)
}

async fn service(known: &Known, web: &Web, cache: &Cache, kept: Duration) -> Service {
    let read = state(known, web, cache, kept).await;
    let (level, incidents, read_at_ms) = match read {
        Some((level, incidents, at_ms)) => (level, incidents, Some(at_ms)),
        None => (None, Vec::new(), None),
    };
    Service {
        id: known.id.clone(),
        name: known.name.clone(),
        vendor: known.vendor.clone(),
        page: known.page.clone(),
        readable: known.feed.is_some(),
        level,
        incidents,
        read_at_ms,
    }
}

async fn state(
    known: &Known,
    web: &Web,
    cache: &Cache,
    kept: Duration,
) -> Option<(Option<Level>, Vec<Incident>, i64)> {
    let feed = known.feed.as_deref()?;
    // Deux outils d'un même fournisseur partagent une page, donc une réponse enregistrée.
    let file = |part: &str| format!("statut-{}{part}.json", host(feed));
    let answer = cache.get(web, feed, &file(""), kept).await?;
    let summary: Summary = serde_json::from_str(&answer.body).ok()?;
    let mut published = match summary.incidents {
        Some(incidents) => incidents,
        None => {
            // Une liste d'incidents illisible ne retire rien à l'état des services, déjà connu.
            let url = feed.replace("summary.json", "incidents.json");
            let answer = cache.get(web, &url, &file("-incidents"), kept).await;
            answer
                .and_then(|answer| serde_json::from_str::<Incidents>(&answer.body).ok())
                .map_or_else(Vec::new, |list| list.incidents)
        }
    };
    published.extend(summary.scheduled_maintenances);

    let named: HashSet<&str> = (summary.components.iter())
        .filter(|component| known.watch.contains(&component.name))
        .map(|component| component.id.as_str())
        .collect();
    // Suivre un groupe, c'est suivre ce qu'il contient.
    let watched: HashSet<&str> = (summary.components.iter())
        .filter(|component| {
            named.contains(component.id.as_str())
                || component.group_id.as_deref().is_some_and(|group| named.contains(group))
        })
        .map(|component| component.id.as_str())
        .collect();

    let mut level = (summary.components.iter())
        .filter(|component| watched.contains(component.id.as_str()))
        .filter_map(|component| component_level(&component.status))
        .max()
        // La page a été réorganisée : reste son état général.
        .or_else(|| page_level(&summary.status.indicator));
    let mut incidents = Vec::new();
    for incident in published {
        let Some(phase) = phase(&incident.status) else { continue };
        let direct = (incident.components.as_ref())
            .filter(|touched| !touched.is_empty())
            .map(|touched| touched.iter().any(|component| watched.contains(component.id.as_str())));
        if direct == Some(true) && matches!(phase, Phase::Investigating | Phase::Identified) {
            level = level.max(incident.impact.as_deref().and_then(page_level));
        }
        incidents.push(Incident {
            name: incident.name,
            phase,
            direct,
            started_at: incident.started_at.or(incident.created_at),
            updated_at: incident.updated_at,
            message: (incident.incident_updates.into_iter().next())
                .and_then(|update| update.body)
                .and_then(|body| excerpt(&body)),
        });
    }
    incidents.sort_by_key(|incident| match incident.direct {
        Some(true) => 0,
        None => 1,
        Some(false) => 2,
    });
    Some((level, incidents, answer.at_ms.min(now_ms())))
}

fn host(url: &str) -> &str {
    url.trim_start_matches("https://").split('/').next().unwrap_or_default()
}

fn component_level(status: &str) -> Option<Level> {
    Some(match status {
        "operational" => Level::Operational,
        "under_maintenance" => Level::Maintenance,
        "degraded_performance" => Level::Degraded,
        "partial_outage" => Level::PartialOutage,
        "major_outage" | "full_outage" => Level::MajorOutage,
        _ => return None,
    })
}

fn page_level(impact: &str) -> Option<Level> {
    Some(match impact {
        "none" => Level::Operational,
        "maintenance" => Level::Maintenance,
        "minor" => Level::Degraded,
        "major" => Level::PartialOutage,
        "critical" => Level::MajorOutage,
        _ => return None,
    })
}

/// `None` : fini, ou pas encore commencé.
fn phase(status: &str) -> Option<Phase> {
    match status {
        "resolved" | "postmortem" | "completed" | "scheduled" => None,
        "investigating" => Some(Phase::Investigating),
        "identified" => Some(Phase::Identified),
        "monitoring" => Some(Phase::Monitoring),
        "in_progress" | "verifying" => Some(Phase::Maintenance),
        _ => Some(Phase::Other),
    }
}

fn excerpt(body: &str) -> Option<String> {
    let text = body.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        return None;
    }
    if text.chars().count() <= MESSAGE_LIMIT {
        return Some(text);
    }
    let cut: String = text.chars().take(MESSAGE_LIMIT).collect();
    let whole = cut.rfind(' ').map_or(cut.as_str(), |end| &cut[..end]);
    Some(format!("{whole}…"))
}

#[cfg(test)]
mod tests;
