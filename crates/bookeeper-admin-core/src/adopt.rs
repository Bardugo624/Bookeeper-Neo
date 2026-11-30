//! Adoption of an existing server folder: scanning it and taking it over.

use crate::docker::Compose;
use crate::error::AdminError;
use crate::host::{Cmd, Host};
use crate::model::{AdoptFound, Layout, ProxyKind};
use serde_json::Value;

const IMAGE_NAME: &str = "bookeeper-server";
const L_DIR: &str = "com.docker.compose.project.working_dir";
const L_FILES: &str = "com.docker.compose.project.config_files";
const L_PROJECT: &str = "com.docker.compose.project";
const L_SERVICE: &str = "com.docker.compose.service";

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// The container to take: one with a `bookeeper-server` image, a running one first.
async fn find_container(host: &dyn Host, sudo: bool) -> Result<Option<String>, AdminError> {
    let ps = host
        .run(
            &Cmd::new("docker")
                .args(&["ps", "-a", "--format", "{{json .}}"])
                .sudo(sudo),
        )
        .await?;
    if !ps.success() {
        return Ok(None);
    }
    let mut found: Vec<(bool, String)> = Vec::new();
    for line in ps.stdout.lines() {
        let Ok(row) = serde_json::from_str::<Value>(line.trim()) else {
            continue;
        };
        if !text(&row, "Image").contains(IMAGE_NAME) {
            continue;
        }
        let running = text(&row, "State") == "running" || text(&row, "Status").starts_with("Up");
        found.push((running, text(&row, "ID").to_string()));
    }
    found.sort_by_key(|(running, _)| !*running);
    Ok(found.into_iter().map(|(_, id)| id).next())
}

fn env_of(inspect: &Value) -> Vec<(String, String)> {
    inspect
        .pointer("/Config/Env")
        .and_then(Value::as_array)
        .map(|vars| {
            vars.iter()
                .filter_map(Value::as_str)
                .filter_map(|kv| kv.split_once('='))
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect()
        })
        .unwrap_or_default()
}

/// What `docker ps` and `docker inspect` say about a Bookeeper server on `host`: where it lives,
/// what it runs, who gives it HTTPS. `None` when there is none, or it was not started by Compose.
pub async fn scan(host: &dyn Host, sudo: bool) -> Result<Option<(AdoptFound, Layout)>, AdminError> {
    let Some(container) = find_container(host, sudo).await? else {
        return Ok(None);
    };
    let inspect = host
        .run(&Cmd::new("docker").args(&["inspect", &container]).sudo(sudo))
        .await?;
    if !inspect.success() {
        return Ok(None);
    }
    let Ok(parsed) = serde_json::from_str::<Value>(inspect.stdout.trim()) else {
        return Ok(None);
    };
    let Some(one) = parsed.as_array().and_then(|a| a.first()).or(Some(&parsed)) else {
        return Ok(None);
    };
    let label = |name: &str| {
        one.pointer("/Config/Labels")
            .and_then(|l| l.get(name))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(str::to_string)
    };
    let (Some(dir), Some(project), Some(service)) =
        (label(L_DIR), label(L_PROJECT), label(L_SERVICE))
    else {
        return Ok(None);
    };
    let compose_file = match label(L_FILES)
        .and_then(|f| f.split(',').next().map(|f| f.trim().to_string()))
        .filter(|f| !f.is_empty())
    {
        Some(f) if f.starts_with('/') => f,
        Some(f) => format!("{}/{f}", dir.trim_end_matches('/')),
        None => return Ok(None),
    };
    let image_ref = one
        .pointer("/Config/Image")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();

    let compose_text = host
        .read_file(&compose_file)
        .await?
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default();
    let env_file = compose_text
        .contains("${BOOKEEPER_GOOGLE_BOOKS_KEY")
        .then(|| format!("{}/.env", dir.trim_end_matches('/')));

    let env = env_of(one);
    let var = |k: &str| {
        env.iter()
            .find(|(name, _)| name == k)
            .map(|(_, v)| v.as_str())
    };
    let public = var("BOOKEEPER_PUBLIC_URL")
        .map(str::trim)
        .filter(|u| u.starts_with("https://"))
        .map(str::to_string);
    let (proxy, public_url) = if var("BOOKEEPER_TLS") == Some("self") {
        (ProxyKind::SelfTls, None)
    } else if public.is_some() {
        (ProxyKind::External, public)
    } else {
        (ProxyKind::None, None)
    };

    let layout = Layout {
        dir: dir.clone(),
        compose_file,
        project,
        service: service.clone(),
        image_ref: image_ref.clone(),
        caddy_service: None,
        env_file,
        sudo,
        marker: false,
    };
    let version = match host
        .run(&Compose { layout: &layout }.cmd(&[
            "exec",
            "-T",
            &service,
            "bookeeper-server",
            "--version",
        ]))
        .await
    {
        Ok(out) if out.success() => out
            .stdout
            .split_whitespace()
            .rev()
            .find(|w| {
                w.trim_start_matches('v')
                    .starts_with(|c: char| c.is_ascii_digit())
            })
            .map(|w| w.trim_start_matches('v').to_string()),
        _ => None,
    };
    let found = AdoptFound {
        dir,
        service,
        image_ref,
        version,
        proxy,
        public_url,
        google_key_from_env: layout.env_file.is_some(),
    };
    Ok(Some((found, layout)))
}
