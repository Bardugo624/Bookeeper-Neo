Leggi prima `docs/forge/fase-12/CONTRATTO.md`.

# Computer: l'anteprima con il foglio vero e la calibrazione

## File
In `apps/desktop/src/modules/labels/`:
- `PreviewDialog.tsx` e `.module.css`;
- `pdfPreview.ts`;
- `CalibrateDialog.tsx` e `.module.css`;
- `preview.test.tsx`;
- `SheetBar.tsx` e `LabelsPage.tsx`, per collegare i dialoghi.

I testi in `labels.json` (it ed en).

## Cosa fare
- `pdfPreview.ts` dà `renderPdfPage(bytes, pageIndex, canvas)`, con pdf.js come dice il contratto.
  - Disegna alla densità dello schermo e restituisce il numero di pagine.
  - Nei test si sostituisce.
- `PreviewDialog` segue lo schizzo `02-anteprima.png` e la sezione «L'anteprima» della specifica. È un `Dialog` grande.
  - A sinistra il foglio: il canvas del PDF in `preview`, con sopra i bottoni delle caselle, posti con le misure del formato:
    - le caselle già usate sono tratteggiate;
    - la prima libera ha il contorno `--bk-accent-control` e «Si comincia da qui»;
    - toccare una casella la sceglie.
  - A destra:
    - «Foglio N di M» con le frecce;
    - «Prima casella libera» con il selettore −/+ (icona `minus`, `plus`);
    - «Sul foglio»;
    - «Disegna i bordi delle caselle»;
    - la nota «Stampa al 100%…» con il collegamento «calibra la stampante»;
    - «Annulla» e «Crea il PDF» (icona `file`).
  - Il PDF si chiede di nuovo 300 ms dopo l'ultima modifica, con lo spostamento del computer e la lingua dell'app.
  - «Crea il PDF»:
    - chiama `labelsSheet` in modo `print`;
    - salva con `platform.saveFile` (nome `etichette-AAAA-MM-GG.pdf`, filtro PDF);
    - poi chiude il dialogo e passa a `SheetBar` il risultato per «Le hai stampate?».

    Se il salvataggio si annulla, il dialogo resta. Se c'è un errore, il messaggio va nel dialogo, con «Riprova».
- `CalibrateDialog` segue lo schizzo `07-calibra.png`.
  - «Crea la pagina di prova» chiama `labelsSheet` in modo `test` e salva il PDF.
  - Due selettori da −5 a 5 mm a passi di 0,5, scritti con la virgola in italiano.
  - «Azzera», «Annulla», «Salva»; il salvataggio va nelle preferenze del computer.
  - Si apre da «Calibra la stampante», nell'intestazione, e dal collegamento della nota.
- Accessibilità:
  - le caselle del foglio sono bottoni con il nome («Casella 25: si comincia da qui»);
  - il canvas ha un testo alternativo («Anteprima del foglio 1 di 2»).

## Test
- `preview.test.tsx`, con `renderPdfPage` e il client finti:
  - `preview_requests_the_sheet_with_the_chosen_first_cell`;
  - `clicking_a_cell_moves_the_first_cell`;
  - `outlines_toggle_is_sent`;
  - `create_pdf_prints_saves_and_asks_if_printed`;
  - `cancelled_save_keeps_the_dialog_open`;
  - `calibration_saves_the_offset_and_the_test_page_uses_it`;
  - `stepper_clamps_between_minus_five_and_five`.

## Acceptance criteria
- `npm test -w @bookeeper/desktop -- src/modules/labels` e `npm test -w @bookeeper/i18n` passano.
- `npm run typecheck -w @bookeeper/desktop` e `npm run build -w @bookeeper/desktop` passano.
