# Richiesta (da pianificare)

I P3 rimasti dopo la release 2.5.0, per la build hotfix successiva.

## Dalla 13A (Forge)
- `crates/bookeeper-core/src/lookup/text.rs:185` — `natural_name` prende per ruolo quello che segue un nome abbreviato: «Gómez, Ma. Teresa» diventa «Ma Gómez» invece di «Ma. Teresa Gómez».
- `apps/desktop/src/modules/books/FieldChoices.tsx:52` — per gli autori, la spunta di «Altre versioni» confronta il valore senza togliere le voci vuote: dopo «Aggiungi autore» la voce in uso non ha più la spunta.

## Dalla fase 12B
- `apps/desktop/src/modules/labels/LabelsPage.tsx:83` — se si cambia il filtro «Mobile» mentre c'è la domanda «Le hai stampate?», le righe nascoste dal filtro sfumano come se fossero state stampate.

## Dal documentarista (riquadro «Fonti»)
- «Riprova» sul telefono è un `Button` `sm` alto 30 px: il minimo approvato sul telefono è 44 × 44.
- «Riprova» è un bottone `ghost` con il fondo `--bk-inset` al passaggio, dentro un riquadro `--bk-inset`: al passaggio cambia solo il colore del testo.
- Il menu «Altre versioni», aperto in fondo al dialogo, copre i bottoni «Salva».
