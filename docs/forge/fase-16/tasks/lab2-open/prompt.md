Leggi prima `docs/forge/fase-16/CONTRATTO.md`, la voce `Platform.openFile`.

# Computer: aprire un PDF nel programma di sistema

## Cosa fare
- In Rust, un comando `open_file` (`suggested_name`, `bytes_base64`):
  - decodifica con `files::decode_base64`, pulisce il nome con `files::sanitize_name`;
  - rifiuta ciò che non finisce in `.pdf` o non comincia con `%PDF-`;
  - scrive in una cartella `open` nella cache dell'app con `files::write_atomic`, dopo averne tolto i file più vecchi di un giorno;
  - apre con `tauri_plugin_opener::OpenerExt::open_path`, da Rust. Le capability **non** cambiano: la pagina non deve poter aprire percorsi suoi.
- `openFile` in `types.ts`, `tauri.ts`, `browser.ts`, `testing.ts`. Nel finto della piattaforma, un elenco `opened` come quello dei file salvati.
- Nel browser: un indirizzo `blob:` in una scheda nuova, liberato dopo un minuto. Se il browser blocca la scheda, la promessa fallisce.

## Test
- `tests/files.rs`: `only_pdfs_are_opened` (estensione, contenuto, nome con `..` e con separatori); `old_opened_files_are_removed` senza toccare quelli recenti.
- `tauri.test.ts`: `open_file_sends_name_and_bytes`. `browser.test.ts`: `open_file_uses_a_new_tab` e `a_blocked_tab_is_an_error`.

## Acceptance criteria
- `cargo test -p bookeeper-desktop --test files` e `cargo clippy -p bookeeper-desktop --all-targets -- -D warnings` passano.
- `cd apps/desktop && npx vitest run src/platform && npm run typecheck` passa.
