//! ISBN metadata lookup across external providers.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Serialize;
use utoipa::ToSchema;

pub mod annas;
pub mod bne;
pub mod bnf;
pub mod dnb;
pub mod google;
pub mod loc;
mod marc;
pub mod openlibrary;
pub mod sbn;
mod text;

pub use annas::AnnasArchive;
pub use bne::Bne;
pub use bnf::Bnf;
pub use dnb::Dnb;
pub use google::GoogleBooks;
pub use loc::LibraryOfCongress;
pub use openlibrary::OpenLibrary;
pub use sbn::Sbn;

#[derive(Debug, Clone, Default, PartialEq, Serialize, ToSchema)]
pub struct Metadata {
    pub title: Option<String>,
    pub subtitle: Option<String>,
    pub authors: Vec<String>,
    pub publisher: Option<String>,
    pub published_year: Option<i32>,
    pub page_count: Option<i32>,
    pub language: Option<String>,
    pub description: Option<String>,
    pub genre: Option<String>,
    pub isbn_13: Option<String>,
    pub isbn_10: Option<String>,
    /// https URLs, most authoritative first.
    pub cover_candidates: Vec<String>,
    /// Providers that contributed at least one field.
    pub sources: Vec<String>,
    pub series: Option<String>,
    /// Dewey class, e.g. «823.914».
    pub dewey: Option<String>,
    /// At most 8.
    pub subjects: Vec<String>,
    /// Field name → id of the source that gave it.
    pub field_sources: BTreeMap<String, String>,
    /// Values of other sources that differ from the chosen one.
    pub alternatives: Vec<FieldAlternative>,
}

/// A value for `field` offered by `source` that was not chosen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct FieldAlternative {
    pub field: String,
    pub value: String,
    pub source: String,
}

/// Failure of a provider (network, unexpected format).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderError(pub String);

impl std::fmt::Display for ProviderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ProviderError {}

const RATE_LIMITED_PREFIX: &str = "rate_limited: ";

impl ProviderError {
    /// The provider answered 429 (or equivalent).
    pub fn rate_limited(provider: &str) -> Self {
        ProviderError(format!("{RATE_LIMITED_PREFIX}{provider}: status 429"))
    }

    pub fn is_rate_limited(&self) -> bool {
        self.0.starts_with(RATE_LIMITED_PREFIX)
    }
}

/// Outcome of one source, as exposed by the report.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SourceStatus {
    Found,
    Empty,
    Error,
    Timeout,
    RateLimited,
    NotConfigured,
    /// Still being asked; not an answer.
    Pending,
}

impl SourceStatus {
    /// The source answered (or has nothing to answer with): a "not found" is reliable.
    fn settled(self) -> bool {
        matches!(self, Self::Found | Self::Empty | Self::NotConfigured)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct ProviderStatus {
    pub id: String,
    pub status: SourceStatus,
}

/// Merged metadata plus the status of each visible source.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct LookupReport {
    pub metadata: Option<Metadata>,
    pub providers: Vec<ProviderStatus>,
}

/// Anna's Archive works but is never listed.
const HIDDEN_PROVIDER: &str = "annas-archive";

#[async_trait::async_trait]
pub trait Provider: Send + Sync {
    /// "google-books" | "sbn" | "open-library" | "loc" | "annas-archive"
    fn name(&self) -> &'static str;
    /// `Ok(None)` = no result. `Err` = provider failure.
    async fn lookup(&self, isbn_13: &str) -> Result<Option<Metadata>, ProviderError>;
    /// `false` when the provider lacks required configuration (never called then).
    fn configured(&self) -> bool {
        true
    }
    /// ISBN-13 prefixes this provider is the national library for; empty = all ISBNs.
    fn regions(&self) -> &'static [&'static str] {
        &[]
    }
}

const PROVIDER_TIMEOUT: Duration = Duration::from_secs(8);
const POSITIVE_TTL: i64 = 30 * 24 * 3600;
const NEGATIVE_TTL: i64 = 24 * 3600;
const MAX_CACHE: usize = 5_000;

struct CacheEntry {
    value: Option<Metadata>,
    providers: Vec<ProviderStatus>,
    expires_at: i64,
    stored_at: i64,
    seq: u64,
}

#[derive(Default)]
struct Cache {
    map: HashMap<String, CacheEntry>,
    seq: u64,
}

pub struct LookupService {
    providers: Vec<Arc<dyn Provider>>,
    cache: Mutex<Cache>,
    timeout: Duration,
}

impl LookupService {
    /// Google Books, SBN, Open Library, Library of Congress, Anna's Archive, in this order.
    pub fn new(http: reqwest::Client) -> Self {
        Self::with_google_key(http, None)
    }

    /// Same as [`new`](Self::new); Google Books is called only with a key.
    pub fn with_google_key(http: reqwest::Client, google_key: Option<String>) -> Self {
        Self::with_providers(vec![
            Arc::new(GoogleBooks::new(http.clone()).with_key(google_key)),
            Arc::new(Sbn::new(http.clone())),
            Arc::new(OpenLibrary::new(http.clone())),
            Arc::new(LibraryOfCongress::new(http.clone())),
            Arc::new(AnnasArchive::new(http)),
        ])
    }

    pub fn with_providers(providers: Vec<Arc<dyn Provider>>) -> Self {
        Self {
            providers,
            cache: Mutex::new(Cache::default()),
            timeout: PROVIDER_TIMEOUT,
        }
    }

    /// Overrides the per-provider time limit (8 s by default).
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    pub fn provider_names(&self) -> Vec<&'static str> {
        self.providers.iter().map(|p| p.name()).collect()
    }

    /// Number of cached ISBNs (positive and negative).
    pub fn cache_len(&self) -> usize {
        self.cache.lock().map(|c| c.map.len()).unwrap_or(0)
    }

    /// Merged metadata for the ISBN.
    pub async fn lookup(&self, isbn_13: &str, fresh: bool, now: i64) -> Option<Metadata> {
        self.lookup_report(isbn_13, fresh, now).await.metadata
    }

    /// Merged metadata and the status of each visible source.
    pub async fn lookup_report(&self, isbn_13: &str, fresh: bool, now: i64) -> LookupReport {
        if !fresh {
            if let Ok(cache) = self.cache.lock() {
                if let Some(e) = cache.map.get(isbn_13) {
                    if e.expires_at > now {
                        return LookupReport {
                            metadata: e.value.clone(),
                            providers: e.providers.clone(),
                        };
                    }
                }
            }
        }

        let mut tasks = Vec::with_capacity(self.providers.len());
        for p in &self.providers {
            let p = Arc::clone(p);
            let isbn = isbn_13.to_string();
            let limit = self.timeout;
            tasks.push(tokio::spawn(async move {
                if !p.configured() {
                    return (SourceStatus::NotConfigured, None);
                }
                match tokio::time::timeout(limit, p.lookup(&isbn)).await {
                    Ok(Ok(Some(m))) => (SourceStatus::Found, Some(m)),
                    Ok(Ok(None)) => (SourceStatus::Empty, None),
                    Ok(Err(e)) => {
                        tracing::debug!(provider = p.name(), "lookup failed");
                        let st = if e.is_rate_limited() {
                            SourceStatus::RateLimited
                        } else {
                            SourceStatus::Error
                        };
                        (st, None)
                    }
                    Err(_) => {
                        tracing::debug!(provider = p.name(), "lookup timed out");
                        (SourceStatus::Timeout, None)
                    }
                }
            }));
        }
        let mut results: Vec<(&'static str, Metadata)> = Vec::new();
        let mut providers = Vec::new();
        let mut all_settled = true;
        for (p, t) in self.providers.iter().zip(tasks) {
            let (status, m) = t.await.unwrap_or((SourceStatus::Error, None));
            if let Some(m) = m {
                results.push((p.name(), m));
            }
            // The hidden source counts too: a failure there is not a "not found".
            all_settled &= status.settled();
            if p.name() != HIDDEN_PROVIDER {
                providers.push(ProviderStatus {
                    id: p.name().to_string(),
                    status,
                });
            }
        }

        // Contract order, whatever the merge order is.
        const ORDER: [&str; 4] = ["sbn", "google-books", "open-library", "loc"];
        providers.sort_by_key(|s| ORDER.iter().position(|n| *n == s.id).unwrap_or(ORDER.len()));
        let merged = merge(isbn_13, results);
        if merged.is_some() {
            self.store(isbn_13, merged.clone(), &providers, now, POSITIVE_TTL);
        } else if all_settled {
            self.store(isbn_13, None, &providers, now, NEGATIVE_TTL);
        }
        LookupReport {
            metadata: merged,
            providers,
        }
    }

    fn store(
        &self,
        isbn: &str,
        value: Option<Metadata>,
        providers: &[ProviderStatus],
        now: i64,
        ttl: i64,
    ) {
        let Ok(mut c) = self.cache.lock() else { return };
        if !c.map.contains_key(isbn) && c.map.len() >= MAX_CACHE {
            c.map.retain(|_, e| e.expires_at > now);
            while c.map.len() >= MAX_CACHE {
                let oldest = c
                    .map
                    .iter()
                    .min_by_key(|(_, e)| (e.stored_at, e.seq))
                    .map(|(k, _)| k.clone());
                match oldest {
                    Some(k) => c.map.remove(&k),
                    None => break,
                };
            }
        }
        c.seq += 1;
        let seq = c.seq;
        c.map.insert(
            isbn.to_string(),
            CacheEntry {
                value,
                providers: providers.to_vec(),
                expires_at: now + ttl,
                stored_at: now,
                seq,
            },
        );
    }
}

fn nonempty(s: &Option<String>) -> bool {
    s.as_deref().is_some_and(|v| !v.trim().is_empty())
}

fn isbn10_from_13(isbn13: &str) -> Option<String> {
    if isbn13.len() != 13
        || !isbn13.starts_with("978")
        || !isbn13.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let body = &isbn13[3..12];
    let sum: u32 = body
        .bytes()
        .enumerate()
        .map(|(i, b)| u32::from(b - b'0') * (10 - i as u32))
        .sum();
    let check = (11 - sum % 11) % 11;
    let c = if check == 10 {
        'X'
    } else {
        char::from_digit(check, 10)?
    };
    Some(format!("{body}{c}"))
}

/// `results` are in provider order.
fn merge(isbn_13: &str, results: Vec<(&'static str, Metadata)>) -> Option<Metadata> {
    let mut out = Metadata::default();
    let mut sources = Vec::new();
    for (name, m) in results {
        let mut contributed = false;
        macro_rules! scalar {
            ($f:ident) => {
                if out.$f.is_none() && nonempty(&m.$f) {
                    out.$f = m.$f.clone();
                    contributed = true;
                }
            };
        }
        scalar!(title);
        scalar!(subtitle);
        scalar!(publisher);
        scalar!(language);
        scalar!(description);
        scalar!(genre);
        scalar!(isbn_10);
        if out.published_year.is_none() && m.published_year.is_some_and(|v| v != 0) {
            out.published_year = m.published_year;
            contributed = true;
        }
        if out.page_count.is_none() && m.page_count.is_some_and(|v| v != 0) {
            out.page_count = m.page_count;
            contributed = true;
        }
        if out.authors.is_empty() && m.authors.iter().any(|a| !a.trim().is_empty()) {
            out.authors = m.authors.clone();
            contributed = true;
        }
        for url in &m.cover_candidates {
            if url.starts_with("https://") && !out.cover_candidates.contains(url) {
                out.cover_candidates.push(url.clone());
                contributed = true;
            }
        }
        if contributed {
            sources.push(name.to_string());
        }
    }
    out.title.as_ref()?;
    out.isbn_13 = Some(isbn_13.to_string());
    if out.isbn_10.is_none() {
        out.isbn_10 = isbn10_from_13(isbn_13);
    }
    out.sources = sources;
    Some(out)
}
