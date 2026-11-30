Leggi prima `docs/forge/fase-14b/CONTRATTO.md` («Il kit») e `docs/forge/fase-14/CONTRATTO.md` (§2, §13). Guarda `docs/superpowers/specs/2026-11-30-bookeeper-admin/05-installazione.png`, `06-primo-invito.png` e `08-panoramica.png`, con i loro HTML e `kit.css`.

# Admin, kit: campo da copiare, lista dei passi, titolo della pagina e due P3 del ponte

## Cosa fare

1. **`src/kit/CopyField.*`,** come il contratto 14B. Oggi `overflow-wrap: anywhere` manda il valore a capo, su `--bk-surface`, con «Copia» fuori dal campo.
2. **`src/kit/StepList.*`,** come il contratto 14B. Oggi le righe non hanno filetti, e `detail` va sotto la barra.
3. **`src/kit/PageTitle.*`:** le azioni allineate al fondo del blocco del titolo.
4. **`src/bridge/hooks.tsx:157`:** se parte una nuova operazione dello stesso tipo, le sue prime righe tecniche si perdono.
   - Le righe di un'operazione si azzerano quando arriva la prima `ProgressEvent` del suo **primo** passo in `running`, non dopo.
   - Oppure: si tengono le righe arrivate da quando l'ultima operazione è finita.
   - Scegli tu, con un test che lo dimostra.
5. **`src/bridge/shapes.fixture.json`:** mancano alcune varianti delle unioni. Aggiungi un esempio per ogni valore di `Tone`, `Place`, `Channel`, `Role`, `HeadlineKey`, `ProblemId`, `ActionId`, `OpKind`, `StepId`, `ErrorCode`, `CheckId`, `CheckFix`, `KeyStatus`, `GoogleState`, `JournalKind` e `HistoryEntry.result`, dove compaiono nei tipi elencati.
   - Il test Rust `crates/bookeeper-admin-core/tests/bridge_shapes.rs` deve continuare a passare. Se un valore non torna uguale, correggi `crates/bookeeper-admin-core/src/model.rs` perché segua il §2.

## Test

- `src/kit/CopyField.test.tsx`: una riga, `title` col valore intero, «Copia» dentro il campo, «Copiata».
- `src/kit/StepList.test.tsx`: il fatto a destra, la barra sotto il passo in corso, i filetti.
- `src/kit/PageTitle.test.tsx`: le azioni nel blocco del titolo.
- `src/bridge/hooks.test.tsx`: `the_first_tech_lines_of_a_new_run_are_kept`.
- `src/bridge/shapes.test.ts`: le varianti nuove ci sono.

## Acceptance criteria

- `npm test -w @bookeeper/admin` passa.
- `cargo test -p bookeeper-admin-core --test bridge_shapes` passa.
