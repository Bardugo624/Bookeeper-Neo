//! Biblioteca Nacional de España (SRU, MARC21).

use super::marc::{fetch, parse_marc};
use super::{Metadata, Provider, ProviderError};

const DEFAULT_BASE: &str = "https://catalogo.bne.es";

pub struct Bne {
    http: reqwest::Client,
    base_url: String,
}

impl Bne {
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
    parse_marc(body, isbn_13, "bne")
}

#[async_trait::async_trait]
impl Provider for Bne {
    fn name(&self) -> &'static str {
        "bne"
    }

    async fn lookup(&self, isbn_13: &str) -> Result<Option<Metadata>, ProviderError> {
        let url = format!("{}/view/sru/34BNE_INST", self.base_url);
        let query = format!("alma.isbn={isbn_13}");
        let params = [
            ("version", "1.2"),
            ("operation", "searchRetrieve"),
            ("query", query.as_str()),
            ("maximumRecords", "1"),
        ];
        match fetch(&self.http, "bne", &url, &params).await? {
            Some(body) => parse(&body, isbn_13),
            None => Ok(None),
        }
    }

    fn regions(&self) -> &'static [&'static str] {
        &["97884"]
    }
}
