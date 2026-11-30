//! Takes secrets out of the text that «Dettagli tecnici» shows.

/// The alphabet of the setup codes (`crates/bookeeper-core/src/auth/tokens.rs`).
const CODE_ALPHABET: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";

const SECRET: &str = "‹segreto›";

fn is_code_at(b: &[u8]) -> bool {
    // XXXX-XXXX-XXXX
    b.len() >= 14
        && b[..14].iter().enumerate().all(|(i, c)| {
            if i == 4 || i == 9 {
                *c == b'-'
            } else {
                CODE_ALPHABET.contains(c)
            }
        })
}

/// Removes: setup codes (`XXXX-XXXX-XXXX`) → `‹codice›`; `key=…` → `key=‹segreto›`;
/// `Authorization: …` and `Bearer …` → `‹segreto›`; every non-empty string of `extra`.
pub fn redact(text: &str, extra: &[&str]) -> String {
    let mut text = text.to_string();
    let mut extra: Vec<&str> = extra.iter().copied().filter(|e| !e.is_empty()).collect();
    extra.sort_by_key(|e| std::cmp::Reverse(e.len()));
    for e in extra {
        text = text.replace(e, SECRET);
    }
    let text = text.as_str();
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < bytes.len() {
        let rest = &text[i..];
        let boundary_before = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
        if boundary_before
            && is_code_at(&bytes[i..])
            && !bytes.get(i + 14).is_some_and(|c| c.is_ascii_alphanumeric())
        {
            out.push_str("‹codice›");
            i += 14;
        } else if boundary_before && rest.starts_with("key=") {
            out.push_str("key=");
            out.push_str(SECRET);
            i += 4;
            while i < bytes.len() && !matches!(bytes[i], b'&' | b' ' | b'\'' | b'"' | b'\n' | b'\r')
            {
                i += 1;
            }
        } else if bytes[i..]
            .get(..14)
            .is_some_and(|b| b.eq_ignore_ascii_case(b"authorization:"))
        {
            out.push_str("Authorization: ");
            out.push_str(SECRET);
            i += 14;
            // Only the value: the scheme (`Bearer`, `Basic`…) and the word after it.
            let skip_blanks = |i: &mut usize| {
                while *i < bytes.len() && matches!(bytes[*i], b' ' | b'\t') {
                    *i += 1;
                }
            };
            let word = |i: &mut usize| {
                if let Some(q @ (b'"' | b'\'')) = bytes.get(*i).copied() {
                    // A quoted value: everything up to the closing quote.
                    if let Some(end) = bytes[*i + 1..].iter().position(|&b| b == q) {
                        *i += end + 2;
                        return;
                    }
                    // No closing quote (a cut-off line): hide the rest of the line.
                    while *i < bytes.len() && !matches!(bytes[*i], b'\n' | b'\r') {
                        *i += 1;
                    }
                    return;
                }
                while *i < bytes.len()
                    && !matches!(bytes[*i], b' ' | b'\t' | b'\'' | b'"' | b'\n' | b'\r')
                {
                    *i += 1;
                }
            };
            skip_blanks(&mut i);
            word(&mut i);
            let after_scheme = i;
            skip_blanks(&mut i);
            let start = i;
            word(&mut i);
            if i == start {
                i = after_scheme;
            }
        } else if boundary_before
            && bytes[i..]
                .get(..7)
                .is_some_and(|b| b.eq_ignore_ascii_case(b"bearer "))
        {
            out.push_str("Bearer ");
            out.push_str(SECRET);
            i += 7;
            while i < bytes.len() && !matches!(bytes[i], b' ' | b'\'' | b'"' | b'\n' | b'\r') {
                i += 1;
            }
        } else {
            let ch = rest.chars().next().unwrap_or(' ');
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}
