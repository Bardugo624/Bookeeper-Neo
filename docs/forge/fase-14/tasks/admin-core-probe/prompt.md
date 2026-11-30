Leggi prima `docs/forge/fase-14/CONTRATTO.md` (§6.6, §7, §10) e la specifica `docs/superpowers/specs/2026-11-30-bookeeper-admin-design.md` («I tuoi server», «Panoramica», «Log», «Dominio e HTTPS»).

# Admin: il controllo dello stato, il certificato e i log

## Cosa fare

**`crates/bookeeper-admin-core/src/probe.rs`:** `ProbeCtx` (i campi di `InstallCtx`, con `host: Option<&dyn Host>`) e `probe(ctx) -> StatusSnapshot`. Raccoglie i fatti, riempie il `status::Probe` del §10, chiama `compute`, salva `status` nel record ed emette `admin://status`.

**Da dove viene ogni fatto:**
- **`install_half`:** `install` non nullo. **`running_op`:** dall'`OpGuard`, passato nel contesto.
- **`reach`:**
  - VPS senza host: `VpsDown`;
  - `ssh_auth_refused` o `ssh_host_key_changed` alla connessione: `KeyRefused` o `HostKeyChanged`;
  - in casa, `docker version` che fallisce: `DockerOff`;
  - il container del servizio fermo (`ps -q S` vuoto, o `docker inspect` con `Running` falso), oppure la salute che non risponde né da fuori né in loopback: `ServerStopped`.
- **`version`:** dalla salute. **`running_since`:** da `container_started_at`. **`last_answer`:** l'ora di ora, se la salute risponde; altrimenti quella del controllo prima.
- **`rolled_back`:** l'ultima voce `rolledBack` di `history`, se è di meno di 24 ore. **`rollback_failed`:** `operation` con `op: rollback`.
- **Certificato:** con Caddy o un server web esterno, `net.cert(dominio, 443)`.
  - `cert_renew_error` vale se nel log di Caddy delle ultime 24 ore c'è un errore ACME (`"level":"error"` con `acme` o `challenge`);
  - `cert_managed_by_admin` vale con il Caddy di Admin.
- **`google`:**
  - `exec -T S bookeeper-server check-source google`, al massimo una volta ogni 30 minuti;
  - il risultato si ricorda in `google` del record: `ok` → `active`, `invalid_key` → `invalid`, `quota` → `quota`, `not_configured` → `none`; senza risposta, `unknown`.
- **`disk`:** `df -Pk D` sulla VPS; `sysinfo` in casa.
- **`latest`:** `release::fetch_latest`, al massimo una volta all'ora per canale, in memoria nel contesto. Si riempie solo se `is_newer` della versione che gira.
- **`address`:** in casa, `ip:porta`.
- **`people` e `pending_invites`:** con un account, `users` e `invites`, senza far fallire il controllo se l'API non risponde.
- **`ssh`:** `ThisKey`, o `Refused`.
- **Un aggiornamento fatto fuori da Admin:** se la versione è cambiata rispetto all'ultimo controllo, senza un'operazione di Admin, si aggiunge a `history` una voce `external`.
- **Ogni passo ha il suo timeout** (5 s per la rete, 10 s per SSH). Un fatto che non arriva resta `null`: il controllo non fallisce mai per un fatto solo.

**`logs.rs`: `fetch(host, layout)`:**
- il comando del §7, con `caddy` solo se c'è `caddy_service`;
- le righe di `docker compose logs` hanno un prefisso `servizio-N  | ` e il tempo di Docker:
  - una riga del server (formato di `tracing`: `TIMESTAMP  LEVEL target: messaggio`) dà livello e testo;
  - una riga di Caddy è JSON (`level`, `ts`, `msg` e i campi): dà `info`, `warn` o `error` e un testo leggibile, `msg` più `error` o `host` se ci sono;
- ogni testo passa da `redact::redact`;
- al massimo 2000 righe, le ultime.

**`apps/admin/src-tauri/src/cmd/probe.rs`:**
- **`server_check`:** ottiene l'host con `HostPool` (un errore di connessione diventa il `reach` giusto) e chiama `probe`.
- **`tls_info`:** dal record e da `net.cert`.
  - In casa: `kind: 'self'`, l'impronta di `tls_pin` e la frase da `bookeeper_net::phrase::verification_phrase`.
  - `lastRenewalError`: l'ultima riga d'errore ACME di Caddy, ripulita.
- **`logs_fetch`.**
- **`logs_save`:** scrive il testo ripulito nel percorso scelto.

## Test

`crates/bookeeper-admin-core/tests/probe.rs`, con `FakeHost`, `FakeNet` e uno `Store` temporaneo, un caso per stato:
- `a_healthy_vps_is_all_good`;
- `an_unreachable_vps_is_vps_down`;
- `a_stopped_container_is_server_stopped`;
- `docker_off_at_home`;
- `a_refused_key_is_key_refused`;
- `a_certificate_near_expiry_is_reported_with_renew_error`;
- `google_invalid_from_check_source`;
- `the_google_check_is_cached_for_30_minutes`;
- `low_disk_is_reported`;
- `a_newer_release_is_update_available`;
- `a_recent_rollback_is_reported`;
- `a_failed_rollback_wins`;
- `an_outside_update_lands_in_history`;
- `a_missing_fact_does_not_fail_the_check`;
- `the_snapshot_is_saved_and_emitted`.

`tests/logs.rs`:
- `parses_server_tracing_lines`;
- `parses_caddy_json_lines`;
- `maps_levels`;
- `redacts_setup_codes`;
- `keeps_the_last_2000_lines`;
- `an_adopted_layout_without_caddy_asks_only_the_server`.

`apps/admin/src-tauri/tests/probe_commands.rs`:
- `server_check_of_an_unreachable_vps_reports_vps_down`;
- `tls_info_at_home_has_the_phrase`;
- `logs_save_writes_redacted_text`.

## Acceptance criteria

- `cargo test -p bookeeper-admin-core --test probe --test logs` e `cargo test -p bookeeper-admin --test probe_commands` passano.
- `cargo clippy -p bookeeper-admin-core -p bookeeper-admin --all-targets -- -D warnings` e `cargo fmt --check` passano.
