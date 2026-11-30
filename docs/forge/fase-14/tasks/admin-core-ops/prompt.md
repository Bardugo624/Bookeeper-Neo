Leggi prima `docs/forge/fase-14/CONTRATTO.md` (§7, §8, §9) e la specifica `docs/superpowers/specs/2026-11-30-bookeeper-admin-design.md` («Chiavi delle fonti», «Dominio e HTTPS», «Impostazioni del server»).

# Admin: chiave di Google, Caddy, dominio, riavvio e disinstallazione

## Cosa fare

### `crates/bookeeper-admin-core/src/keys.rs`

**`google_check_candidate(host, layout, key)`:**
- serve `env_file`, altrimenti `not_admin_managed`;
- scrive `<cartella di env_file>/.env.candidate` (0600) con `write_file`, cioè dallo standard input: `BOOKEEPER_GOOGLE_BOOKS_KEY=<chiave>`;
- poi `docker run --rm --env-file <candidate> R check-source google`, e legge la riga JSON;
- poi `rm -f <candidate>`, **sempre**, anche se `docker run` fallisce.
- La chiave non compare mai negli argomenti, nelle `TechLine` o nei log.

**`google_save(ctx, key, force)`:**
1. prova la candidata;
2. con `ok` o `quota`, oppure `unreachable` con `force`: legge `.env`, `templates::merge_env`, lo riscrive (0600), poi `up -d S`;
3. salva la chiave nel portachiavi (`google-key`) e scrive `keySaved` nel diario;
4. aggiorna il ricordo `google` del record;
5. risponde `GoogleKeySave { status, saved }`.
- Con `invalid_key`, o `unreachable` senza `force`, non salva.

**`google_remove`:** la chiave vuota in `.env`, `up -d S`, il portachiavi, il diario (`keyRemoved`).

### `apps/admin/src-tauri/src/cmd/ops.rs`

- **`google_key_info`:**
  - lo stato viene dal ricordo `google`;
  - `last4` dalla chiave nel portachiavi;
  - `editable` vale se c'è `env_file`.
- **`google_key_save`, `google_key_remove`.**
- **`server_restart`** (`op: restart`, passo `restart`): `restart S`, poi la salute. Nel diario `restarted`.
- **`docker_start`:**
  - Windows: avvia `Docker Desktop.exe` dalla sua cartella;
  - Mac: `open -a Docker`;
  - Linux: niente, `not_ready` con una spiegazione.
- **`caddy_restart`** (`op: caddy`): solo con il Caddy di Admin (`caddy_service`), altrimenti `not_admin_managed`. `restart caddy`, poi `net.cert` fino a `timeouts.cert`.
- **`domain_change`** (`op: domain`): solo con il segno di Admin e Caddy.
  1. `check_domain`, e `dns_mismatch` se il dominio non porta alla VPS;
  2. passo `write`: riscrive `compose.yaml` e `Caddyfile` dai modelli;
  3. passo `start`: `up -d`;
  4. passo `certificate`;
  5. salva `address` e `public_url`; nel diario `domainChanged`.
- **`server_uninstall`** (`op: uninstall`): solo per i server installati da Admin (`marker`).
  1. passo `stop`: `down` (in casa, `down -v` con `delete_data`);
  2. passo `remove`: `docker image rm` delle etichette `bookeeper-server:*` di questo server;
  3. passo `deleteData`, solo con `delete_data` sulla VPS: `rm -rf -- /opt/bookeeper`, **solo se** `D` è esattamente la cartella del record e c'è il segno, letto un attimo prima;
  4. poi dimentica il server, come `server_forget`.
  - Un server collegato risponde `not_admin_managed`.

## Test

`crates/bookeeper-admin-core/tests/keys.rs`, con `FakeHost`:
- `the_candidate_goes_through_stdin_with_0600`;
- `the_candidate_file_is_removed_even_when_docker_fails`;
- `an_invalid_key_is_not_saved`;
- `a_quota_key_is_saved`;
- `unreachable_is_saved_only_with_force`;
- `save_keeps_the_other_env_lines`;
- `a_layout_without_env_file_is_not_admin_managed`;
- `the_key_never_reaches_commands_or_tech_lines`.

`tests/ops.rs`:
- `uninstall_keeps_data_by_default`;
- `uninstall_deletes_data_only_with_the_marker`;
- `uninstall_at_home_uses_down_v`;
- `domain_change_checks_dns_first`;
- `domain_change_rewrites_both_files`.

`apps/admin/src-tauri/tests/ops_commands.rs`:
- `google_key_info_reads_last4_and_editable`;
- `caddy_restart_needs_admin_caddy`;
- `uninstall_of_an_adopted_server_is_refused`;
- `restart_records_the_journal`.

## Acceptance criteria

- `cargo test -p bookeeper-admin-core --test keys --test ops` e `cargo test -p bookeeper-admin --test ops_commands` passano.
- `cargo clippy -p bookeeper-admin-core -p bookeeper-admin --all-targets -- -D warnings` e `cargo fmt --check` passano.
