Leggi prima `docs/forge/fase-14/CONTRATTO.md` (§12) e la specifica `docs/superpowers/specs/2026-11-30-bookeeper-admin-design.md` («Il server: tre comandi nuovi»).

# Server: copia del database, ritorno alla copia e prova della chiave di Google

## Cosa fare

**Tre comandi nuovi in `Command`** (`crates/bookeeper-server/src/config.rs`), gestiti in `main.rs` come `SetupCode`. Prima di aprire porte:
- `Snapshot { to: PathBuf, keep: Option<usize>, data_dir: Option<PathBuf> }`;
- `RestoreSnapshot { from: PathBuf, data_dir: Option<PathBuf> }`;
- `CheckSource { source: SourceName /* google */ }`, con la chiave che viene da `--google-books-key` o da `BOOKEEPER_GOOGLE_BOOKS_KEY`, come oggi.

**La logica** sta in `crates/bookeeper-server/src/snapshot.rs`, con funzioni che i test chiamano direttamente:
- `snapshot(data_dir, to, keep)`;
- `restore(data_dir, from, now)`;
- `server_lock(data_dir) -> Result<std::fs::File, StartError>`.

**Le regole sono quelle del §12:**
- **`snapshot`:**
  - `rusqlite` in sola lettura su `bookeeper.sqlite`, senza `Db::open`: niente migrazioni;
  - `VACUUM INTO`, creando la cartella;
  - un file che c'è già è un errore;
  - `--keep` tiene i `pre-*.sqlite` più recenti, per data di modifica.
- **`restore`:**
  1. `PRAGMA quick_check` sulla copia; se non dice `ok`, si ferma prima di toccare il resto;
  2. il lucchetto `server.lock`: occupato vuol dire «il server è acceso», esce con 1;
  3. rinomina `bookeeper.sqlite`, `-wal` e `-shm` (quelli che ci sono) con `.replaced-<AAAAMMGGThhmmssZ>`;
  4. copia la copia al posto di `bookeeper.sqlite`.
- **Il lucchetto:** `run()` in `lib.rs` (o `main.rs`) prende `server.lock` con `File::try_lock()` prima di aprire la porta, e lo tiene finché il server gira. Già preso: esce con 1, «un altro server usa già questa cartella».
- **`check-source google`:**
  - stampa una sola riga JSON, la parola dello stato in `snake_case`, ed esce con 0;
  - senza chiave: `not_configured`.

**In `crates/bookeeper-core/src/lookup/google.rs`:** `pub enum KeyCheck { Ok, InvalidKey, Quota, Unreachable }` e `pub async fn check_key(http: &reqwest::Client, base_url: &str, key: &str) -> KeyCheck`, con la classificazione del §12. Il corpo letto è di 64 KiB al massimo; la chiave non finisce mai in un messaggio.

## Test

- `crates/bookeeper-core/tests/lookup_google_key.rs`, con un server HTTP locale come in `lookup_google.rs`:
  - `ok_on_200`;
  - `invalid_key_on_api_key_invalid`;
  - `quota_on_daily_limit`;
  - `quota_on_429`;
  - `invalid_key_on_access_not_configured`;
  - `unreachable_on_500`;
  - `unreachable_on_a_closed_port`.
- `crates/bookeeper-server/tests/snapshot.rs`:
  - `snapshot_copies_the_rows`;
  - `snapshot_refuses_an_existing_file`;
  - `snapshot_keep_prunes_the_oldest`;
  - `snapshot_does_not_migrate` (un database fatto a mano con meno tabelle resta così);
  - `restore_replaces_and_keeps_the_old_files` (con `-wal` e `-shm`);
  - `restore_checks_the_copy_first`;
  - `restore_refuses_while_the_lock_is_held`;
  - `a_second_server_lock_fails`.
- `crates/bookeeper-server/tests/cli.rs`:
  - `the_new_commands_parse` (con `Cli::try_parse_from`);
  - `check_source_line_formats` (la riga JSON di ogni stato, compreso `not_configured`).

## Acceptance criteria

- `cargo test -p bookeeper-server --test snapshot --test cli` e `cargo test -p bookeeper-core --test lookup_google_key` passano.
- `cargo test -p bookeeper-server` passa tutto: il lucchetto non rompe i test che avviano il server.
- `cargo clippy -p bookeeper-server -p bookeeper-core --all-targets -- -D warnings` e `cargo fmt --check` passano.
