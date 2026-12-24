Leggi prima `docs/forge/fase-16/CONTRATTO.md`.

# Nucleo: l'etichetta del mobile e la scala nella pagina di prova

## Cosa fare
- In `labels.rs`: `shelf_code`, `ParsedCode::Shelf`, `LabelItem::Shelf`, come nel contratto. Il disegno è `08-mobile-telefono.png`.
- In `api/labels.rs` solo ciò che serve a compilare: `resolve` risponde 404 per `ParsedCode::Shelf`. Lo completa `lab2-api`.
- Nella pagina di prova (`render_test_page`), due righelli di 50 mm che si incrociano al centro della pagina, uno in orizzontale e uno in verticale:
  - una tacca ogni millimetro, più lunga ogni 5 e ogni 10;
  - i numeri 0, 10, 20, 30, 40, 50 in Regular 6 pt;
  - uno sfondo bianco sotto, perché si leggano sopra le cornici;
  - accanto a quello orizzontale: «50 mm: se misura meno, la stampa non è al 100%» (`en`: «50 mm: if it measures less, the print is not at 100%»).
- Il PDF resta deterministico.

## Test (`tests/labels_render.rs`)
- `parse_code_reads_a_cabinet_label`: `SH:12` → `Shelf`; `SH:0`, `SH:012`, `SH:12.`, `SH:` → `None`; `SH:12.3` resta un ripiano.
- `a_cabinet_label_shows_number_name_and_room`, nei tre formati; senza stanza la terza riga non c'è.
- `a_long_cabinet_name_is_cut`, nei tre formati: nessun testo esce dall'etichetta.
- `the_test_page_has_a_fifty_millimetre_scale`: controlla la lunghezza vera, 50 mm in punti, non solo il testo.

## Acceptance criteria
- `cargo test -p bookeeper-core --test labels_render --test labels_api` passa.
- `cargo clippy -p bookeeper-core --all-targets -- -D warnings` e `cargo fmt --check` passano.
