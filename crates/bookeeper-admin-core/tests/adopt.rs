use bookeeper_admin_core::adopt::scan;
use bookeeper_admin_core::host::{FakeHost, HostKind};
use bookeeper_admin_core::model::ProxyKind;
use serde_json::json;

/// What `docker ps -a` and `docker inspect` say for `ops/vps/deploy/docker-compose.yml`.
fn deploy_host() -> FakeHost {
    let host = FakeHost::new(HostKind::Ssh);
    let ps = [
        json!({"ID": "aaa111", "Image": "caddy:2", "Names": "caddy", "State": "running"}),
        json!({"ID": "9f8e7d6c5b4a", "Image": "bookeeper-server:deploy", "Names": "bookeeper", "State": "running", "Status": "Up 3 days"}),
    ]
    .iter()
    .map(|r| r.to_string())
    .collect::<Vec<_>>()
    .join("\n");
    host.ok("sudo -n docker ps -a --format", &format!("{ps}\n"));
    let inspect = json!([{
        "Id": "9f8e7d6c5b4a0000",
        "Name": "/bookeeper",
        "Config": {
            "Image": "bookeeper-server:deploy",
            "Env": [
                "PATH=/usr/bin",
                "BOOKEEPER_TLS=off",
                "BOOKEEPER_PUBLIC_URL=https://mobile.neokeeper.dev",
                "BOOKEEPER_GOOGLE_BOOKS_KEY="
            ],
            "Labels": {
                "com.docker.compose.project": "bookeeper",
                "com.docker.compose.project.working_dir": "/opt/bookeeper",
                "com.docker.compose.project.config_files": "/opt/bookeeper/docker-compose.yml",
                "com.docker.compose.service": "bookeeper"
            }
        }
    }]);
    host.ok("sudo -n docker inspect 9f8e7d6c5b4a", &inspect.to_string());
    host.put_file(
        "/opt/bookeeper/docker-compose.yml",
        include_bytes!("../../../ops/vps/deploy/docker-compose.yml"),
    );
    host.ok(
        "sudo -n docker compose -f /opt/bookeeper/docker-compose.yml -p bookeeper exec -T bookeeper bookeeper-server --version",
        "bookeeper-server 2.5.0\n",
    );
    host
}

#[tokio::test]
async fn scan_finds_the_deploy_layout() {
    let host = deploy_host();
    let (found, layout) = scan(&host, true).await.unwrap().unwrap();
    assert_eq!(found.dir, "/opt/bookeeper");
    assert_eq!(found.service, "bookeeper");
    assert_eq!(found.image_ref, "bookeeper-server:deploy");
    assert_eq!(found.version.as_deref(), Some("2.5.0"));
    assert_eq!(found.proxy, ProxyKind::External);
    assert_eq!(
        found.public_url.as_deref(),
        Some("https://mobile.neokeeper.dev")
    );
    assert!(found.google_key_from_env);

    assert_eq!(layout.dir, "/opt/bookeeper");
    assert_eq!(layout.compose_file, "/opt/bookeeper/docker-compose.yml");
    assert_eq!(layout.project, "bookeeper");
    assert_eq!(layout.service, "bookeeper");
    assert_eq!(layout.image_ref, "bookeeper-server:deploy");
    assert_eq!(layout.env_file.as_deref(), Some("/opt/bookeeper/.env"));
    assert_eq!(layout.caddy_service, None);
    assert!(layout.sudo);
    assert!(!layout.marker);
}

#[tokio::test]
async fn a_compose_that_does_not_read_the_key_has_no_env_file() {
    let host = deploy_host();
    host.put_file(
        "/opt/bookeeper/docker-compose.yml",
        b"services:\n  bookeeper:\n    image: bookeeper-server:deploy\n",
    );
    let (found, layout) = scan(&host, true).await.unwrap().unwrap();
    assert!(!found.google_key_from_env);
    assert_eq!(layout.env_file, None);
}

#[tokio::test]
async fn self_tls_is_told_from_an_external_proxy() {
    let host = FakeHost::new(HostKind::Local);
    host.ok(
        "docker ps -a",
        "{\"ID\":\"abc\",\"Image\":\"ghcr.io/x/bookeeper-server:2.5.0\",\"State\":\"exited\"}\n",
    );
    host.ok(
        "docker inspect abc",
        &json!([{"Config": {"Image": "ghcr.io/x/bookeeper-server:2.5.0",
            "Env": ["BOOKEEPER_TLS=self"],
            "Labels": {
                "com.docker.compose.project": "home",
                "com.docker.compose.project.working_dir": "/srv/home",
                "com.docker.compose.project.config_files": "compose.yaml",
                "com.docker.compose.service": "server"}}}])
        .to_string(),
    );
    let (found, layout) = scan(&host, false).await.unwrap().unwrap();
    assert_eq!(found.proxy, ProxyKind::SelfTls);
    assert_eq!(found.public_url, None);
    assert_eq!(
        found.version, None,
        "a stopped container has no version to give"
    );
    assert_eq!(layout.compose_file, "/srv/home/compose.yaml");
    assert!(!layout.sudo);
}

#[tokio::test]
async fn scan_without_bookeeper_is_none() {
    let host = FakeHost::new(HostKind::Ssh);
    host.ok(
        "docker ps -a",
        "{\"ID\":\"aaa\",\"Image\":\"caddy:2\",\"State\":\"running\"}\n",
    );
    assert!(scan(&host, false).await.unwrap().is_none());

    let no_docker = FakeHost::new(HostKind::Ssh);
    assert!(scan(&no_docker, false).await.unwrap().is_none());
}
