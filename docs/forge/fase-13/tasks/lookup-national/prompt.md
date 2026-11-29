Leggi prima `docs/forge/fase-13/CONTRATTO.md`.

# Ricerca ISBN: le biblioteche nazionali tedesca, francese e spagnola

## Cosa fare
- Le tre fonti `dnb`, `bnf` e `bne` della sezione «Fonti» del contratto, con i loro `regions()`.
- Il lettore MARC21 comune `lookup/marc.rs`, usato da `dnb` e `bne`.
- Ogni fonte ha `parse(body, isbn_13)` pura, come `sbn::parse`, e un indirizzo di base che i test possono cambiare.
- In `mod.rs` solo le dichiarazioni dei moduli e i `pub use`: le fonti **non** entrano ancora nell'elenco di `LookupService` (lo fa `lookup-routing`).
- Usa gli attrezzi di `lookup/text.rs`.

## Test
`tests/lookup_national.rs`, con i file di `tests/fixtures/`:
- `dnb_reads_the_marc_record`: «Der Gesang der Flusskrebse», sottotitolo «Roman», autore «Delia Owens» (non i traduttori), editore «hanserblau», 2019, 459 pagine, lingua «de»;
- `dnb_zero_records_is_empty`;
- `bne_reads_the_marc_record`: titolo, autore, editore e anno del file `bne/9788420412146.xml`, lingua «es»;
- `bne_zero_records_is_empty`;
- `bnf_reads_dublin_core`: «Le petit prince», «Antoine de Saint-Exupéry», «Gallimard», 1999, 97 pagine, «fr», collana «Collection Folio»;
- `bnf_zero_records_is_empty`;
- `a_diagnostic_is_an_error`, per le tre fonti;
- `a_server_error_is_an_error`, con un server finto;
- `regions_match_the_contract`.

## Acceptance criteria
- `cargo test -p bookeeper-core --test lookup_national` passa.
- `cargo clippy -p bookeeper-core --all-targets -- -D warnings` e `cargo fmt --check` passano.
