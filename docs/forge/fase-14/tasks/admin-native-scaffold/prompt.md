Leggi prima `docs/forge/fase-14/CONTRATTO.md` (soprattutto §1–§9) e la specifica `docs/superpowers/specs/2026-11-30-bookeeper-admin-design.md`.

# Admin: il crate del nucleo, l'app Tauri e i comandi

## Cosa fare

### Il crate `crates/bookeeper-admin-core`

- **Nel workspace:** aggiungi `crates/bookeeper-admin-core` e `apps/admin/src-tauri` a `members` nel `Cargo.toml` della radice.
- **`Cargo.toml`** ha **tutte** le dipendenze del §6, comprese quelle dei compiti dopo e quelle di dev. Le feature:
  - `russh` senza le feature di serie, con `ring`, `flate2` e `rsa`;
  - `keyring` come in `apps/desktop/src-tauri/Cargo.toml`.
- **Controlla:** `cargo tree -p bookeeper-admin-core -i aws-lc-sys` e `-i openssl-sys` non trovano niente.
- **La feature `testing`** (vuota) nel `Cargo.toml` del crate: accende `ssh::testing` fuori dai test del crate. `apps/admin/src-tauri` la usa nelle dipendenze di dev.
- **`lib.rs`** ha tutti i moduli del §6. I moduli degli altri compiti contengono solo la riga `//!` con lo scopo; `release.rs` contiene anche `pub const BASE`.
- **I tuoi moduli,** come nel §6.1: `error`, `model` (con `CertInfo`), `host` (`Cmd`, `Output`, `Host`, `LocalHost`, `FakeHost`), `net` (il tratto e `FakeNet`), `progress` (`Sink`, `NullSink`, `VecSink`, `run_logged`), `quote`, `secrets` e `store`.
  - **`run_logged`** ripulisce l'uscita: finché `redact` non c'è, usa una funzione locale che toglie i codici di setup, `key=…` e `Authorization`. Il compito `admin-core-release` la sostituirà con `redact::redact`.
- **`model.rs`:** i tipi del §2 con `serde(rename_all = "camelCase")`. Le unioni:
  - `AddressChoice`, `VpsAuth`: `#[serde(tag = "kind", rename_all = "camelCase")]`;
  - `ConnectResult`: `tag = "state"`;
  - `OpOutcome`: una struct con `ok: bool` e i campi opzionali che il §2 vuole, serializzata come il §2: `{ok: true}` senza altri campi, oppure tutti i campi.
  - **La regola:** il JSON deve tornare uguale a quello di `apps/admin/src/bridge/shapes.fixture.json`.
- **`LocalHost`:** processi con `tokio::process`.
  - Su Windows c'è `CREATE_NO_WINDOW`: nessuna finestra nera che lampeggia.
  - Il comando `docker` si cerca nel `PATH` e nelle cartelle del §6.1: le app con finestra, sul Mac, non ereditano il `PATH` della shell.
  - `write_file` scrive con i permessi dati (su Unix); su Windows i permessi si ignorano.
- **`FakeHost`** è compilato sempre, non solo nei test, perché lo usano altri crate.

### L'app Tauri `apps/admin/src-tauri`

Come `apps/setup/src-tauri`.

- **`Cargo.toml`:**
  - pacchetto `bookeeper-admin`, lib `bookeeper_admin_lib`, bin `bookeeper-admin`;
  - dipendenze: `bookeeper-admin-core`, `tauri 2`, `tauri-plugin-single-instance`, `tauri-plugin-dialog`, `tauri-plugin-opener`, `tauri-plugin-updater` e `tauri-plugin-process`, più quelle che servono ai comandi (`serde`, `serde_json`, `tokio`, `reqwest`, `time`).
- **`build.rs`:** scrive la pagina segnaposto in `../dist`, come `apps/setup/src-tauri/build.rs`, senza il manifest di Windows.
- **`tauri.conf.json`:**
  - `productName` «Bookeeper Admin», `identifier` `org.bookeeper.admin`, senza `version`;
  - `devUrl` `http://localhost:5176`, `beforeDevCommand` e `beforeBuildCommand` come Setup;
  - la finestra `main`: 1120×720, minimo 880×600, `decorations: false`, centrata, `visible: true`;
  - `csp` come `apps/desktop`;
  - `bundle`: `active: true`, `targets` `nsis`, `dmg`, `app`, `appimage`, `deb`, `createUpdaterArtifacts: true`, e le icone di `apps/desktop/src-tauri/icons` come Setup.
- **`capabilities/default.json`:** i permessi della finestra (min, max, chiudi, trascina, ridimensiona), `core:event:default`, `dialog:allow-open`, `dialog:allow-save`, `opener:allow-open-url`, `updater:default` e `process:allow-restart`.
- **`src/state.rs`, `AppState`:**
  - `store`;
  - `secrets: Arc<dyn Secrets>`, con `keychain_ok`;
  - `http`;
  - `data_dir`;
  - `sink`: `TauriSink`, che emette gli eventi del §4;
  - `hosts: HostPool`;
  - `ops: OpGuard`: una sola operazione per server, la seconda risponde `busy`. `begin(id, op)` dà un biglietto che libera alla fine; `current(id)` dice quale operazione gira;
  - `base`: `BOOKEEPER_UPDATES_BASE` dall'ambiente, oppure `release::BASE`;
  - `pubkey`: `option_env!("BOOKEEPER_UPDATER_PUBKEY")`;
  - `computer_name`.
  - Se il portachiavi non risponde (`secrets::probe`), `secrets` è `MemorySecrets` e `keychain_ok` è falso.
- **`src/error.rs`:** `CmdError` da `AdminError`.
- **`src/events.rs`:** `TauriSink`.
- **`src/hosts.rs`:** `HostPool::get(&AppState, &ServerId)`. In casa dà `LocalHost`; per una VPS, per ora `not_ready`. Il ramo SSH lo scrive `admin-core-ssh`.
- **`src/cmd/*.rs`:** un file per riga della tabella del §3.
  - I tuoi comandi sono veri.
  - Gli altri sono stub con la firma giusta, che rispondono `not_ready`.
  - Ogni comando è un `#[tauri::command]` sottile che chiama una funzione `…_impl(&AppState, …)`, perché i test la chiamano senza Tauri.
- **I tuoi comandi:**
  - `app_info`;
  - `servers_list`: i `summary()`, nell'ordine del file; l'ordine alfabetico lo fa la pagina;
  - `server_rename`: nome da 1 a 60 caratteri, altrimenti `invalid_input`;
  - `server_set_channel`;
  - `server_forget`: il record e tutti i suoi segreti;
  - `local_addresses`: come `private_ipv4()` in `apps/desktop/src-tauri/src/sharing.rs`;
  - `install_start`: un record nuovo con `install = { step: 'access' | 'checks', done: ['where'] }`. In casa c'è un solo server: un secondo locale risponde `invalid_input`;
  - `install_finish`: `install = null`, e nel diario `installed`;
  - `install_abandon`: come `server_forget`.
- **`lib.rs`:** registra i plugin (istanza singola per primo), lo stato e **tutti** i comandi del §3.

## Test

- `crates/bookeeper-admin-core/tests/bridge_shapes.rs`:
  - legge `apps/admin/src/bridge/shapes.fixture.json` con `include_str!`;
  - per ogni chiave e ogni esempio, il JSON → tipo Rust → JSON torna **uguale**;
  - una chiave che manca in Rust è un errore del test.
- `tests/errors.rs`: `ErrorCode` si serializza con le stringhe del §2, tutte e nello stesso ordine.
- `tests/store.rs`:
  - aprire, inserire, aggiornare, togliere;
  - la scrittura è atomica, e un file rotto dà un errore chiaro, senza perdere il file;
  - `journal` ne tiene 30 e `history` 20;
  - `summary()` dà le ultime 5 voci del diario.
- `tests/secrets.rs`: i nomi degli account; `MemorySecrets`; `forget_all` toglie le cinque voci; `probe`.
- `tests/host.rs`:
  - `FakeHost`: il prefisso, l'ordine delle risposte, `commands()`, `file()`, la risposta 127 senza preparazione;
  - `Cmd::display()`: `sudo -n` davanti, le virgolette di `quote::sh`, mai lo stdin;
  - `LocalHost` esegue `echo`; `write_file` mette i permessi, su Unix.
- `tests/quote.rs`: parole semplici senza apici; spazi, `$`, `'` e a capo quotati bene.
- `tests/net.rs`: `FakeNet` risponde come preparato.
- `apps/admin/src-tauri/tests/commands.rs`, con una cartella temporanea e `MemorySecrets`:
  - `install_start` locale e VPS, e il secondo locale rifiutato;
  - `server_rename` (nome vuoto rifiutato);
  - `server_forget` toglie anche i segreti;
  - `install_finish`;
  - uno stub risponde `not_ready`.

## Acceptance criteria

- `cargo test -p bookeeper-admin-core -p bookeeper-admin` passa.
- `cargo clippy -p bookeeper-admin-core -p bookeeper-admin --all-targets -- -D warnings` e `cargo fmt --check` passano.
- `cargo tree -p bookeeper-admin-core -i aws-lc-sys` e `-i openssl-sys` non trovano niente.
- `cargo build -p bookeeper-admin` compila.
