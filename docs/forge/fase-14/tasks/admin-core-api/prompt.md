Leggi prima `docs/forge/fase-14/CONTRATTO.md` (§6.4, §9) e la specifica `docs/superpowers/specs/2026-11-30-bookeeper-admin-design.md` («Persone e inviti», «Il primo invito e l'accesso all'API»). Le forme dei corpi sono in `packages/api/openapi.json`. Le regole dei ruoli sono in `crates/bookeeper-core/src/api/users.rs` (`may()`) e `invites.rs`.

# Admin: l'API del server, l'account, persone e inviti

## Cosa fare

**`crates/bookeeper-admin-core/src/api.rs`,** come il §6.4.

- **`Api`:** `reqwest` con timeout di 20 s.
  - Con `pin`, il client usa `bookeeper_net::tls::pinned_client_config`. Un certificato diverso è `api_unreachable`, con il dettaglio «certificato diverso da quello registrato».
  - Gli errori vengono dagli stati e dai codici del server:
    - 401 al login: `api_auth`;
    - 403: `api_forbidden`, ma `setup_code_invalid` resta `setup_code_invalid`;
    - 409 `setup_closed`: `setup_closed`;
    - 429: `rate_limited`;
    - rete o 5xx: `api_unreachable`.
- **Senza sessione:**
  - `health()`: la versione;
  - `setup_status()`;
  - `setup(form, setup_code, device_name)`: `POST /api/v1/setup`, `device_kind: desktop`;
  - `libraries(email, password)`;
  - `login(email, password, library_id, device_name)`;
  - `redeem(code, device_name)`: `/pairing/redeem`.
  - Danno `AuthOut`.
- **`Session`:**
  - i token `access` e `refresh` stanno nel portachiavi del server (`secrets::account`), mai nel record;
  - al primo 401 chiama `/auth/refresh`, salva i token nuovi e riprova una volta;
  - se il rinnovo fallisce, `api_session_expired`.
  - **Le chiamate:** `me`, `users`, `update_user` (ruolo), `remove_user`, `transfer_owner` (`POST /users/{id}/owner`), `invites`, `create_invite` (ruolo e giorni), `revoke_invite`, `lookup_stats` e `logout` (revoca il dispositivo di Admin, se l'API lo permette, poi cancella i token).
- **Il nome del dispositivo:** «Bookeeper Admin su <nome del computer>».

**`apps/admin/src-tauri/src/cmd/account.rs`:**
- **`create_owner`:**
  - usa `public_url`, `tls_pin` e il codice nel portachiavi (`setup-code`, JSON);
  - salva i token, `account` e `account_meta`;
  - cancella il codice usato.
- **`api_libraries`, `api_login`, `api_pair`:** salvano allo stesso modo. `ApiAccount.libraryName` viene dalla risposta.
- **`api_logout`:** toglie token, `account` e `account_meta`.
- **`people_list`:** `Person`, con `devices` uguale al numero dei dispositivi e `email` solo se c'è.
- **`invites_list`, `invite_create`, `invite_revoke`:**
  - il link è `<public_url>/#/pair?code=<codice>`, come `apps/desktop/src/modules/devices/model.ts`;
  - il diario ha `inviteCreated` e `inviteRevoked`.
- **`person_set_role`, `person_remove`, `person_make_owner`.**
- **`source_stats`:** `null` senza account.

## Test

`crates/bookeeper-admin-core/tests/api.rs`, contro il server vero in processo:
- `bookeeper_server::build_with_data` con un database temporaneo, la politica `CodeRequired` e un codice da `issue_setup_code`, servito su `127.0.0.1`.
- I test:
  - `health_reads_the_version`;
  - `setup_status_before_and_after`;
  - `setup_with_the_code_stores_tokens_only_in_secrets`;
  - `wrong_setup_code_is_reported`;
  - `login_and_libraries`;
  - `wrong_password_is_api_auth`;
  - `redeem_a_device_code`;
  - `session_refreshes_after_a_bad_access_token`;
  - `failed_refresh_is_session_expired`;
  - `invites_round_trip` (crea, elenca, ritira);
  - `an_admin_cannot_invite_an_admin`;
  - `people_list_maps_the_fields`;
  - `lookup_stats_map_to_source_stats`.
- Più `pinned_certificate_is_checked`: un server TLS di prova con `rcgen`, la `pin` giusta passa e quella sbagliata no.

`apps/admin/src-tauri/tests/account_commands.rs`:
- `create_owner_saves_the_account_and_forgets_the_code`;
- `api_login_then_logout`;
- `invite_create_builds_the_pair_link`;
- `people_commands_need_an_account`.

## Acceptance criteria

- `cargo test -p bookeeper-admin-core --test api` e `cargo test -p bookeeper-admin --test account_commands` passano.
- `cargo clippy -p bookeeper-admin-core -p bookeeper-admin --all-targets -- -D warnings` e `cargo fmt --check` passano.
