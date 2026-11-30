Leggi prima `docs/forge/fase-14/CONTRATTO.md` (§6.5, §7, §8, §9) e la specifica `docs/superpowers/specs/2026-11-30-bookeeper-admin-design.md` («Aggiungere un server», «Collegare un server che c'è già», «La disposizione sulla VPS», «Il primo invito e l'accesso all'API»). La disposizione di oggi sulla VPS è in `ops/vps/deploy/docker-compose.yml`.

# Admin: Docker, l'installazione guidata, il primo invito e il collegamento

## Cosa fare

**`net.rs`: `RealNet`:**
- `resolve` con `tokio::net::lookup_host`;
- `cert` con `tls::probe`;
- `health` e `setup_status` con `api::Api`;
- `get_bytes` e `download` con `reqwest` (download a pezzi, `on_progress` al massimo 4 volte al secondo, prima in `<dest>.part` e poi il rename).

**`templates.rs`:** i file del §8, **esattamente** con quelle righe:
- `compose_caddy(domain, caddy_image)`, `compose_external(public_url)`, `compose_home(short_id, port)`;
- `caddyfile(domain, email)`, `marker(id, proxy)`;
- `env_line(key)`, e `merge_env(existing, key)` che sostituisce o aggiunge `BOOKEEPER_GOOGLE_BOOKS_KEY=…` e lascia le altre righe.

**`docker.rs`:** `Compose`, `download_image`, `load_image`, `container_started_at` e `health_via`, come il §6.5, con i comandi del §7.
- **`download_image`:**
  - sulla VPS, `curl -#` su `.part`: la frazione viene dallo stderr (`(\d+(?:[.,]\d+)?)%`, al massimo 4 volte al secondo), poi `mv` e `sha256sum`;
  - in casa, `net.download` e lo SHA-256 in Rust;
  - un'impronta diversa è `checksum_mismatch`, e il file si cancella.
- **`load_image`:** legge `Loaded image: bookeeper-server:<v>`.
- **`health_via`:**
  - con `public_url`, `net.health`;
  - senza, sulla VPS, `curl` in loopback.

**`install.rs`:**
- **`checks`,** gli elementi del §2 (`CheckItem`) nell'ordine della specifica.
  - **In casa:**
    - `docker` (manca → `fix: downloadDocker`), `compose`;
    - `port`: `TcpListener` su `0.0.0.0:<porta>`; occupata → `fix: changePort`, con `params.suggested` = la prima libera da 7843;
    - `disk`: almeno 2 GiB, con `sysinfo`;
    - `system` e `arch`;
    - `sharing`: se `https://127.0.0.1:7842/api/v1/server` risponde con `tls: self` (certificato accettato senza controllo, solo per questa domanda), uno stato `problem` che spiega la condivisione dell'app.
  - **Sulla VPS:**
    - `system` (da `/etc/os-release`; `canInstallDocker` su Debian 12/13 e Ubuntu 22.04/24.04), `arch` (`unsupported_arch` fuori da amd64/arm64);
    - `root`;
    - `docker` (manca → `fix: installDocker` se si può), `compose`;
    - `ports` (80 e 443 da `ss -H -ltnp`; occupate → `fix: useExternal`, con il nome del processo in `params.by`), `port` (7842 in loopback);
    - `disk` (`df -Pk /opt`);
    - `existing`: un container con immagine `bookeeper-server`, o `/opt/bookeeper` senza il segno → `fix: adopt`.
- **`install_docker`:** i passi del §7, solo se `canInstallDocker`. Ogni comando passa da `run_logged`.
- **`check_domain`:** `net.resolve`; `pointsHere` se uno degli indirizzi è l'IP della VPS (`vps.host`, o il suo indirizzo risolto); le porte da `ss`.
- **`run`:** i passi del §2 (`prepare`, `download`, `verify`, `load`, `start`, `certificate` solo con Caddy, `health`), ripartendo dopo l'ultimo fatto e salvandolo nel record a ogni passo.
  - **`prepare`:**
    - sulla VPS `install -d`, poi `write_file` di `compose.yaml`, `Caddyfile`, `.env` (0600, chiave vuota), `.bookeeper-admin.json`;
    - in casa la stessa cosa in `local_dir`;
    - se la cartella c'è e non ha il segno: `not_admin_managed`.
  - **`download` e `verify`:** con `release::fetch_latest` del canale del server e la chiave `arch_key` della macchina.
  - **`load`:** `docker load`, poi `docker tag bookeeper-server:<v> bookeeper-server:current`.
  - **`start`:** con Caddy, `pull caddy`, poi `up -d`.
  - **`certificate`:** `net.cert(domain, 443)` finché `webpki_valid`, ogni `timeouts.poll`, fino a `timeouts.cert`, altrimenti `certificate_timeout`.
  - **`health`:** fino a `timeouts.health`; la versione deve essere quella del manifest.
  - **In casa, dopo `start`:** `exec -T server bookeeper-server fingerprint` dà l'impronta per `tls_pin`, e `public_url` diventa `https://<ip>:<porta>`.
  - **Alla fine:** `Layout` nel record (`marker: true`); il passo `install` fatto; nel diario `installed`. Le operazioni lunghe passano da `OpGuard`, nel comando.
- **`owner_invite`:**
  - prima `net.setup_status`: se la libreria c'è, `setup_closed`;
  - con un codice nel portachiavi e lo stesso `startedAt` del container, e senza `reissue`, usa quello;
  - altrimenti `exec -T server bookeeper-server setup-code`, legge `Codice di setup: (…)` e lo salva come JSON `{"code","startedAt"}`;
  - il link è `<public_url>/#/setup?code=<codice>`;
  - **il codice non va mai** in una `TechLine` (`run_logged` lo toglie) né nel log di Admin.

**`adopt.rs`: `scan`:**
- `docker ps -a --format '{{json .}}'`, poi `docker inspect` del container con immagine che contiene `bookeeper-server`;
- il `Layout` viene dalle etichette compose (§8): `marker` falso; `env_file` solo se il compose contiene `${BOOKEEPER_GOOGLE_BOOKS_KEY`;
- `AdoptFound.proxy`: `selfTls` se `BOOKEEPER_TLS=self`, `external` se c'è `BOOKEEPER_PUBLIC_URL` con https, altrimenti `none`;
- la versione con `exec -T <servizio> bookeeper-server --version`.

**`apps/admin/src-tauri/src/cmd/install.rs`:** i comandi della tabella del §3.
- Gli `InstallCtx` vengono dall'`AppState`, con `RealNet` e i tempi veri.
- `install_set_address` salva `address` e `public_url` (`https://<dominio>`, l'indirizzo scritto, o `https://<ip>:<porta>`) e segna fatto il passo `address`.
- `adopt_confirm` salva `Layout`, `public_url`, `origin: adopted`, `install = null`, e nel diario `adopted`.

## Test

- `crates/bookeeper-admin-core/tests/templates.rs`:
  - `caddy_compose_matches_the_contract` (il testo intero per un esempio);
  - `external_compose_publishes_loopback_only`;
  - `home_compose_uses_self_tls_and_a_named_volume`;
  - `caddyfile_with_and_without_email`;
  - `merge_env_keeps_other_lines`;
  - `marker_json`.
- `tests/docker.rs`:
  - `compose_cmd_uses_file_and_project`;
  - `sudo_layout_prefixes_compose`;
  - `download_reports_fraction_from_curl`;
  - `checksum_mismatch_removes_the_file`;
  - `load_image_reads_the_tag`.
- `tests/install.rs`, con `FakeHost`, `FakeNet`, `MemorySecrets`, uno `Store` temporaneo e tempi di pochi millisecondi:
  - `local_checks_report_missing_docker`;
  - `vps_checks_offer_docker_on_ubuntu`;
  - `vps_checks_refuse_an_unknown_arch`;
  - `busy_ports_suggest_external`;
  - `an_existing_bookeeper_suggests_adopt`;
  - `docker_install_runs_the_three_steps`;
  - `caddy_install_runs_every_step_in_order` (comandi ed eventi);
  - `install_resumes_after_the_saved_step`;
  - `a_failed_download_keeps_the_done_steps`;
  - `certificate_timeout_is_reported`;
  - `home_install_reads_the_fingerprint`;
  - `env_file_is_written_through_stdin_with_0600`;
  - `a_folder_without_marker_is_not_admin_managed`;
  - `owner_invite_issues_and_stores_the_code`;
  - `owner_invite_reissues_after_a_restart`;
  - `owner_invite_after_setup_is_setup_closed`;
  - `the_setup_code_never_reaches_tech_lines`.
- `tests/adopt.rs`:
  - `scan_finds_the_deploy_layout`: con l'uscita di `docker ps` e `docker inspect` della disposizione di `ops/vps/deploy/docker-compose.yml` (immagine `bookeeper-server:deploy`, servizio `bookeeper`, cartella `/opt/bookeeper`, `docker-compose.yml`, indirizzo `https://mobile.neokeeper.dev`);
  - `scan_without_bookeeper_is_none`.
- `apps/admin/src-tauri/tests/install_commands.rs`:
  - `set_address_saves_the_public_url`;
  - `adopt_confirm_saves_the_layout`;
  - `install_run_is_busy_while_running`.

## Acceptance criteria

- `cargo test -p bookeeper-admin-core --test templates --test docker --test install --test adopt` e `cargo test -p bookeeper-admin --test install_commands` passano.
- `cargo clippy -p bookeeper-admin-core -p bookeeper-admin --all-targets -- -D warnings` e `cargo fmt --check` passano.
