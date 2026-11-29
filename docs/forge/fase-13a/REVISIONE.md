# Revisione finale della ricerca ISBN, secondo giro

Revisione finale di Impeccable sulla build integrata in `850d97d` (fase 13). Le catture non sono nel repository: stanno in `/home/user/Bookeeper-Neo/.impeccable/review/fonti2/`. Qui sotto c'è l'estratto del rapporto: il verdetto, le correzioni e cosa tenere. Le misure sono del revisore.

disposition: fix

## persistence

fail, on one point: DESIGN.md does not document the «Fonti» box. `SourceList` is missing from the «Libro (`book`)» vocabulary and the new infinite pulse is not among the approved movements in Motion.

## fidelity (the contradicted rows)

| Element | Verdict | Detail |
|---|---|---|
| `pending`: hollow dot, «In attesa», opacity pulse | match by code, contradicted in effect | The ring is `--bk-border-strong` on `--bk-inset`: 1.13:1 in dark, 1.29:1 in light. A pulse to 0.45 opacity on that ring cannot be seen. |
| Pulse timing | uncited deviation | `1.2s ease-in-out infinite` with a literal curve. The kit's own pulse (Skeleton) is `1400ms var(--bk-ease) infinite alternate`, with the keyframes inside the media query. |
| «Suggeriti:» with pressable `Tag` chips | match in light, contradicted in dark | In dark the chip fill is (31,29,26) on a dialog of (33,31,27): 1.02:1. The button is 22px tall; the approved minimum on desktop is 24×24. No hover state. |
| Settings «Fonti ISBN» | match by code, unseen, with defects | See fix 3. |

Everything else matches: only the sources asked, national library first; the three new names; «Altre versioni»; the phone sheet; type, material and ground.

## ceiling

- **Settings state column** is plain text. The box's dot vocabulary and the `Tag` tones (`warn` for «In pausa…», `neutral` for «Chiave da configurare») are not used.
- **Menu entries** give value and source the same weight. The source in `--bk-text-muted` would let the value lead.
- **A source arriving** (pending to found) swaps the dot at once. The kit's `--bk-dur` opacity transition is not used.
- **«Trovati» and «Tempo medio»** are not right-aligned and have no tabular figures.

## material_fixes

1. **BLOCKS THE SHIP. Suggested-tag chips.**
   - File: `apps/desktop/src/modules/books/BookForm.module.css` (`.suggestedButton`) and `SuggestedTags.tsx`.
   - Target: a button at least 24px tall; a chip that reads as pressable in both themes (a 1px `--bk-border` outline or a leading `plus` icon from the kit); a hover state on `--bk-inset` with `--bk-text-strong`. Tokens only.
2. **BLOCKS THE SHIP. The `pending` dot cannot be seen, and nobody has seen the state.**
   - File: `packages/ui/src/book/SourceList.module.css` (`.pending`, `@keyframes source-pending-pulse`).
   - Target: give the pending ring `border-color: var(--bk-text-faint)`, so it also differs from «Nessun dato» under reduced motion. Pulse in the kit's form, `1400ms var(--bk-ease) infinite alternate`, keyframes inside the media query. Then capture it in light, dark and phone.
3. **BLOCKS THE SHIP, for the capture. Settings «Fonti ISBN» has never been rendered.**
   - File: `apps/desktop/src/modules/settings/sections/lookup/section.tsx:11` and `LookupSection.tsx`.
   - Target: drop `visible: platform === 'tauri'` and capture the section in light and dark. From code: the three bare `<Skeleton />` render 0×0 (use `shape="line"` with a width); «Dall'avvio del server.» and the error text are bare `<p>` where sibling sections use a muted note class; check that the table fills the block.
4. **Can wait, but in this phase. Record the box in DESIGN.md.**
5. **Can wait for a hotfix. «Altre versioni» menu.**
   - File: `apps/desktop/src/modules/books/FieldChoices.tsx` and `packages/ui/src/overlays/Menu.module.css`.
   - Target: mark the entry in use (`icon: 'check'`, the others indented to the same text edge). Cap the menu at `max-width: min(420px, available width)` and ellipsize the label.
6. **Can wait for a hotfix. A row stuck on «In attesa».**
   - File: `apps/desktop/src/modules/books/useBookEditor.ts:155`.
   - Target: when polling stops because an ISBN field was edited, settle the pending rows to a final label or keep polling.
7. **Can wait for a hotfix. The notice repeats the box and reflows the form.**
   - File: `packages/i18n/src/locales/{it,en}/books.json` (`lookup.found`) and `LookupNotice.tsx`.
   - Target: when the box is shown, the notice names no sources: «Dati trovati. Controllali prima di salvare.» With the long names it wraps, and as sources arrive it grows and pushes «Titolo» down under the cursor.
8. **Can wait for a hotfix. A guest sees only a permission alert in «Fonti ISBN».**
   - Target: hide the section with `roleCan`, as the other sections do.

## keep

The quiet box: 28px rows with one dot, the name and a right-aligned state on `--bk-inset`, national library first, no new colors; and the additions as small ghost controls under their own field that never compete with «Salva».
