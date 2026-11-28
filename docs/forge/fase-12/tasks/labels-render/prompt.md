Leggi prima `docs/forge/fase-12/CONTRATTO.md`.

# Etichette: il PDF nuovo con Inter, i formati e i codici

## File
`crates/bookeeper-core/Cargo.toml` e `Cargo.lock`. Il modulo `crates/bookeeper-core/src/labels.rs`, con i sottomoduli che servono in `src/labels/`. I font in `crates/bookeeper-core/assets/fonts/` ci sono già (Inter 4.1 Regular, SemiBold e Bold, con `OFL.txt` e `VENDOR.md`). I test in `tests/labels_render.rs`, che è nuovo, e in `tests/labels_api.rs`.

## Cosa fare
- Aggiungi `krilla` e `ttf-parser` con le versioni del contratto. I pacchetti sono già nella cache di cargo, quindi `cargo build --offline` funziona.
- Scrivi le interfacce `labels` del contratto: `FormatId`, `SheetFormat` e `sheet_format`, i codici, `location_text`, `layout_sheet`, `render_sheet` e `render_test_page`.
- Rispetta le misure, i corpi, le linee di base e le regole delle sezioni «Formati», «Codici» ed «Etichetta».
- Separa la disposizione dal disegno:
  - `layout_sheet` calcola le caselle, i codici e le righe di testo già adattate (corpo della collocazione, titolo troncato con «…»);
  - `render_sheet` disegna con krilla quello che `layout_sheet` ha calcolato.
- Ogni peso di Inter si carica una volta sola (`std::sync::OnceLock`), con `include_bytes!` dalla cartella dei font.
- Un esempio con krilla 0.8.2 che funziona:
  - `Font::new(bytes.to_vec().into(), 0)`;
  - `Document::new()`, `start_page_with(PageSettings::from_wh(w_pt, h_pt).unwrap())`, `page.surface()`;
  - `set_fill(Some(Fill { paint: rgb::Color::new(0, 0, 0).into(), ..Default::default() }))`;
  - `PathBuilder::new()` con `push_rect(Rect::from_xywh(..).unwrap())`, poi `draw_path(&path)`;
  - `draw_text(Point::from_xy(x, baseline), font, size_pt, text, false, TextDirection::Auto)`;
  - in fondo `surface.finish(); page.finish(); document.finish()`.

  L'origine è in alto a sinistra e 1 mm vale 72 / 25,4 pt.
- Il Data Matrix usa il crate `datamatrix` che c'è già: `DataMatrix::encode(code.as_bytes(), SymbolList::default().enforce_square())`, poi `bitmap().pixels()` per i moduli neri.
- `render_pdf(&[Label])` resta con la stessa firma per il vecchio indirizzo. Ora disegna `LabelItem::Book` con il formato `grande`, dalla casella 1, in italiano. `label_code` e il codice a 12 cifre se ne vanno, e con loro i test che li provavano.
- `VENDOR.md` dei font ha gli SHA-256: un test controlla che i tre file corrispondano.

## Test
- `tests/labels_render.rs`:
  - `formats_match_the_contract`: le tre righe della tabella e `cells()` = 65, 84, 44;
  - `codes_round_trip`: `BK:412`, `SH:12.3`;
  - `parse_rejects_other_texts`: `BK:0`, `BK:012`, `SH:12.13`, `SH:12`, `bk:1`, `9788804739494`, la stringa vuota;
  - `location_text_uses_a_middle_dot`;
  - `first_cell_skips_the_used_cells` (`dorso`, `first_cell` 25: la prima etichetta è nella casella 25, riga 5 e colonna 5);
  - `labels_flow_onto_a_second_page`;
  - `location_shrinks_to_fit` («1234 · 12» sul dorso sta nella larghezza del testo);
  - `long_titles_end_with_an_ellipsis`;
  - `unplaced_books_show_the_number_large`;
  - `row_labels_name_the_shelf` (it ed en);
  - `strip_keeps_the_number_on_the_first_line`;
  - `offset_moves_every_label`;
  - `pdf_is_deterministic_and_embeds_inter` (i byte cominciano con `%PDF-`, due chiamate danno gli stessi byte, il PDF contiene `Inter-Bold`, `Inter-SemiBold` e `Inter-Regular`);
  - `greek_and_cyrillic_titles_render`;
  - `test_page_outlines_every_cell` (`layout` o conteggio delle pagine);
  - `datamatrix_round_trips` (`datamatrix::DataMatrix::decode` sul codice di un'etichetta);
  - `fonts_match_vendor_sha`.
- `tests/labels_api.rs`: i test delle route del vecchio indirizzo restano e passano; quelli che cercavano il testo nei byte del PDF ora controllano le pagine o usano `layout_sheet`.

## Acceptance criteria
- `cargo test -p bookeeper-core --test labels_render --test labels_api` passa.
- `cargo test -p bookeeper-core --lib` passa.
- `cargo clippy -p bookeeper-core --all-targets -- -D warnings` e `cargo fmt --check` passano.
- Un foglio pieno `dorso` pesa meno di 300 KB.
