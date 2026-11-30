Leggi prima `docs/forge/fase-14c/CONTRATTO.md` e la parte «Fonti» di `DESIGN.md`.

# P3: «Riprova» delle fonti sul telefono

## Cosa fare

1. **`SourceList`** (`packages/ui/src/book/`) riceve la prop facoltativa `touch?: boolean`.
   - Con `touch`, «Riprova» è alto e largo almeno 44 px (il minimo approvato sul telefono).
   - Senza, resta com'è: il computer non cambia.
2. **Al passaggio,** «Riprova» ha il fondo `--bk-surface`, visibile dentro il riquadro su `--bk-inset`. Oggi al passaggio cambia solo il colore del testo. Vale con e senza `touch`.
3. **Il telefono** (`apps/mobile/src/modules/scan/ResultSheet.tsx`) passa `touch`.

## Test

- `packages/ui/src/book/SourceList.test.tsx`:
  - `touch_makes_retry_44px` (classe o stile che lo dà);
  - `retry_without_touch_is_unchanged`.
- Un test del telefono, nella cartella `scan`, che controlla che `ResultSheet` passi `touch`.

## Acceptance criteria

- `npm test -w @bookeeper/ui` e `npm test -w @bookeeper/mobile` passano.
