//! Releases: the manifest, its signature and the image files.

use crate::error::{AdminError, ErrorCode};
use crate::model::Channel;
use crate::net::Net;
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Where the server releases live unless `BOOKEEPER_UPDATES_BASE` says otherwise.
pub const BASE: &str = "https://updates.neokeeper.dev/v2";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageFile {
    pub file: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub version: String,
    pub pub_date: String,
    pub notes: String,
    pub caddy_image: String,
    /// `linux-amd64`, `linux-arm64`.
    pub images: BTreeMap<String, ImageFile>,
}

#[derive(Deserialize)]
struct Pointer {
    manifest: String,
}

fn sig_invalid(detail: &str) -> AdminError {
    AdminError::new(ErrorCode::SignatureInvalid, Some(detail.to_string()))
}

fn unavailable(detail: String) -> AdminError {
    AdminError::new(ErrorCode::ReleaseUnavailable, Some(detail))
}

fn channel_name(c: Channel) -> &'static str {
    match c {
        Channel::Stable => "stable",
        Channel::Beta => "beta",
    }
}

/// `<base>/server/<channel>.json` → manifest + `.sig` → signature checked → `Manifest`.
pub async fn fetch_latest(
    net: &dyn Net,
    base: &str,
    channel: Channel,
    pubkey: Option<&str>,
) -> Result<Manifest, AdminError> {
    let pubkey = pubkey
        .filter(|k| !k.trim().is_empty())
        .ok_or_else(|| sig_invalid("no public key"))?;
    let base = base.trim_end_matches('/');
    let folder = format!("{base}/server/");
    let pointer_url = format!("{folder}{}.json", channel_name(channel));
    let pointer_bytes = net
        .get_bytes(&pointer_url)
        .await
        .map_err(|e| unavailable(format!("{pointer_url}: {e}")))?;
    let pointer: Pointer = serde_json::from_slice(&pointer_bytes)
        .map_err(|e| unavailable(format!("{pointer_url}: {e}")))?;
    let manifest_url = pointer.manifest;
    if !is_inside(&folder, &manifest_url) {
        return Err(unavailable(format!("pointer outside {folder}")));
    }
    let manifest_bytes = net
        .get_bytes(&manifest_url)
        .await
        .map_err(|e| unavailable(format!("{manifest_url}: {e}")))?;
    let sig_bytes = net
        .get_bytes(&format!("{manifest_url}.sig"))
        .await
        .map_err(|_| sig_invalid("no signature"))?;
    let sig = String::from_utf8(sig_bytes).map_err(|_| sig_invalid("signature is not text"))?;
    verify(pubkey, &sig, &manifest_bytes)?;
    serde_json::from_slice(&manifest_bytes).map_err(|e| unavailable(format!("manifest: {e}")))
}

/// The parsed `url` stays under `folder`: same scheme, host and port, and the path segments of
/// the folder are a prefix of its own, with no `.` or `..` (encoded or not).
fn is_inside(folder: &str, url: &str) -> bool {
    let (Ok(folder), Ok(url)) = (url::Url::parse(folder), url::Url::parse(url)) else {
        return false;
    };
    if folder.scheme() != url.scheme()
        || folder.host_str() != url.host_str()
        || folder.port_or_known_default() != url.port_or_known_default()
        || url.query().is_some()
        || !url.username().is_empty()
    {
        return false;
    }
    let segments = |u: &url::Url| -> Option<Vec<String>> {
        Some(u.path_segments()?.map(String::from).collect())
    };
    let (Some(base), Some(got)) = (segments(&folder), segments(&url)) else {
        return false;
    };
    // `folder` ends with `/`, so its last segment is empty.
    let base = &base[..base.len() - 1];
    got.len() > base.len()
        && got[..base.len()] == *base
        && got[base.len()..].iter().all(|s| {
            let lower = s.to_ascii_lowercase();
            !matches!(
                lower.as_str(),
                "" | "." | ".." | "%2e" | "%2e%2e" | ".%2e" | "%2e."
            ) && !lower.contains("%2f")
                && !lower.contains("%5c")
        })
}

pub fn is_prerelease(v: &str) -> bool {
    semver::Version::parse(v.trim().trim_start_matches('v')).is_ok_and(|v| !v.pre.is_empty())
}

fn decode_text(b64: &str) -> Result<String, AdminError> {
    let compact: String = b64.split_whitespace().collect();
    let raw = base64::engine::general_purpose::STANDARD
        .decode(compact)
        .map_err(|_| sig_invalid("not base64"))?;
    String::from_utf8(raw).map_err(|_| sig_invalid("not text"))
}

/// The signature the way Tauri writes it: `pubkey_b64` and `sig_b64` are base64 of the minisign texts.
pub fn verify(pubkey_b64: &str, sig_b64: &str, data: &[u8]) -> Result<(), AdminError> {
    let key = minisign_verify::PublicKey::decode(&decode_text(pubkey_b64)?)
        .map_err(|e| sig_invalid(&format!("public key: {e}")))?;
    let sig = minisign_verify::Signature::decode(&decode_text(sig_b64)?)
        .map_err(|e| sig_invalid(&format!("signature: {e}")))?;
    key.verify(data, &sig, false)
        .map_err(|e| sig_invalid(&e.to_string()))
}

/// `<base>/server/<version>/<file>`.
pub fn image_url(base: &str, version: &str, file: &str) -> String {
    format!("{}/server/{version}/{file}", base.trim_end_matches('/'))
}

pub fn arch_key(arch: &str) -> Option<&'static str> {
    match arch.trim() {
        "x86_64" | "amd64" => Some("linux-amd64"),
        "aarch64" | "arm64" => Some("linux-arm64"),
        _ => None,
    }
}

/// Semver order: a pre-release is older than its release, so a beta is not newer than the stable.
pub fn is_newer(candidate: &str, current: &str) -> bool {
    let parse = |s: &str| semver::Version::parse(s.trim().trim_start_matches('v')).ok();
    match (parse(candidate), parse(current)) {
        (Some(c), Some(cur)) => c > cur,
        _ => false,
    }
}
