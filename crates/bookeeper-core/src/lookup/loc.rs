//! Library of Congress provider (SRU, MODS).
//!
//! Queries `{base}/sru/lcdb?...query=bath.isbn={isbn}&recordSchema=mods`, first with the
//! ISBN-13 and, when that finds nothing, with the ISBN-10.

use super::text::{decode_entities, read_limited};
use super::{isbn10_from_13, Metadata, Provider, ProviderError};

const DEFAULT_BASE: &str = "https://lx2.loc.gov";
const MAX_BODY: usize = 1 << 20;

pub struct LibraryOfCongress {
    http: reqwest::Client,
    base_url: String,
}

impl LibraryOfCongress {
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

    async fn fetch(&self, isbn: &str) -> Result<Option<String>, ProviderError> {
        let url = format!("{}/sru/lcdb", self.base_url);
        let query = format!("bath.isbn={isbn}");
        let resp = self
            .http
            .get(&url)
            .query(&[
                ("version", "1.1"),
                ("operation", "searchRetrieve"),
                ("query", query.as_str()),
                ("maximumRecords", "1"),
                ("recordSchema", "mods"),
            ])
            .header("Accept", "application/xml")
            .send()
            .await
            .map_err(|e| ProviderError(format!("loc: request: {e}")))?;
        let status = resp.status();
        if status.as_u16() == 429 || status.is_server_error() {
            return Err(ProviderError(format!("loc: status {status}")));
        }
        if !status.is_success() {
            return Ok(None);
        }
        read_limited(resp, MAX_BODY)
            .await
            .map(Some)
            .map_err(|e| ProviderError(format!("loc: {e}")))
    }
}

#[async_trait::async_trait]
impl Provider for LibraryOfCongress {
    fn name(&self) -> &'static str {
        "loc"
    }

    async fn lookup(&self, isbn_13: &str) -> Result<Option<Metadata>, ProviderError> {
        let mut candidates = vec![isbn_13.to_string()];
        candidates.extend(isbn10_from_13(isbn_13));
        for isbn in candidates {
            let Some(body) = self.fetch(&isbn).await? else {
                continue;
            };
            if let Some(m) = parse(&body, isbn_13)? {
                return Ok(Some(m));
            }
        }
        Ok(None)
    }
}

// --- minimal XML tree -------------------------------------------------------------------

#[derive(Debug, Default)]
struct Node {
    name: String,
    attrs: Vec<(String, String)>,
    text: String,
    children: Vec<Node>,
}

impl Node {
    fn attr(&self, key: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
    fn kids<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Node> {
        self.children.iter().filter(move |c| c.name == name)
    }
    fn kid<'a>(&'a self, name: &'a str) -> Option<&'a Node> {
        self.kids(name).next()
    }
    fn text_of(&self) -> Option<String> {
        let t = decode_entities(self.text.trim());
        let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
        (!t.is_empty()).then_some(t)
    }
}

fn local(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

fn parse_attrs(s: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = s.trim();
    while let Some(eq) = rest.find('=') {
        let key = local(rest[..eq].trim()).to_string();
        let after = rest[eq + 1..].trim_start();
        let Some(q) = after.chars().next().filter(|c| *c == '"' || *c == '\'') else {
            break;
        };
        let Some(end) = after[1..].find(q) else { break };
        out.push((key, decode_entities(&after[1..1 + end])));
        rest = after[end + 2..].trim_start();
    }
    out
}

/// Parses the document into a tree; fails on mismatched or unterminated tags.
fn parse_xml(s: &str) -> Result<Node, String> {
    let mut stack = vec![Node::default()];
    let mut rest = s;
    while let Some(i) = rest.find('<') {
        if let Some(top) = stack.last_mut() {
            top.text.push_str(&rest[..i]);
        }
        rest = &rest[i..];
        if let Some(r) = rest.strip_prefix("<!--") {
            let e = r.find("-->").ok_or("unterminated comment")?;
            rest = &r[e + 3..];
        } else if let Some(r) = rest.strip_prefix("<![CDATA[") {
            let e = r.find("]]>").ok_or("unterminated CDATA")?;
            let escaped = r[..e].replace('&', "&amp;");
            stack
                .last_mut()
                .ok_or("empty stack")?
                .text
                .push_str(&escaped);
            rest = &r[e + 3..];
        } else if rest.starts_with("<?") || rest.starts_with("<!") {
            let e = rest.find('>').ok_or("unterminated declaration")?;
            rest = &rest[e + 1..];
        } else {
            let e = rest.find('>').ok_or("unterminated tag")?;
            let inner = &rest[1..e];
            rest = &rest[e + 1..];
            if let Some(name) = inner.strip_prefix('/') {
                let node = stack.pop().ok_or("unbalanced tags")?;
                if stack.is_empty() || node.name != local(name.trim()) {
                    return Err("mismatched closing tag".into());
                }
                stack
                    .last_mut()
                    .ok_or("unbalanced tags")?
                    .children
                    .push(node);
            } else {
                let self_closing = inner.ends_with('/');
                let inner = inner.trim_end_matches('/');
                let (name, attrs) = match inner.split_once(char::is_whitespace) {
                    Some((n, a)) => (n, parse_attrs(a)),
                    None => (inner, Vec::new()),
                };
                let node = Node {
                    name: local(name).to_string(),
                    attrs,
                    ..Node::default()
                };
                if self_closing {
                    stack.last_mut().ok_or("empty stack")?.children.push(node);
                } else {
                    stack.push(node);
                }
            }
        }
    }
    if stack.len() != 1 {
        return Err("unterminated element".into());
    }
    stack.pop().ok_or_else(|| "empty document".into())
}

fn find<'a>(node: &'a Node, name: &str) -> Option<&'a Node> {
    if node.name == name {
        return Some(node);
    }
    node.children.iter().find_map(|c| find(c, name))
}

// --- MODS --------------------------------------------------------------------------------

/// Pure: SRU response body to result. `None` when the search found no record.
pub fn parse(body: &str, isbn_13: &str) -> Result<Option<Metadata>, ProviderError> {
    let doc = parse_xml(body).map_err(|e| ProviderError(format!("loc: decode: {e}")))?;
    if let Some(diag) = find(&doc, "diagnostics").and_then(|d| find(d, "diagnostic")) {
        let msg = find(diag, "message").and_then(Node::text_of);
        return Err(ProviderError(match msg {
            Some(m) => format!("loc: diagnostic: {m}"),
            None => "loc: diagnostic".to_string(),
        }));
    }
    let Some(mods) = find(&doc, "mods") else {
        return Ok(None);
    };

    let title_info = mods
        .kids("titleInfo")
        .find(|t| t.attr("type").is_none())
        .or_else(|| mods.kid("titleInfo"));
    let title = title_info.and_then(|t| {
        let main = t.kid("title")?.text_of()?;
        Some(match t.kid("nonSort").and_then(Node::text_of) {
            Some(ns) => format!("{ns} {main}"),
            None => main,
        })
    });
    let subtitle = title_info
        .and_then(|t| t.kid("subTitle"))
        .and_then(Node::text_of)
        .map(|s| s.trim_end_matches([' ', '/', ':', ';']).to_string())
        .filter(|s| !s.is_empty());
    let title = title.map(|t| t.trim_end_matches([' ', '/', ':', ';', '.']).to_string());

    let authors: Vec<String> = mods
        .kids("name")
        .filter(|n| is_author(n))
        .filter_map(|n| {
            let part = n.kids("namePart").find(|p| p.attr("type").is_none())?;
            natural_name(&part.text_of()?)
        })
        .collect();

    let origin: Vec<&Node> = mods.kids("originInfo").collect();
    let publisher = origin.iter().find_map(|o| {
        o.kid("publisher").and_then(Node::text_of).or_else(|| {
            o.kid("agent")
                .and_then(|a| a.kid("namePart"))
                .and_then(Node::text_of)
        })
    });
    let publisher = publisher.map(|p| p.trim_end_matches([' ', ',', ';', ':']).to_string());
    let published_year = origin.iter().find_map(|o| {
        o.kids("dateIssued")
            .chain(o.kids("copyrightDate"))
            .find_map(|d| d.text_of().and_then(|t| year_in(&t)))
    });

    let page_count = mods
        .kids("physicalDescription")
        .find_map(|p| p.kid("extent").and_then(Node::text_of))
        .and_then(|e| pages(&e));

    let language = mods
        .kids("language")
        .flat_map(|l| l.kids("languageTerm"))
        .filter(|t| t.attr("type") == Some("code"))
        .find_map(|t| t.text_of().and_then(|c| iso639_1(&c)))
        .map(str::to_string);

    let isbn_10 = mods
        .kids("identifier")
        .filter(|i| i.attr("type") == Some("isbn"))
        .filter_map(Node::text_of)
        .map(|s| s.replace('-', "").to_uppercase())
        .find(|s| s.len() == 10);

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
        isbn_13: Some(isbn_13.to_string()),
        isbn_10,
        sources: vec!["loc".to_string()],
        ..Metadata::default()
    }))
}

/// Names without a role, or with the role author/creator.
fn is_author(name: &Node) -> bool {
    let roles: Vec<String> = name
        .kids("role")
        .flat_map(|r| r.kids("roleTerm"))
        .filter_map(Node::text_of)
        .map(|r| r.trim_end_matches('.').to_lowercase())
        .collect();
    roles.is_empty()
        || roles
            .iter()
            .any(|r| r == "author" || r == "creator" || r == "aut" || r == "cre")
}

/// «Austen, Jane, 1775-1817.» → «Jane Austen»; «Penguin Books» stays as it is.
fn natural_name(s: &str) -> Option<String> {
    let s = s.trim().trim_end_matches([',', ' ']);
    let s = strip_full_stop(s);
    let mut parts = s.split(',').map(str::trim);
    let last = parts.next().unwrap_or("");
    let first = parts
        .next()
        .filter(|f| !f.is_empty() && !f.starts_with(|c: char| c.is_ascii_digit()));
    let out = match first {
        // Anything after the second comma (dates, titles) is not part of the name.
        Some(first) => format!("{} {last}", strip_full_stop(first)),
        None => s.split(',').next().unwrap_or("").trim().to_string(),
    };
    let out = strip_full_stop(out.trim_end_matches([',', ' ']));
    (!out.is_empty()).then(|| out.to_string())
}

/// Drops a closing full stop, but keeps the dot of a final initial («Iain M.»).
fn strip_full_stop(s: &str) -> &str {
    let t = s.trim_end();
    match t.strip_suffix('.') {
        Some(head) => {
            let word = head.rsplit(' ').next().unwrap_or("");
            // A lone letter or «J.R.R» is an initial: it keeps its dot.
            if word.chars().count() > 1 && !word.contains('.') {
                head
            } else {
                t
            }
        }
        None => t,
    }
}

/// First run of exactly four digits in 1000..=2100.
fn year_in(s: &str) -> Option<i32> {
    let mut run = String::new();
    for c in s.chars().chain(std::iter::once(' ')) {
        if c.is_ascii_digit() {
            run.push(c);
        } else {
            if run.len() == 4 {
                if let Ok(y) = run.parse::<i32>() {
                    if (1000..=2100).contains(&y) {
                        return Some(y);
                    }
                }
            }
            run.clear();
        }
    }
    None
}

/// «xlii, 435 p. ; 20 cm.» → 435: the number right before the first « p».
fn pages(extent: &str) -> Option<i32> {
    let bytes = extent.as_bytes();
    let mut search = 0;
    while let Some(off) = extent[search..].find('p') {
        let at = search + off;
        search = at + 1;
        let after_ok = bytes.get(at + 1).is_none_or(|b| !b.is_ascii_alphabetic())
            || extent[at..].starts_with("pages");
        if !after_ok {
            continue;
        }
        let head = extent[..at].trim_end();
        let num: String = head
            .chars()
            .rev()
            .take_while(char::is_ascii_digit)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        if let Ok(n) = num.parse::<i32>() {
            if n > 0 {
                return Some(n);
            }
        }
    }
    None
}

fn iso639_1(code: &str) -> Option<&'static str> {
    Some(match code.trim().to_ascii_lowercase().as_str() {
        "eng" => "en",
        "ita" => "it",
        "fre" | "fra" => "fr",
        "ger" | "deu" => "de",
        "spa" => "es",
        "por" => "pt",
        "lat" => "la",
        "dut" | "nld" => "nl",
        "rus" => "ru",
        "chi" | "zho" => "zh",
        "jpn" => "ja",
        "kor" => "ko",
        "ara" => "ar",
        "heb" => "he",
        "gre" | "ell" => "el",
        "swe" => "sv",
        "dan" => "da",
        "nor" => "no",
        "fin" => "fi",
        "pol" => "pl",
        "cze" | "ces" => "cs",
        "hun" => "hu",
        "tur" => "tr",
        "cat" => "ca",
        "rum" | "ron" => "ro",
        "hin" => "hi",
        "ukr" => "uk",
        "wel" | "cym" => "cy",
        "gle" => "ga",
        "hrv" => "hr",
        "srp" => "sr",
        "slv" => "sl",
        "slo" | "slk" => "sk",
        "bul" => "bg",
        "lit" => "lt",
        "lav" => "lv",
        "est" => "et",
        "ice" | "isl" => "is",
        _ => return None,
    })
}
