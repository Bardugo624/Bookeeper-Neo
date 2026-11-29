//! SBN provider (Italian national catalogue).
//!
//! Queries `{base}/opacmobilegw/search.json?isbn={isbn13}` and reads the first record whose
//! ISBN matches. No cover: SBN's `copertina` URL embeds a key that belongs to SBN.

use std::time::Duration;

use serde_json::Value;

use super::text::{pages_from, read_limited, strip_nonsorting};
use super::{Metadata, Provider, ProviderError};

const DEFAULT_BASE: &str = "https://opac.sbn.it";
const MAX_BODY: usize = 1 << 20;
const RETRY_DELAY: Duration = Duration::from_millis(700);

pub struct Sbn {
    http: reqwest::Client,
    base_url: String,
    /// Pause before the single retry (shortened in tests).
    pub retry_delay: Duration,
}

impl Sbn {
    pub fn new(http: reqwest::Client) -> Self {
        Self::with_base_url(http, DEFAULT_BASE)
    }

    /// Same provider, different base address (for tests).
    pub fn with_base_url(http: reqwest::Client, base_url: &str) -> Self {
        Self {
            http,
            base_url: base_url.trim_end_matches('/').to_string(),
            retry_delay: RETRY_DELAY,
        }
    }

    /// Same provider, different pause before the retry (for tests).
    pub fn with_retry_delay(mut self, delay: Duration) -> Self {
        self.retry_delay = delay;
        self
    }

    /// One search attempt. The flag says whether a failure is worth one more try.
    async fn search_once(&self, isbn_13: &str) -> Result<Option<Brief>, (ProviderError, bool)> {
        let url = format!("{}/opacmobilegw/search.json", self.base_url);
        let resp = self
            .http
            .get(&url)
            .query(&[("isbn", isbn_13)])
            .header("Accept", "application/json")
            .send()
            .await
            .map_err(|e| (ProviderError(format!("sbn: request: {e}")), true))?;
        let status = resp.status();
        if status.as_u16() == 404 {
            return Ok(None);
        }
        if status.as_u16() == 429 {
            return Err((ProviderError(format!("sbn: status {status}")), false));
        }
        if status.is_server_error() {
            return Err((ProviderError(format!("sbn: status {status}")), true));
        }
        if !status.is_success() {
            return Ok(None);
        }
        let body = read_limited(resp, MAX_BODY)
            .await
            // A connection that drops mid-body is a network error; an oversized body is not.
            .map_err(|e| {
                (
                    ProviderError(format!("sbn: {e}")),
                    e.starts_with("read body"),
                )
            })?;
        let retry = is_error_reply(&body);
        parse_brief(&body, isbn_13).map_err(|e| (e, retry))
    }

    /// Best effort: the full record's data, or `None` when it cannot be had.
    async fn full_record(&self, bid: &str) -> Option<Value> {
        let url = format!("{}/opacmobilegw/full.json", self.base_url);
        let resp = self
            .http
            .get(&url)
            .query(&[("bid", bid)])
            .header("Accept", "application/json")
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let body = read_limited(resp, MAX_BODY).await.ok()?;
        let v: Value = serde_json::from_str(&body).ok()?;
        (v.is_object() && v.get("error").is_none()).then_some(v)
    }
}

#[async_trait::async_trait]
impl Provider for Sbn {
    fn name(&self) -> &'static str {
        "sbn"
    }

    fn regions(&self) -> &'static [&'static str] {
        &["97888", "97912"]
    }

    async fn lookup(&self, isbn_13: &str) -> Result<Option<Metadata>, ProviderError> {
        let brief = match self.search_once(isbn_13).await {
            Ok(b) => b,
            Err((_, true)) => {
                tokio::time::sleep(self.retry_delay).await;
                self.search_once(isbn_13).await.map_err(|(e, _)| e)?
            }
            Err((e, false)) => return Err(e),
        };
        let Some(Brief { mut meta, bid }) = brief else {
            return Ok(None);
        };
        if let Some(full) = match bid {
            Some(b) => self.full_record(&b).await,
            None => None,
        } {
            apply_full(&mut meta, &full);
        }
        Ok(Some(meta))
    }
}

struct Brief {
    meta: Metadata,
    bid: Option<String>,
}

/// True when the body is a JSON object with an `error` key.
fn is_error_reply(body: &str) -> bool {
    serde_json::from_str::<Value>(body)
        .ok()
        .is_some_and(|v| v.get("error").is_some())
}

/// Pure: response body to result. No network access.
pub fn parse(body: &str, isbn_13: &str) -> Result<Option<Metadata>, ProviderError> {
    Ok(parse_brief(body, isbn_13)?.map(|b| b.meta))
}

fn parse_brief(body: &str, isbn_13: &str) -> Result<Option<Brief>, ProviderError> {
    let root: Value =
        serde_json::from_str(body).map_err(|e| ProviderError(format!("sbn: decode: {e}")))?;
    let Some(root) = root.as_object() else {
        return Err(ProviderError("sbn: decode: expected a JSON object".into()));
    };
    if let Some(err) = root.get("error") {
        let msg = err
            .get("msg")
            .and_then(Value::as_str)
            .and_then(clean)
            .or_else(|| err.as_str().and_then(clean));
        return Err(ProviderError(match msg {
            Some(m) => format!("sbn: error: {m}"),
            None => "sbn: error".to_string(),
        }));
    }
    let Some(records) = root.get("briefRecords").and_then(Value::as_array) else {
        return Ok(None);
    };
    let Some(rec) = records.iter().find(|r| {
        r.get("isbn")
            .and_then(Value::as_str)
            .is_some_and(|s| lists_isbn(s, isbn_13))
    }) else {
        return Ok(None);
    };
    let text = |key: &str| rec.get(key).and_then(Value::as_str).and_then(clean);

    let (title, subtitle) = text("titolo")
        .map(|t| split_title(&t))
        .unwrap_or((None, None));
    let (publisher, published_year) = text("pubblicazione")
        .map(|p| split_publication(&p))
        .unwrap_or((None, None));
    let authors = text("autorePrincipale")
        .and_then(|a| natural_name(&a))
        .into_iter()
        .collect();

    Ok(Some(Brief {
        meta: Metadata {
            title,
            subtitle,
            authors,
            publisher,
            published_year,
            isbn_13: Some(isbn_13.to_string()),
            sources: vec!["sbn".to_string()],
            ..Metadata::default()
        },
        bid: text("codiceIdentificativo"),
    }))
}

/// Adds pages, language, series and Dewey class from the full record.
fn apply_full(meta: &mut Metadata, full: &Value) {
    let text = |key: &str| full.get(key).and_then(Value::as_str).and_then(clean);
    if let Some(pages) = text("descrizioneFisica").and_then(|d| pages_from(&d)) {
        meta.page_count = Some(pages);
    }
    meta.language = text("linguaPubblicazione").and_then(|l| {
        let code = match l.to_uppercase().as_str() {
            "ITALIANO" => "it",
            "INGLESE" => "en",
            "FRANCESE" => "fr",
            "TEDESCO" => "de",
            "SPAGNOLO" => "es",
            "LATINO" => "la",
            _ => return None,
        };
        Some(code.to_string())
    });
    if let Some(series) = text("collezione") {
        meta.series = Some(series);
    }
    if let Some(dewey) = text("classificazioneDewey") {
        let (class, caption) = split_dewey(&dewey);
        meta.dewey = class;
        if let Some(c) = caption {
            meta.subjects = vec![c];
        }
    }
}

/// «823.914 (23.) NARRATIVA INGLESE, 1945-1999» → («823.914», «Narrativa inglese, 1945-1999»).
fn split_dewey(s: &str) -> (Option<String>, Option<String>) {
    let s = s.trim();
    let (class, rest) = s.split_once(char::is_whitespace).unwrap_or((s, ""));
    let class = class.trim_end_matches('.');
    let class = (!class.is_empty() && class.starts_with(|c: char| c.is_ascii_digit()))
        .then(|| class.to_string());
    let mut rest = rest.trim();
    if rest.starts_with('(') {
        if let Some(end) = rest.find(')') {
            rest = rest[end + 1..].trim();
        }
    }
    let mut chars = rest.chars();
    let caption = chars.next().map(|f| {
        f.to_uppercase()
            .chain(chars.flat_map(char::to_lowercase))
            .collect::<String>()
    });
    (class, caption)
}

/// True when the field holds the ISBN-13, or its ISBN-10 form, among possibly several ISBNs.
fn lists_isbn(field: &str, isbn_13: &str) -> bool {
    let isbn_10 = super::isbn10_from_13(isbn_13);
    field
        .split(|c: char| c.is_whitespace() || matches!(c, ';' | ',' | '/' | '|'))
        .map(|t| {
            t.chars()
                .filter(|c| c.is_ascii_digit() || matches!(c, 'x' | 'X'))
                .collect::<String>()
                .to_ascii_uppercase()
        })
        .any(|t| t == isbn_13 || isbn_10.as_deref() == Some(t.as_str()))
}

fn clean(s: &str) -> Option<String> {
    let s = strip_nonsorting(s);
    let t = s.trim();
    (!t.is_empty()).then(|| t.to_string())
}

/// «Titolo : sottotitolo / responsabilità» → (titolo, sottotitolo).
fn split_title(s: &str) -> (Option<String>, Option<String>) {
    let head = s.split(" / ").next().unwrap_or(s);
    match head.split_once(" : ") {
        Some((t, sub)) => (clean(t), clean(sub)),
        None => (clean(head), None),
    }
}

/// «Milano : Mondadori, 2021» → (Mondadori, 2021).
fn split_publication(s: &str) -> (Option<String>, Option<i32>) {
    let after_place = s.split_once(" : ").map_or(s, |(_, rest)| rest);
    match after_place.rsplit_once(',') {
        Some((name, tail)) => (clean(name), year_in(tail)),
        None => (clean(after_place), None),
    }
}

/// Last run of exactly four digits in 1000..=2100.
fn year_in(s: &str) -> Option<i32> {
    let mut found = None;
    let mut run = String::new();
    for c in s.chars().chain(std::iter::once(' ')) {
        if c.is_ascii_digit() {
            run.push(c);
        } else {
            if run.len() == 4 {
                if let Ok(y) = run.parse::<i32>() {
                    if (1000..=2100).contains(&y) {
                        found = Some(y);
                    }
                }
            }
            run.clear();
        }
    }
    found
}

/// «Banks, Iain M.» → «Iain M. Banks».
fn natural_name(s: &str) -> Option<String> {
    match s.split_once(',') {
        Some((last, first)) if !first.trim().is_empty() => {
            clean(&format!("{} {}", first.trim(), last.trim()))
        }
        _ => clean(s.trim_end_matches(',')),
    }
}
