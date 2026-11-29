# Revisione finale delle etichette

Revisione finale di Impeccable sulla build integrata in `159bfb9` (fase 12).

- **Catture:** non sono nel repository; stanno in `/home/user/Bookeeper-Neo/.impeccable/review/etichette/`.
- **Dati delle catture:** una libreria di prova con tre mobili (codici 1, 2, 3), 14 libri di carta e tre e-book vecchi.

Il rapporto segue invariato.

disposition: fix

Inputs I read: the surface brief, the spec, the 8 sketches, the craft-floor Refuse list, the 8 known_issues.md files, and the code. I did not read DESIGN.md beyond a grep (it has no labels section) and did not read CONTRATTO.md (the spec and brief were enough to judge against). I opened every capture in `.impeccable/review/etichette/`, all 15 PNGs, and ran pdffonts/pdfinfo on etichette-light.pdf.

What I did not check:
- Motion: the gauge width transition, rows leaving in `--bk-dur-fast`, and reduced motion. Stills cannot show it.
- The 960×600 window.
- English locale.
- Keyboard and screen-reader behaviour (meter, `aria-checked="mixed"`, cell buttons).
- Multi-sheet pager.
- Striscia and Grande formats.
- Dark first use, dark empty queue, dark «scelti», and dark preview with a start cell above 1.

Note on the captures: the light and dark runs are different data states. Light was started at cell 8 and its moved books still show «nuovo numero». Dark was started at cell 1 and its moved books show N. 418/419, because «Crea il PDF» assigns numbers. Both are consistent with the spec.

## persistence

pass.
- PRODUCT.md and DESIGN.md exist. This is an extension of an established world; no new tokens were introduced.
- This is a code-led build, so there is no state.json or comp-diff. `.impeccable/mocks/` holds only `decision/`, which is exempt.
- The approval is recorded: the surface brief and the spec both name «A · Coda da etichettare» as the owner's pick.
- FORM carries `seed:7ba6064fe0a060b3`. `impeccable concept-seed --check-seed` returns "SEED KNOWN … rolled on this machine" (exit 0).
- After the fixes, DESIGN.md should gain the sheet gauge and the preview cell overlay as components (documenter step). This is not a finding.

## fidelity

### Queue (01-coda.png vs desktop-01-coda-light/-dark, desktop-03-stampate-*)

| Element | Verdict | Detail |
|---|---|---|
| Lora title, count line, three groups in order | match | Groups have tri-state header, small-caps label, count and right-hand hint. |
| 46 px rows: checkbox, title + author, bold tabular location, N. | match | |
| Moved row: old location struck through → amber arrow → new | match | Light and dark. |
| «Altri N» | match | |
| «nuovo numero» in the N. column | contradicted | It wraps onto two lines inside the 72 px column (desktop-01-coda-light, desktop-03-stampate-light). The sketch's column is a single tabular line. |
| Sheet bar, «sospesa sopra la lista» | contradicted | `position: sticky; bottom: 16px` leaves the list visible below the bar: «Altri 3» at y≈757 in 01/03/07, and the «Libreria grande · ripiano 2» row under the bar in 05-primo-uso. In the sketch the ground lies below the bar and no rows show through. |
| Gauge with «18 etichette, dalla casella 1» / «18 di 65 caselle» / legend / «Ne mancano…» | match | |
| Legend swatch «libere» | added | Harmless; the spec asks for a legend. |
| Format select reads «Dorso · 38 × 21 mm · 65 per foglio» in one weight | adaptation | The sketch mutes «65 per foglio». Uncited, minor. |
| «Calibra la stampante» | contradicted | Ghost button (LabelsPage.tsx:180 `variant="ghost"`); the sketch has an outlined secondary button. |
| Overflow menu next to it | missing | FIRST VIEWPORT says «a destra … e il menu». |
| «Mobile: Tutti» | adaptation | The label sits outside the select rather than inside one pill. Acceptable as a kit Select limit, but uncited. |
| Sidebar «Etichette 18» badge | contradicted | It is amber (Sidebar.module.css:106 `--bk-warn-bg`/`--bk-warn-strong`, the overdue-loans tone). OWN-WORLD reserves amber for the moved-book arrow only, and the sketch's badge is sage. |

### «Le hai stampate?» (03-stampate.png vs desktop-03-stampate-light/-dark)

| Element | Verdict | Detail |
|---|---|---|
| Question, saved-file line, «Non ancora», «Sì, sono stampate» | match | |
| File-icon tile on the left | missing | |
| Check icon on the primary button | missing | |
| «Non ancora» | adaptation | Ghost rather than outlined. |
| Serif title | adaptation | The sketch uses sans semibold; serif is consistent with the world. |

### Preview (02-anteprima.png vs desktop-02-anteprima-light/-dark, desktop-02b)

| Element | Verdict | Detail |
|---|---|---|
| Real pdf.js page, right-hand column | match | Column has header, «Prima casella libera» stepper and hint, «Sul foglio» 8 – 25 / 40, borders checkbox, 100% note with link, Annulla / Crea il PDF. |
| Click a cell to move the start, with «Si comincia da qui» | match | Seen in 02b. |
| Whole A4 sheet visible | contradicted | The sheet is sized by column width, so its lower ~40% is cut off at the dialog's bottom edge in both themes. The sketch shows the whole A4 with margin. |
| «Si comincia da qui» chip at cell 1 | contradicted | It escapes the paper and the inset frame at top and left (chip x≈133 vs frame x≈145). This is the default state of every first print and the SIGNATURE element. |
| Used cells | adaptation | Dashed boxes, where the sketch hatches them and dashes the free cells. The spec only says «tratteggiate», so acceptable. |
| Used cells in dark | unverified | `.used` and `.sheet` take `background: var(--bk-surface)`, which is dark in the dark theme, over the white PDF. With a start above 1 this should paint dark patches on the white paper. No dark capture with a start above 1 exists. |

### Labels and PDF (04-etichette.png vs pdf-pagina-1, pdf-dettaglio-400dpi-1)

match.
- Data Matrix on the left; big «1 · 1»; N. in semibold; title truncated with «…».
- Shelf labels show «Libreria grande / ripiano N».
- Unplaced books show «N. 415» big with the title below.
- Inter Regular, SemiBold and Bold are embedded as subsets; page is A4 595×842 pt.
- Rows follow the 21.2 mm pitch; output starts at cell 8 exactly as the light run says. The code is crisp at 400 dpi.

### First use (05-primo-uso.png vs desktop-05-primo-uso-light)

| Element | Verdict | Detail |
|---|---|---|
| «Un mobile alla volta» card, three unit cards, count line «17 libri e 15 ripiani senza etichetta · nessuna stampa finora» | match | |
| Selected-card state | not shown | Nothing is picked, which is correct. |
| Bar overlapping rows | contradicted | Same sticky-gap defect as the queue. |

### Empty queue (06-vuota.png vs desktop-06-vuota-light)

| Element | Verdict | Detail |
|---|---|---|
| Icon tile, Lora title, text | match | |
| Started-sheet line with miniature sheet | missing | «Sul foglio avviato Dorso · 38 × 21 mm restano N caselle: la prossima stampa parte dalla M.» LabelsPage.tsx:164 renders a bare EmptyState and no code produces this line. The spec lists it explicitly, and both runs left a started sheet. |
| Header | missing | Reads «Ultima stampa oggi» without «· 22 etichette». Minor. |

### Picked from Libri (desktop-08-scelti-light)

match. «Scelti da Libri · 2» with ✕, group «Da stampare», hint «Nell'ordine in cui li hai scelti».

### Calibrate (07-calibra.png vs desktop-07-calibra-light/-dark)

match.
- Three numbered steps, «Crea la pagina di prova».
- Two steppers with «+ sposta a destra / in basso», showing «0,0 mm».
- Azzera / Annulla / Salva.

One adaptation: the step-2 illustration drops the solid label outline under each dashed frame. It now shows only dashed boxes, so it no longer pictures frames «cadere sulle etichette». See ceiling.

### Phone (08-telefono.png vs mobile-08-ripiano-light/-dark, mobile-09-riempi-light)

| Element | Verdict | Detail |
|---|---|---|
| Row sheet: big «1 · 1», «Libreria grande, ripiano 1» (serif), «Soggiorno · 1 libro», «Riempi questo ripiano» primary, «Vedi i libri» | match | |
| «Ripiano» as the sheet title instead of an eyebrow | adaptation | Correct: the floor bans kickers outright, so the sketch's «RIPIANO» eyebrow cannot be reproduced. |
| Grab handle | missing | |
| Close ✕ in the corner | added | Shown with a focus ring on open. The ring comes from the kit BottomSheet, so it is not this phase's code. |
| Fill session confirmation | match (text) | «Il barone rampante · 3 · 1 struck → 1 · 1 · l'etichetta va rifatta» matches the spec text. |
| Confirmation layout | contradicted | A plain wrapped sentence, where the sketch has a card with a check mark, bold title and a muted second line. |
| Fill header | contradicted | «Riempi un ripiano» + «Libreria grande, ripiano 1» without the location code. The sketch's header leads with «12 · 3». |
| Buttons | adaptation | Two rows with «Ho finito» full width, instead of one row. |
| Camera hint | contradicted (copy) | «Inquadra il codice a barre sul retro del libro» is wrong while label codes on the spine are being read. |

### Floor

clean.
- No eyebrows: group headers are the headings themselves, and field captions are labels.
- No side stripes, gradient text, glyph icons or offset shadows.

## ceiling

- **Empty state:** the bespoke miniature sheet, the one drawn object on this page, is absent (see fix 4).
- **Calibration illustration:** it should show the label outline and the dashed frame as two layers, offset by a hair, so the picture explains the check. Today it is six dashed rectangles.
- **«Le hai stampate?»:** the file tile and the check on «Sì» are the only cues that this is a different state of the same bar. Without them the swap reads as a toast.
- **Phone fill header:** lacks the location code that the whole feature is built around («Grande sul dorso: la collocazione»).
- **Gauge in dark:** the «libere» swatch and the free track are near-invisible against the dark surface. The three-stroke reading survives only by the text.

## material_fixes

1. **Sheet bar lets the list show below it.** BLOCKS THE SHIP.
   - File: apps/desktop/src/modules/labels/SheetBar.module.css:1-4
   - Seen in: desktop-01-coda-light/-dark, desktop-03-stampate-*, desktop-05-primo-uso-light, desktop-07-calibra-*
   - Target: wrap the bar in a sticky footer at `bottom: 0` with `padding-block-end: 16px` and `background: var(--bk-bg)` (a short top fade is optional). Give the page bottom padding equal to the bar's height, so the last row and «Altri N» scroll fully above the bar and nothing shows below it.
2. **Preview sheet is clipped at the bottom.** BLOCKS THE SHIP.
   - File: apps/desktop/src/modules/labels/PreviewDialog.module.css:14-25 (`.sheetCol`, `.sheet`)
   - Seen in: desktop-02-anteprima-light/-dark, desktop-02b
   - Target: size the paper by height, e.g. `.sheet { aspect-ratio: 210/297; height: min(calc(100dvh - 200px), 100%); width: auto; margin-inline: auto }`. The whole A4 must be visible with the inset margin around it at 1280×800 and 960×600, as in 02-anteprima.png.
3. **«Si comincia da qui» chip escapes the paper.** BLOCKS THE SHIP.
   - File: apps/desktop/src/modules/labels/PreviewDialog.module.css:74-78 (`.tag`) and PreviewDialog.tsx where the start cell renders
   - Seen in: desktop-02-anteprima-light/-dark (cell 1)
   - Target: left-anchor the chip (`left: 0; right: auto`) when the start cell is in the first column. Place it below the cell (`top: calc(100% + 4px)`) when the cell is in the first row. The chip must stay inside the white sheet in every position.
4. **Empty queue is missing the started-sheet line.** BLOCKS THE SHIP.
   - File: apps/desktop/src/modules/labels/LabelsPage.tsx:163-164
   - Seen in: desktop-06-vuota-light
   - Target: when `labelsDevice` holds a next cell above 1 for the current format, render below the EmptyState the bordered row from 06-vuota.png. It holds a miniature 5×13 grid (used cells filled, free cells outlined) and the text «Sul foglio avviato {format} restano {n} caselle: la prossima stampa parte dalla {m}.» Add the keys to it/en labels.json. Also restore «· 22 etichette» in the header.
5. **«nuovo numero» wraps.** BLOCKS THE SHIP.
   - File: apps/desktop/src/modules/labels/QueueList.module.css:54 (last track `72px`) and :127 `.number`
   - Seen in: desktop-01-coda-light, desktop-03-stampate-light, desktop-07-calibra-light
   - Target: last track `minmax(72px, auto)` plus `white-space: nowrap` on `.number`. «nuovo numero» stays on one muted line, right-aligned with «N. 400».
6. **Sidebar badge is amber.** BLOCKS THE SHIP (one-line contract breach visible on every screen).
   - File: apps/desktop/src/shell/Sidebar.tsx:39 / Sidebar.module.css:106 and apps/desktop/src/modules/labels/routes.tsx:13
   - Seen in: every desktop capture
   - Target: give the nav badge a tone (`warn` | `accent`) and render Etichette in sage (as in 01-coda.png). Prestiti stays amber.
7. **Used cells may turn dark in the dark preview.** BLOCKS THE SHIP unless a dark capture with start 8 proves otherwise.
   - File: apps/desktop/src/modules/labels/PreviewDialog.module.css:21-25 and :56-60
   - Target: the paper is paper in both themes. `.sheet { background: #fff }`. `.used` must not repaint the paper with `--bk-surface`: use a transparent fill with a fixed-light hatch (or a dashed border in a fixed grey) that reads on white in both themes. Recapture desktop-02b in dark.
8. **Can wait for a hotfix, bundled:**
   - (a) LabelsPage.tsx:180: «Calibra la stampante» to the kit's outlined secondary variant. Either add the header `Menu` the contract names, or cite its removal in the brief.
   - (b) SheetBar saved state: file-icon tile on the left, check icon on «Sì, sono stampate», «Non ancora» outlined (03-stampate.png).
   - (c) apps/mobile/src/modules/scan/SessionFeedback.tsx: card with check mark, bold title, muted second line. ShelfSession header leads with the location code «1 · 1» (08-telefono.png right). The camera hint during a fill session should mention the label as well as the ISBN (mscan.json).
   - (d) Known issue labels.json:140 «1 etichette»: add the singular. It is realistic and user-visible.
   - (e) Known issue QueueList.tsx:113: name the cabinet in the hint when filtered.
   - (f) Known issue RowSheet.module.css:1: close as won't-fix (the floor bans the eyebrow) and delete the dead `.kicker`.

The other P3s (OpenAPI param location, preview retry state, labelsDevice under blocked storage, weakened test, ProgressSlider ticks, dead `.barSlot`/`LabelsSelection`) are not visual and can wait.

Pre-existing, outside this phase:
- The scan reticle uses `border: var(--bk-surface)` (Scan.module.css:25), so it turns black on the camera in dark (mobile-08-ripiano-dark).
- The kit BottomSheet shows a focus ring on its ✕ when it opens.

## keep

The three-stroke sheet gauge with «N di 65 caselle» and the moved row's «struck old → amber arrow → new». Keep both exactly as they are, and keep amber only on that arrow, which is why fix 6 matters.
