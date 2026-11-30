//! Reading and parsing the server and Caddy logs.
//!
//! The command is `docker compose logs --since 24h --timestamps --no-color --tail 2000 S [caddy]`.
//! Every line comes as `service-N  | <docker time> <what the program wrote>`; the server writes
//! `tracing` lines (`TIMESTAMP  LEVEL target: message`), Caddy writes JSON.

use crate::docker::{command_failed, Compose};
use crate::error::AdminError;
use crate::host::Host;
use crate::model::{Layout, LogLevel, LogLine, LogService};
use crate::redact::redact;
use serde_json::Value;
use std::time::Duration;

/// The most lines `fetch` gives back: the last ones.
pub const MAX_LINES: usize = 2000;
const FETCH_TIMEOUT: Duration = Duration::from_secs(30);

/// The raw text of `docker compose logs`, with `caddy` only when the layout has it.
pub async fn fetch_raw(host: &dyn Host, layout: &Layout) -> Result<String, AdminError> {
    raw(host, layout, true).await
}

/// Like `fetch_raw`, for Caddy alone; empty when there is no Caddy.
pub async fn fetch_caddy_raw(host: &dyn Host, layout: &Layout) -> Result<String, AdminError> {
    if layout.caddy_service.is_none() {
        return Ok(String::new());
    }
    raw(host, layout, false).await
}

async fn raw(host: &dyn Host, layout: &Layout, server: bool) -> Result<String, AdminError> {
    let compose = Compose { layout };
    let mut args = vec!["logs", "--since", "24h", "--timestamps", "--no-color"];
    args.extend(["--tail", "2000"]);
    if server {
        args.push(layout.service.as_str());
    }
    if let Some(caddy) = &layout.caddy_service {
        args.push(caddy.as_str());
    }
    let out = host.run(&compose.cmd(&args).timeout(FETCH_TIMEOUT)).await?;
    if !out.success() {
        return Err(command_failed(&out));
    }
    Ok(out.stdout)
}

/// The last 2000 lines of the server and Caddy, oldest first, with the secrets taken out.
pub async fn fetch(host: &dyn Host, layout: &Layout) -> Result<Vec<LogLine>, AdminError> {
    let raw = fetch_raw(host, layout).await?;
    Ok(parse(&raw, layout))
}

/// Turns the output of `docker compose logs` into lines.
pub fn parse(raw: &str, layout: &Layout) -> Vec<LogLine> {
    let mut lines: Vec<LogLine> = raw.lines().filter_map(|l| parse_line(l, layout)).collect();
    // Compose prints each container's stream as it comes; Docker's times have a fixed width.
    if lines.iter().all(|l| l.at.is_some()) {
        lines.sort_by(|a, b| a.at.cmp(&b.at));
    }
    let skip = lines.len().saturating_sub(MAX_LINES);
    lines.drain(..skip);
    lines
}

/// The text of the last error of the certificate in Caddy's log (the ACME client or a
/// challenge), cleaned; `None` when there is none.
pub fn last_acme_error(raw: &str, layout: &Layout) -> Option<String> {
    raw.lines()
        .filter_map(|l| {
            let (service, _, body) = split_line(l, layout);
            let json: Value = serde_json::from_str(body.trim()).ok()?;
            if service != LogService::Caddy || caddy_level(&json) != LogLevel::Error {
                return None;
            }
            let lower = body.to_ascii_lowercase();
            (lower.contains("acme") || lower.contains("challenge"))
                .then(|| redact(&caddy_text(&json), &[]))
        })
        .next_back()
}

/// `(service, docker time, what the program wrote)`.
fn split_line<'a>(line: &'a str, layout: &Layout) -> (LogService, Option<String>, &'a str) {
    let (prefix, rest) = match line.split_once('|') {
        Some((p, r)) if !p.trim().is_empty() && !p.trim().contains(char::is_whitespace) => {
            (p.trim(), r)
        }
        _ => ("", line),
    };
    let rest = rest.strip_prefix(' ').unwrap_or(rest);
    let name = match prefix.rsplit_once('-') {
        Some((n, d)) if !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()) => n,
        _ => prefix,
    };
    let caddy = layout.caddy_service.as_deref();
    let service = if !name.is_empty() && Some(name) == caddy {
        LogService::Caddy
    } else if !name.is_empty() || !rest.trim_start().starts_with('{') {
        LogService::Server
    } else {
        LogService::Caddy
    };
    let (at, body) = match rest.split_once(' ') {
        Some((t, b)) if looks_like_time(t) => (Some(t.to_string()), b),
        _ if looks_like_time(rest.trim()) => (Some(rest.trim().to_string()), ""),
        _ => (None, rest),
    };
    (service, at, body)
}

/// `2026-11-30T10:00:00.123Z`: the shape Docker and `tracing` write.
fn looks_like_time(t: &str) -> bool {
    let b = t.as_bytes();
    b.len() >= 19
        && b[4] == b'-'
        && b[7] == b'-'
        && b[10] == b'T'
        && b[..4].iter().all(u8::is_ascii_digit)
}

fn parse_line(line: &str, layout: &Layout) -> Option<LogLine> {
    let line = strip_ansi(line.trim_end_matches('\r'));
    if line.trim().is_empty() {
        return None;
    }
    let (service, at, body) = split_line(&line, layout);
    let body = body.trim();
    if body.is_empty() {
        return None;
    }
    let (level, text) = match serde_json::from_str::<Value>(body) {
        Ok(json) if json.is_object() => (caddy_level(&json), caddy_text(&json)),
        _ => tracing_line(body),
    };
    Some(LogLine {
        at,
        service,
        level,
        text: redact(&text, &[]),
    })
}

fn tracing_line(body: &str) -> (LogLevel, String) {
    let mut rest = body.trim_start();
    // The time `tracing` wrote itself.
    if let Some((first, after)) = rest.split_once(char::is_whitespace) {
        if looks_like_time(first) {
            rest = after.trim_start();
        }
    }
    if let Some((word, after)) = rest.split_once(char::is_whitespace) {
        if let Some(level) = level_of(word) {
            return (level, after.trim().to_string());
        }
    }
    (LogLevel::Info, body.to_string())
}

fn level_of(word: &str) -> Option<LogLevel> {
    match word.to_ascii_uppercase().as_str() {
        "ERROR" | "FATAL" | "PANIC" | "CRITICAL" => Some(LogLevel::Error),
        "WARN" | "WARNING" => Some(LogLevel::Warn),
        "INFO" | "DEBUG" | "TRACE" => Some(LogLevel::Info),
        _ => None,
    }
}

fn caddy_level(json: &Value) -> LogLevel {
    json.get("level")
        .and_then(Value::as_str)
        .and_then(level_of)
        .unwrap_or(LogLevel::Info)
}

fn caddy_text(json: &Value) -> String {
    let field = |k: &str| {
        json.get(k)
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    };
    let msg = field("msg")
        .or_else(|| field("message"))
        .unwrap_or_default();
    if let Some(err) = field("error") {
        format!("{msg}: {err}")
    } else if let Some(host) = field("host") {
        format!("{msg} ({host})")
    } else {
        msg
    }
}

fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' && chars.peek() == Some(&'[') {
            chars.next();
            for n in chars.by_ref() {
                if n.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// The text `logs_save` writes: one line each, cleaned.
pub fn to_text(lines: &[LogLine]) -> String {
    let mut out = String::new();
    for l in lines {
        let level = match l.level {
            LogLevel::Info => "INFO",
            LogLevel::Warn => "WARN",
            LogLevel::Error => "ERROR",
        };
        let service = match l.service {
            LogService::Server => "server",
            LogService::Caddy => "caddy",
        };
        out.push_str(&format!(
            "{} [{service}] {level} {}\n",
            l.at.as_deref().unwrap_or("-"),
            l.text
        ));
    }
    redact(&out, &[])
}
