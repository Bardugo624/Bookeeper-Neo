Leggi prima `docs/forge/fase-14/CONTRATTO.md` (§6.2, §9, §10, §11) e la specifica `docs/superpowers/specs/2026-11-30-bookeeper-admin-design.md` («L'immagine del server sul sito», «I tuoi server»).

# Admin: il manifest firmato, lo stato, la pulizia dei segreti e i certificati

## Cosa fare

- **`release.rs`:**
  - `Manifest`, `ImageFile`, `fetch_latest`, `verify`, `image_url`, `arch_key`, `is_newer`, come nel §6.2;
  - **`fetch_latest`:**
    - legge `<base>/server/<canale>.json` e poi il manifest indicato, con `net.get_bytes`;
    - il puntatore deve stare sotto `<base>/server/`, se no `release_unavailable`;
    - verifica la firma `<manifest>.sig` prima di leggere il manifest;
    - senza chiave pubblica, o senza firma, risponde `signature_invalid`.
  - **La firma** è quella degli aggiornamenti di Tauri (`tauri-plugin-updater`): la chiave pubblica e il `.sig` sono base64 del testo minisign. Si verifica con `minisign-verify`.
- **`status.rs`:** `Reach`, `SshFact`, `Probe` e `compute`, esattamente come il §10. È una funzione pura: nessuna rete, nessun orologio. `now` arriva nel `Probe`.
- **`redact.rs`:** il §6.2. L'alfabeto dei codici di setup è quello di `crates/bookeeper-core/src/auth/tokens.rs`.
  - In `progress::run_logged`, al posto della funzione provvisoria, chiama `redact::redact`. È l'unica riga che cambi fuori dai tuoi file: è nel contratto.
- **`tls.rs`:** `probe(host, port, timeout)`. Due passi:
  1. una stretta di mano con `tokio-rustls` e un verificatore che accetta tutto e tiene il certificato: da lì scadenza, emittente e SHA-256 (con `x509-parser`);
  2. `webpki_valid` viene da una seconda verifica, con le radici di `webpki-roots`.
  - Le date sono in ISO 8601 UTC.
- **`apps/admin/src-tauri/src/cmd/release.rs`:** `app_update_check` e `app_update_install`, come `apps/desktop/src-tauri/src/updates.rs`.
  - Il manifest è `<base>/admin/<canale>/latest.json`.
  - La chiave è `option_env!("BOOKEEPER_UPDATER_PUBKEY")`; senza chiave, `null`.
  - `app_update_install` scarica, installa e riavvia con `tauri-plugin-process`.

## Test

- `crates/bookeeper-admin-core/tests/release.rs`, con `minisign` in dev per creare una coppia di chiavi e firmare, codificate come fa Tauri:
  - `verify_accepts_a_tauri_style_signature`;
  - `verify_rejects_a_changed_byte`;
  - `fetch_latest_reads_pointer_manifest_and_signature` (con `FakeNet`);
  - `fetch_latest_without_signature_is_signature_invalid`;
  - `fetch_latest_without_pubkey_is_signature_invalid`;
  - `a_pointer_outside_the_server_folder_is_refused`;
  - `arch_keys`;
  - `is_newer_respects_prerelease_on_stable`.
- `tests/status.rs`: un test per ogni riga della tabella del §10, più:
  - `problems_keep_the_table_order`;
  - `update_available_keeps_ok_tone`;
  - `install_half_has_unknown_tone`;
  - `rolled_back_older_than_a_day_is_forgotten`;
  - `cert_action_depends_on_who_manages_it`;
  - `facts_copy_the_probe`.
- `tests/redact.rs`:
  - `setup_codes_become_placeholders`;
  - `key_params_are_hidden`;
  - `authorization_and_bearer_are_hidden`;
  - `extra_literals_are_hidden`;
  - `ordinary_text_is_untouched`, con un ISBN, un'ora e un percorso.
- `tests/tls.rs`, con un server TLS locale e un certificato di `rcgen`:
  - `probe_reads_a_self_signed_certificate`: scadenza, SHA-256, `webpki_valid` falso;
  - `probe_times_out`: un ascoltatore che non risponde, con un timeout di 200 ms.

## Acceptance criteria

- `cargo test -p bookeeper-admin-core --test release --test status --test redact --test tls` passa.
- `cargo test -p bookeeper-admin` passa.
- `cargo clippy -p bookeeper-admin-core -p bookeeper-admin --all-targets -- -D warnings` e `cargo fmt --check` passano.
