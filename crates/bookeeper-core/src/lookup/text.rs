//! Text helpers shared by the providers: HTML stripping, entity decoding, bounded body reads.

/// Plain text from an HTML fragment: tags removed, line breaks on block tags, entities decoded.
///
/// A `<` opens a tag only when followed by an ASCII letter, `/` or `!`; a lone `<` or a
/// tag that never closes stays as text.
pub fn strip_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('<') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        let opens_tag = after
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '/' || c == '!');
        let end = if opens_tag { after.find('>') } else { None };
        match end {
            Some(e) => {
                let name: String = after[..e]
                    .trim_start_matches('/')
                    .chars()
                    .take_while(char::is_ascii_alphanumeric)
                    .collect::<String>()
                    .to_ascii_lowercase();
                if matches!(name.as_str(), "br" | "p" | "div" | "li" | "ul" | "ol")
                    && !out.is_empty()
                    && !out.ends_with('\n')
                {
                    out.push('\n');
                }
                rest = &after[e + 1..];
            }
            None if opens_tag => {
                // No `>` anywhere after this point: the rest is plain text (keeps this linear).
                out.push('<');
                rest = after;
                break;
            }
            None => {
                out.push('<');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    let decoded = decode_entities(&out);
    decoded.trim_end_matches('\n').to_string()
}

/// Decode numeric (`&#233;`, `&#xE9;`) and common named entities; unknown ones stay as-is.
pub fn decode_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let decoded = rest
            .bytes()
            .take(11)
            .position(|b| b == b';')
            .and_then(|e| entity(&rest[1..e]).map(|c| (c, e + 1)));
        match decoded {
            Some((c, len)) => {
                out.push(c);
                rest = &rest[len..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn entity(name: &str) -> Option<char> {
    if let Some(n) = name.strip_prefix('#') {
        let code = match n.strip_prefix(['x', 'X']) {
            Some(h) => u32::from_str_radix(h, 16).ok()?,
            None => n.parse::<u32>().ok()?,
        };
        return char::from_u32(code);
    }
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => ' ',
        "hellip" => '…',
        "mdash" => '—',
        "ndash" => '–',
        "lsquo" => '‘',
        "rsquo" => '’',
        "ldquo" => '“',
        "rdquo" => '”',
        "laquo" => '«',
        "raquo" => '»',
        "copy" => '©',
        "reg" => '®',
        "euro" => '€',
        "deg" => '°',
        "szlig" => 'ß',
        "ccedil" => 'ç',
        "Ccedil" => 'Ç',
        "ntilde" => 'ñ',
        "Ntilde" => 'Ñ',
        _ => return accented(name),
    })
}

/// Accented vowels: one vowel followed by grave/acute/circ/uml, any case of the vowel.
fn accented(name: &str) -> Option<char> {
    let first = name.chars().next()?;
    let accent = name.get(1..)?;
    let table: &str = match accent {
        "grave" => "aàeèiìoòuù",
        "acute" => "aáeéiíoóuú",
        "circ" => "aâeêiîoôuû",
        "uml" => "aäeëiïoöuü",
        _ => return None,
    };
    let lower = first.to_ascii_lowercase();
    let mut it = table.chars();
    while let (Some(base), Some(acc)) = (it.next(), it.next()) {
        if base == lower {
            return if first.is_ascii_uppercase() {
                acc.to_uppercase().next()
            } else {
                Some(acc)
            };
        }
    }
    None
}

/// Read a response body in chunks; more than `max` bytes is an error, without reading the rest.
pub async fn read_limited(mut resp: reqwest::Response, max: usize) -> Result<String, String> {
    let mut buf: Vec<u8> = Vec::new();
    while let Some(chunk) = resp.chunk().await.map_err(|e| format!("read body: {e}"))? {
        if buf.len() + chunk.len() > max {
            return Err(format!("body larger than {max} bytes"));
        }
        buf.extend_from_slice(&chunk);
    }
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

/// Removes the MARC non-sorting marks (U+0088, U+0089, U+0098, U+009C).
pub fn strip_nonsorting(s: &str) -> String {
    s.chars()
        .filter(|c| !matches!(c, '\u{88}' | '\u{89}' | '\u{98}' | '\u{9c}'))
        .collect()
}

/// «Austen, Jane, 1775-1817.» → «Jane Austen»; «Saint-Exupéry, Antoine de (1900-1944).
/// Auteur du texte» → «Antoine de Saint-Exupéry»; «Penguin Books» stays as it is.
pub fn natural_name(s: &str) -> Option<String> {
    let s = strip_nonsorting(s);
    // Parenthesised dates and anything after them (roles) are not part of the name.
    let s = s.split(" (").next().unwrap_or("");
    let s = s.trim().trim_end_matches([',', ' ']);
    // After the first comma everything is the given name, dots included («Ma. Teresa»), up to a
    // role that is recognisably one («Jean. Auteur du texte»). Without a comma, the stop rules.
    let s = match s.split_once(',') {
        Some((last, rest)) => match given_name_role_stop(rest) {
            Some(at) => &s[..last.len() + 1 + at],
            None => s,
        },
        None => strip_role_after_stop(s),
    };
    let s = strip_full_stop(s);
    let mut parts = s.split(',').map(str::trim);
    let last = parts.next().unwrap_or("");
    let first = parts
        .next()
        .filter(|f| !f.is_empty() && !f.starts_with(|c: char| c.is_ascii_digit()));
    let out = match first {
        // Anything after the second comma (dates, titles) is not part of the name.
        Some(first) => format!("{} {last}", strip_full_stop(first)),
        None => last.to_string(),
    };
    let out = strip_full_stop(out.trim_end_matches([',', ' ']));
    (!out.is_empty()).then(|| out.to_string())
}

/// Byte of the dot that ends a given name when a known role follows it («Ha. Auteur du texte»).
fn given_name_role_stop(rest: &str) -> Option<usize> {
    const ROLES: [&str; 26] = [
        "auteur",
        "traduct",
        "préfac",
        "prefac",
        "postfac",
        "illustr",
        "éditeur",
        "editeur",
        "directeur",
        "adaptat",
        "commentat",
        "collab",
        "contribut",
        "narrat",
        "author",
        "translator",
        "editor",
        "foreword",
        "autor",
        "tradutor",
        "ilustr",
        "prólogo",
        "herausgeber",
        "übersetzer",
        "autore",
        "traduttore",
    ];
    let mut from = 0;
    while let Some(off) = rest[from..].find(". ") {
        let at = from + off;
        from = at + 2;
        let after = rest[from..].trim_start().to_lowercase();
        if ROLES.iter().any(|r| after.starts_with(r)) {
            return Some(at);
        }
    }
    None
}

/// Where a role starts after a full stop («Dupont, Jean. Auteur du texte»: the byte of the dot).
/// The stop must end a real word: an initial («M.») or a title («Dr.») does not count.
fn role_stop(s: &str) -> Option<usize> {
    let mut from = 0;
    while let Some(off) = s[from..].find(". ") {
        let at = from + off;
        from = at + 2;
        let word = s[..at].rsplit([' ', ',']).next().unwrap_or("");
        let is_title = matches!(
            word.to_lowercase().as_str(),
            "dr" | "mr" | "mrs" | "ms" | "st" | "sr" | "jr" | "prof" | "dott" | "sig"
        );
        // A single letter («J.») is an initial, not the end of the name.
        if word.chars().count() > 1 && !word.contains('.') && !is_title {
            return Some(at);
        }
    }
    None
}

fn strip_role_after_stop(s: &str) -> &str {
    role_stop(s).map_or(s, |at| &s[..at])
}

/// The role written after a full stop, if any («Michelin. Auteur du texte» → «Auteur du texte»).
pub fn role_after_stop(s: &str) -> Option<&str> {
    let role = s[role_stop(s)? + 2..].trim_matches(|c: char| c == '.' || c.is_whitespace());
    (!role.is_empty()).then_some(role)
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

/// The largest Arabic number right before «p.», «pp.», «S.», «Seiten» or «páginas»
/// («VIII, 947 p. ; 25 cm» → 947; «1.024 páginas» → 1024).
#[allow(dead_code)] // used by the national-library sources (later tasks)
pub fn pages_from(s: &str) -> Option<i32> {
    let lower = s.to_lowercase();
    let mut best: Option<i32> = None;
    for marker in [
        "seiten", "páginas", "paginas", "pp.", "p.", "s.", " p ", " p",
    ] {
        let mut from = 0;
        while let Some(off) = lower[from..].find(marker) {
            let at = from + off;
            from = at + marker.len();
            let head = lower[..at].trim_end();
            let digits = number_before(head);
            if digits.is_empty() {
                continue;
            }
            // «p» alone must end the word (not «pages» tails etc. mid-word letters).
            if marker.trim() == "p"
                && lower[at + marker.len()..].starts_with(|c: char| c.is_alphabetic())
            {
                continue;
            }
            if let Ok(n) = digits.parse::<i32>() {
                if n > 0 && best.is_none_or(|b| n > b) {
                    best = Some(n);
                }
            }
        }
    }
    best
}

/// The number that ends `head`, reading «.» or «,» followed by exactly three digits as a
/// thousands separator («1.024» → «1024»; «2001.947» → «947»).
fn number_before(head: &str) -> String {
    let tail: String = head
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit() || matches!(c, '.' | ','))
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let groups: Vec<&str> = tail.split(['.', ',']).collect();
    let mut keep = groups.len();
    // Walk back from the last group while the groups are three digits behind a 1–3 digit head.
    while keep > 1 && groups[keep - 1].len() == 3 {
        keep -= 1;
    }
    let first = groups[keep - 1];
    let grouped = keep < groups.len() && !first.is_empty() && first.len() <= 3;
    if grouped {
        groups[keep - 1..].concat()
    } else {
        groups.last().map(|g| g.to_string()).unwrap_or_default()
    }
}

/// ISO 639-2 (`ger`, `fre`, …) → ISO 639-1.
pub fn lang_639_1(code: &str) -> Option<String> {
    lang_639_1_static(code).map(str::to_string)
}

fn lang_639_1_static(code: &str) -> Option<&'static str> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lone_less_than_is_text() {
        assert_eq!(strip_html("a < b e c > d"), "a < b e c > d");
    }

    #[test]
    fn paragraphs_become_lines() {
        assert_eq!(strip_html("<p>uno</p><p>due</p>"), "uno\ndue");
        assert_eq!(strip_html("a<br/>b<ul><li>c</li></ul>"), "a\nb\nc");
    }

    #[test]
    fn unclosed_tag_stays_text() {
        assert_eq!(strip_html("ciao <b non chiuso"), "ciao <b non chiuso");
    }

    #[test]
    fn many_unclosed_tags_are_linear() {
        let s = "<a".repeat(500_000);
        assert_eq!(strip_html(&s), s);
        let amp = "&".repeat(500_000);
        assert_eq!(decode_entities(&amp), amp);
    }

    #[test]
    fn entities() {
        assert_eq!(decode_entities("&egrave;"), "è");
        assert_eq!(decode_entities("&Egrave;&Uuml;&acirc;"), "ÈÜâ");
        assert_eq!(decode_entities("&#233;"), "é");
        assert_eq!(decode_entities("&#xE9;"), "é");
        assert_eq!(decode_entities("&hellip;"), "…");
        assert_eq!(decode_entities("a&nbsp;b"), "a b");
        assert_eq!(decode_entities("&sconosciuta;"), "&sconosciuta;");
        assert_eq!(decode_entities("&szlig;&ntilde;&ccedil;"), "ßñç");
    }

    #[test]
    fn strips_nonsorting_marks() {
        assert_eq!(strip_nonsorting("\u{98}Der\u{9c} Gesang"), "Der Gesang");
    }

    #[test]
    fn short_given_names_still_leave_roles_out() {
        assert_eq!(
            natural_name("Jin, Ha. Auteur du texte").as_deref(),
            Some("Ha Jin")
        );
        assert_eq!(natural_name("Li, Bo. Traducteur").as_deref(), Some("Bo Li"));
        assert_eq!(
            role_after_stop("Jin, Ha. Auteur du texte"),
            Some("Auteur du texte")
        );
        assert_eq!(
            natural_name("Dickens, Chas. John").as_deref(),
            Some("Chas. John Dickens")
        );
    }

    #[test]
    fn abbreviated_first_names_keep_their_dot() {
        assert_eq!(
            natural_name("Gómez, Ma. Teresa").as_deref(),
            Some("Ma. Teresa Gómez")
        );
        assert_eq!(
            natural_name("Tolkien, J. R. R.").as_deref(),
            Some("J. R. R. Tolkien")
        );
    }

    #[test]
    fn natural_names() {
        assert_eq!(natural_name("Owens, Delia").as_deref(), Some("Delia Owens"));
        assert_eq!(
            natural_name("Banks, Iain M.").as_deref(),
            Some("Iain M. Banks")
        );
        assert_eq!(
            natural_name("Saint-Exupéry, Antoine de (1900-1944). Auteur du texte").as_deref(),
            Some("Antoine de Saint-Exupéry")
        );
        assert_eq!(
            natural_name("Austen, Jane, 1775-1817.").as_deref(),
            Some("Jane Austen")
        );
        assert_eq!(
            natural_name("Penguin Books").as_deref(),
            Some("Penguin Books")
        );
    }

    #[test]
    fn a_role_after_a_full_stop_goes() {
        assert_eq!(
            natural_name("Dupont, Jean. Auteur du texte").as_deref(),
            Some("Jean Dupont")
        );
        assert_eq!(
            natural_name("Michelin. Auteur du texte").as_deref(),
            Some("Michelin")
        );
        assert_eq!(
            natural_name("Banks, Iain M.").as_deref(),
            Some("Iain M. Banks")
        );
    }

    #[test]
    fn pages_with_a_thousands_separator() {
        assert_eq!(pages_from("1.024 páginas"), Some(1024));
        assert_eq!(pages_from("1,024 p. ; 25 cm"), Some(1024));
        assert_eq!(pages_from("XII, 947 p."), Some(947));
    }

    #[test]
    fn pages_with_pp() {
        assert_eq!(pages_from("300 pp."), Some(300));
        assert_eq!(pages_from("xii, 300 pp. ; 24 cm"), Some(300));
    }

    #[test]
    fn pages() {
        assert_eq!(pages_from("VIII, 947 p. ; 25 cm"), Some(947));
        assert_eq!(pages_from("459 Seiten"), Some(459));
        assert_eq!(pages_from("97 p. : ill."), Some(97));
        assert_eq!(pages_from("320 páginas ; 21 cm"), Some(320));
        assert_eq!(pages_from("ill."), None);
    }

    #[test]
    fn languages() {
        assert_eq!(lang_639_1("ger").as_deref(), Some("de"));
        assert_eq!(lang_639_1("fre").as_deref(), Some("fr"));
        assert_eq!(lang_639_1("deu").as_deref(), Some("de"));
        assert_eq!(lang_639_1("xxx"), None);
    }
}
