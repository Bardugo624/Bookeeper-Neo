use bookeeper_admin_core::templates::*;

#[test]
fn caddy_compose_matches_the_contract() {
    let expected = r#"# Scritto da Bookeeper Admin.
name: bookeeper
services:
  server:
    image: bookeeper-server:current
    environment:
      BOOKEEPER_TLS: "off"
      BOOKEEPER_PUBLIC_URL: https://libri.famigliarossi.it
      BOOKEEPER_GOOGLE_BOOKS_KEY: ${BOOKEEPER_GOOGLE_BOOKS_KEY:-}
    volumes:
      - ./data:/data
    restart: unless-stopped
    mem_limit: 256m
  caddy:
    image: caddy:2-alpine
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
"#;
    assert_eq!(
        compose_caddy("libri.famigliarossi.it", "caddy:2-alpine"),
        expected
    );
}

#[test]
fn external_compose_publishes_loopback_only() {
    let text = compose_external("https://mobile.example.org");
    assert!(text.contains("BOOKEEPER_PUBLIC_URL: https://mobile.example.org\n"));
    assert!(text.contains("      - \"127.0.0.1:7842:7842\"\n"));
    assert!(!text.contains("caddy"));
    assert!(!text.contains("\nvolumes:"));
    assert!(text.contains("      - ./data:/data\n"));
    assert!(text.contains("BOOKEEPER_TLS: \"off\""));
}

#[test]
fn home_compose_uses_self_tls_and_a_named_volume() {
    let text = compose_home("a1b2c3", 7843);
    assert!(text.contains("name: bookeeper-a1b2c3\n"));
    assert!(text.contains("BOOKEEPER_TLS: self\n"));
    assert!(text.contains("BOOKEEPER_MDNS: \"off\"\n"));
    assert!(text.contains("      - \"7843:7842\"\n"));
    assert!(text.contains("      - data:/data\n"));
    assert!(text.ends_with("volumes:\n  data:\n"));
    assert!(!text.contains("PUBLIC_URL"));
    assert!(!text.contains("caddy"));
}

#[test]
fn caddyfile_with_and_without_email() {
    assert_eq!(
        caddyfile("libri.example.org", Some("anna@example.org")),
        "{\n\temail anna@example.org\n}\n\nlibri.example.org {\n\tencode zstd gzip\n\treverse_proxy server:7842\n}\n"
    );
    let plain = "libri.example.org {\n\tencode zstd gzip\n\treverse_proxy server:7842\n}\n";
    assert_eq!(caddyfile("libri.example.org", None), plain);
    assert_eq!(caddyfile("libri.example.org", Some("  ")), plain);
}

#[test]
fn merge_env_keeps_other_lines() {
    assert_eq!(env_line(""), "BOOKEEPER_GOOGLE_BOOKS_KEY=\n");
    assert_eq!(env_line("AIza1"), "BOOKEEPER_GOOGLE_BOOKS_KEY=AIza1\n");
    // A key cannot carry a second line into the file.
    assert_eq!(env_line("a\nb=c"), "BOOKEEPER_GOOGLE_BOOKS_KEY=ab=c\n");

    let existing = "# mine\nTZ=Europe/Rome\nBOOKEEPER_GOOGLE_BOOKS_KEY=old\nOTHER=1\n";
    assert_eq!(
        merge_env(existing, "new"),
        "# mine\nTZ=Europe/Rome\nBOOKEEPER_GOOGLE_BOOKS_KEY=new\nOTHER=1\n"
    );
    assert_eq!(
        merge_env("TZ=Europe/Rome", "k"),
        "TZ=Europe/Rome\nBOOKEEPER_GOOGLE_BOOKS_KEY=k\n"
    );
    assert_eq!(merge_env("", "k"), "BOOKEEPER_GOOGLE_BOOKS_KEY=k\n");
    assert_eq!(
        merge_env("BOOKEEPER_GOOGLE_BOOKS_KEY=old\n", ""),
        "BOOKEEPER_GOOGLE_BOOKS_KEY=\n"
    );
}

#[test]
fn marker_json() {
    let text = marker(&"abc123def456".to_string(), "caddy");
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        v,
        serde_json::json!({"layout": 1, "serverId": "abc123def456", "proxy": "caddy"})
    );
    assert_eq!(
        marker(&"x".to_string(), "external"),
        r#"{"layout":1,"serverId":"x","proxy":"external"}"#
    );
}
