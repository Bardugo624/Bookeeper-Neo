Leggi prima `docs/forge/fase-14c/CONTRATTO.md` («Decisioni») e la sezione «Bookeeper Admin» di `DESIGN.md`, sottosezione «Osservazioni».

# P3: Admin, token, scala dei caratteri, QR e dettagli tecnici

Tocca **solo** i file `.module.css` di `apps/admin/src`, più:
- `apps/admin/src/app/global.css`;
- `apps/admin/src/kit/QrCode.tsx`;
- `apps/admin/src/adminStyles.test.ts`;
- i token di `packages/ui`;
- il brief di Admin;
- `DESIGN.md` e `.impeccable/design.json`.

Nessun file `.tsx` o `.ts` delle viste: quelli sono di altri compiti.

## Cosa fare

1. **`--bk-font-mono`** in `packages/ui/src/tokens.css`, col valore del contratto. In `apps/admin/src`, ogni pila monospazio scritta a mano diventa `var(--bk-font-mono)`: sono 10 regole.
2. **`--bk-dur-breath`** (`2400ms`) in `tokens.css`. Il respiro di `StatusDot` lo usa.
3. **La scala dei caratteri,** come il contratto: 13,5 → 14, 12,5 → 13, 14,5 → 15, 11,5 → 12, in tutti i `.module.css` di Admin.
4. **Il QR** (`kit/QrCode.tsx` e `QrCode.module.css`):
   - i colori fissi restano, ma stanno nel CSS con un commento sul perché, oppure nel componente come dati;
   - la cornice bianca non usa più `--bk-on-primary`;
   - `QrCode.module.css` entra fra le eccezioni (`literalOk`) di `adminStyles.test.ts`.
5. **`TechDetails`** su `--bk-inset`.
6. **`DESIGN.md`:**
   - i due token nuovi nella sezione «Token»;
   - nella sezione «Bookeeper Admin», le misure nuove dei caratteri;
   - le «Osservazioni» diventano decisioni: i raggi da 5 e 10 px vengono dal mondo, il QR resta nero su bianco, `TechDetails` sta su `--bk-inset`;
   - in `.impeccable/design.json`, le voci corrispondenti.
7. **Il brief** (`apps/admin/.impeccable/surfaces/src-main-tsx.md`): nel FIRST VIEWPORT, «la frase dello stato (14 px, 500)». Il resto del brief non cambia.

## Test

- `packages/ui/src/tokens.test.ts`: i due token nuovi esistono.
- `apps/admin/src/adminStyles.test.ts`: nessun `font-size` a mezzo pixel nei CSS di Admin, e nessuna pila monospazio scritta a mano.

## Acceptance criteria

- `npm test -w @bookeeper/ui` e `npm test -w @bookeeper/admin` passano.
- `npm run build -w @bookeeper/admin` passa.
