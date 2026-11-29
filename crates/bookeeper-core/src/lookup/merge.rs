//! Merges what the sources answered, field by field, by quality.
//!
//! Pure: no network, no clock. The order of the sources depends on the field (see
//! `docs/forge/fase-13/CONTRATTO.md`, «Unione dei campi»).

use std::collections::BTreeMap;

use super::routing::{self, Rank};
use super::{FieldAlternative, Metadata};

/// Most subjects kept.
const MAX_SUBJECTS: usize = 8;
/// Most alternatives kept per field.
const MAX_ALTERNATIVES: usize = 3;

/// One source's answer. Inputs are given in service order.
#[derive(Debug, Clone)]
pub struct Input {
    pub name: &'static str,
    pub rank: Rank,
    pub meta: Metadata,
}

pub fn nonempty(s: &Option<String>) -> bool {
    s.as_deref().is_some_and(|v| !v.trim().is_empty())
}

pub fn isbn10_from_13(isbn13: &str) -> Option<String> {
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

/// Same value after lowercasing, squeezing spaces and dropping the final punctuation.
pub fn normalize(s: &str) -> String {
    let squeezed = s.split_whitespace().collect::<Vec<_>>().join(" ");
    squeezed
        .to_lowercase()
        .trim_end_matches(|c: char| !c.is_alphanumeric())
        .to_string()
}

fn tier_a(r: Rank) -> u8 {
    match r {
        Rank::Prefix => 0,
        Rank::Google => 1,
        Rank::OpenLibrary => 2,
        Rank::General => 3,
        Rank::Library => 4,
        Rank::Annas => 5,
    }
}

fn tier_b(r: Rank) -> u8 {
    match r {
        Rank::Google => 0,
        Rank::Prefix => 1,
        other => tier_a(other),
    }
}

fn sorted(inputs: &[Input], tier: fn(Rank) -> u8) -> Vec<&Input> {
    let mut v: Vec<&Input> = inputs.iter().collect();
    // Stable: equal tiers keep the service order.
    v.sort_by_key(|i| {
        let sub = if i.rank == Rank::Library {
            routing::library_index(i.name)
        } else {
            0
        };
        (tier(i.rank), sub)
    });
    v
}

/// First non-empty value in `order`, with the source that gave it.
fn pick<T>(order: &[&Input], get: impl Fn(&Metadata) -> Option<T>) -> Option<(T, &'static str)> {
    order.iter().find_map(|i| get(&i.meta).map(|v| (v, i.name)))
}

fn text(m: &Metadata, f: fn(&Metadata) -> &Option<String>) -> Option<String> {
    let v = f(m);
    if nonempty(v) {
        v.clone()
    } else {
        None
    }
}

fn authors(m: &Metadata) -> Option<Vec<String>> {
    m.authors
        .iter()
        .any(|a| !a.trim().is_empty())
        .then(|| m.authors.clone())
}

fn year(m: &Metadata) -> Option<i32> {
    m.published_year.filter(|v| *v != 0)
}

fn pages(m: &Metadata) -> Option<i32> {
    m.page_count.filter(|v| *v != 0)
}

/// Text of a field of a source, for the alternatives.
fn as_text(field: &str, m: &Metadata) -> Option<String> {
    match field {
        "title" => text(m, |m| &m.title),
        "authors" => authors(m).map(|a| a.join("; ")),
        "publisher" => text(m, |m| &m.publisher),
        "published_year" => year(m).map(|v| v.to_string()),
        "page_count" => pages(m).map(|v| v.to_string()),
        _ => None,
    }
}

/// Merges the answers; `None` when nobody gave a title.
pub fn merge(isbn_13: &str, inputs: Vec<Input>) -> Option<Metadata> {
    let a = sorted(&inputs, tier_a);
    let b = sorted(&inputs, tier_b);
    let mut out = Metadata::default();
    let mut fs: BTreeMap<String, String> = BTreeMap::new();
    let mut contributors: Vec<&'static str> = Vec::new();
    let mut note = |name: &'static str| {
        if !contributors.contains(&name) {
            contributors.push(name);
        }
    };

    macro_rules! chosen {
        ($field:literal, $order:expr, $get:expr, $slot:expr) => {
            if let Some((v, src)) = pick($order, $get) {
                $slot = v.into();
                fs.insert($field.to_string(), src.to_string());
                note(src);
            }
        };
    }
    chosen!("title", &a, |m| text(m, |m| &m.title), out.title);
    chosen!("subtitle", &a, |m| text(m, |m| &m.subtitle), out.subtitle);
    chosen!("authors", &a, authors, out.authors);
    chosen!(
        "publisher",
        &a,
        |m| text(m, |m| &m.publisher),
        out.publisher
    );
    chosen!("published_year", &a, year, out.published_year);
    chosen!("series", &a, |m| text(m, |m| &m.series), out.series);
    chosen!("page_count", &b, pages, out.page_count);
    chosen!(
        "description",
        &b,
        |m| text(m, |m| &m.description),
        out.description
    );
    chosen!("genre", &b, |m| text(m, |m| &m.genre), out.genre);
    chosen!("language", &a, |m| text(m, |m| &m.language), out.language);
    out.title.as_ref()?;

    if let Some((v, src)) = pick(&b, |m| text(m, |m| &m.isbn_10)) {
        out.isbn_10 = Some(v);
        note(src);
    }

    // Dewey and subjects come from libraries only: the prefix one first.
    let libraries: Vec<&Input> = a
        .iter()
        .copied()
        .filter(|i| matches!(i.rank, Rank::Prefix | Rank::Library))
        .collect();
    if let Some((v, src)) = pick(&libraries, |m| text(m, |m| &m.dewey)) {
        out.dewey = Some(v);
        note(src);
    }
    let mut seen: Vec<String> = Vec::new();
    'subjects: for i in &libraries {
        for s in &i.meta.subjects {
            if out.subjects.len() >= MAX_SUBJECTS {
                break 'subjects;
            }
            let key = normalize(s);
            if key.is_empty() || seen.contains(&key) {
                continue;
            }
            seen.push(key);
            out.subjects.push(s.trim().to_string());
            note(i.name);
        }
    }

    // Covers: Google Books, Open Library, then the others in service order.
    let mut cover_order: Vec<&Input> = Vec::new();
    for rank in [Rank::Google, Rank::OpenLibrary] {
        cover_order.extend(inputs.iter().filter(|i| i.rank == rank));
    }
    cover_order.extend(
        inputs
            .iter()
            .filter(|i| !matches!(i.rank, Rank::Google | Rank::OpenLibrary)),
    );
    for i in cover_order {
        for url in &i.meta.cover_candidates {
            if url.starts_with("https://") && !out.cover_candidates.contains(url) {
                out.cover_candidates.push(url.clone());
                note(i.name);
            }
        }
    }
    // The guaranteed last candidate is nobody's contribution.
    let by_isbn = format!("https://covers.openlibrary.org/b/isbn/{isbn_13}-L.jpg?default=false");
    if !out.cover_candidates.contains(&by_isbn) {
        out.cover_candidates.push(by_isbn);
    }

    if out.language.is_none() {
        out.language = routing::prefix_language(isbn_13).map(str::to_string);
    }

    for (field, order) in [
        ("title", &a),
        ("authors", &a),
        ("publisher", &a),
        ("published_year", &a),
        ("page_count", &b),
    ] {
        let chosen = as_text(field, &out).map(|v| normalize(&v));
        let mut seen: Vec<String> = chosen.into_iter().collect();
        let mut count = 0;
        for i in order {
            let Some(value) = as_text(field, &i.meta) else {
                continue;
            };
            let key = normalize(&value);
            if key.is_empty() || seen.contains(&key) {
                continue;
            }
            if count == MAX_ALTERNATIVES {
                break;
            }
            seen.push(key);
            count += 1;
            out.alternatives.push(FieldAlternative {
                field: field.to_string(),
                value,
                source: i.name.to_string(),
            });
        }
    }

    out.isbn_13 = Some(isbn_13.to_string());
    if out.isbn_10.is_none() {
        out.isbn_10 = isbn10_from_13(isbn_13);
    }
    out.field_sources = fs;
    out.sources = a
        .iter()
        .map(|i| i.name)
        .filter(|n| contributors.contains(n))
        .map(str::to_string)
        .collect();
    out.sources.dedup();
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_squeezes_and_trims() {
        assert_eq!(normalize("  Dune,  Part   One. "), "dune, part one");
        assert_eq!(normalize("DUNE /"), "dune");
    }

    #[test]
    fn isbn10_follows_978() {
        assert_eq!(
            isbn10_from_13("9780306406157").as_deref(),
            Some("0306406152")
        );
        assert_eq!(isbn10_from_13("9791032305690"), None);
    }
}
