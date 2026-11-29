# Contratto della fase 12B (versione 2.4.1)

I P3 rimasti dopo la 2.4.0, elencati in `request.md`.

## Lettore: girare pagina durante una ricerca

- **Prima si misura.** Nello scenario `search` dell'e2e, in Chromium sul telefono, si registrano i compiti lunghi (`PerformanceObserver` di tipo `longtask`) mentre la ricerca è in corso. La causa va scritta nel commit, con i numeri.
- **Poi si spezza il lavoro nostro.** In `packages/reader/src/frame/search.ts`, il ciclo sui risultati di un capitolo lascia la pagina al browser (`breathe()`) almeno ogni 8 ms di lavoro, non solo tra un capitolo e l'altro. foliate-js resta com'è (`vendor/`, non modificato).
- **La misura:**
  - lo scenario `search` gira 40 pagine invece di 20, così il p95 non è più il massimo;
  - il limite resta 100 ms;
  - il primo giro conta come gli altri.
- **La prova:** in locale lo scenario passa tre volte di fila in Chromium (telefono e portatile).

## Etichette sul computer: stile e movimento

- **I raggi:**
  - 14 px e 12 px diventano `--bk-radius`, 10 px diventa `--bk-radius-sm`;
  - restano i raggi da 1 a 7 px dei segni piccoli (il binario del misuratore, l'etichetta «Si comincia da qui», le caselline).
- **Le schede del primo uso (`.unit`)** non animano più sfondo e bordo: cambiano di colpo. Il movimento ammette solo `transform` e `opacity`.
- **L'uscita delle righe stampate:**
  - dopo «Sì, sono stampate», le righe stampate escono con l'opacità in `--bk-dur-fast` e solo dopo spariscono dalla lista;
  - con `prefers-reduced-motion` spariscono subito.
- **Il misuratore** continua ad animare la larghezza: la sezione «Motion» di `DESIGN.md` lo scrive come unica eccezione, con il motivo (è la firma della pagina).

## Kit: il dialogo largo

- **`Dialog`** riceve `size: 'xl'`, larghezza `min(1040px, calc(100vw - 64px))`.
- **L'anteprima delle etichette** lo usa e toglie la regola `[role='dialog']:has(.root)`.

## Telefono

- **I caratteri:** `RowSheet.module.css` e `Shelf.module.css` (`.whereCode`) usano `var(--bk-font-ui)` invece di `Inter, system-ui, sans-serif`.
- **«Riprova»:** compare accanto all'errore di rete e all'avviso dell'etichetta di ripiano. Non compare accanto all'avviso «annullamento non riuscito», dove sembrerebbe ripetere l'annullamento.
