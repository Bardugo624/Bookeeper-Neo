//! google-books provider: the Volumes API, called with the server's key.

use serde_json::Value;

use super::text::{read_limited, strip_html};
use super::{Metadata, Provider, ProviderError};

const DEFAULT_BASE: &str = "https://www.googleapis.com";
const NAME: &str = "google-books";
const MAX_BODY: usize = 1 << 20;

pub struct GoogleBooks {
    http: reqwest::Client,
    base_url: String,
    key: Option<String>,
}

impl GoogleBooks {
    pub fn new(http: reqwest::Client) -> Self {
        Self::with_base_url(http, DEFAULT_BASE)
    }

    /// Same provider, different base address (tests).
    pub fn with_base_url(http: reqwest::Client, base_url: &str) -> Self {
        Self {
            http,
            base_url: base_url.trim_end_matches('/').to_string(),
            key: None,
        }
    }

    /// The API key; without one the provider is never called.
    pub fn with_key(mut self, key: Option<String>) -> Self {
        self.key = key.map(|k| k.trim().to_string()).filter(|k| !k.is_empty());
        self
    }
}

#[async_trait::async_trait]
impl Provider for GoogleBooks {
    fn name(&self) -> &'static str {
        NAME
    }

    fn configured(&self) -> bool {
        self.key.is_some()
    }

    async fn lookup(&self, isbn_13: &str) -> Result<Option<Metadata>, ProviderError> {
        let Some(key) = self.key.as_deref() else {
            return Ok(None);
        };
        let isbn: String = isbn_13
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect();
        let url = format!(
            "{}/books/v1/volumes?q=isbn:{}&key={}",
            self.base_url,
            isbn,
            encode_component(key)
        );
        let resp = self
            .http
            .get(&url)
            .header("Accept", "application/json")
            .send()
            .await
            // The error text would carry the URL, and the URL carries the key.
            .map_err(|e| {
                ProviderError(format!("google-books: request failed: {}", e.without_url()))
            })?;
        let status = resp.status();
        if status.as_u16() == 404 {
            return Ok(None);
        }
        if status.as_u16() == 429 {
            return Err(ProviderError::rate_limited(NAME));
        }
        if status.is_server_error() {
            return Err(ProviderError(format!(
                "google-books: status {}",
                status.as_u16()
            )));
        }
        if !status.is_success() {
            // Other 4xx (bad key, API disabled...): a failure, not "no record".
            return Err(ProviderError(format!(
                "google-books: status {}",
                status.as_u16()
            )));
        }
        let body = read_limited(resp, MAX_BODY)
            .await
            .map_err(|e| ProviderError(format!("google-books: {}", strip_url(&e))))?;
        parse(&body, isbn_13)
    }
}

/// Drops any ` for url (...)` tail: the URL carries the key.
fn strip_url(e: &str) -> &str {
    e.split(" for url (").next().unwrap_or(e)
}

fn encode_component(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Pure: response body to result. No network access.
pub fn parse(body: &str, isbn_13: &str) -> Result<Option<Metadata>, ProviderError> {
    let root: Value = serde_json::from_str(body)
        .map_err(|e| ProviderError(format!("google-books: malformed body: {e}")))?;
    if !root.is_object() {
        return Err(ProviderError("google-books: unexpected body shape".into()));
    }
    if root.get("totalItems").and_then(Value::as_i64) == Some(0) {
        return Ok(None);
    }
    let items: Vec<&Value> = match root.get("items").and_then(Value::as_array) {
        Some(a) => a.iter().filter(|i| i.is_object()).collect(),
        None => return Ok(None),
    };
    if items.is_empty() {
        return Ok(None);
    }
    let wanted = normalize_isbn(isbn_13);
    let item = items
        .iter()
        .find(|i| {
            identifiers(i)
                .iter()
                .any(|(_, id)| normalize_isbn(id) == wanted)
        })
        .unwrap_or(&items[0]);
    let empty = Value::Null;
    let v = item.get("volumeInfo").unwrap_or(&empty);

    let mut m = Metadata {
        title: str_field(v, "title"),
        subtitle: str_field(v, "subtitle"),
        authors: str_list(v, "authors"),
        publisher: str_field(v, "publisher"),
        published_year: str_field(v, "publishedDate").and_then(|d| parse_year(&d)),
        page_count: v
            .get("pageCount")
            .and_then(Value::as_i64)
            .filter(|n| *n > 0)
            .and_then(|n| i32::try_from(n).ok()),
        language: str_field(v, "language").map(|l| l.to_lowercase()),
        description: str_field(v, "description")
            .map(|d| strip_html(&d))
            .and_then(|d| clean(&d)),
        genre: str_list(v, "categories")
            .into_iter()
            .next()
            .map(|c| c.replace(" / ", " › ")),
        cover_candidates: cover_candidates(v.get("imageLinks")),
        sources: vec![NAME.to_string()],
        ..Metadata::default()
    };
    for (kind, id) in identifiers(item) {
        match kind.as_str() {
            "ISBN_13" if m.isbn_13.is_none() => m.isbn_13 = Some(id),
            "ISBN_10" if m.isbn_10.is_none() => m.isbn_10 = Some(id),
            _ => {}
        }
    }
    let empty_result = Metadata {
        sources: Vec::new(),
        ..m.clone()
    } == Metadata::default();
    if empty_result {
        return Ok(None);
    }
    Ok(Some(m))
}

fn normalize_isbn(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_uppercase()
}

fn clean(s: &str) -> Option<String> {
    let t = s.trim();
    (!t.is_empty()).then(|| t.to_string())
}

fn str_field(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).and_then(clean)
}

fn str_list(v: &Value, key: &str) -> Vec<String> {
    v.get(key)
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().and_then(clean))
                .collect()
        })
        .unwrap_or_default()
}

/// (type, identifier) pairs of an item's volumeInfo.
fn identifiers(item: &Value) -> Vec<(String, String)> {
    item.get("volumeInfo")
        .and_then(|v| v.get("industryIdentifiers"))
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|e| {
                    let t = str_field(e, "type")?;
                    let id = str_field(e, "identifier")?;
                    Some((t, id))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// First run of exactly four digits (not adjacent to other digits) in 1000..=2100.
fn parse_year(date: &str) -> Option<i32> {
    date.split(|c: char| !c.is_ascii_digit())
        .filter(|run| run.len() == 4)
        .find_map(|run| {
            run.parse::<i32>()
                .ok()
                .filter(|n| (1000..=2100).contains(n))
        })
}

fn cover_candidates(links: Option<&Value>) -> Vec<String> {
    let Some(links) = links.filter(|l| l.is_object()) else {
        return Vec::new();
    };
    let mut out: Vec<String> = Vec::new();
    let mut push = |u: String| {
        if !out.contains(&u) {
            out.push(u);
        }
    };
    for key in [
        "extraLarge",
        "large",
        "medium",
        "small",
        "thumbnail",
        "smallThumbnail",
    ] {
        let Some(raw) = str_field(links, key) else {
            continue;
        };
        let base = raw
            .replacen("http://", "https://", 1)
            .replace("&edge=curl", "");
        if let Some(z) = with_zoom_zero(&base) {
            push(z);
        }
        push(base);
    }
    out
}

fn with_zoom_zero(u: &str) -> Option<String> {
    let idx = u.find("zoom=")?;
    let start = idx + "zoom=".len();
    let end = u[start..]
        .find(|c: char| !c.is_ascii_digit())
        .map_or(u.len(), |p| start + p);
    Some(format!("{}0{}", &u[..start], &u[end..]))
}
