//! Which sources to ask for an ISBN, and in which order to list and merge them.
//!
//! Pure functions: the service only runs what they decide.

/// What the router needs to know about a source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Source {
    pub name: &'static str,
    /// ISBN-13 prefixes the source is the national library for; empty = general source.
    pub regions: &'static [&'static str],
}

pub const GOOGLE: &str = "google-books";
pub const OPEN_LIBRARY: &str = "open-library";
pub const ANNAS: &str = "annas-archive";

/// The libraries, in the order they are listed when asked outside their prefix.
pub const LIBRARY_ORDER: [&str; 5] = ["sbn", "loc", "dnb", "bnf", "bne"];

const SBN: &[&str] = &["97888", "97912"];
const LOC: &[&str] = &["9780", "9781", "9798"];
const DNB: &[&str] = &["9783"];
const BNF: &[&str] = &["9782", "97910"];
const BNE: &[&str] = &["97884"];

/// Prefixes of a known library; empty for anything else.
fn known_regions(name: &str) -> &'static [&'static str] {
    match name {
        "sbn" => SBN,
        "loc" => LOC,
        "dnb" => DNB,
        "bnf" => BNF,
        "bne" => BNE,
        _ => &[],
    }
}

/// The prefixes a provider answers for: its own, else the built-in table of the libraries.
pub fn effective_regions(name: &str, declared: &'static [&'static str]) -> &'static [&'static str] {
    if declared.is_empty() {
        known_regions(name)
    } else {
        declared
    }
}

/// Language of the country behind the prefix, the last resort for the `language` field.
pub fn prefix_language(isbn_13: &str) -> Option<&'static str> {
    [
        (SBN, "it"),
        (DNB, "de"),
        (BNF, "fr"),
        (BNE, "es"),
        (LOC, "en"),
    ]
    .iter()
    .find(|(prefixes, _)| matches_prefix(isbn_13, prefixes))
    .map(|(_, lang)| *lang)
}

fn matches_prefix(isbn_13: &str, prefixes: &[&str]) -> bool {
    prefixes.iter().any(|p| isbn_13.starts_with(p))
}

/// Role of a source for one ISBN.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rank {
    /// The national library of the ISBN prefix.
    Prefix,
    Google,
    OpenLibrary,
    /// Any other source that answers for every ISBN.
    General,
    /// A national library of another prefix.
    Library,
    Annas,
}

pub fn rank(isbn_13: &str, source: &Source) -> Rank {
    match source.name {
        GOOGLE => Rank::Google,
        OPEN_LIBRARY => Rank::OpenLibrary,
        ANNAS => Rank::Annas,
        _ if source.regions.is_empty() => Rank::General,
        _ if matches_prefix(isbn_13, source.regions) => Rank::Prefix,
        _ => Rank::Library,
    }
}

/// Position among the libraries asked outside their prefix.
pub fn library_index(name: &str) -> usize {
    LIBRARY_ORDER
        .iter()
        .position(|n| *n == name)
        .unwrap_or(LIBRARY_ORDER.len())
}

/// First round: every general source and the libraries of the prefix (indices into `sources`).
pub fn first_round(isbn_13: &str, sources: &[Source]) -> Vec<usize> {
    (0..sources.len())
        .filter(|&i| rank(isbn_13, &sources[i]) != Rank::Library)
        .collect()
}

/// Second round: the other libraries, asked only when the first round gave no title.
pub fn second_round(isbn_13: &str, sources: &[Source]) -> Vec<usize> {
    (0..sources.len())
        .filter(|&i| rank(isbn_13, &sources[i]) == Rank::Library)
        .collect()
}

/// The asked sources in the order of the report: libraries of the prefix, Google Books,
/// Open Library, other general sources, the other libraries (`sbn`, `loc`, `dnb`, `bnf`,
/// `bne`), Anna's Archive.
pub fn report_order(isbn_13: &str, sources: &[Source], asked: &[usize]) -> Vec<usize> {
    let mut out = asked.to_vec();
    out.sort_by_key(|&i| {
        let r = rank(isbn_13, &sources[i]);
        let group = match r {
            Rank::Prefix => 0,
            Rank::Google => 1,
            Rank::OpenLibrary => 2,
            Rank::General => 3,
            Rank::Library => 4,
            Rank::Annas => 5,
        };
        let sub = if r == Rank::Library {
            library_index(sources[i].name)
        } else {
            0
        };
        (group, sub, i)
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn src(name: &'static str) -> Source {
        Source {
            name,
            regions: effective_regions(name, &[]),
        }
    }

    fn all() -> Vec<Source> {
        [
            "google-books",
            "open-library",
            "annas-archive",
            "sbn",
            "loc",
            "dnb",
            "bnf",
            "bne",
        ]
        .into_iter()
        .map(src)
        .collect()
    }

    fn names(s: &[Source], idx: &[usize]) -> Vec<&'static str> {
        idx.iter().map(|&i| s[i].name).collect()
    }

    #[test]
    fn prefixes_pick_the_library() {
        let s = all();
        for (isbn, lib) in [
            ("9788804739494", "sbn"),
            ("9791221000000", "sbn"),
            ("9780306406157", "loc"),
            ("9798000000000", "loc"),
            ("9783161484100", "dnb"),
            ("9782070360024", "bnf"),
            ("9791032305690", "bnf"),
            ("9788437604947", "bne"),
        ] {
            let first = names(&s, &first_round(isbn, &s));
            assert!(first.contains(&lib), "{isbn}");
            assert_eq!(first.len(), 4, "{isbn}");
            assert_eq!(second_round(isbn, &s).len(), 4, "{isbn}");
        }
    }

    #[test]
    fn languages_follow_the_prefix() {
        assert_eq!(prefix_language("9788804739494"), Some("it"));
        assert_eq!(prefix_language("9783161484100"), Some("de"));
        assert_eq!(prefix_language("9791032305690"), Some("fr"));
        assert_eq!(prefix_language("9788437604947"), Some("es"));
        assert_eq!(prefix_language("9780306406157"), Some("en"));
        assert_eq!(prefix_language("9785000000000"), None);
    }

    #[test]
    fn report_order_follows_the_contract() {
        let s = all();
        let isbn = "9783161484100";
        let mut asked = first_round(isbn, &s);
        asked.extend(second_round(isbn, &s));
        let order = names(&s, &report_order(isbn, &s, &asked));
        assert_eq!(
            order,
            [
                "dnb",
                "google-books",
                "open-library",
                "sbn",
                "loc",
                "bnf",
                "bne",
                "annas-archive"
            ]
        );
    }

    #[test]
    fn unknown_sources_are_general() {
        let s = vec![src("a"), src("sbn")];
        assert_eq!(rank("9780306406157", &s[0]), Rank::General);
        assert_eq!(first_round("9780306406157", &s), vec![0]);
        assert_eq!(second_round("9780306406157", &s), vec![1]);
    }
}
