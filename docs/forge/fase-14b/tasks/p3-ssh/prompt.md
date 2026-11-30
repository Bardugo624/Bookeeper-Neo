Leggi prima `docs/forge/fase-14/CONTRATTO.md` (§6.3, §9).

# Admin, SSH: i P3 della run 14

## Cosa fare

0. **La feature per i test del crate.** Senza `debug_assertions`, i test di integrazione del crate (`tests/ssh.rs`) non vedono più `ssh::testing`. Accendila per i test con una dipendenza di sviluppo del crate su sé stesso, in `crates/bookeeper-admin-core/Cargo.toml`:

   ```toml
   [dev-dependencies]
   bookeeper-admin-core = { path = ".", features = ["testing"] }
   ```

   Così `cargo test -p bookeeper-admin-core` la vede, e le build normali no. Aggiorna `Cargo.lock` se cambia.
1. **`crates/bookeeper-admin-core/src/ssh.rs:531`:** `TestServer`, con la sua password fissa, si compila anche nelle build di debug (`debug_assertions`). Il cancello è `#[cfg(any(test, feature = "testing"))]` e basta. I test di `apps/admin/src-tauri` lo prendono dalla feature `testing`, che c'è già.
2. **`ssh.rs:323`:** `channel.data_bytes(input.to_vec())` copia lo stdin fuori da `Zeroizing`. La copia si azzera dopo l'invio (`zeroize`), o si manda senza copiarla.
3. **`apps/admin/src-tauri/src/hosts.rs:84`:** un solo mutex `opening` per tutte le VPS. Una VPS spenta fa aspettare le altre fino a 20 s. Serve un mutex per server: una mappa di `Arc<tokio::sync::Mutex<()>>` per id.
4. **`apps/admin/src-tauri/src/cmd/ssh.rs:380`:** se `removeKey` fallisce dopo che la chiave nuova è salvata, il diario non ha `sshKeyRotated`. La voce si scrive lo stesso, con `params.oldKeyLeft = 1`. Il passo `removeKey` resta `failed`, e l'esito lo dice.

## Test

- In `tests/ssh.rs`: `stdin_copy_is_wiped`, se si può provare. Altrimenti un commento sul perché, e la scelta che evita la copia.
- In `apps/admin/src-tauri/tests/ssh_commands.rs`:
  - `an_offline_vps_does_not_block_another`, con due server e il primo verso una porta che non risponde;
  - `rotate_key_records_the_journal_when_remove_fails`.

## Acceptance criteria

- `cargo test -p bookeeper-admin-core --test ssh` e `cargo test -p bookeeper-admin --test ssh_commands` passano.
- `cargo build -p bookeeper-admin` (debug) non compila più `TestServer`. Controlla con `cargo rustc -p bookeeper-admin-core --lib -- --print cfg`, o col simbolo assente nella lib.
- `cargo clippy -p bookeeper-admin-core -p bookeeper-admin --all-targets -- -D warnings` passa.
