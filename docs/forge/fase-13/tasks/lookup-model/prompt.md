Leggi prima `docs/forge/fase-13/CONTRATTO.md`.

# Ricerca ISBN: i campi nuovi dei metadati e gli attrezzi comuni

## Cosa fare
Solo le basi su cui lavorano i compiti dopo. Il comportamento di oggi non cambia.
- `Metadata` riceve i campi della sezione «Metadati» del contratto, con `FieldAlternative`. Per ora restano vuoti.
- `SourceStatus` riceve `Pending`; non conta come risposta arrivata (`settled`).
- `Provider` riceve `fn regions(&self) -> &'static [&'static str]`, che di base è vuoto (tutti gli ISBN).
- In `lookup/text.rs`, con i loro test, gli attrezzi comuni che le fonti useranno:
  - `strip_nonsorting(&str) -> String` (i quattro caratteri del contratto);
  - `natural_name(&str) -> Option<String>` («Cognome, Nome» → «Nome Cognome», senza date né ruoli; quello di `loc.rs` passa a usarlo);
  - `pages_from(&str) -> Option<i32>` (il numero arabo più grande prima di «p.», «S.», «Seiten», «páginas»);
  - `lang_639_1(&str) -> Option<String>` (da ISO 639-2, comprese `ger`/`deu`, `fre`/`fra`, `spa`, `ita`, `eng`, `lat`).
- I test che costruiscono `Metadata` per esteso si aggiornano.

## Test
In `text.rs`:
- `strips_nonsorting_marks` («\u{98}Der\u{9c} Gesang» → «Der Gesang»);
- `natural_names` («Owens, Delia» → «Delia Owens»; «Banks, Iain M.» → «Iain M. Banks»; «Saint-Exupéry, Antoine de (1900-1944). Auteur du texte» → «Antoine de Saint-Exupéry»);
- `pages` («VIII, 947 p. ; 25 cm» → 947; «459 Seiten» → 459; «97 p. : ill.» → 97);
- `languages` («ger» → «de», «fre» → «fr»).

## Acceptance criteria
- `cargo test -p bookeeper-core --lib lookup` e `cargo test -p bookeeper-core --test lookup_api --test lookup_loc --test lookup_sbn --test lookup_google` passano.
- `cargo clippy -p bookeeper-core --all-targets -- -D warnings` passa.
