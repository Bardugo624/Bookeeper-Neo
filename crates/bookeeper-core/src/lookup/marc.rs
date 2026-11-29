//! Shared pieces of the SRU sources: a small XML tree, the fetch, and the MARC21 reader
//! used by `dnb` and `bne`.

use super::text::{
    decode_entities, lang_639_1, natural_name, pages_from, read_limited, strip_nonsorting,
};
use super::{Metadata, ProviderError};

const MAX_BODY: usize = 2 << 20;
/// Deeper elements are an error: the tree stays shallow, so walking it cannot overflow the stack.
pub(super) const MAX_DEPTH: usize = 64;

// --- fetch ---------------------------------------------------------------------------------

/// GET `url` with `params`; 429 → rate limited, 5xx and network errors → error,
/// other non-success statuses → `Ok(None)`.
pub(super) async fn fetch(
    http: &reqwest::Client,
    provider: &str,
    url: &str,
    params: &[(&str, &str)],
) -> Result<Option<String>, ProviderError> {
    let resp = http
        .get(url)
        .query(params)
        .header("Accept", "application/xml")
        .send()
        .await
        .map_err(|e| ProviderError(format!("{provider}: request: {e}")))?;
    let status = resp.status();
    if status.as_u16() == 429 {
        return Err(ProviderError::rate_limited(provider));
    }
    if status.is_server_error() {
        return Err(ProviderError(format!("{provider}: status {status}")));
    }
    if !status.is_success() {
        return Ok(None);
    }
    read_limited(resp, MAX_BODY)
        .await
        .map(Some)
        .map_err(|e| ProviderError(format!("{provider}: {e}")))
}

// --- minimal XML tree ------------------------------------------------------------------------

#[derive(Debug, Default)]
pub(super) struct Node {
    pub name: String,
    attrs: Vec<(String, String)>,
    text: String,
    pub children: Vec<Node>,
}

impl Node {
    pub fn attr(&self, key: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    pub fn kids<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Node> {
        self.children.iter().filter(move |c| c.name == name)
    }

    /// Entities decoded, non-sorting marks removed, whitespace collapsed; `None` if empty.
    pub fn text_of(&self) -> Option<String> {
        let t = strip_nonsorting(&decode_entities(&self.text));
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
pub(super) fn parse_xml(s: &str) -> Result<Node, String> {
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
                    if stack.len() > MAX_DEPTH {
                        return Err("XML nested too deeply".into());
                    }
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

pub(super) fn find<'a>(node: &'a Node, name: &str) -> Option<&'a Node> {
    find_where(node, &|n| n.name == name)
}

fn find_where<'a>(node: &'a Node, pred: &dyn Fn(&Node) -> bool) -> Option<&'a Node> {
    if pred(node) {
        return Some(node);
    }
    node.children.iter().find_map(|c| find_where(c, pred))
}

/// Reads an SRU response: an SRU diagnostic or an unreadable body is an error; otherwise the
/// document root.
pub(super) fn sru_document(body: &str, provider: &str) -> Result<Node, ProviderError> {
    let doc = parse_xml(body).map_err(|e| ProviderError(format!("{provider}: decode: {e}")))?;
    if let Some(diag) = find(&doc, "diagnostics").or_else(|| find(&doc, "diagnostic")) {
        let msg = find(diag, "message")
            .or_else(|| find(diag, "details"))
            .and_then(Node::text_of);
        return Err(ProviderError(match msg {
            Some(m) => format!("{provider}: diagnostic: {m}"),
            None => format!("{provider}: diagnostic"),
        }));
    }
    if find(&doc, "searchRetrieveResponse").is_none() {
        return Err(ProviderError(format!(
            "{provider}: decode: not an SRU response"
        )));
    }
    Ok(doc)
}

// --- shared text rules --------------------------------------------------------------------

/// First run of exactly four digits.
pub(super) fn year_in(s: &str) -> Option<i32> {
    let mut run = String::new();
    for c in s.chars().chain(std::iter::once(' ')) {
        if c.is_ascii_digit() {
            run.push(c);
        } else {
            if run.len() == 4 {
                return run.parse().ok();
            }
            run.clear();
        }
    }
    None
}

fn trim_isbd(s: &str) -> String {
    s.trim_matches(|c: char| c.is_whitespace() || matches!(c, '/' | ':' | ';' | ',' | '='))
        .to_string()
}

// --- MARC21 --------------------------------------------------------------------------------

struct Field<'a>(&'a Node);

impl Field<'_> {
    fn tag(&self) -> &str {
        self.0.attr("tag").unwrap_or("")
    }
    /// First subfield with this code.
    fn sub(&self, code: &str) -> Option<String> {
        self.subs(code).into_iter().next()
    }
    fn subs(&self, code: &str) -> Vec<String> {
        self.0
            .kids("subfield")
            .filter(|s| s.attr("code") == Some(code))
            .filter_map(Node::text_of)
            .collect()
    }
}

/// Pure: SRU/MARC21 response body to metadata. `None` when the search found no record.
pub(super) fn parse_marc(
    body: &str,
    isbn_13: &str,
    source: &'static str,
) -> Result<Option<Metadata>, ProviderError> {
    let doc = sru_document(body, source)?;
    let Some(rec) = find_where(&doc, &|n| {
        n.name == "record" && n.children.iter().any(|c| c.name == "datafield")
    }) else {
        return Ok(None);
    };
    let fields: Vec<Field> = rec.kids("datafield").map(Field).collect();
    let by_tag = |tag: &'static str| fields.iter().filter(move |f| f.tag() == tag);

    let f245 = by_tag("245").next();
    let title = f245
        .and_then(|f| f.sub("a"))
        .map(|t| trim_isbd(&t))
        .filter(|t| !t.is_empty());
    let subtitle = f245
        .and_then(|f| f.sub("b"))
        .map(|t| trim_isbd(&t))
        .filter(|t| !t.is_empty());

    let has_100 = by_tag("100").next().is_some();
    let mut authors: Vec<String> = Vec::new();
    let candidates = by_tag("100")
        .chain(by_tag("700").filter(|f| !has_100 || f.subs("4").iter().any(|r| r.trim() == "aut")));
    for f in candidates {
        if let Some(name) = f.sub("a").and_then(|a| natural_name(&a)) {
            if !authors.contains(&name) {
                authors.push(name);
            }
        }
    }

    let imprint = by_tag("264")
        .find(|f| f.0.attr("ind2") == Some("1"))
        .or_else(|| by_tag("264").next())
        .or_else(|| by_tag("260").next());
    let publisher = imprint
        .and_then(|f| f.sub("b"))
        .map(|p| trim_isbd(&p))
        .filter(|p| !p.is_empty());
    let published_year = imprint.and_then(|f| f.sub("c")).and_then(|c| year_in(&c));

    let page_count = by_tag("300")
        .find_map(|f| f.sub("a"))
        .and_then(|a| pages_from(&a));

    let language = by_tag("041")
        .find_map(|f| f.sub("a"))
        .and_then(|c| lang_639_1(&c))
        .or_else(|| {
            rec.kids("controlfield")
                .find(|c| c.attr("tag") == Some("008"))
                .map(|c| c.text.chars().skip(35).take(3).collect::<String>())
                .and_then(|c| lang_639_1(&c))
        });

    let dewey = by_tag("082")
        .flat_map(|f| f.subs("a"))
        .find(|c| c.starts_with(|ch: char| ch.is_ascii_digit()))
        .map(|c| c.trim_matches('/').to_string());

    let mut subjects: Vec<String> = Vec::new();
    for s in by_tag("650").filter_map(|f| f.sub("a")) {
        let s = trim_isbd(&s).trim_end_matches('.').to_string();
        if !s.is_empty() && !subjects.contains(&s) && subjects.len() < 8 {
            subjects.push(s);
        }
    }

    let series = by_tag("490")
        .find_map(|f| f.sub("a"))
        .map(|s| trim_isbd(&s))
        .filter(|s| !s.is_empty());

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
        dewey,
        subjects,
        isbn_13: Some(isbn_13.to_string()),
        sources: vec![source.to_string()],
        ..Metadata::default()
    }))
}
