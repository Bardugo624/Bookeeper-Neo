Leggi prima `docs/forge/fase-14/CONTRATTO.md` (§12).

# Server: i P3 dei comandi di copia

## Cosa fare

1. **`crates/bookeeper-server/src/snapshot.rs:73`:** `--keep 0` cancella anche la copia appena fatta, poi stampa il percorso ed esce con 0. `--keep` vale almeno 1: con 0 la riga di comando lo rifiuta (clap, `value_parser` con il minimo).
2. **`snapshot.rs:135`:** `restore` rinomina i file vivi prima di copiare. Se la copia si ferma a metà (disco pieno), resta un `bookeeper.sqlite` parziale. Copia prima in `bookeeper.sqlite.restoring` nella stessa cartella, poi rinomina gli originali, poi rinomina il file copiato. Con un errore prima dei rename, il file temporaneo si toglie e gli originali restano dove sono.
3. **`main.rs:13`:** il lucchetto si prende dopo `bind()`. Va bene così: una porta occupata non deve lasciare cartelle. Il contratto diceva «prima di aprire la porta»: scrivi accanto al codice una riga che spiega l'ordine, e niente altro.

## Test

In `crates/bookeeper-server/tests/snapshot.rs`:
- `keep_zero_is_refused`;
- `a_failed_copy_leaves_the_live_files_in_place` (copia da un file che non si legge, o da una cartella).

## Acceptance criteria

- `cargo test -p bookeeper-server --test snapshot --test cli` passa.
- `cargo clippy -p bookeeper-server --all-targets -- -D warnings` passa.
