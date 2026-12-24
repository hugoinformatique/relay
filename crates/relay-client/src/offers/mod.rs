//! Offres de VPS montrées à l'accueil : un catalogue relevé à la main, complété en direct par les
//! API publiques d'OVHcloud (prix et stock) et de Scaleway (stock).
//!
//! La rémunération (`affiliate_url`) ne change que le lien : le classement ne la lit jamais.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use futures_util::future::{join, join_all};
use serde::{Deserialize, Serialize};

use crate::failure::{Failure, Outcome};

const CATALOG: &str = include_str!("catalog.json");
/// Au-delà, un prix relevé à la main a pu changer.
const PRICE_LIFE_MS: i64 = 90 * DAY_MS;
const DAY_MS: i64 = 86_400_000;
const KEPT: Duration = Duration::from_secs(600);
/// TVA française, appliquée à tous les prix hors taxes.
const VAT: f64 = 1.20;

const OVH_CATALOG: &str = "https://eu.api.ovh.com/v1/order/catalog/public/vps?ovhSubsidiary=FR";
const OVH_STOCK: &str =
    "https://eu.api.ovh.com/v1/vps/order/rule/datacenter?ovhSubsidiary=FR&planCode=";
/// Centres d'OVHcloud dans l'Union européenne : les autres ne comptent pas.
const OVH_CITIES: [(&str, &str); 6] = [
    ("GRA", "Gravelines"),
    ("EU-WEST-RBX", "Roubaix"),
    ("SBG", "Strasbourg"),
    ("DE", "Limbourg"),
    ("WAW", "Varsovie"),
    ("EU-SOUTH-MIL", "Milan"),
];
const SCALEWAY_ZONES: [(&str, &str); 7] = [
    ("fr-par-1", "Paris"),
    ("fr-par-2", "Paris"),
    ("nl-ams-1", "Amsterdam"),
    ("nl-ams-2", "Amsterdam"),
    ("pl-waw-1", "Varsovie"),
    ("pl-waw-2", "Varsovie"),
    ("it-mil-1", "Milan"),
];
/// La liste d'une zone dépasse cent types : elle tient en deux pages.
const SCALEWAY_PAGES: [u8; 2] = [1, 2];

/// D'où viennent les réponses des hébergeurs.
pub enum Web {
    /// Les API publiques, par le `curl` du système.
    Live,
    /// Des réponses enregistrées, pour les tests et le pont de développement.
    Folder(PathBuf),
}

impl Web {
    /// `url` est toujours l'une des adresses fixes de ce module : rien sur l'utilisateur ne part.
    async fn get(&self, url: &str, file: &str) -> Option<String> {
        match self {
            Self::Folder(folder) => tokio::fs::read_to_string(folder.join(file)).await.ok(),
            Self::Live => {
                let output = tokio::process::Command::new("/usr/bin/curl")
                    // `-q` doit rester en tête : il écarte `~/.curlrc`.
                    .args(["-q", "-fsS", "--proto", "=https", "--max-time", "8"])
                    .args(["--max-filesize", "20000000", "--compressed", "-A", "Relay", url])
                    .stdin(Stdio::null())
                    .stderr(Stdio::null())
                    .kill_on_drop(true)
                    .output()
                    .await
                    .ok()?;
                output.status.success().then(|| String::from_utf8(output.stdout).ok()).flatten()
            }
        }
    }
}

#[derive(Clone)]
struct Answer {
    body: Arc<str>,
    at_ms: i64,
}

/// Réponses reçues, gardées dix minutes. Un échec n'est pas retenu : il sera retenté.
#[derive(Default)]
pub struct Cache(Mutex<HashMap<String, (Instant, Answer)>>);

impl Cache {
    async fn get(&self, web: &Web, url: &str, file: &str) -> Option<Answer> {
        let kept = self.lock().get(url).filter(|(since, _)| since.elapsed() < KEPT).cloned();
        if let Some((_, answer)) = kept {
            return Some(answer);
        }
        let body = web.get(url, file).await?;
        let answer = Answer { body: body.into(), at_ms: now_ms() };
        self.lock().insert(url.to_owned(), (Instant::now(), answer.clone()));
        Some(answer)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, (Instant, Answer)>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Deserialize)]
struct Catalog {
    providers: Vec<Provider>,
}

#[derive(Deserialize)]
struct Provider {
    name: String,
    /// Jour du relevé, `AAAA-MM-JJ`.
    checked_on: String,
    url: String,
    /// Lien rémunéré, quand un programme est souscrit.
    affiliate_url: Option<String>,
    regions: Vec<String>,
    /// Taux de TVA déjà compris dans les prix relevés, en pourcentage.
    #[serde(default)]
    vat_in_prices: f64,
    live: Option<Source>,
    /// Par RAM croissante.
    plans: Vec<Plan>,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum Source {
    Ovhcloud,
    Scaleway,
}

#[derive(Deserialize)]
struct Plan {
    plan: String,
    /// Nom de l'offre dans l'API de l'hébergeur.
    #[serde(default)]
    code: String,
    vcpus: u32,
    ram_gb: u32,
    disk_gb: u32,
    #[serde(default)]
    arm: bool,
    monthly: Option<f64>,
    renewal: Option<f64>,
    #[serde(default)]
    commitment_months: u32,
    setup: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
enum Stock {
    // À prix égal, l'ordre des variantes départage les offres.
    Available,
    Unknown,
    SoldOut,
}

#[derive(Debug, Serialize)]
struct Offer {
    provider: String,
    plan: String,
    vcpus: u32,
    ram_gb: u32,
    disk_gb: u32,
    arm: bool,
    monthly_cents: Option<u32>,
    renewal_cents: Option<u32>,
    commitment_months: u32,
    setup_cents: Option<u32>,
    price_read_at_ms: Option<i64>,
    stock: Stock,
    regions: Vec<String>,
    url: String,
    paid_link: bool,
}

#[derive(Debug, Serialize)]
pub struct Report {
    checked_at_ms: i64,
    offers: Vec<Offer>,
}

/// Les offres d'au moins `ram_gb`, une par hébergeur. Une source en panne ne fait rien échouer.
pub async fn read(web: &Web, cache: &Cache, ram_gb: u32) -> Outcome<Report> {
    let catalog =
        serde_json::from_str(CATALOG).map_err(|error| Failure::with("invalid_response", error))?;
    Ok(report(catalog, web, cache, ram_gb, now_ms()).await)
}

async fn report(catalog: Catalog, web: &Web, cache: &Cache, ram_gb: u32, now: i64) -> Report {
    let chosen = catalog.providers.iter().filter_map(|provider| {
        let plan = provider.plans.iter().find(|plan| plan.ram_gb >= ram_gb)?;
        Some(offer(provider, plan, web, cache, now))
    });
    let (mut offers, read): (Vec<Offer>, Vec<Option<i64>>) =
        join_all(chosen).await.into_iter().unzip();
    offers.sort_by_key(rank);
    // L'heure annoncée est celle de la plus ancienne réponse encore utilisée.
    Report { checked_at_ms: read.into_iter().flatten().min().unwrap_or(now), offers }
}

/// Du moins cher au plus cher, au prix normal ; sans prix ensuite, épuisé à la fin. Un stock confirmé
/// ne départage que deux prix égaux : peu d'hébergeurs publient le leur, et ce ne sont pas les moins
/// chers.
fn rank(offer: &Offer) -> (bool, bool, Option<u32>, Stock, String) {
    let price = offer.renewal_cents.or(offer.monthly_cents);
    let sold_out = offer.stock == Stock::SoldOut;
    (sold_out, price.is_none(), price, offer.stock, offer.provider.to_lowercase())
}

/// Rend aussi l'heure de la plus ancienne réponse lue pour cette offre.
async fn offer(
    provider: &Provider,
    plan: &Plan,
    web: &Web,
    cache: &Cache,
    now: i64,
) -> (Offer, Option<i64>) {
    let listed = date_ms(&provider.checked_on).filter(|read| now - read <= PRICE_LIFE_MS);
    let ttc = |price: f64| cents(price / (1.0 + provider.vat_in_prices / 100.0) * VAT);
    let known = |price: Option<f64>| price.filter(|_| listed.is_some()).map(ttc);
    let mut offer = Offer {
        provider: provider.name.clone(),
        plan: plan.plan.clone(),
        vcpus: plan.vcpus,
        ram_gb: plan.ram_gb,
        disk_gb: plan.disk_gb,
        arm: plan.arm,
        monthly_cents: known(plan.monthly),
        renewal_cents: known(plan.renewal),
        commitment_months: plan.commitment_months,
        setup_cents: known(plan.setup),
        price_read_at_ms: listed.filter(|_| plan.monthly.is_some()),
        stock: Stock::Unknown,
        regions: provider.regions.clone(),
        url: provider.affiliate_url.as_ref().unwrap_or(&provider.url).clone(),
        paid_link: provider.affiliate_url.is_some(),
    };
    let (stock, read) = match provider.live {
        None => (None, None),
        Some(Source::Scaleway) => scaleway_stock(web, cache, &plan.code).await,
        Some(Source::Ovhcloud) => {
            let stock_url = format!("{OVH_STOCK}{}", plan.code);
            let stock_file = format!("ovh-stock-{}.json", plan.code);
            let (prices, stock) = join(
                cache.get(web, OVH_CATALOG, "ovh-catalog.json"),
                cache.get(web, &stock_url, &stock_file),
            )
            .await;
            if let Some(answer) = &prices
                && let Some((monthly, setup)) = ovh_price(&answer.body, &plan.code)
            {
                offer.monthly_cents = Some(monthly);
                offer.renewal_cents = None;
                offer.setup_cents = setup;
                offer.price_read_at_ms = Some(answer.at_ms);
            }
            let read = prices.iter().chain(&stock).map(|answer| answer.at_ms).min();
            (stock.and_then(|answer| ovh_stock(&answer.body)), read)
        }
    };
    if let Some((stock, regions)) = stock {
        offer.stock = stock;
        offer.regions = regions;
    }
    (offer, read)
}

#[derive(Deserialize)]
struct OvhCatalog {
    plans: Vec<OvhPlan>,
    addons: Vec<OvhPlan>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OvhPlan {
    plan_code: String,
    #[serde(default)]
    addon_families: Vec<OvhFamily>,
    pricings: Vec<OvhPricing>,
}

#[derive(Deserialize)]
struct OvhFamily {
    mandatory: bool,
    addons: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OvhPricing {
    mode: String,
    commitment: u32,
    interval: u32,
    interval_unit: String,
    capacities: Vec<String>,
    /// En cent-millionièmes d'euro, hors taxes ; `tax` s'y ajoute.
    price: u64,
    tax: u64,
}

impl OvhPlan {
    /// Prix TTC au tarif par défaut, sans engagement.
    fn price(&self, capacity: &str) -> Option<u64> {
        let pricing = self.pricings.iter().find(|pricing| {
            pricing.mode == "default"
                && pricing.commitment == 0
                && pricing.capacities.iter().any(|name| name == capacity)
                && (capacity != "renew"
                    || (pricing.interval == 1 && pricing.interval_unit == "month"))
        })?;
        pricing.price.checked_add(pricing.tax)
    }
}

/// Mensualité et mise en service TTC, en centimes, options obligatoires comprises.
fn ovh_price(body: &str, code: &str) -> Option<(u32, Option<u32>)> {
    let catalog: OvhCatalog = serde_json::from_str(body).ok()?;
    let plan = catalog.plans.iter().find(|plan| plan.plan_code == code)?;
    let mut monthly = plan.price("renew")?;
    let mut setup = plan.price("installation");
    for family in plan.addon_families.iter().filter(|family| family.mandatory) {
        let (price, addon) = family
            .addons
            .iter()
            .filter_map(|code| catalog.addons.iter().find(|addon| &addon.plan_code == code))
            .filter_map(|addon| Some((addon.price("renew")?, addon)))
            .min_by_key(|(price, _)| *price)?;
        monthly = monthly.checked_add(price)?;
        setup = setup.zip(addon.price("installation")).map(|(a, b)| a.saturating_add(b));
    }
    let cents = |value: u64| u32::try_from((value + 500_000) / 1_000_000).ok();
    Some((cents(monthly)?, setup.and_then(cents)))
}

#[derive(Deserialize)]
struct OvhStock {
    datacenters: Vec<OvhDatacenter>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OvhDatacenter {
    datacenter: String,
    linux_status: String,
}

/// `None` si la réponse ne permet pas de conclure.
fn ovh_stock(body: &str) -> Option<(Stock, Vec<String>)> {
    let stock: OvhStock = serde_json::from_str(body).ok()?;
    let mut regions = Vec::new();
    let (mut seen, mut unclear) = (false, false);
    for (code, city) in OVH_CITIES {
        let Some(center) = stock.datacenters.iter().find(|center| center.datacenter == code) else {
            continue;
        };
        seen = true;
        match center.linux_status.as_str() {
            "available" => regions.push(city.to_owned()),
            "out-of-stock" => {}
            _ => unclear = true,
        }
    }
    if !regions.is_empty() {
        Some((Stock::Available, regions))
    } else if seen && !unclear {
        Some((Stock::SoldOut, regions))
    } else {
        None
    }
}

#[derive(Deserialize)]
struct ScalewayStock {
    servers: BTreeMap<String, ScalewayType>,
}

#[derive(Deserialize)]
struct ScalewayType {
    availability: String,
}

async fn scaleway_stock(
    web: &Web,
    cache: &Cache,
    code: &str,
) -> (Option<(Stock, Vec<String>)>, Option<i64>) {
    let pages = SCALEWAY_ZONES.iter().flat_map(|&(zone, city)| {
        SCALEWAY_PAGES.map(|page| async move {
            let url = format!(
                "https://api.scaleway.com/instance/v1/zones/{zone}/products/servers/availability?per_page=100&page={page}"
            );
            let answer = cache.get(web, &url, &format!("scaleway-{zone}-{page}.json")).await;
            (city, answer)
        })
    });
    let mut regions: Vec<String> = Vec::new();
    let (mut listed, mut complete, mut read) = (false, true, None::<i64>);
    for (city, answer) in join_all(pages).await {
        let parsed = answer.and_then(|answer| {
            let stock: ScalewayStock = serde_json::from_str(&answer.body).ok()?;
            Some((stock, answer.at_ms))
        });
        let Some((mut stock, at_ms)) = parsed else {
            complete = false;
            continue;
        };
        read = Some(read.map_or(at_ms, |read| read.min(at_ms)));
        let Some(found) = stock.servers.remove(code) else { continue };
        listed = true;
        match found.availability.as_str() {
            "available" | "scarce" => {
                if !regions.iter().any(|region| region == city) {
                    regions.push(city.to_owned());
                }
            }
            "shortage" => {}
            _ => complete = false,
        }
    }
    let stock = if !regions.is_empty() {
        Some((Stock::Available, regions))
    } else {
        // Une zone muette avait peut-être du stock : pas de « épuisé » sans toutes les réponses.
        (listed && complete).then_some((Stock::SoldOut, regions))
    };
    (stock, read)
}

fn cents(euros: f64) -> u32 {
    // Montants positifs et petits : la conversion ne perd que la fraction de centime.
    (euros * 100.0).round() as u32
}

fn now_ms() -> i64 {
    let elapsed = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
}

/// Minuit UTC d'une date `AAAA-MM-JJ` (algorithme « days from civil » de Howard Hinnant).
fn date_ms(date: &str) -> Option<i64> {
    let mut parts = date.split('-').map(str::parse::<i64>);
    let (year, month, day) = (parts.next()?.ok()?, parts.next()?.ok()?, parts.next()?.ok()?);
    if parts.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let year = if month <= 2 { year - 1 } else { year };
    let of_era = year.rem_euclid(400);
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let days = year.div_euclid(400) * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year;
    Some((days - 719_468) * DAY_MS)
}

#[cfg(test)]
mod tests;
