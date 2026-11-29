# Richiesta

Il proprietario: «procedi con la 2.4.1».

I P3 rimasti dopo la release 2.4.0, per la build hotfix successiva («se ci sono solo P3, prima la release»).

## Dalla 12A (Forge)
- `apps/mobile/src/modules/scan/SessionFeedback.tsx:84` — «Riprova» compare anche accanto ad altri avvisi quando `failed` c'è, compreso quello dell'annullamento fallito. Lì sembra «riprova l'annullamento», ma rimanda l'ISBN fallito.

## Dal documentarista (derive dal mondo di `DESIGN.md`)
- Le schede del primo uso (`.unit`) animano sfondo e bordo: il movimento ammette solo `transform` e `opacity`.
- Raggi scritti a mano (14, 10, 7, 6, 3 px) dove ci sono i token `--bk-radius-*`.
- `RowSheet.module.css` e `Shelf.module.css` (`.whereCode`) scrivono `Inter, system-ui` invece di `--bk-font-ui`.
- Il dialogo dell'anteprima si allarga oltre le misure del kit con `[role='dialog']:has(.root)`: serve una misura del kit.
- L'uscita delle righe stampate in `--bk-dur-fast`, promessa dal contratto della direzione, non c'è.
- Il misuratore anima `width`: è un'eccezione scritta per quel componente in `DESIGN.md`. Va decisa e messa nella sezione «Motion», oppure tolta.

## Dalla CI
- **Il test e2e del lettore «search» fallisce a volte sui runner.** Un passaggio su 20 supera i 100 ms; la mediana resta intorno ai 30 ms. Gli sforamenti visti:
  - 115,8 ms in Chromium sul telefono, il 28 novembre;
  - 104 ms in WebKit sul telefono, il 29 novembre;
  - 203,8 ms in Chromium sul telefono, il 29 novembre, alla seconda prova.

  Il proprietario ha scelto di rilasciare la 2.4.0 con questo controllo rosso e di correggerlo qui: prima capire se nel lettore c'è un passaggio lento vero (un 204 ms non è solo rumore), poi rendere la misura solida (più passaggi, il primo scartato).
