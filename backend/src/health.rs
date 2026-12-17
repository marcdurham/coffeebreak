//! `GET /api/health`: a readiness check that actually exercises the app's
//! data paths and upstream dependencies before reporting healthy. Each check
//! runs concurrently under its own timeout; the endpoint answers 200 only
//! when every check passes, otherwise 503 with per-check details.
//!
//! Checks:
//! - `database`: Postgres answers and the schema is migrated.
//! - `places`: counts live app places and loads one through the same
//!   detail query `GET /api/places/{id}` uses.
//! - `overpass_cache`: the cached Overpass POI/tile tables are readable.
//! - `map_tiles`: loads the z0 world tile through the tile proxy (cache
//!   first, OSM on a miss) and checks it is a PNG.
//! - `overpass`: a tiny live query parses on at least one configured
//!   Overpass endpoint (each endpoint's result is listed). Skipped entirely
//!   when `OVERPASS_ENABLED=false`.
//! - `nominatim`: a live geocode returns a hit.

use std::future::Future;
use std::time::{Duration, Instant};

use actix_web::web::{Data, ServiceConfig};
use actix_web::{get, HttpResponse};
use serde::Serialize;
use shared::BBox;
use uuid::Uuid;

use crate::AppState;

/// Upper bound on any single check, so a hung dependency can't hang the
/// health endpoint itself.
const CHECK_TIMEOUT: Duration = Duration::from_secs(8);

/// Per-endpoint budget inside the `overpass` check, under [`CHECK_TIMEOUT`].
const OVERPASS_PROBE_TIMEOUT: Duration = Duration::from_secs(7);

const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

pub fn configure(cfg: &mut ServiceConfig) {
    cfg.service(health);
}

#[derive(Debug, Serialize)]
struct CheckResult {
    name: &'static str,
    ok: bool,
    ms: u128,
    detail: String,
}

#[derive(Debug, Serialize)]
struct HealthReport {
    status: &'static str,
    checks: Vec<CheckResult>,
}

/// Runs one check under [`CHECK_TIMEOUT`], timing it and folding errors and
/// timeouts into a failed [`CheckResult`].
async fn run_check<F>(name: &'static str, check: F) -> CheckResult
where
    F: Future<Output = Result<String, String>>,
{
    let start = Instant::now();
    let outcome = tokio::time::timeout(CHECK_TIMEOUT, check)
        .await
        .unwrap_or_else(|_| Err(format!("timed out after {}s", CHECK_TIMEOUT.as_secs())));
    let ms = start.elapsed().as_millis();
    if let Err(detail) = &outcome {
        tracing::warn!(check = name, %detail, "health check failed");
    }
    let (ok, detail) = match outcome {
        Ok(detail) => (true, detail),
        Err(detail) => (false, detail),
    };
    CheckResult {
        name,
        ok,
        ms,
        detail,
    }
}

async fn check_database(state: &AppState) -> Result<String, String> {
    let migrations: i64 = sqlx::query_scalar("SELECT count(*) FROM _sqlx_migrations WHERE success")
        .fetch_one(&state.pool)
        .await
        .map_err(|e| e.to_string())?;
    if migrations == 0 {
        return Err("no migrations applied".to_owned());
    }
    Ok(format!("{migrations} migrations applied"))
}

async fn check_places(state: &AppState) -> Result<String, String> {
    let (count, sample): (i64, Option<Uuid>) = sqlx::query_as(
        "SELECT count(*), (SELECT id FROM places WHERE deleted_at IS NULL LIMIT 1)
         FROM places WHERE deleted_at IS NULL",
    )
    .fetch_one(&state.pool)
    .await
    .map_err(|e| e.to_string())?;
    let Some(id) = sample else {
        return Ok("0 places".to_owned());
    };
    let place = crate::db::get_place(&state.pool, id, None)
        .await
        .map_err(|e| format!("loading place {id}: {e}"))?;
    Ok(format!("{count} places; loaded \"{}\"", place.summary.name))
}

async fn check_overpass_cache(state: &AppState) -> Result<String, String> {
    let (tiles, pois): (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM overpass_tiles), (SELECT count(*) FROM overpass_pois)",
    )
    .fetch_one(&state.pool)
    .await
    .map_err(|e| e.to_string())?;
    Ok(format!("{tiles} cached tiles, {pois} cached POIs"))
}

async fn check_map_tiles(state: &AppState) -> Result<String, String> {
    let body = crate::tiles::load_tile(state, 0, 0, 0)
        .await
        .map_err(|e| e.to_string())?;
    if !body.starts_with(PNG_SIGNATURE) {
        return Err(format!("tile 0/0/0 is not a PNG ({} bytes)", body.len()));
    }
    Ok(format!("tile 0/0/0 is a {}-byte PNG", body.len()))
}

async fn check_overpass(state: &AppState) -> Result<String, String> {
    // A ~100 m box (Pike Place Market) keeps the live query cheap.
    let bbox = BBox {
        min_lat: 47.6090,
        min_lng: -122.3430,
        max_lat: 47.6100,
        max_lng: -122.3415,
    };
    // Probe every endpoint concurrently (just under the check's own timeout)
    // so the report shows the whole fallback chain. Healthy when any answers,
    // since `overpass::fetch_bbox` would fall back to it.
    let mut probes = tokio::task::JoinSet::new();
    for (i, url) in state.overpass_urls.iter().enumerate() {
        let (http, url) = (state.http.clone(), url.clone());
        probes.spawn(async move {
            let result =
                crate::overpass::fetch_bbox_from(&http, &url, &bbox, OVERPASS_PROBE_TIMEOUT).await;
            (i, url, result)
        });
    }
    let mut results = probes.join_all().await;
    results.sort_by_key(|(i, ..)| *i);

    let any_ok = results.iter().any(|(.., r)| r.is_ok());
    let detail = results
        .iter()
        .map(|(_, url, r)| {
            let host = url.split('/').nth(2).unwrap_or(url);
            match r {
                Ok(pois) => format!("{host}: ok ({} POIs)", pois.len()),
                Err(e) => format!("{host}: {e}"),
            }
        })
        .collect::<Vec<_>>()
        .join("; ");
    if any_ok {
        Ok(detail)
    } else if detail.is_empty() {
        Err("no Overpass endpoints configured".to_owned())
    } else {
        Err(detail)
    }
}

async fn check_nominatim(state: &AppState) -> Result<String, String> {
    match crate::geocode::geocode(&state.http, &state.nominatim_url, "Seattle, WA").await {
        Ok(Some(hit)) => Ok(format!("geocoded to {:.3},{:.3}", hit.lat, hit.lng)),
        Ok(None) => Err("no geocode result for sample query".to_owned()),
        Err(e) => Err(e.to_string()),
    }
}

#[get("/api/health")]
async fn health(state: Data<AppState>) -> HttpResponse {
    let state = state.get_ref();
    // Not run at all with `OVERPASS_ENABLED=false`, so an Overpass outage
    // can't fail the report.
    let overpass_check = async {
        if state.overpass_enabled {
            Some(run_check("overpass", check_overpass(state)).await)
        } else {
            None
        }
    };
    let (database, places, overpass_cache, map_tiles, overpass, nominatim) = tokio::join!(
        run_check("database", check_database(state)),
        run_check("places", check_places(state)),
        run_check("overpass_cache", check_overpass_cache(state)),
        run_check("map_tiles", check_map_tiles(state)),
        overpass_check,
        run_check("nominatim", check_nominatim(state)),
    );
    let mut checks = vec![database, places, overpass_cache, map_tiles];
    checks.extend(overpass);
    checks.push(nominatim);
    let healthy = checks.iter().all(|c| c.ok);
    let report = HealthReport {
        status: if healthy { "ok" } else { "unhealthy" },
        checks,
    };
    if healthy {
        HttpResponse::Ok().json(report)
    } else {
        HttpResponse::ServiceUnavailable().json(report)
    }
}
