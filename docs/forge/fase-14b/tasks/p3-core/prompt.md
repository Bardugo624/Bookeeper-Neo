Leggi prima `docs/forge/fase-14b/CONTRATTO.md` e `docs/forge/fase-14/CONTRATTO.md` (§6.2, §10).

# Admin, nucleo: i P3 della run 14 e la ragione del certificato

## Cosa fare

1. **`crates/bookeeper-admin-core/src/release.rs:73`:** il controllo che tiene il manifest sotto `<base>/server/` cerca solo `..` letterale. `%2e%2e` passa: `https://u.test/v2/server/%2e%2e/%2e%2e/x/m.json` va a `https://u.test/x/m.json`.
   - Confronta il percorso **dopo** il parsing dell'URL (`url::Url`), segmento per segmento, con lo stesso host e lo stesso schema della base.
2. **`release.rs:77`:** senza chiave pubblica il manifest si scarica lo stesso, e un download fallito dà `release_unavailable`. Senza chiave, `signature_invalid` subito, prima di ogni richiesta.
3. **`redact.rs:52`:** `Authorization:` nasconde fino a fine riga. `curl -H 'Authorization: Bearer x' https://host/api` perde anche l'URL. Nascondi solo il valore: lo schema (`Bearer`, `Basic`…) e la parola successiva. Il resto della riga resta.
4. **`apps/admin/src-tauri/src/cmd/release.rs:37`:** sul canale stabile, una versione è una prerelease solo se `semver::Version::pre` non è vuoto. Oggi basta un trattino: `2.6.0+build-5` viene scartata.
5. **`install.rs:1046`** e **`apps/admin/src-tauri/src/cmd/servers.rs`** (`install_finish_impl`): `installed` finisce due volte nel diario. Lo scrive solo `run_steps`, con la versione; `install_finish` non scrive più niente nel diario.
6. **`probe.rs:465`:** dopo una voce `Failed` nella storia, il controllo può aggiungere un falso «aggiornato fuori da Admin». Un cambio di versione conta come esterno solo se l'ultima versione vista è nota e non c'è una voce di Admin (riuscita, annullata o fallita) più recente di quel controllo.
7. **La ragione del certificato:** in `status.rs` il `Probe` ha `cert_reason: Option<String>`, e `compute` mette `reason` fra i parametri di `certExpiring`. `probe.rs` la ricava dal log di Caddy come dice il contratto 14B.

## Test

- `tests/release.rs`:
  - `an_encoded_dot_dot_pointer_is_refused`;
  - `without_pubkey_nothing_is_downloaded`.
- `tests/redact.rs`: `authorization_hides_only_the_value`.
- `tests/install.rs`: `installed_is_written_once`.
- `tests/probe.rs`:
  - `a_failed_update_is_not_an_outside_update`;
  - `cert_reason_from_caddy_errors` (le cinque ragioni).
- `tests/status.rs`: `cert_expiring_carries_days_and_reason`.
- In `apps/admin/src-tauri/tests/commands.rs`, `install_finish_writes_no_journal_entry`.
- Il filtro del canale si prova con una funzione pura in `cmd/release.rs`: `build_metadata_is_not_a_prerelease`.

## Acceptance criteria

- `cargo test -p bookeeper-admin-core --test release --test redact --test install --test probe --test status` e `cargo test -p bookeeper-admin --test commands` passano.
- `cargo clippy -p bookeeper-admin-core -p bookeeper-admin --all-targets -- -D warnings` passa.
