# Contratto della fase 14C (2.6.1)

Valgono i contratti di `docs/forge/fase-14/` e `fase-14b/`, `DESIGN.md` e le regole di sempre:
- test senza rete;
- rosso solo nelle conferme;
- apostrofi tipografici;
- ogni compito tocca solo i suoi file.

## Decisioni

- **`--bk-font-mono`** è un token nuovo in `packages/ui/src/tokens.css`: `ui-monospace, 'SF Mono', Menlo, Consolas, 'Liberation Mono', monospace`. Admin lo usa al posto delle pile scritte a mano.
- **`--bk-dur-breath`** è un token nuovo, `2400ms`: il respiro del pallino che lavora.
- **La scala dei caratteri di Admin** segue quella dell'app (11, 12, 13, 14 px per il testo):
  - 13,5 px diventa 14 px (la frase dello stato e i testi a 13,5);
  - 12,5 px diventa 13 px (i fatti e le note);
  - 14,5 px diventa 15 px;
  - 11,5 px diventa 12 px.
  - Il brief di Admin si aggiorna: «la frase dello stato (14 px, 500)».
- **I raggi** restano come sono, perché vengono dal mondo: 5 px sul segno della barra del titolo (come `apps/setup`), 10 px sui conteggi (come la barra laterale dell'app). `DESIGN.md` li scrive come decisioni, non come osservazioni.
- **Il QR** resta nero su bianco anche nel tema scuro, perché il telefono lo deve leggere.
  - `#ffffff` e `#1a1a1a` sono colori voluti: `QrCode.module.css` entra fra le eccezioni di `adminStyles.test.ts`, come la carta delle etichette nell'app.
  - La cornice bianca non usa più `--bk-on-primary`.
- **`TechDetails`** sta su `--bk-inset`, come dice il contratto della direzione.
- **«Riprova» nel riquadro «Fonti»:**
  - sul telefono è alto e largo almeno 44 px, con la prop nuova `touch` di `SourceList`, che il telefono passa;
  - al passaggio ha un fondo visibile dentro il riquadro: `--bk-surface`, non `--bk-inset`.
- **Il menu «Altre versioni»** non copre mai i bottoni del piede del dialogo: si apre verso l'alto quando sotto non c'è spazio. Il `Menu` del kit riceve la prop facoltativa `collisionBoundary`, che passa a Radix.
