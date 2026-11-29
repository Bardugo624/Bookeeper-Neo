//! Routing and merging of the sources, with fake providers.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use bookeeper_core::lookup::{LookupService, Metadata, Provider, ProviderError, SourceStatus};

const IT: &str = "9788804739494";
const EN: &str = "9780306406157";
const DE: &str = "9783161484100";

#[derive(Clone)]
#[allow(clippy::large_enum_variant)]
enum B {
    Found(Metadata),
    Nothing,
    Fail,
}

struct Fake {
    name: &'static str,
    regions: &'static [&'static str],
    behavior: B,
    log: Arc<Mutex<Vec<&'static str>>>,
    calls: Arc<AtomicUsize>,
}

#[async_trait::async_trait]
impl Provider for Fake {
    fn name(&self) -> &'static str {
        self.name
    }
    fn regions(&self) -> &'static [&'static str] {
        self.regions
    }
    async fn lookup(&self, _isbn: &str) -> Result<Option<Metadata>, ProviderError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.log.lock().unwrap().push(self.name);
        match &self.behavior {
            B::Found(m) => Ok(Some(m.clone())),
            B::Nothing => Ok(None),
            B::Fail => Err(ProviderError("boom".into())),
        }
    }
}

fn regions(name: &str) -> &'static [&'static str] {
    match name {
        "sbn" => &["97888", "97912"],
        "loc" => &["9780", "9781", "9798"],
        "dnb" => &["9783"],
        "bnf" => &["9782", "97910"],
        "bne" => &["97884"],
        _ => &[],
    }
}

const ALL: [&str; 8] = [
    "sbn",
    "google-books",
    "open-library",
    "loc",
    "dnb",
    "bnf",
    "bne",
    "annas-archive",
];

struct Rig {
    svc: LookupService,
    log: Arc<Mutex<Vec<&'static str>>>,
}

/// One fake per source, each with its behavior (default: nothing).
fn rig(behaviors: Vec<(&'static str, B)>) -> Rig {
    let log = Arc::new(Mutex::new(Vec::new()));
    let providers: Vec<Arc<dyn Provider>> = ALL
        .iter()
        .map(|&name| {
            let behavior = behaviors
                .iter()
                .find(|(n, _)| *n == name)
                .map_or(B::Nothing, |(_, b)| b.clone());
            Arc::new(Fake {
                name,
                regions: regions(name),
                behavior,
                log: log.clone(),
                calls: Arc::new(AtomicUsize::new(0)),
            }) as Arc<dyn Provider>
        })
        .collect();
    Rig {
        svc: LookupService::with_providers(providers),
        log,
    }
}

fn titled(title: &str) -> Metadata {
    Metadata {
        title: Some(title.into()),
        ..Default::default()
    }
}

fn asked(r: &Rig) -> Vec<&'static str> {
    let mut v = r.log.lock().unwrap().clone();
    v.sort();
    v
}

#[tokio::test]
async fn an_italian_isbn_asks_sbn_google_and_open_library_first() {
    let r = rig(vec![("sbn", B::Found(titled("Titolo")))]);
    let report = r.svc.lookup_report(IT, false, 0).await;
    assert_eq!(
        asked(&r),
        vec!["annas-archive", "google-books", "open-library", "sbn"]
    );
    assert_eq!(report.metadata.unwrap().title.as_deref(), Some("Titolo"));
}

#[tokio::test]
async fn the_second_round_runs_only_without_a_title() {
    // A title in the first round: the other libraries are not asked.
    let r = rig(vec![("google-books", B::Found(titled("T")))]);
    r.svc.lookup_report(DE, false, 0).await;
    assert!(!asked(&r).contains(&"sbn"));
    assert!(!asked(&r).contains(&"loc"));
    // No title there: the other libraries are asked, and one can save the day.
    let r = rig(vec![("bne", B::Found(titled("Libro")))]);
    let report = r.svc.lookup_report(DE, false, 0).await;
    assert_eq!(asked(&r).len(), 8);
    assert_eq!(report.metadata.unwrap().title.as_deref(), Some("Libro"));
}

#[tokio::test]
async fn the_report_lists_only_asked_sources_in_contract_order() {
    let r = rig(vec![("google-books", B::Found(titled("T")))]);
    let ids: Vec<_> = r
        .svc
        .lookup_report(DE, false, 0)
        .await
        .providers
        .into_iter()
        .map(|p| p.id)
        .collect();
    assert_eq!(ids, ["dnb", "google-books", "open-library"]);
    let r = rig(vec![]);
    let ids: Vec<_> = r
        .svc
        .lookup_report(DE, false, 0)
        .await
        .providers
        .into_iter()
        .map(|p| p.id)
        .collect();
    assert_eq!(
        ids,
        [
            "dnb",
            "google-books",
            "open-library",
            "sbn",
            "loc",
            "bnf",
            "bne"
        ]
    );
}

#[tokio::test]
async fn the_national_library_wins_title_and_authors() {
    let mk = |t: &str, a: &str| Metadata {
        title: Some(t.into()),
        authors: vec![a.into()],
        ..Default::default()
    };
    let r = rig(vec![
        ("sbn", B::Found(mk("Titolo SBN", "Autore SBN"))),
        (
            "google-books",
            B::Found(mk("Titolo Google", "Autore Google")),
        ),
    ]);
    let m = r.svc.lookup(IT, false, 0).await.unwrap();
    assert_eq!(m.title.as_deref(), Some("Titolo SBN"));
    assert_eq!(m.authors, vec!["Autore SBN".to_string()]);
}

#[tokio::test]
async fn google_wins_pages_and_description() {
    let mk = |pages, d: &str| Metadata {
        title: Some("T".into()),
        page_count: Some(pages),
        description: Some(d.into()),
        ..Default::default()
    };
    let r = rig(vec![
        ("sbn", B::Found(mk(100, "SBN"))),
        ("google-books", B::Found(mk(250, "Google"))),
    ]);
    let m = r.svc.lookup(IT, false, 0).await.unwrap();
    assert_eq!(m.page_count, Some(250));
    assert_eq!(m.description.as_deref(), Some("Google"));
    assert_eq!(m.field_sources["page_count"], "google-books");
}

#[tokio::test]
async fn language_falls_back_to_the_prefix() {
    for (isbn, lang) in [(IT, "it"), (DE, "de"), (EN, "en"), ("9782070360024", "fr")] {
        let r = rig(vec![("google-books", B::Found(titled("T")))]);
        let m = r.svc.lookup(isbn, false, 0).await.unwrap();
        assert_eq!(m.language.as_deref(), Some(lang), "{isbn}");
    }
    let r = rig(vec![(
        "google-books",
        B::Found(Metadata {
            language: Some("pt".into()),
            ..titled("T")
        }),
    )]);
    let m = r.svc.lookup(IT, false, 0).await.unwrap();
    assert_eq!(m.language.as_deref(), Some("pt"));
}

#[tokio::test]
async fn field_sources_name_who_gave_each_field() {
    let r = rig(vec![
        (
            "sbn",
            B::Found(Metadata {
                title: Some("T".into()),
                authors: vec!["A".into()],
                series: Some("Serie".into()),
                ..Default::default()
            }),
        ),
        (
            "google-books",
            B::Found(Metadata {
                title: Some("Other".into()),
                publisher: Some("Pub".into()),
                page_count: Some(10),
                genre: Some("G".into()),
                ..Default::default()
            }),
        ),
        (
            "open-library",
            B::Found(Metadata {
                subtitle: Some("Sub".into()),
                published_year: Some(1999),
                ..Default::default()
            }),
        ),
    ]);
    let m = r.svc.lookup(IT, false, 0).await.unwrap();
    let f = |k: &str| m.field_sources.get(k).map(String::as_str);
    assert_eq!(f("title"), Some("sbn"));
    assert_eq!(f("authors"), Some("sbn"));
    assert_eq!(f("series"), Some("sbn"));
    assert_eq!(f("publisher"), Some("google-books"));
    assert_eq!(f("page_count"), Some("google-books"));
    assert_eq!(f("genre"), Some("google-books"));
    assert_eq!(f("subtitle"), Some("open-library"));
    assert_eq!(f("published_year"), Some("open-library"));
    assert_eq!(f("description"), None);
    assert_eq!(m.sources, vec!["sbn", "google-books", "open-library"]);
}

#[tokio::test]
async fn alternatives_list_other_values_once() {
    let mk = |t: &str, p: i32| Metadata {
        title: Some(t.into()),
        publisher: Some("Einaudi".into()),
        page_count: Some(p),
        authors: vec!["Primo Levi".into(), "Altro".into()],
        ..Default::default()
    };
    let r = rig(vec![
        ("sbn", B::Found(mk("Se questo è un uomo", 200))),
        ("google-books", B::Found(mk("se questo è un uomo.", 200))),
        ("open-library", B::Found(mk("Se questo e un uomo", 210))),
        ("annas-archive", B::Found(mk("Survival in Auschwitz", 210))),
    ]);
    let m = r.svc.lookup(IT, false, 0).await.unwrap();
    let alts: Vec<(&str, &str, &str)> = m
        .alternatives
        .iter()
        .map(|a| (a.field.as_str(), a.value.as_str(), a.source.as_str()))
        .collect();
    assert_eq!(
        alts,
        vec![
            ("title", "Se questo e un uomo", "open-library"),
            ("title", "Survival in Auschwitz", "annas-archive"),
            ("page_count", "210", "open-library"),
        ]
    );
    // Same publisher and authors everywhere: no alternative.
    assert!(m.alternatives.iter().all(|a| a.field != "publisher"));
    assert!(m.alternatives.iter().all(|a| a.field != "authors"));

    // At most 3 per field.
    let many: Vec<_> = ["sbn", "google-books", "open-library", "annas-archive"]
        .into_iter()
        .map(|n| (n, B::Found(titled(&format!("Title {n}")))))
        .collect();
    let m = rig(many).svc.lookup(IT, false, 0).await.unwrap();
    assert_eq!(m.alternatives.len(), 3);
    // Authors are joined with «; ».
    let r = rig(vec![
        (
            "sbn",
            B::Found(Metadata {
                authors: vec!["A".into()],
                ..titled("T")
            }),
        ),
        (
            "google-books",
            B::Found(Metadata {
                authors: vec!["B".into(), "C".into()],
                ..titled("T")
            }),
        ),
    ]);
    let m = r.svc.lookup(IT, false, 0).await.unwrap();
    assert_eq!(m.alternatives.len(), 1);
    assert_eq!(m.alternatives[0].value, "B; C");
}

#[tokio::test]
async fn the_open_library_cover_by_isbn_is_always_last() {
    let by_isbn = format!("https://covers.openlibrary.org/b/isbn/{IT}-L.jpg?default=false");
    let r = rig(vec![
        (
            "sbn",
            B::Found(Metadata {
                cover_candidates: vec!["https://sbn/c.jpg".into()],
                ..titled("T")
            }),
        ),
        (
            "google-books",
            B::Found(Metadata {
                cover_candidates: vec!["https://g/c.jpg".into(), "http://g/insecure".into()],
                ..Default::default()
            }),
        ),
    ]);
    let m = r.svc.lookup(IT, false, 0).await.unwrap();
    assert_eq!(
        m.cover_candidates,
        vec![
            "https://g/c.jpg".to_string(),
            "https://sbn/c.jpg".to_string(),
            by_isbn.clone()
        ]
    );
    // Open Library gave nothing else: it does not appear among the contributors.
    let r = rig(vec![("sbn", B::Found(titled("T")))]);
    let m = r.svc.lookup(IT, false, 0).await.unwrap();
    assert_eq!(m.cover_candidates, vec![by_isbn.clone()]);
    assert_eq!(m.sources, vec!["sbn"]);
    // Already offered by Open Library: not repeated, and Open Library does count.
    let r = rig(vec![(
        "open-library",
        B::Found(Metadata {
            cover_candidates: vec![by_isbn.clone()],
            ..titled("T")
        }),
    )]);
    let m = r.svc.lookup(IT, false, 0).await.unwrap();
    assert_eq!(m.cover_candidates, vec![by_isbn]);
}

#[tokio::test]
async fn subjects_are_merged_without_duplicates() {
    let mk = |s: &[&str], dewey: &str| Metadata {
        subjects: s.iter().map(|s| s.to_string()).collect(),
        dewey: Some(dewey.into()),
        ..titled("T")
    };
    // 9783…: the prefix library (dnb) has no title, so the second round asks sbn and loc.
    let no_title = |s: &[&str], dewey: &str| Metadata {
        title: None,
        ..mk(s, dewey)
    };
    let r = rig(vec![
        ("dnb", B::Found(no_title(&["Narrativa", "Storia"], "853"))),
        ("sbn", B::Found(mk(&["storia", "Mare"], "111"))),
        ("loc", B::Found(mk(&["narrativa.", "Guerra"], "999"))),
    ]);
    let m = r.svc.lookup(DE, false, 0).await.unwrap();
    assert_eq!(m.subjects, vec!["Narrativa", "Storia", "Mare", "Guerra"]);
    assert_eq!(m.dewey.as_deref(), Some("853"));
    // At most 8.
    let ten: Vec<String> = (0..10).map(|i| format!("S{i}")).collect();
    let r = rig(vec![(
        "sbn",
        B::Found(Metadata {
            subjects: ten,
            ..titled("T")
        }),
    )]);
    assert_eq!(r.svc.lookup(IT, false, 0).await.unwrap().subjects.len(), 8);
}

#[tokio::test]
async fn a_hidden_source_failure_still_caches_not_found() {
    let r = rig(vec![("annas-archive", B::Fail)]);
    assert!(r.svc.lookup(IT, false, 0).await.is_none());
    assert_eq!(r.svc.cache_len(), 1);
    // A visible source failing still blocks it.
    let r = rig(vec![("sbn", B::Fail)]);
    let report = r.svc.lookup_report(IT, false, 0).await;
    assert!(report.metadata.is_none());
    assert_eq!(report.providers[0].status, SourceStatus::Error);
    assert_eq!(r.svc.cache_len(), 0);
}
