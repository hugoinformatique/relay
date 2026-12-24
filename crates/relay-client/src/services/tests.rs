use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::*;

fn dev(folder: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("dev").join(folder)
}

fn catalog() -> Vec<Known> {
    serde_json::from_str(CATALOG).unwrap()
}

async fn states(web: &Web, ids: &[&str]) -> Vec<Value> {
    let ids: Vec<String> = ids.iter().map(ToString::to_string).collect();
    let services = read(web, &Cache::default(), &ids, false).await.unwrap();
    serde_json::from_value(serde_json::to_value(services).unwrap()).unwrap()
}

/// État de Claude Code quand sa page rend `summary`.
async fn claude(summary: Value) -> Value {
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(folder.path().join("statut-status.claude.com.json"), summary.to_string())
        .unwrap();
    states(&Web::Folder(folder.path().into()), &["claude"]).await.remove(0)
}

fn page(code: &str, incidents: Value) -> Value {
    json!({
        "status": { "indicator": "major" },
        "components": [
            { "id": "code", "name": "Claude Code", "status": code },
            { "id": "web", "name": "claude.ai", "status": "major_outage" },
        ],
        "incidents": incidents,
    })
}

fn incident(status: &str, impact: &str, touched: &str) -> Value {
    json!({
        "name": "Erreurs", "status": status, "impact": impact,
        "created_at": "2026-12-18T15:27:46Z",
        "components": [{ "id": touched, "name": "peu importe", "status": "operational" }],
        "incident_updates": [{ "body": "Dernier  message\n" }, { "body": "Premier" }],
    })
}

#[test]
fn the_catalog_matches_the_tools_relay_installs() {
    let known = catalog();
    let assistants: Vec<Value> =
        serde_json::from_str(include_str!("../../../relay-agent/src/assistants/catalog.json"))
            .unwrap();
    for assistant in assistants {
        let entry = known.iter().find(|entry| assistant["id"] == entry.id);
        let entry = entry.unwrap_or_else(|| panic!("{} manque", assistant["id"]));
        assert_eq!(
            (&assistant["name"], &assistant["vendor"]),
            (&json!(entry.name), &json!(entry.vendor))
        );
    }
    for entry in known {
        let (page, feed) = (entry.page.as_deref(), entry.feed.as_deref());
        assert!([page, feed].into_iter().flatten().all(|url| url.starts_with("https://")));
        assert_eq!(feed.is_some(), !entry.watch.is_empty(), "{}", entry.id);
        if let (Some(page), Some(feed)) = (page, feed) {
            assert_eq!(host(page), host(feed));
            assert!(feed.ends_with("/summary.json"));
        }
    }
}

#[tokio::test]
async fn every_recorded_page_is_understood() {
    let readable = catalog().into_iter().filter(|known| known.feed.is_some());
    let ids: Vec<String> = readable.map(|known| known.id).collect();
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    let states = states(&Web::Folder(dev("reponses")), &ids).await;
    assert_eq!(states.len(), 11);
    for state in states {
        assert_eq!(state["level"], "operational", "{}", state["id"]);
        // OpenAI et Amp publient leurs incidents à part, résolus compris : aucun n'est en cours.
        assert_eq!(state["incidents"], json!([]), "{}", state["id"]);
        assert!(state["read_at_ms"].is_i64());
    }
}

#[tokio::test]
async fn a_replayed_incident_reaches_the_tool() {
    let state = states(&Web::Folder(dev("reponses/incident")), &["claude"]).await.remove(0);
    assert_eq!(state["level"], "partial_outage");
    assert_eq!(state["incidents"][0]["phase"], "identified");
    assert_eq!(state["incidents"][0]["direct"], true);
}

#[tokio::test]
async fn an_unreadable_page_is_unknown_and_a_missing_one_is_said() {
    let states = states(&Web::Folder(dev("absent")), &["claude", "gemini", "goose", "x"]).await;
    let seen: Vec<_> = (states.iter())
        .map(|state| (&state["readable"], state["page"].is_string(), &state["level"]))
        .collect();
    let (yes, no, unknown) = (&json!(true), &json!(false), &Value::Null);
    assert_eq!(seen, [(yes, true, unknown), (no, true, unknown), (no, false, unknown)]);
    let odd = claude(json!({ "status": "une autre page" })).await;
    assert_eq!((&odd["level"], &odd["read_at_ms"]), (unknown, unknown));
}

#[tokio::test]
async fn only_the_services_the_tool_depends_on_count() {
    let quiet =
        claude(page("operational", json!([incident("identified", "critical", "web")]))).await;
    assert_eq!(quiet["level"], "operational");
    assert_eq!(quiet["incidents"][0]["direct"], false);

    let both = json!([
        incident("investigating", "critical", "web"),
        incident("investigating", "minor", "code"),
        incident("resolved", "critical", "code"),
    ]);
    let touched = claude(page("operational", both)).await;
    // Le service est encore vert, mais un incident le concerne déjà.
    assert_eq!(touched["level"], "degraded");
    assert_eq!(touched["incidents"].as_array().unwrap().len(), 2);
    let first = &touched["incidents"][0];
    assert_eq!((&first["direct"], &first["message"]), (&json!(true), &json!("Dernier message")));
    assert_eq!(first["started_at"], "2026-12-18T15:27:46Z");
}

#[tokio::test]
async fn an_incident_under_watch_no_longer_worsens_the_state() {
    let state = claude(page("operational", json!([incident("monitoring", "major", "code")]))).await;
    assert_eq!(state["level"], "operational");
    assert_eq!(state["incidents"][0]["phase"], "monitoring");
}

#[tokio::test]
async fn an_incident_without_named_services_stays_undecided() {
    let mut loose = incident("investigating", "critical", "code");
    loose.as_object_mut().unwrap().remove("components");
    let state = claude(page("degraded_performance", json!([loose]))).await;
    assert_eq!(
        (&state["level"], &state["incidents"][0]["direct"]),
        (&json!("degraded"), &Value::Null)
    );
}

#[tokio::test]
async fn a_reorganised_page_falls_back_to_its_overall_state() {
    let page = json!({
        "status": { "indicator": "critical" },
        "components": [{ "id": "new", "name": "Nouveau nom", "status": "operational" }],
        "incidents": [],
    });
    assert_eq!(claude(page).await["level"], "major_outage");
}

#[tokio::test]
async fn a_group_stands_for_what_it_contains() {
    let folder = tempfile::tempdir().unwrap();
    let page = json!({
        "status": { "indicator": "minor" },
        "components": [
            { "id": "group", "name": "Kimi Code", "status": "operational" },
            { "id": "model", "name": "K3", "status": "partial_outage", "group_id": "group" },
            { "id": "other", "name": "Website", "status": "major_outage", "group_id": "kimi" },
        ],
        "incidents": [],
    });
    std::fs::write(folder.path().join("statut-status.moonshot.cn.json"), page.to_string()).unwrap();
    let state = states(&Web::Folder(folder.path().into()), &["kimi"]).await.remove(0);
    assert_eq!(state["level"], "partial_outage");
}

#[test]
fn a_long_message_is_cut_between_words() {
    let long = "mot ".repeat(400);
    let cut = excerpt(&long).unwrap();
    assert!(cut.ends_with("mot…") && cut.chars().count() <= MESSAGE_LIMIT + 1);
    assert_eq!(excerpt(" \n "), None);
}

/// Essai contre les vraies pages : `cargo test -p relay-client services -- --ignored --nocapture`.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "interroge les pages de statut des fournisseurs"]
async fn live_services() {
    let ids: Vec<String> = catalog().into_iter().map(|known| known.id).collect();
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    for state in states(&Web::Live, &ids).await {
        println!("{} | {} | {}", state["id"], state["level"], state["incidents"]);
        assert_eq!(state["readable"] == json!(true), state["level"].is_string(), "{state}");
    }
}
