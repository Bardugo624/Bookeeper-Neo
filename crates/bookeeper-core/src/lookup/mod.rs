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
pub mod merge;
pub mod openlibrary;
pub mod routing;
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

// Children (loc, sbn) reach it as `super::isbn10_from_13`.
use merge::isbn10_from_13;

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
    /// Every source: Google Books, SBN, Open Library, Library of Congress, DNB, BnF, BNE and
    /// Anna's Archive. Which are asked, and in which order they are listed, depends on the ISBN.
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
            Arc::new(Dnb::new(http.clone())),
            Arc::new(Bnf::new(http.clone())),
            Arc::new(Bne::new(http.clone())),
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

        let sources: Vec<routing::Source> = self
            .providers
            .iter()
            .map(|p| routing::Source {
                name: p.name(),
                regions: routing::effective_regions(p.name(), p.regions()),
            })
            .collect();

        // First round: general sources and the library of the prefix. The others only when
        // that gave no title.
        let mut asked = routing::first_round(isbn_13, &sources);
        let mut answers: Vec<(usize, SourceStatus, Option<Metadata>)> =
            self.ask(isbn_13, &asked).await;
        let has_title = |answers: &[(usize, SourceStatus, Option<Metadata>)]| {
            merge_answers(isbn_13, &sources, answers).is_some()
        };
        if !has_title(&answers) {
            let second = routing::second_round(isbn_13, &sources);
            answers.extend(self.ask(isbn_13, &second).await);
            asked.extend(second);
        }

        let merged = merge_answers(isbn_13, &sources, &answers);
        // Anna's Archive is never listed and never decides a "not found".
        let mut providers = Vec::new();
        let mut all_settled = true;
        for i in routing::report_order(isbn_13, &sources, &asked) {
            if sources[i].name == HIDDEN_PROVIDER {
                continue;
            }
            let status = answers
                .iter()
                .find(|(j, _, _)| *j == i)
                .map_or(SourceStatus::Error, |(_, s, _)| *s);
            all_settled &= status.settled();
            providers.push(ProviderStatus {
                id: sources[i].name.to_string(),
                status,
            });
        }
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

    /// Asks the given providers (indices) in parallel; answers come back in the same order.
    async fn ask(
        &self,
        isbn_13: &str,
        which: &[usize],
    ) -> Vec<(usize, SourceStatus, Option<Metadata>)> {
        let mut tasks = Vec::with_capacity(which.len());
        for &i in which {
            let p = Arc::clone(&self.providers[i]);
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
        let mut out = Vec::with_capacity(which.len());
        for (&i, t) in which.iter().zip(tasks) {
            let (status, m) = t.await.unwrap_or((SourceStatus::Error, None));
            out.push((i, status, m));
        }
        out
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

/// Merges the answers in service order (`answers` may be in two rounds).
fn merge_answers(
    isbn_13: &str,
    sources: &[routing::Source],
    answers: &[(usize, SourceStatus, Option<Metadata>)],
) -> Option<Metadata> {
    let mut inputs: Vec<(usize, merge::Input)> = answers
        .iter()
        .filter_map(|(i, _, m)| {
            m.as_ref().map(|m| {
                (
                    *i,
                    merge::Input {
                        name: sources[*i].name,
                        rank: routing::rank(isbn_13, &sources[*i]),
                        meta: m.clone(),
                    },
                )
            })
        })
        .collect();
    inputs.sort_by_key(|(i, _)| *i);
    merge::merge(isbn_13, inputs.into_iter().map(|(_, m)| m).collect())
}
