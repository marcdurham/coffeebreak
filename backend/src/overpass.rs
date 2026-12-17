//! Fetches and caches points of interest from the Overpass API (a query
//! service over OpenStreetMap's raw data — distinct from the Leaflet map
//! tile imagery, which comes from a separate OSM tile server). Follows the
//! same pure-parse / async-fetch split as `geocode.rs`, so the parsing logic
//! is unit-testable without a live network call.

use std::collections::HashMap;
use std::time::Duration;

use serde::Deserialize;
use shared::{BBox, PlaceType};
use sqlx::PgPool;

use crate::error::ApiError;

/// A point of interest parsed from an Overpass response, ready to cache.
#[derive(Debug, Clone, PartialEq)]
pub struct RawPoi {
    pub id: String,
    pub name: String,
    pub place_type: PlaceType,
    pub lat: f64,
    pub lng: f64,
    pub address: String,
    pub tags: serde_json::Value,
}

#[derive(Debug, Deserialize)]
struct OverpassCenter {
    lat: f64,
    lon: f64,
}

#[derive(Debug, Deserialize)]
struct OverpassElement {
    #[serde(rename = "type")]
    kind: String,
    id: u64,
    #[serde(default)]
    lat: Option<f64>,
    #[serde(default)]
    lon: Option<f64>,
    #[serde(default)]
    center: Option<OverpassCenter>,
    #[serde(default)]
    tags: Option<HashMap<String, String>>,
}

#[derive(Debug, Deserialize)]
struct OverpassResponseRaw {
    elements: Vec<OverpassElement>,
}

/// Builds the Overpass QL query for one bbox, covering every target
/// category (fast food, cafés, stores, malls, parks). `out center 200;` is
/// a generous Overpass-side cap per tile — kept high so the "nearest to
/// center" pass in `db::list_overpass_pois` isn't starved by Overpass's
/// non-distance element ordering, while still bounding worst-case payload
/// size in dense urban cores.
pub fn build_query(bbox: &BBox) -> String {
    let bb = format!(
        "{},{},{},{}",
        bbox.min_lat, bbox.min_lng, bbox.max_lat, bbox.max_lng
    );
    let filters = [
        format!("node[\"amenity\"=\"fast_food\"]({bb});"),
        format!("way[\"amenity\"=\"fast_food\"]({bb});"),
        format!("node[\"amenity\"=\"cafe\"]({bb});"),
        format!("way[\"amenity\"=\"cafe\"]({bb});"),
        format!("node[\"shop\"][\"shop\"!=\"mall\"]({bb});"),
        format!("way[\"shop\"][\"shop\"!=\"mall\"]({bb});"),
        format!("node[\"shop\"=\"mall\"]({bb});"),
        format!("way[\"shop\"=\"mall\"]({bb});"),
        format!("node[\"leisure\"=\"park\"]({bb});"),
        format!("way[\"leisure\"=\"park\"]({bb});"),
    ]
    .join("");
    format!("[out:json][timeout:25];({filters});out center 200;")
}

/// Maps OSM tags to one of the app's [`PlaceType`]s; `None` for anything
/// outside the target categories (shouldn't happen given `build_query`
/// already filters server-side, but kept defensive against tag drift).
fn map_tags_to_place_type(tags: &HashMap<String, String>) -> Option<PlaceType> {
    if tags.get("amenity").map(String::as_str) == Some("fast_food") {
        Some(PlaceType::FastFood)
    } else if tags.get("amenity").map(String::as_str) == Some("cafe") {
        Some(PlaceType::Shop)
    } else if tags.get("shop").map(String::as_str) == Some("mall") {
        Some(PlaceType::Mall)
    } else if tags.contains_key("shop") {
        Some(PlaceType::Store)
    } else if tags.get("leisure").map(String::as_str) == Some("park") {
        Some(PlaceType::Park)
    } else {
        None
    }
}

/// Builds a one-line address from `addr:*` tags, when present.
fn build_address(tags: &HashMap<String, String>) -> String {
    let mut parts = Vec::new();
    match (tags.get("addr:housenumber"), tags.get("addr:street")) {
        (Some(num), Some(street)) => parts.push(format!("{num} {street}")),
        (None, Some(street)) => parts.push(street.clone()),
        _ => {}
    }
    if let Some(city) = tags.get("addr:city") {
        parts.push(city.clone());
    }
    parts.join(", ")
}

/// Extracts the message from Overpass's HTML error page, which it serves
/// with a `200` status when the instance itself is broken, e.g.
/// `<strong ...>Error</strong>: runtime error: ...</p>`.
fn overpass_error_message(body: &str) -> Option<String> {
    let start = body.find("Error</strong>:")? + "Error</strong>:".len();
    let rest = &body[start..];
    let msg = rest[..rest.find("</p>").unwrap_or(rest.len())].trim();
    (!msg.is_empty()).then(|| msg.to_owned())
}

/// Parses an Overpass `[out:json]` response body into cache-ready POIs.
/// Pure and network-free, so it's directly unit-testable. Elements with no
/// resolvable coordinates, no `name` tag, or tags outside the target
/// categories are skipped.
pub fn parse_overpass_response(body: &str) -> Result<Vec<RawPoi>, ApiError> {
    let raw: OverpassResponseRaw = serde_json::from_str(body).map_err(|e| {
        ApiError::BadRequest(match overpass_error_message(body) {
            Some(msg) => format!("Overpass error: {msg}"),
            None => format!("unexpected Overpass response: {e}"),
        })
    })?;
    let mut pois = Vec::new();
    for el in raw.elements {
        let Some(tags) = el.tags else { continue };
        let Some(name) = tags.get("name").filter(|n| !n.trim().is_empty()) else {
            continue;
        };
        let Some(place_type) = map_tags_to_place_type(&tags) else {
            continue;
        };
        let (lat, lng) = match (el.lat, el.lon, el.center) {
            (Some(lat), Some(lon), _) => (lat, lon),
            (_, _, Some(center)) => (center.lat, center.lon),
            _ => continue,
        };
        pois.push(RawPoi {
            id: format!("{}/{}", el.kind, el.id),
            name: name.clone(),
            place_type,
            lat,
            lng,
            address: build_address(&tags),
            tags: serde_json::to_value(&tags).unwrap_or_default(),
        });
    }
    Ok(pois)
}

/// How long one Overpass endpoint gets to answer before [`fetch_bbox`]
/// moves on to the next. Generous because a dense-city viewport is a real
/// query, but bounded so one hung instance can't stall the request forever.
pub const ENDPOINT_TIMEOUT: Duration = Duration::from_secs(20);

/// Splits a comma-separated `OVERPASS_URL` value into endpoint URLs,
/// trimming whitespace and dropping empty entries.
pub fn parse_endpoint_list(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(str::trim)
        .filter(|u| !u.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Reads the `OVERPASS_ENABLED` value (`None` when unset): the Overpass POI
/// layer is on unless the value is one of the usual "off" spellings
/// (`false`, `0`, `no`, `off`, any case). Anything else, including unset,
/// leaves it on.
pub fn parse_enabled_flag(value: Option<&str>) -> bool {
    let off = matches!(
        value.map(|v| v.trim().to_ascii_lowercase()).as_deref(),
        Some("false" | "0" | "no" | "off")
    );
    !off
}

/// Fetches every POI one Overpass endpoint reports within `bbox`, giving up
/// after `timeout`.
pub async fn fetch_bbox_from(
    http: &reqwest::Client,
    url: &str,
    bbox: &BBox,
    timeout: Duration,
) -> Result<Vec<RawPoi>, ApiError> {
    let query = build_query(bbox);
    let body = http
        .post(url)
        .timeout(timeout)
        .form(&[("data", query)])
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;
    parse_overpass_response(&body)
}

/// Fetches every POI Overpass reports within `bbox`, trying each endpoint
/// in `urls` in order (each under [`ENDPOINT_TIMEOUT`]) and returning the
/// first success. Fails with the last endpoint's error only when all fail.
pub async fn fetch_bbox(
    http: &reqwest::Client,
    urls: &[String],
    bbox: &BBox,
) -> Result<Vec<RawPoi>, ApiError> {
    let mut last_err = ApiError::BadRequest("no Overpass endpoints configured".to_owned());
    for url in urls {
        match fetch_bbox_from(http, url, bbox, ENDPOINT_TIMEOUT).await {
            Ok(pois) => return Ok(pois),
            Err(e) => {
                tracing::warn!(%url, error = %e, "Overpass endpoint failed; trying next");
                last_err = e;
            }
        }
    }
    Err(last_err)
}

/// Ensures every geohash tile covering `bbox` has been fetched within the
/// last 7 days, fetching and caching the whole bbox in one Overpass call if
/// any covered tile is missing or stale. A no-op (no network call) when
/// everything is already fresh.
pub async fn ensure_bbox_cached(
    pool: &PgPool,
    http: &reqwest::Client,
    overpass_urls: &[String],
    bbox: &BBox,
) -> Result<(), ApiError> {
    let tiles = shared::tiles::tiles_covering_bbox(bbox, shared::tiles::OVERPASS_TILE_PRECISION);
    let stale = crate::db::stale_overpass_tiles(pool, &tiles).await?;
    if stale.is_empty() {
        return Ok(());
    }

    let pois = fetch_bbox(http, overpass_urls, bbox).await?;

    let mut tx = pool.begin().await?;
    for poi in &pois {
        let tile_id =
            shared::tiles::geohash_encode(poi.lat, poi.lng, shared::tiles::OVERPASS_TILE_PRECISION);
        // The POI's own tile might fall just outside the requested bbox's
        // covering set (near an edge) -- ensure it exists before the POI
        // row references it via a foreign key.
        crate::db::upsert_overpass_tile(&mut *tx, &tile_id).await?;
        crate::db::upsert_overpass_poi(&mut *tx, &tile_id, poi).await?;
    }
    // Every requested tile gets a fresh timestamp, even ones that yielded
    // zero POIs, so empty-but-covered areas aren't re-fetched every pan.
    for tile_id in &tiles {
        crate::db::upsert_overpass_tile(&mut *tx, tile_id).await?;
    }
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seattle_bbox() -> BBox {
        BBox {
            min_lat: 47.60,
            min_lng: -122.35,
            max_lat: 47.62,
            max_lng: -122.32,
        }
    }

    #[test]
    fn build_query_includes_bbox_and_every_category() {
        let q = build_query(&seattle_bbox());
        assert!(q.contains("47.6,-122.35,47.62,-122.32"));
        assert!(q.contains("\"amenity\"=\"fast_food\""));
        assert!(q.contains("\"amenity\"=\"cafe\""));
        assert!(q.contains("\"shop\"=\"mall\""));
        assert!(q.contains("\"shop\"!=\"mall\""));
        assert!(q.contains("\"leisure\"=\"park\""));
        assert!(q.contains("out center 200;"));
    }

    type TagCase = (&'static [(&'static str, &'static str)], Option<PlaceType>);

    #[test]
    fn map_tags_to_place_type_covers_every_target_category() {
        let cases: [TagCase; 6] = [
            (&[("amenity", "fast_food")], Some(PlaceType::FastFood)),
            (&[("amenity", "cafe")], Some(PlaceType::Shop)),
            (&[("shop", "mall")], Some(PlaceType::Mall)),
            (&[("shop", "convenience")], Some(PlaceType::Store)),
            (&[("leisure", "park")], Some(PlaceType::Park)),
            (&[("amenity", "fuel")], None),
        ];
        for (tags, expected) in cases {
            let map: HashMap<String, String> = tags
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect();
            assert_eq!(map_tags_to_place_type(&map), expected, "tags: {tags:?}");
        }
    }

    #[test]
    fn parse_overpass_response_maps_node_and_way_with_center() {
        let body = r#"{
            "elements": [
                {"type": "node", "id": 1, "lat": 47.61, "lon": -122.34,
                 "tags": {"name": "Camber Coffee", "amenity": "cafe",
                          "addr:housenumber": "214", "addr:street": "Maple Ave"}},
                {"type": "way", "id": 2, "center": {"lat": 47.615, "lon": -122.33},
                 "tags": {"name": "Northgate Mall", "shop": "mall"}},
                {"type": "node", "id": 3, "lat": 47.6, "lon": -122.3,
                 "tags": {"amenity": "cafe"}},
                {"type": "node", "id": 4, "lat": 47.6, "lon": -122.3,
                 "tags": {"name": "Random Bench", "amenity": "bench"}}
            ]
        }"#;
        let pois = parse_overpass_response(body).expect("parse");
        assert_eq!(pois.len(), 2);

        let cafe = &pois[0];
        assert_eq!(cafe.id, "node/1");
        assert_eq!(cafe.name, "Camber Coffee");
        assert_eq!(cafe.place_type, PlaceType::Shop);
        assert_eq!(cafe.address, "214 Maple Ave");
        assert!((cafe.lat - 47.61).abs() < 1e-9);

        let mall = &pois[1];
        assert_eq!(mall.id, "way/2");
        assert_eq!(mall.place_type, PlaceType::Mall);
        assert!((mall.lat - 47.615).abs() < 1e-9);
        assert!((mall.lng - (-122.33)).abs() < 1e-9);
    }

    #[test]
    fn parse_overpass_response_rejects_invalid_json() {
        assert!(parse_overpass_response("not json").is_err());
    }

    #[test]
    fn parse_overpass_response_surfaces_html_error_page_message() {
        let body = r#"<html><body><p>The data included ...</p>
<p><strong style="color:#FF0000">Error</strong>: runtime error: open64: 2 No such file or directory /opt/osm/db//osm3s_osm_base Unix_Socket::7 </p>
</body></html>"#;
        let err = parse_overpass_response(body).unwrap_err().to_string();
        assert!(
            err.contains("Overpass error: runtime error: open64"),
            "got: {err}"
        );
    }

    #[test]
    fn parse_endpoint_list_trims_and_drops_empties() {
        assert_eq!(
            parse_endpoint_list(" https://a/api , ,https://b/api,"),
            vec!["https://a/api".to_owned(), "https://b/api".to_owned()]
        );
        assert!(parse_endpoint_list(" , ").is_empty());
    }

    /// Serves a canned Overpass response on a local port, so the fallback
    /// test never touches the network.
    fn spawn_fake_overpass() -> String {
        use actix_web::{web, App, HttpResponse, HttpServer};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = HttpServer::new(|| {
            App::new().route(
                "/api/interpreter",
                web::post().to(|| async {
                    HttpResponse::Ok().body(
                        r#"{"elements":[{"type":"node","id":7,"lat":47.6,"lon":-122.3,
                            "tags":{"amenity":"cafe","name":"Fallback Cafe"}}]}"#,
                    )
                }),
            )
        })
        .workers(1)
        .listen(listener)
        .unwrap()
        .run();
        actix_web::rt::spawn(server);
        format!("http://127.0.0.1:{port}/api/interpreter")
    }

    #[actix_web::test]
    async fn fetch_bbox_falls_back_to_next_endpoint() {
        let fake = spawn_fake_overpass();
        let http = reqwest::Client::new();
        // First endpoint refuses connections; the second answers.
        let urls = vec!["http://127.0.0.1:1/api/interpreter".to_owned(), fake];
        let pois = fetch_bbox(&http, &urls, &seattle_bbox()).await.unwrap();
        assert_eq!(pois.len(), 1);
        assert_eq!(pois[0].name, "Fallback Cafe");
    }

    #[actix_web::test]
    async fn fetch_bbox_fails_when_every_endpoint_fails() {
        let http = reqwest::Client::new();
        let urls = vec![
            "http://127.0.0.1:1/a".to_owned(),
            "http://127.0.0.1:1/b".to_owned(),
        ];
        assert!(fetch_bbox(&http, &urls, &seattle_bbox()).await.is_err());
        assert!(fetch_bbox(&http, &[], &seattle_bbox()).await.is_err());
    }

    #[test]
    fn enabled_flag_is_on_unless_explicitly_turned_off() {
        assert!(parse_enabled_flag(None));
        assert!(parse_enabled_flag(Some("")));
        assert!(parse_enabled_flag(Some("true")));
        assert!(parse_enabled_flag(Some("1")));
        assert!(parse_enabled_flag(Some("yes")));
        assert!(!parse_enabled_flag(Some("false")));
        assert!(!parse_enabled_flag(Some("FALSE")));
        assert!(!parse_enabled_flag(Some(" off ")));
        assert!(!parse_enabled_flag(Some("0")));
        assert!(!parse_enabled_flag(Some("no")));
    }
}
