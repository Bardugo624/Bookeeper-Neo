//! Progress and the technical lines: the `Sink` that carries them to the page.

use crate::error::AdminError;
use crate::host::{Cmd, Host, Output};
use crate::model::{OpKind, ProgressEvent, ServerId, TechKind, TechLine};
use std::sync::Mutex;

/// The most lines of output a command shows.
const MAX_OUT_LINES: usize = 40;

pub trait Sink: Send + Sync {
    fn progress(&self, e: ProgressEvent);
    fn tech(&self, l: TechLine);
}

/// Drops everything.
pub struct NullSink;

impl Sink for NullSink {
    fn progress(&self, _e: ProgressEvent) {}
    fn tech(&self, _l: TechLine) {}
}

/// Keeps everything, for tests.
#[derive(Default)]
pub struct VecSink {
    progress: Mutex<Vec<ProgressEvent>>,
    tech: Mutex<Vec<TechLine>>,
}

impl VecSink {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn progress_events(&self) -> Vec<ProgressEvent> {
        self.progress
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }

    pub fn tech_lines(&self) -> Vec<TechLine> {
        self.tech.lock().unwrap_or_else(|p| p.into_inner()).clone()
    }
}

impl Sink for VecSink {
    fn progress(&self, e: ProgressEvent) {
        self.progress
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .push(e);
    }

    fn tech(&self, l: TechLine) {
        self.tech.lock().unwrap_or_else(|p| p.into_inner()).push(l);
    }
}

/// Runs `cmd` on `host`, showing the command, its output (cleaned of secrets, the last 40 lines)
/// and the result. Gives back the real output: the caller may need what is in it.
pub async fn run_logged(
    host: &dyn Host,
    sink: &dyn Sink,
    id: &ServerId,
    op: OpKind,
    cmd: &Cmd,
) -> Result<Output, AdminError> {
    let line = |kind: TechKind, text: String| TechLine {
        server_id: id.clone(),
        op,
        kind,
        text,
    };
    sink.tech(line(TechKind::Cmd, clean(&cmd.display())));
    match host.run(cmd).await {
        Ok(out) => {
            let mut shown: Vec<&str> = Vec::new();
            shown.extend(out.stdout.lines());
            shown.extend(out.stderr.lines());
            let skip = shown.len().saturating_sub(MAX_OUT_LINES);
            for l in shown.into_iter().skip(skip) {
                sink.tech(line(TechKind::Out, clean(l)));
            }
            if out.status == 0 {
                sink.tech(line(TechKind::Ok, "fatto".into()));
            } else {
                sink.tech(line(TechKind::Err, format!("exit {}", out.status)));
            }
            Ok(out)
        }
        Err(e) => {
            sink.tech(line(TechKind::Err, clean(&e.to_string())));
            Err(e)
        }
    }
}

const CODE_ALPHABET: &str = "ABCDEFGHJKMNPQRSTUVWXYZ23456789";

fn is_code_at(b: &[u8]) -> bool {
    // XXXX-XXXX-XXXX
    b.len() >= 14
        && b[..14].iter().enumerate().all(|(i, c)| {
            if i == 4 || i == 9 {
                *c == b'-'
            } else {
                CODE_ALPHABET.as_bytes().contains(c)
            }
        })
}

/// A stand-in until `redact::redact` takes over: setup codes, `key=…` and `Authorization`/`Bearer`.
fn clean(text: &str) -> String {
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
        } else if (i == 0 || !bytes[i - 1].is_ascii_alphanumeric()) && rest.starts_with("key=") {
            out.push_str("key=‹segreto›");
            i += 4;
            while i < bytes.len() && !matches!(bytes[i], b'&' | b' ' | b'\'' | b'"' | b'\n' | b'\r')
            {
                i += 1;
            }
        } else if bytes[i..]
            .get(..14)
            .is_some_and(|b| b.eq_ignore_ascii_case(b"authorization:"))
        {
            out.push_str("Authorization: ‹segreto›");
            i += 14;
            while i < bytes.len() && !matches!(bytes[i], b'\n' | b'\r') {
                i += 1;
            }
        } else if bytes[i..]
            .get(..7)
            .is_some_and(|b| b.eq_ignore_ascii_case(b"bearer "))
        {
            out.push_str("Bearer ‹segreto›");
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

#[cfg(test)]
mod clean_tests {
    use super::clean;

    #[test]
    fn non_ascii_text_does_not_panic() {
        assert_eq!(clean("abcdefghijklm… done ✔"), "abcdefghijklm… done ✔");
        assert_eq!(clean("Authorization: x è"), "Authorization: ‹segreto›");
    }
}
