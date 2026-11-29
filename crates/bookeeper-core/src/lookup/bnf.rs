//! Bibliothèque nationale de France (SRU, Dublin Core).

use super::marc::{fetch, find, sru_document, year_in, Node};
use super::text::{lang_639_1, natural_name, pages_from, role_after_stop};
use super::{Metadata, Provider, ProviderError};

const DEFAULT_BASE: &str = "https://catalogue.bnf.fr";

pub struct Bnf {
    http: reqwest::Client,
    base_url: String,
}

impl Bnf {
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

#[async_trait::async_trait]
impl Provider for Bnf {
    fn name(&self) -> &'static str {
        "bnf"
    }

    async fn lookup(&self, isbn_13: &str) -> Result<Option<Metadata>, ProviderError> {
        let url = format!("{}/api/SRU", self.base_url);
        let query = format!("bib.ean adj \"{isbn_13}\"");
        let params = [
            ("version", "1.2"),
            ("operation", "searchRetrieve"),
            ("query", query.as_str()),
            ("recordSchema", "dublincore"),
            ("maximumRecords", "1"),
        ];
        match fetch(&self.http, "bnf", &url, &params).await? {
            Some(body) => parse(&body, isbn_13),
            None => Ok(None),
        }
    }

    fn regions(&self) -> &'static [&'static str] {
        &["9782", "97910"]
    }
}

fn values(dc: &Node, name: &str) -> Vec<String> {
    dc.kids(name).filter_map(Node::text_of).collect()
}

/// «Saint-Exupéry, Antoine de (1900-1944). Auteur du texte» → the role after the dates (or after the full stop when there are none).
fn role_of(creator: &str) -> Option<&str> {
    let Some((_, after)) = creator.rsplit_once(')') else {
        // No dates: the role follows the name after a full stop.
        return role_after_stop(creator);
    };
    let role = after.trim_matches(|c: char| c == '.' || c.is_whitespace());
    (!role.is_empty()).then_some(role)
}

/// Pure: SRU response body to result. `None` when the search found no record.
pub fn parse(body: &str, isbn_13: &str) -> Result<Option<Metadata>, ProviderError> {
    let doc = sru_document(body, "bnf")?;
    let Some(dc) = find(&doc, "dc") else {
        return Ok(None);
    };

    let (title, subtitle) = match values(dc, "title").first() {
        Some(raw) => {
            let head = raw.split(" / ").next().unwrap_or(raw);
            match head.split_once(" : ") {
                Some((t, s)) => (Some(t.trim().to_string()), Some(s.trim().to_string())),
                None => (Some(head.trim().to_string()), None),
            }
        }
        None => (None, None),
    };
    let title = title.filter(|t| !t.is_empty());
    let subtitle = subtitle.filter(|s| !s.is_empty());

    let creators = values(dc, "creator");
    let any_role = creators.iter().any(|c| role_of(c).is_some());
    let mut authors: Vec<String> = Vec::new();
    for c in &creators {
        let wanted = !any_role || role_of(c).is_some_and(|r| r.contains("Auteur du texte"));
        if !wanted {
            continue;
        }
        if let Some(name) = natural_name(c) {
            if !authors.contains(&name) {
                authors.push(name);
            }
        }
    }

    let publisher = values(dc, "publisher").first().and_then(|p| {
        let name = p.split(" (").next().unwrap_or(p).trim();
        (!name.is_empty()).then(|| name.to_string())
    });
    let published_year = values(dc, "date").iter().find_map(|d| year_in(d));
    let page_count = values(dc, "format").iter().find_map(|f| pages_from(f));
    let language = values(dc, "language").iter().find_map(|l| lang_639_1(l));
    let series = values(dc, "description").iter().find_map(|d| {
        let rest = d.strip_prefix("Collection :")?;
        let name = rest.split(" ; ").next().unwrap_or(rest).trim();
        (!name.is_empty()).then(|| name.to_string())
    });

    if title.is_none() {
        return Ok(None);
    }
    Ok(Some(Metadata {
        title,
        subtitle,
        authors,
        publisher,
        published_year,
        page_count,
        language,
        series,
        isbn_13: Some(isbn_13.to_string()),
        sources: vec!["bnf".to_string()],
        ..Metadata::default()
    }))
}
