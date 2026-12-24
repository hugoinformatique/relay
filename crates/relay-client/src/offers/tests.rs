use std::path::Path;

use serde_json::{Value, json};

use super::*;

const TODAY: &str = "2026-12-23";

fn recorded() -> Web {
    Web::Folder(Path::new(env!("CARGO_MANIFEST_DIR")).join("dev/reponses"))
}

fn silent() -> Web {
    Web::Folder(Path::new(env!("CARGO_MANIFEST_DIR")).join("dev/absent"))
}

fn catalog() -> Catalog {
    serde_json::from_str(CATALOG).unwrap()
}

fn today() -> i64 {
    date_ms(TODAY).unwrap()
}

async fn offers(web: &Web, catalog: Catalog, ram_gb: u32, now: i64) -> Vec<Offer> {
    report(catalog, web, &Cache::default(), ram_gb, now).await.offers
}

fn of<'a>(offers: &'a [Offer], provider: &str) -> &'a Offer {
    offers.iter().find(|offer| offer.provider == provider).unwrap()
}

fn names(offers: &[Offer]) -> Vec<&str> {
    offers.iter().map(|offer| offer.provider.as_str()).collect()
}

#[test]
fn the_catalog_is_well_formed() {
    let providers = catalog().providers;
    assert_eq!(providers.len(), 8);
    for provider in providers {
        assert!(date_ms(&provider.checked_on).is_some(), "{}", provider.name);
        assert!(provider.url.starts_with("https://") && !provider.regions.is_empty());
        assert!(provider.affiliate_url.is_none(), "aucun programme souscrit");
        assert!(provider.plans.windows(2).all(|pair| pair[0].ram_gb < pair[1].ram_gb));
        assert!(provider.live.is_none() || provider.plans.iter().all(|plan| !plan.code.is_empty()));
    }
}

#[test]
fn dates_are_read_as_utc_midnight() {
    assert_eq!(date_ms("1970-01-02"), Some(DAY_MS));
    assert_eq!(date_ms("2000-03-01"), Some(951_868_800_000));
    assert_eq!(date_ms("2000-13-01"), None);
}

#[tokio::test]
async fn ovh_prices_add_the_cheapest_mandatory_options() {
    let body = recorded().get("", "ovh-catalog.json").await.unwrap();
    // 8,49 € et 0,50 € de sauvegarde, TVA comprise ; l'option facultative ne compte pas.
    assert_eq!(ovh_price(&body, "vps-2027-model2"), Some((1079, Some(0))));
    assert_eq!(ovh_price(&body, "vps-2027-model9"), None);
    assert_eq!(ovh_price("{}", "vps-2027-model2"), None);
}

#[test]
fn ovh_stock_only_counts_european_centers() {
    let body = |gra: &str, waw: &str| {
        json!({ "datacenters": [
            { "datacenter": "YNM", "linuxStatus": "available" },
            { "datacenter": "GRA", "linuxStatus": gra },
            { "datacenter": "WAW", "linuxStatus": waw },
        ]})
        .to_string()
    };
    let gravelines = Some((Stock::Available, vec!["Gravelines".to_owned()]));
    assert_eq!(ovh_stock(&body("available", "out-of-stock")), gravelines);
    let none = Some((Stock::SoldOut, vec![]));
    assert_eq!(ovh_stock(&body("out-of-stock", "out-of-stock")), none);
    assert_eq!(ovh_stock(&body("out-of-stock", "bientôt")), None);
    assert_eq!(ovh_stock(r#"{"datacenters":[]}"#), None);
    assert_eq!(ovh_stock("<html>"), None);
}

#[tokio::test]
async fn recorded_answers_give_live_stock_and_prices() {
    let now = today();
    let list = offers(&recorded(), catalog(), 8, now).await;
    let ovh = of(&list, "OVHcloud");
    assert_eq!((ovh.plan.as_str(), ovh.stock), ("VPS-2", Stock::Available));
    assert_eq!(ovh.regions, ["Gravelines"]);
    assert!(ovh.price_read_at_ms.unwrap() > now);
    let scaleway = of(&list, "Scaleway");
    assert_eq!((scaleway.plan.as_str(), scaleway.stock), ("DEV1-L", Stock::Available));
    assert_eq!(scaleway.regions, ["Paris"]);
    let sold_out = offers(&recorded(), catalog(), 4, now).await;
    assert_eq!(of(&sold_out, "OVHcloud").stock, Stock::SoldOut);
    assert_eq!(sold_out.last().unwrap().provider, "OVHcloud");
}

#[tokio::test]
async fn unreadable_sources_keep_the_catalog() {
    let broken = tempfile::tempdir().unwrap();
    for file in ["ovh-catalog.json", "ovh-stock-vps-2027-model2.json", "scaleway-fr-par-1-1.json"] {
        std::fs::write(broken.path().join(file), "<html>panne</html>").unwrap();
    }
    for web in [silent(), Web::Folder(broken.path().to_owned())] {
        let list = offers(&web, catalog(), 8, today()).await;
        assert_eq!(list.len(), 8);
        assert!(list.iter().all(|offer| offer.stock == Stock::Unknown));
        let ovh = of(&list, "OVHcloud");
        assert_eq!((ovh.monthly_cents, ovh.price_read_at_ms), (Some(1079), Some(today())));
        assert_eq!(ovh.regions.len(), 6);
    }
}

#[tokio::test]
async fn a_silent_zone_forbids_announcing_a_shortage() {
    let dir = tempfile::tempdir().unwrap();
    let body = r#"{"servers":{"DEV1-L":{"availability":"shortage"}}}"#;
    std::fs::write(dir.path().join("scaleway-fr-par-1-1.json"), body).unwrap();
    let list = offers(&Web::Folder(dir.path().to_owned()), catalog(), 8, today()).await;
    assert_eq!(of(&list, "Scaleway").stock, Stock::Unknown);
}

#[tokio::test]
async fn an_old_price_is_no_longer_shown() {
    let limit = today() + PRICE_LIFE_MS;
    let kept = offers(&silent(), catalog(), 8, limit).await;
    assert!(of(&kept, "Hetzner").monthly_cents.is_some());
    let stale = offers(&silent(), catalog(), 8, limit + 1).await;
    assert!(stale.iter().all(|offer| {
        offer.monthly_cents.is_none()
            && offer.renewal_cents.is_none()
            && offer.setup_cents.is_none()
            && offer.price_read_at_ms.is_none()
    }));
}

#[tokio::test]
async fn prices_include_french_vat() {
    let list = offers(&silent(), catalog(), 4, today()).await;
    assert_eq!(of(&list, "Hetzner").monthly_cents, Some(719));
    // Relevé avec la TVA allemande : 8,26 € / 1,19 × 1,20.
    assert_eq!(of(&list, "netcup").monthly_cents, Some(833));
    let hostinger = of(&list, "Hostinger");
    assert_eq!((hostinger.monthly_cents, hostinger.renewal_cents), (Some(659), Some(1439)));
    assert_eq!(of(&list, "Infomaniak").monthly_cents, None);
}

#[tokio::test]
async fn each_provider_offers_its_smallest_sufficient_size() {
    let list = offers(&silent(), catalog(), 9, today()).await;
    assert_eq!(of(&list, "Hetzner").plan, "CX43");
    assert_eq!(of(&list, "Contabo").plan, "Cloud VPS 6");
    assert!(list.iter().all(|offer| offer.ram_gb >= 9));
    // Pas de taille suffisante : l'hébergeur n'est pas cité.
    assert!(!names(&list).contains(&"Infomaniak"));
}

#[tokio::test]
async fn offers_are_ranked_by_usual_price_with_sold_out_ones_last() {
    let list = offers(&recorded(), catalog(), 8, today()).await;
    // Prix après renouvellement. OVHcloud et Hetzner sont au même prix : le stock confirmé passe devant.
    assert_eq!(
        names(&list),
        [
            "Contabo",
            "OVHcloud",
            "Hetzner",
            "netcup",
            "Hostinger",
            "IONOS",
            "Scaleway",
            "Infomaniak"
        ]
    );
}

#[tokio::test]
async fn payment_never_changes_the_ranking() {
    for ram_gb in [4, 8, 16, 32] {
        let plain = offers(&recorded(), catalog(), ram_gb, today()).await;
        for paid in 0..catalog().providers.len() {
            let mut catalog = catalog();
            let provider = &mut catalog.providers[paid];
            provider.affiliate_url = Some("https://example.test/ref".into());
            let name = provider.name.clone();
            let list = offers(&recorded(), catalog, ram_gb, today()).await;
            assert_eq!(names(&list), names(&plain));
            for offer in list {
                assert_eq!(offer.paid_link, offer.provider == name);
                assert_eq!(offer.url == "https://example.test/ref", offer.paid_link);
            }
        }
    }
}

/// Essai contre les vraies API : `cargo test -p relay-client offers -- --ignored --nocapture`.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "interroge OVHcloud et Scaleway"]
async fn live_offers() {
    let cache = Cache::default();
    for ram_gb in [4, 8, 16] {
        let report = read(&Web::Live, &cache, ram_gb).await.unwrap();
        let report: Value = serde_json::to_value(report).unwrap();
        println!("== {ram_gb} Go (relevé {})", report["checked_at_ms"]);
        for offer in report["offers"].as_array().unwrap() {
            println!(
                "{} | {} | {} c puis {} | {} | {} | lu {}",
                offer["provider"].as_str().unwrap(),
                offer["plan"].as_str().unwrap(),
                offer["monthly_cents"],
                offer["renewal_cents"],
                offer["stock"].as_str().unwrap(),
                offer["regions"],
                offer["price_read_at_ms"],
            );
        }
    }
}
