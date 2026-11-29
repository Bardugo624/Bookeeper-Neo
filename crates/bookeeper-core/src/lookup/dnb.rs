//! Deutsche Nationalbibliothek (SRU, MARC21-xml).

use super::marc::{fetch, parse_marc};
use super::{Metadata, Provider, ProviderError};

const DEFAULT_BASE: &str = "https://services.dnb.de";

pub struct Dnb {
    http: reqwest::Client,
    base_url: String,
}

impl Dnb {
    pub fn new(http: reqwest::Client) -> Self {
        Self::with_base_url(http, DEFAULT_BASE)
    }

    /// Same provider, different base address (for tests).
    pub fn with_base_url(http: reqwest::Client, base_url: &str) -> Self {
        Self {
            http,
            base_url: base_url.trim_end_matches('/').to_string(),
        }
    }
}

/// Pure: SRU response body to result. `None` when the search found no record.
pub fn parse(body: &str, isbn_13: &str) -> Result<Option<Metadata>, ProviderError> {
    parse_marc(body, isbn_13, "dnb")
}

#[async_trait::async_trait]
impl Provider for Dnb {
    fn name(&self) -> &'static str {
        "dnb"
    }

    async fn lookup(&self, isbn_13: &str) -> Result<Option<Metadata>, ProviderError> {
        let url = format!("{}/sru/dnb", self.base_url);
        let query = format!("num={isbn_13}");
        let params = [
            ("version", "1.1"),
            ("operation", "searchRetrieve"),
            ("query", query.as_str()),
            ("recordSchema", "MARC21-xml"),
            ("maximumRecords", "1"),
        ];
        match fetch(&self.http, "dnb", &url, &params).await? {
            Some(body) => parse(&body, isbn_13),
            None => Ok(None),
        }
    }

    fn regions(&self) -> &'static [&'static str] {
        &["9783"]
    }
}
