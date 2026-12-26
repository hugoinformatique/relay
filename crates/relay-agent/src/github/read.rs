//! Réponses de GitHub, ramenées au contrat de Relay. Un champ absent reste inconnu.

use std::collections::HashSet;
use std::fmt::Write;

use relay_protocol::chat::FileChange;
use relay_protocol::pulls::{
    CheckState, MergeMethod, MergeReadiness, Pull, PullCheck, PullComment, PullDecision,
    PullDetail, PullRepository, PullReview, PullState, PullThread, PullVerdict,
};
use serde_json::Value;

use super::Slug;
use crate::util::cut;

pub(super) const MAX_FILES: usize = 100;
const MAX_PATCH: usize = 64 * 1024;
const MAX_PATCHES: usize = 1024 * 1024;
pub(super) const MAX_TEXT: usize = 64 * 1024;
pub(super) const MAX_REMARK: usize = 16 * 1024;

/// Recherche des pull requests qui attendent le compte connecté, ou une de ses équipes.
pub(super) fn asked(slugs: &[&Slug]) -> String {
    slugs.iter().fold("is:pr is:open review-requested:@me".to_owned(), |mut query, slug| {
        let _ = write!(query, " repo:{slug}");
        query
    })
}

/// Une seule requête pour plusieurs dépôts, chacun sous son rang.
pub(super) fn list_query(fragments: &str, slugs: &[&Slug]) -> String {
    let mut query = format!(
        "query {{ viewer {{ login }} asked: search(query: \"{}\", type: ISSUE, first: 100) \
         {{ nodes {{ ... on PullRequest {{ id }} }} }}",
        asked(slugs)
    );
    for (rank, slug) in slugs.iter().enumerate() {
        let Slug { owner, name } = slug;
        let _ = write!(
            query,
            " r{rank}: repository(owner: \"{owner}\", name: \"{name}\") {{ ...depot }}"
        );
    }
    query.push_str(" }\n");
    query.push_str(fragments);
    query
}

pub(super) fn text(value: &Value) -> Option<String> {
    value.as_str().map(str::to_owned)
}

pub(super) fn number(value: &Value) -> Option<u32> {
    value.as_u64().and_then(|value| u32::try_from(value).ok())
}

pub(super) fn date(value: &Value) -> Option<i64> {
    Some(value.as_str()?.parse::<jiff::Timestamp>().ok()?.as_millisecond())
}

/// Adresse à ouvrir dans le navigateur : elle vient d'un tiers.
pub(super) fn link(value: &Value) -> Option<String> {
    text(value).filter(|url| url.starts_with("https://"))
}

pub(super) fn nodes(value: &Value) -> impl Iterator<Item = &Value> {
    value["nodes"].as_array().into_iter().flatten()
}

pub(super) fn login(value: &Value) -> Option<String> {
    text(&value["author"]["login"])
}

fn waiting(data: &Value) -> HashSet<&str> {
    nodes(&data["asked"]).filter_map(|node| node["id"].as_str()).collect()
}

/// Remplit les dépôts dans l'ordre de la requête, et rend le nom du compte connecté.
pub(super) fn list(data: &Value, repositories: &mut [PullRepository]) -> Option<String> {
    let asked = waiting(data);
    for (rank, repository) in repositories.iter_mut().enumerate() {
        let found = &data[format!("r{rank}")]["pullRequests"];
        repository.readable = found.is_object();
        repository.open = number(&found["totalCount"]);
        repository.pulls = nodes(found).filter_map(|node| pull(node, &asked)).collect();
    }
    text(&data["viewer"]["login"])
}

fn pull(node: &Value, asked: &HashSet<&str>) -> Option<Pull> {
    let head = text(&node["headRefOid"])?;
    let mine = node["viewerDidAuthor"].as_bool().unwrap_or(false);
    let last = &node["viewerLatestReview"];
    let checks = &node["commits"]["nodes"][0]["commit"]["statusCheckRollup"];
    Some(Pull {
        number: number(&node["number"])?,
        title: text(&node["title"])?,
        url: link(&node["url"])?,
        state: match node["state"].as_str()? {
            "MERGED" => PullState::Merged,
            "CLOSED" => PullState::Closed,
            _ => PullState::Open,
        },
        author: login(node),
        mine,
        asked: node["id"].as_str().is_some_and(|id| asked.contains(id)),
        reviewed: !mine
            && last["commit"]["oid"].as_str() == Some(&head)
            && !matches!(last["state"].as_str(), Some("PENDING" | "DISMISSED")),
        draft: node["isDraft"].as_bool().unwrap_or(false),
        branch: text(&node["headRefName"])?,
        base: text(&node["baseRefName"])?,
        head,
        added: number(&node["additions"])?,
        removed: number(&node["deletions"])?,
        changed_files: number(&node["changedFiles"])?,
        comments: number(&node["totalCommentsCount"]),
        created_at_ms: date(&node["createdAt"]),
        updated_at_ms: date(&node["updatedAt"]),
        checks: status(checks["state"].as_str()),
        decision: match node["reviewDecision"].as_str() {
            Some("APPROVED") => Some(PullDecision::Approved),
            Some("CHANGES_REQUESTED") => Some(PullDecision::ChangesRequested),
            Some("REVIEW_REQUIRED") => Some(PullDecision::Required),
            _ => None,
        },
        conflict: match node["mergeable"].as_str() {
            Some("CONFLICTING") => Some(true),
            Some("MERGEABLE") => Some(false),
            _ => None,
        },
    })
}

fn status(state: Option<&str>) -> Option<CheckState> {
    match state? {
        "SUCCESS" => Some(CheckState::Passed),
        "FAILURE" | "ERROR" => Some(CheckState::Failed),
        "PENDING" | "EXPECTED" => Some(CheckState::Running),
        _ => None,
    }
}

fn check(node: &Value) -> Option<PullCheck> {
    let required = node["isRequired"].as_bool().unwrap_or(false);
    if let Some(name) = text(&node["context"]) {
        let state = status(node["state"].as_str())?;
        return Some(PullCheck { name, state, required, url: link(&node["targetUrl"]) });
    }
    let state = match (node["status"].as_str()?, node["conclusion"].as_str()) {
        ("COMPLETED", Some("SUCCESS" | "NEUTRAL")) => CheckState::Passed,
        ("COMPLETED", Some("SKIPPED" | "STALE")) => CheckState::Skipped,
        ("COMPLETED", _) => CheckState::Failed,
        _ => CheckState::Running,
    };
    Some(PullCheck { name: text(&node["name"])?, state, required, url: link(&node["detailsUrl"]) })
}

fn review(node: &Value, head: &str) -> Option<PullReview> {
    Some(PullReview {
        author: login(node),
        verdict: match node["state"].as_str()? {
            "APPROVED" => PullVerdict::Approve,
            "CHANGES_REQUESTED" => PullVerdict::RequestChanges,
            "COMMENTED" => PullVerdict::Comment,
            // Avis écarté par l'équipe, ou brouillon pas encore envoyé.
            _ => return None,
        },
        body: cut(node["body"].as_str()?, MAX_REMARK).0,
        at_ms: date(&node["submittedAt"]),
        outdated: node["commit"]["oid"].as_str().is_some_and(|commit| commit != head),
    })
}

pub(super) fn comment(node: &Value) -> Option<PullComment> {
    Some(PullComment {
        author: login(node),
        body: cut(node["body"].as_str()?, MAX_REMARK).0,
        at_ms: date(&node["createdAt"]),
    })
}

fn thread(node: &Value) -> Option<PullThread> {
    Some(PullThread {
        path: text(&node["path"])?,
        line: number(&node["line"]),
        resolved: node["isResolved"].as_bool()?,
        outdated: node["isOutdated"].as_bool().unwrap_or(false),
        comments: nodes(&node["comments"]).filter_map(comment).collect(),
    })
}

fn files(list: &Value) -> Vec<FileChange> {
    let mut room = MAX_PATCHES;
    let file = |file: &Value| {
        let whole = file["patch"].as_str().unwrap_or_default();
        let (patch, truncated) = cut(whole, MAX_PATCH.min(room));
        room -= patch.len();
        Some(FileChange {
            path: text(&file["filename"])?,
            added: number(&file["additions"])?,
            removed: number(&file["deletions"])?,
            patch,
            truncated,
        })
    };
    list.as_array().into_iter().flatten().take(MAX_FILES).filter_map(file).collect()
}

/// L'habituelle d'abord, et seulement celles que le dépôt permet.
fn methods(repository: &Value) -> Vec<MergeMethod> {
    let usual = repository["viewerDefaultMergeMethod"].as_str();
    let mut methods: Vec<(&str, MergeMethod)> = [
        ("mergeCommitAllowed", "MERGE", MergeMethod::Merge),
        ("squashMergeAllowed", "SQUASH", MergeMethod::Squash),
        ("rebaseMergeAllowed", "REBASE", MergeMethod::Rebase),
    ]
    .into_iter()
    .filter(|(allowed, ..)| repository[*allowed].as_bool() == Some(true))
    .map(|(_, name, method)| (name, method))
    .collect();
    methods.sort_by_key(|(name, _)| usual != Some(name));
    methods.into_iter().map(|(_, method)| method).collect()
}

pub(super) fn detail(data: &Value, list: &Value, slug: &Slug) -> Option<PullDetail> {
    let repository = &data["repository"];
    let node = &repository["pullRequest"];
    let pull = pull(node, &waiting(data))?;
    let checks = &node["commits"]["nodes"][0]["commit"]["statusCheckRollup"]["contexts"];
    let files = files(list);
    let more = |field: &str, limit: u32| {
        number(&node[field]["totalCount"]).is_some_and(|total| total > limit)
    };
    let requested = |node: &Value| {
        let reviewer = &node["requestedReviewer"];
        text(&reviewer["login"]).or_else(|| text(&reviewer["name"]))
    };
    let mut opinions: Vec<PullReview> =
        nodes(&node["latestOpinionatedReviews"]).filter_map(|r| review(r, &pull.head)).collect();
    // Ce qui bloque avant ce qui est acquis.
    opinions.sort_by_key(|opinion| opinion.verdict != PullVerdict::RequestChanges);
    let written = |review: &PullReview| !review.body.trim().is_empty();
    Some(PullDetail {
        repository: slug.to_string(),
        body: cut(node["body"].as_str().unwrap_or_default(), MAX_TEXT).0,
        commits: number(&node["commits"]["totalCount"]),
        checks_list: nodes(checks).filter_map(check).collect(),
        checks_total: number(&checks["totalCount"]).unwrap_or(0),
        waiting_for: nodes(&node["reviewRequests"]).filter_map(requested).collect(),
        opinions,
        reviews: nodes(&node["reviews"])
            .filter_map(|node| review(node, &pull.head))
            .filter(written)
            .collect(),
        comments_list: nodes(&node["comments"]).filter_map(comment).collect(),
        threads: nodes(&node["reviewThreads"]).filter_map(thread).collect(),
        discussion_truncated: more("reviews", 40)
            || more("comments", 40)
            || more("reviewThreads", 60),
        files_truncated: (files.len() as u64) < u64::from(pull.changed_files),
        files,
        merge: match node["mergeStateStatus"].as_str() {
            _ if pull.draft => MergeReadiness::Draft,
            Some("CLEAN" | "HAS_HOOKS") => MergeReadiness::Ready,
            Some("UNSTABLE") => MergeReadiness::Unstable,
            Some("BLOCKED") => MergeReadiness::Blocked,
            Some("BEHIND") => MergeReadiness::Behind,
            Some("DIRTY") => MergeReadiness::Conflict,
            _ => MergeReadiness::Unknown,
        },
        methods: methods(repository),
        can_merge: matches!(
            repository["viewerPermission"].as_str(),
            Some("ADMIN" | "MAINTAIN" | "WRITE")
        ),
        merge_pending: node["isInMergeQueue"].as_bool() == Some(true)
            || node["autoMergeRequest"].is_object(),
        pull,
    })
}
