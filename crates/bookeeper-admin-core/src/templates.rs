//! The files written to a server: compose, env, Caddyfile and the marker.
//! The text is the one of `CONTRATTO.md` §8, line for line.

use crate::model::ServerId;

/// The name of the key in `.env` and in the compose file.
pub const GOOGLE_KEY: &str = "BOOKEEPER_GOOGLE_BOOKS_KEY";

/// The file that says a folder is Admin's.
pub const MARKER_FILE: &str = ".bookeeper-admin.json";

/// The compose file of a VPS with Caddy in front of the server.
pub fn compose_caddy(domain: &str, caddy_image: &str) -> String {
    format!(
        r#"# Scritto da Bookeeper Admin.
name: bookeeper
services:
  server:
    image: bookeeper-server:current
    environment:
      BOOKEEPER_TLS: "off"
      BOOKEEPER_PUBLIC_URL: https://{domain}
      BOOKEEPER_GOOGLE_BOOKS_KEY: ${{BOOKEEPER_GOOGLE_BOOKS_KEY:-}}
    volumes:
      - ./data:/data
    restart: unless-stopped
    mem_limit: 256m
  caddy:
    image: {caddy_image}
    ports:
      - "80:80"
      - "443:443"
      - "443:443/udp"
    volumes:
      - ./Caddyfile:/etc/caddy/Caddyfile:ro
      - caddy-data:/data
      - caddy-config:/config
    restart: unless-stopped
volumes:
  caddy-data:
  caddy-config:
"#
    )
}

/// The compose file of a VPS behind a web server that is not Admin's: loopback only.
pub fn compose_external(public_url: &str) -> String {
    format!(
        r#"# Scritto da Bookeeper Admin.
name: bookeeper
services:
  server:
    image: bookeeper-server:current
    environment:
      BOOKEEPER_TLS: "off"
      BOOKEEPER_PUBLIC_URL: {public_url}
      BOOKEEPER_GOOGLE_BOOKS_KEY: ${{BOOKEEPER_GOOGLE_BOOKS_KEY:-}}
    ports:
      - "127.0.0.1:7842:7842"
    volumes:
      - ./data:/data
    restart: unless-stopped
    mem_limit: 256m
"#
    )
}

/// The compose file at home: its own HTTPS, a named volume, no proxy.
pub fn compose_home(short_id: &str, port: u16) -> String {
    format!(
        r#"# Scritto da Bookeeper Admin.
name: bookeeper-{short_id}
services:
  server:
    image: bookeeper-server:current
    environment:
      BOOKEEPER_TLS: self
      BOOKEEPER_MDNS: "off"
      BOOKEEPER_GOOGLE_BOOKS_KEY: ${{BOOKEEPER_GOOGLE_BOOKS_KEY:-}}
    ports:
      - "{port}:7842"
    volumes:
      - data:/data
    restart: unless-stopped
    mem_limit: 256m
volumes:
  data:
"#
    )
}

/// The Caddyfile: the global block only with an email.
pub fn caddyfile(domain: &str, email: Option<&str>) -> String {
    let global = match email.map(str::trim).filter(|e| !e.is_empty()) {
        Some(email) => format!("{{\n\temail {email}\n}}\n\n"),
        None => String::new(),
    };
    format!("{global}{domain} {{\n\tencode zstd gzip\n\treverse_proxy server:7842\n}}\n")
}

/// `.bookeeper-admin.json`: `proxy` is `caddy` or `external`.
pub fn marker(id: &ServerId, proxy: &str) -> String {
    let text = |v: &str| serde_json::Value::from(v).to_string();
    format!(
        r#"{{"layout":1,"serverId":{},"proxy":{}}}"#,
        text(id),
        text(proxy)
    )
}

fn clean(key: &str) -> String {
    key.chars().filter(|c| !c.is_control()).collect()
}

/// `BOOKEEPER_GOOGLE_BOOKS_KEY=<key>` with its newline; an empty key leaves the value empty.
pub fn env_line(key: &str) -> String {
    format!("{GOOGLE_KEY}={}\n", clean(key))
}

/// `existing` with the line of the key replaced, or added at the end. The other lines stay as they are.
pub fn merge_env(existing: &str, key: &str) -> String {
    let line = env_line(key);
    let mut out = String::new();
    let mut replaced = false;
    for l in existing.lines() {
        let is_key = l
            .trim_start()
            .strip_prefix("export ")
            .unwrap_or(l.trim_start())
            .starts_with(&format!("{GOOGLE_KEY}="));
        if is_key {
            if !replaced {
                out.push_str(&line);
                replaced = true;
            }
        } else {
            out.push_str(l);
            out.push('\n');
        }
    }
    if !replaced {
        out.push_str(&line);
    }
    out
}
