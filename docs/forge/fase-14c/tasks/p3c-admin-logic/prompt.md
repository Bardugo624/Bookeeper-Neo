Leggi prima `docs/forge/fase-14c/CONTRATTO.md`.

# P3: Admin, righe tecniche, frase del certificato e filtri del log

## Cosa fare

1. **`apps/admin/src/bridge/hooks.tsx:156`:** quando parte un'operazione diversa dopo che la precedente è finita, i suoi «Dettagli tecnici» mostrano ancora le righe tardive della precedente.
   - Le righe appartengono all'operazione del loro `op`.
   - Una `TechLine` con un `op` diverso da quello dell'operazione in corso, arrivata dopo la sua fine, non entra nelle righe nuove.
   - Le prime righe di un'operazione nuova non si perdono.
2. **`apps/admin/src/kit/text.ts:47`:** una `reason` di `certExpiring` fuori dalle cinque del contratto 14B mostra la chiave grezza («admin.problems.certExpiring.reason.ratelimit»). Una ragione sconosciuta usa il testo generico `admin.problems.certExpiring.text`.
   - Se la scelta della chiave sta meglio in `OverviewArea.tsx`, l'unico chiamante, spostala lì e lascia `text.ts` generico.
3. **`apps/admin/src/server/areas/logs/LogsArea.tsx:133`:** i filtri «Server» e «Caddy» sono interruttori. Un filtro premuto si spegne quando lo premi, e `aria-pressed` dice sempre il vero.
   - Almeno uno dei due resta acceso: spegnere l'ultimo non fa niente.

## Test

- `hooks.test.tsx`: `late_lines_of_a_finished_op_do_not_reach_the_next_one`.
- `text.test.ts` (o `OverviewArea.test.tsx`): `an_unknown_cert_reason_uses_the_generic_text`.
- `LogsArea.test.tsx`:
  - `pressing_a_pressed_filter_turns_it_off`;
  - `the_last_filter_stays_on`.

## Acceptance criteria

- `npm test -w @bookeeper/admin` e `npm run typecheck -w @bookeeper/admin` passano.
