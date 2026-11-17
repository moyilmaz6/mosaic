use std::sync::LazyLock;
use std::time::Duration;

use kiln_core::{Bbox, OvertureType};
use rayon::prelude::*;
use serde_json::Value;
use ureq::http::Response;
use ureq::{Agent, Body, BodyReader};

use crate::source::{Location, SourceFile};
use crate::{IngestError, Result};

const STAC: &str = "https://stac.overturemaps.org";
const ATTEMPTS: u32 = 3;
const JSON_LIMIT: u64 = 64 << 20;

static AGENT: LazyLock<Agent> = LazyLock::new(|| {
    let config = Agent::config_builder().user_agent("kiln").build();
    Agent::new_with_config(config)
});

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub id: String,
    pub base_url: String,
}

// From the Overture STAC catalog; `base_url` is the release's STAC root.
pub fn latest_release() -> Result<Release> {
    let url = format!("{STAC}/catalog.json");
    let catalog = json(&url)?.ok_or_else(|| IngestError::Source(format!("{url}: not found")))?;
    let id = catalog
        .get("latest")
        .and_then(Value::as_str)
        .ok_or_else(|| IngestError::Source(format!("{url}: no latest release")))?;
    Ok(Release {
        id: id.to_owned(),
        base_url: format!("{STAC}/{id}"),
    })
}

// Files of one type from the release's STAC collection, filtered by their bboxes.
pub(crate) fn list_files(
    base_url: &str,
    ty: OvertureType,
    bbox: Option<Bbox>,
) -> Result<Vec<SourceFile>> {
    let url = format!("{base_url}/{}/{}/collection.json", ty.theme(), ty.name());
    let Some(collection) = json(&url)? else {
        return Ok(Vec::new());
    };
    let bad = |what: &str| IngestError::Source(format!("{url}: {what}"));
    let boxes = collection
        .pointer("/extent/spatial/bbox")
        .and_then(Value::as_array)
        .ok_or_else(|| bad("no file extents"))?;
    let items = collection
        .get("links")
        .and_then(Value::as_array)
        .ok_or_else(|| bad("no links"))?
        .iter()
        .filter(|l| l.get("rel").and_then(Value::as_str) == Some("item"))
        .filter_map(|l| l.get("href").and_then(Value::as_str))
        .collect::<Vec<_>>();
    // The first extent is the collection's own, except in a collection of one file.
    let own = boxes.len().saturating_sub(items.len());
    let mut wanted = Vec::new();
    for (extent, href) in boxes.iter().skip(own).zip(items) {
        let extent = parse_bbox(extent).ok_or_else(|| bad("bad file extent"))?;
        if bbox.is_none_or(|b| overlaps(&b, &extent)) {
            wanted.push((extent, href));
        }
    }
    wanted
        .par_iter()
        .map(|&(extent, href)| item_file(ty, extent, href))
        .collect()
}

fn item_file(ty: OvertureType, extent: Bbox, href: &str) -> Result<SourceFile> {
    let bad = |what: &str| IngestError::Source(format!("{href}: {what}"));
    let item = json(href)?.ok_or_else(|| bad("not found"))?;
    let asset = item.pointer("/assets/aws").ok_or_else(|| bad("no asset"))?;
    let data = asset
        .get("href")
        .and_then(Value::as_str)
        .ok_or_else(|| bad("no asset href"))?;
    let bytes = asset
        .get("file:size")
        .and_then(Value::as_u64)
        .ok_or_else(|| bad("no asset size"))?;
    Ok(SourceFile {
        ty,
        location: Location::Remote(data.to_owned()),
        bytes,
        etag: None,
        bbox: Some(extent),
    })
}

fn parse_bbox(v: &Value) -> Option<Bbox> {
    let [min_lon, min_lat, max_lon, max_lat] = v.as_array()?.as_slice() else {
        return None;
    };
    Some(Bbox {
        min_lon: min_lon.as_f64()?,
        min_lat: min_lat.as_f64()?,
        max_lon: max_lon.as_f64()?,
        max_lat: max_lat.as_f64()?,
    })
}

fn overlaps(a: &Bbox, b: &Bbox) -> bool {
    a.min_lon <= b.max_lon
        && a.max_lon >= b.min_lon
        && a.min_lat <= b.max_lat
        && a.max_lat >= b.min_lat
}

// None when the server has no such document.
fn json(url: &str) -> Result<Option<Value>> {
    let response = match fetch(url, None) {
        Ok(response) => response,
        Err(ureq::Error::StatusCode(404)) => return Ok(None),
        Err(e) => return Err(http_error(url, e)),
    };
    let mut body = response.into_body();
    let bytes = body
        .with_config()
        .limit(JSON_LIMIT)
        .read_to_vec()
        .map_err(|e| http_error(url, e))?;
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|e| http_error(url, e))
}

// Retries transport errors and 5xx; a 4xx is final.
fn fetch(url: &str, range: Option<&str>) -> Result<Response<Body>, ureq::Error> {
    let mut attempt = 0;
    loop {
        let mut request = AGENT.get(url);
        if let Some(range) = range {
            request = request.header("Range", range);
        }
        match request.call() {
            Err(e) if !matches!(e, ureq::Error::StatusCode(400..500)) && attempt + 1 < ATTEMPTS => {
                attempt += 1;
                std::thread::sleep(Duration::from_millis(500 << attempt));
            }
            result => return result,
        }
    }
}

fn http_error(url: &str, e: impl std::fmt::Display) -> IngestError {
    IngestError::Http {
        url: url.to_owned(),
        message: e.to_string(),
    }
}

// A remote Parquet file read by HTTP range requests; implements parquet's ChunkReader.
#[allow(dead_code)]
pub(crate) struct HttpFile {
    url: String,
    len: u64,
}

#[allow(dead_code)]
impl HttpFile {
    pub fn open(url: &str) -> Result<HttpFile> {
        let response = fetch(url, Some("bytes=0-0")).map_err(|e| http_error(url, e))?;
        let len = response
            .headers()
            .get("content-range")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.rsplit('/').next())
            .and_then(|v| v.parse().ok())
            .ok_or_else(|| http_error(url, "no byte range in the response"))?;
        Ok(HttpFile {
            url: url.to_owned(),
            len,
        })
    }

    pub fn len(&self) -> u64 {
        self.len
    }

    // Exactly `length` bytes from `start`.
    pub fn read(&self, start: u64, length: usize) -> Result<Vec<u8>> {
        if length == 0 {
            return Ok(Vec::new());
        }
        let range = format!("bytes={start}-{}", start + length as u64 - 1);
        let mut body = fetch(&self.url, Some(&range))
            .map_err(|e| http_error(&self.url, e))?
            .into_body();
        let bytes = body
            .with_config()
            .limit(length as u64)
            .read_to_vec()
            .map_err(|e| http_error(&self.url, e))?;
        if bytes.len() != length {
            return Err(http_error(&self.url, "short range read"));
        }
        Ok(bytes)
    }

    // From `start` to the end of the file.
    pub fn reader(&self, start: u64) -> Result<BodyReader<'static>> {
        let range = format!("bytes={start}-");
        let response = fetch(&self.url, Some(&range)).map_err(|e| http_error(&self.url, e))?;
        Ok(response.into_body().into_reader())
    }
}
