Leggi prima `docs/forge/fase-14c/CONTRATTO.md`.

# P3: nucleo di Admin, server e nomi degli autori

## Cosa fare

1. **`crates/bookeeper-admin-core/src/probe.rs:531`:** il controllo `"port 80"` cerca solo la sottostringa, quindi un errore su `port 8080` diventa `port80`. Il numero deve finire lì: niente cifre subito dopo l'80 (con un'espressione regolare con confine, o un controllo del carattere che segue).
2. **`crates/bookeeper-admin-core/src/redact.rs:65`:** `Authorization: Bearer "tok"` diventa `Authorization: ‹segreto› "tok"`: il segreto resta visibile. La parola dopo lo schema comprende anche le virgolette (`"…"` o `'…'`): se il valore è fra virgolette, si nasconde tutto quello che c'è fra le virgolette.
3. **`crates/bookeeper-server/src/main.rs:14`:** il commento nuovo ripete quello della riga 12. Ne resta uno solo, che dice anche perché il lucchetto si prende dopo `bind()`: una porta occupata non deve lasciare una cartella dati creata per niente.
4. **`crates/bookeeper-core/src/lookup/text.rs:185`, `natural_name`:** «Gómez, Ma. Teresa» diventa «Ma Gómez», invece di «Ma. Teresa Gómez». Un nome abbreviato col punto («Ma.», «J.», «M.ª») fa parte del nome di battesimo: dopo la virgola, tutto il resto è il nome, punti compresi.

## Test

- `tests/probe.rs`: `port_8080_is_not_port_80`.
- `tests/redact.rs`: `a_quoted_authorization_value_is_hidden`, con le virgolette doppie e semplici.
- Nel modulo di test di `text.rs`:
  - `abbreviated_first_names_keep_their_dot`: «Gómez, Ma. Teresa» → «Ma. Teresa Gómez», «Tolkien, J. R. R.» → «J. R. R. Tolkien»;
  - i casi di oggi devono continuare a passare.

## Acceptance criteria

- `cargo test -p bookeeper-admin-core --test probe --test redact`, `cargo test -p bookeeper-core --lib lookup::text` e `cargo test -p bookeeper-server` passano.
- `cargo clippy -p bookeeper-admin-core -p bookeeper-core -p bookeeper-server --all-targets -- -D warnings` passa.
