# Design — Bookeeper Neo 2.0

Sistema visivo condiviso dall'app desktop (`apps/desktop`) e dalla PWA
(`apps/mobile`), che vive in `packages/ui` (`@bookeeper/ui`). Registro:
**product** — il design serve il compito, la familiarità è un pregio.
Direzione: **biblioteca moderna** — editoriale, caldo, preciso; profondità e
micro-interazioni contemporanee. Il libro è il protagonista.

## Fondazioni

### Colore

- **Primary**: verde-salvia, scala `--bk-primary-50` … `--bk-primary-950`
  in [tokens.css](packages/ui/src/tokens.css); `--bk-primary-500` = `#4d8369`.
  Identico in light e dark.
- **Neutri**: `--bk-neutral-0` … `--bk-neutral-950` caldi (`--bk-neutral-50`
  `#fbfaf8` → `--bk-neutral-950` `#0c0b0a`); in `html.dark` la scala è
  invertita.
- **Stati**: `--bk-ok`, `--bk-warn` (`#b7791f`), `--bk-danger` (`#b4493b`),
  ciascuno con `-bg` (velatura) e `-strong` (leggibile come testo su
  `--bk-surface`); `--bk-danger-fill` per i riempimenti, `--bk-on-primary`
  per il testo su primary, `--bk-focus` per l'anello di fuoco.
- **Token semantici dell'accento** (valori propri di ogni tema; nel tema
  scuro le superfici d'accento sono una tinta verde bassa sul fondo scuro):
  `--bk-accent-surface` (fondo tenue), `--bk-accent-surface-strong` (elemento
  selezionato o attivo), `--bk-on-accent-surface` (testo e icone su quei
  due fondi), `--bk-accent-text` (testo, collegamenti, icone nel colore
  d'accento), `--bk-accent-control` (`accent-color`, cursore, indicatori non
  testuali), `--bk-primary-fill` / `--bk-primary-fill-hover` (bottoni e
  controlli pieni: gradini 600 e 700 della scala verde, con `--bk-on-primary`
  sopra), `--bk-focus` (anello di fuoco).
- **Contrasto**: `--bk-text`, `--bk-text-muted`, `--bk-text-faint` e
  `--bk-accent-text` raggiungono 4,5:1 su `--bk-bg`, `--bk-surface`,
  `--bk-surface-raised`, `--bk-chrome` e `--bk-inset` in entrambi i temi;
  lo verifica `tokens.contrast.test.ts`.
- **Mai gradini grezzi nei moduli**: `--bk-primary-N` e `--bk-neutral-N`
  si usano solo in `tokens.css`. Kit e moduli delle app usano i token
  semantici (i test di stile lo vietano). Fanno eccezione i colori dei
  mobili di `shelf/`, che sono dati, e i temi di lettura e le velature del
  lettore (`packages/reader/src/model/themeColors.ts`, `highlightColors.ts`),
  dati anch'essi, presi dalle stesse scale (vedi «Lettore»).
- **Strategia**: restrained — accento primario solo per azioni, selezione e
  stato; i colori pieni vivono nei legni degli scaffali (`SHELF_COLORS`:
  salvia, terracotta, notte, prugna, ambra, grafite) e nei dorsi/copertine
  segnaposto (`CLOTH_TONES`).
- **Temi di lettura**: il lettore ha quattro temi, Chiaro, Seppia, Scuro e
  Nero, più Auto che segue l'app. Vengono dai neutri caldi, dall'ambra dei
  mobili e dal nero pieno, senza colori nuovi; finché il lettore è aperto
  li prendono anche popover, fogli, menu e dialog. Valori e regole in
  «Lettore».

### Token — `packages/ui/src/tokens.css`

Prefisso `--bk-`. Unica fonte per superfici light/dark: i componenti usano
`--bk-surface` / `--bk-border` / `--bk-text-*` e NON scrivono blocchi
`html.dark` duplicati.

- **Superfici**: `--bk-bg` (fondo) · `--bk-surface` (card) ·
  `--bk-surface-raised` (dialog, popover) · `--bk-chrome` (sidebar/topbar) ·
  `--bk-inset` (incassi: track, nicchie) · `--bk-border`,
  `--bk-border-strong`.
- **Testo**: `--bk-text-strong`, `--bk-text`, `--bk-text-muted`,
  `--bk-text-faint`.
- **Ombre** (tinte calde, non nero puro): `--bk-shadow-1`, `--bk-shadow-2`,
  `--bk-shadow-3`, `--bk-shadow-book`, `--bk-shadow-book-lift`.
- **Font**: `--bk-font-ui` · `--bk-font-serif` · `--bk-font-mono`
  (`ui-monospace, 'SF Mono', Menlo, Consolas, 'Liberation Mono', monospace`).
- **Radius**: `--bk-radius-sm` 8px · `--bk-radius` 12px · `--bk-radius-lg` 16px.
- **Z-index semantici**: `--bk-z-sticky` 100 · `--bk-z-dropdown` 1000 ·
  `--bk-z-overlay` 1100 · `--bk-z-modal` 1200 · `--bk-z-toast` 1300 ·
  `--bk-z-tooltip` 1400.

### Tipografia

- `--bk-font-ui` (**Inter Variable**: label, corpo, dati) e `--bk-font-serif`
  (**Lora Variable**: titoli, valori editoriali), caricati da
  [fonts.css](packages/ui/src/fonts.css) senza download a runtime
  (sottoinsiemi latin e latin-ext).
- Scala fissa (registro product), corpo 14px; numeri `tabular-nums`.
- **Pagina del lettore**: il testo del libro usa il carattere dell'editore;
  se manca, Lora. I controlli del lettore restano in Inter. Dimensioni e
  interlinee in «Lettore».

### Motion

Token: `--bk-dur-fast` 150ms (feedback) · `--bk-dur` 200ms (stato) ·
`--bk-dur-slow` 280ms (entrance, layout) · `--bk-dur-breath` 2400ms (il
respiro del pallino che lavora) · `--bk-ease`
`cubic-bezier(0.25, 1, 0.5, 1)` (out-quart) · `--bk-ease-snappy`
`cubic-bezier(0.22, 1, 0.36, 1)` (out-quint) · `--bk-ease-spring`
`cubic-bezier(0.34, 1.56, 0.64, 1)` (elastica, solo per i movimenti
approvati qui sotto). Regole:

- Solo `transform` e `opacity`. Eccezioni, tutte nel codice: il
  riempimento di `ProgressRing` (`stroke-dashoffset`), l'ombra di
  `BookCover` al passaggio (`box-shadow`) e il colore delle etichette di
  `PillTabs` (`color`), e la crescita del `Dialog`: l'altezza del
  pannello anima (Web Animations, `--bk-dur-slow` `--bk-ease`, centrato)
  quando il contenuto cambia, e la larghezza passa tra `default` e `wide`
  (unica deroga per altezza e larghezza). Le barre (`FillBar`) animano con `scaleX`, origin left.
  Il misuratore delle etichette (`SheetBar`, `.used`/`.mine`/`.free`) anima
  la `width` dei tre tratti (`--bk-dur` `--bk-ease`): è l'unica eccezione
  di larghezza fuori dal `Dialog`, perché è la firma della pagina Etichette.
  Le schede del primo uso (`.unit`) invece cambiano sfondo e bordo di colpo.
- Entrance condivisa `bk-rise` (fade + alza 6px); lo stagger si fa con `--i`.
  Il default è visibile: l'animazione parte da `from{}`.
- Uscite più brevi delle entrate.
- **`prefers-reduced-motion`**: ogni animazione e transizione sta dentro
  `@media (prefers-reduced-motion: no-preference)`; con `reduce` lo stato
  finale è immediato (il count-up salta al valore, il dorso estratto passa
  a un contorno fisso).
- **Movimenti approvati** (mockup 2A):
  - Libro 3D (`Book3D`): riposo `rotateY(-8deg)` con prospettiva 900px, al
    passaggio `rotateY(-18deg)`, `--bk-dur-slow` `--bk-ease`.
  - Anello di avanzamento (`ProgressRing`): si riempie in 600ms
    `--bk-ease` al montaggio.
  - Dorso che si sfila (`ShelfUnit`): al passaggio `translateY(-2.5px)`;
    nel "Dov'è?" il dorso evidenziato esce `translateY(10px) scale(1.06)` con
    `--bk-dur-slow` `--bk-ease-spring`, alone che pulsa tre volte.
  - Pillola scorrevole (`PillTabs`): `translateX`, `--bk-dur`
    `--bk-ease-spring`.
  - Tooltip: `scale(0.92)` → 1, `--bk-dur-fast` `--bk-ease-spring`.
  - Copertina (`BookCover`) al passaggio: `translateY(-3px) rotate(-0.5deg)`
    e `--bk-shadow-book-lift`, `--bk-dur` `--bk-ease`.
  - Count-up di `StatCard`: 600ms.
  - Pagina del lettore: scorre di lato e segue il dito; il motore
    (foliate-js, non modificato) la anima in 300ms ease-out. Con `reduce`
    cambia di colpo (attributo `animated` tolto).
  - Controlli del lettore: entrano con opacità e 4px di spostamento (la
    barra in alto scende, quella in basso sale) in `--bk-dur` `--bk-ease`,
    escono in `--bk-dur-fast`. La linea sottile appare in `--bk-dur`.
  - Foglio del lettore (telefono): sale di 24px con dissolvenza,
    `--bk-dur-slow` `--bk-ease`.
  - Fonte in attesa (`SourceList`, pallino `pending`): l'opacità pulsa da
    1 a 0,45, `1400ms` `--bk-ease` `infinite alternate`, la stessa forma di
    `Skeleton`; i keyframe stanno dentro la media query. È l'unico
    movimento senza fine oltre a `Skeleton` e `Spinner`, e finisce quando
    la fonte risponde. Con `reduce` resta l'anello fermo.
  - Fonte che arriva (`SourceList`): il pallino entra in dissolvenza,
    opacità da 0 a 1 in `--bk-dur` `--bk-ease`, al montaggio e quando
    lascia `pending`.

## Vocabolario componenti (`packages/ui/src`)

- **Base** (`base`): `Button` (varianti `primary`, `secondary`, `ghost`,
  `danger`; press `scale(0.98)`), `IconButton`, `Icon` (set a tratto unico),
  `Input`, `Textarea`, `Field`, `Tag` (toni `neutral`, `primary`, `ok`,
  `warn`, `danger`), `Divider`, `Kbd`, `Skeleton`, `Spinner`, `EmptyState`.
- **Overlay** (`overlays`): `Dialog`, `Drawer`, `Menu`, `Select`,
  `PillTabs`, `Tooltip` (con `TooltipProvider`), `ToastProvider` /
  `useToast`.
- **Libro** (`book`): `BookCover` (radius asimmetrico dorso 2px / taglio
  5px, piega del dorso, `--bk-shadow-book`; placeholder = `clothTone`
  deterministica + iniziale in Lora), `Book3D` (scheda libro), `ProgressRing`
  (`role="progressbar"`; sulla copertina della griglia sta senza disco
  sotto, con una `drop-shadow` sul `--bk-scrim`: a 0% è un anello vuoto e
  la copertina si vede attraverso), `FillBar` (track su `--bk-inset`, soglie
  ok/warn/danger), `StatCard` (KPI editoriale: label piccola, valore grande
  in Lora, count-up; niente icon-pill hero-metric). `SourceList` è il
  riquadro «Fonti» della ricerca ISBN: una riga per ogni fonte interrogata,
  nell'ordine in cui arrivano dal core (la biblioteca nazionale per prima).
  - Riquadro su `--bk-inset`, `--bk-radius`, padding 12px 14px, senza bordo
    e senza colori nuovi. Testata alta almeno 28px: il titolo (12px, 600,
    maiuscolo, 0,06em, `--bk-text-muted`) e, solo se una fonte è fallita,
    «Riprova» (`Button` `ghost` `sm`).
  - Righe di 28px: pallino di 8px, nome (13px, 500, `--bk-text`, troncato
    con i puntini) e a destra lo stato in parole (13px, `--bk-text-muted`).
    La riga ha il nome accessibile «fonte: stato»; il pallino è decorativo.
  - Pallino: pieno `--bk-ok` per `found`; pieno `--bk-warn` per `error`,
    `timeout` e `rate_limited`; vuoto con anello di 1,5px
    `--bk-border-strong` per `empty` e `not_configured`; vuoto con anello
    `--bk-text-faint` per `pending`, che così si distingue da «Nessun dato»
    anche senza movimento. Lo stato sta sempre scritto: il colore non lo
    dice mai da solo.
- **Citazione** (`quote`): `Quotation` è la composizione del frontespizio:
  - Lora 500, interlinea 1,24, `text-wrap: balance`;
  - caporali in `--bk-accent-text`, il primo appeso nel margine;
  - versi a capo; di quello troppo lungo per la colonna continuano solo le ultime parole, rientrate di 1 em (`text-wrap: wrap`);
  - didascalia «autore · opera» in Inter 13, l'opera in Lora corsivo.

  La misura la dà `quoteSize`: 33, 26, 22 o 20 px secondo lunghezza e colonna. I versi si misurano con gli avanzamenti di Lora 500 in `advances.json`, scritti da `scripts/quote-advances.mjs`. I dati sono `QUOTES`, le citazioni verificate per lingua, generate da `scripts/quotes.mjs`. `nextQuote` e `useOpeningQuote` le distribuiscono come un mazzo, senza ripetizioni. La usano la pagina d'apertura dell'app e il Setup.
- **Marchio**: `mark.png`, nella pagina d'apertura e nel Setup, è l'icona dell'app (`apps/desktop/src-tauri/icons/128x128.png`) copiata uguale.
- **Scaffale** (`shelf`): `ShelfUnit` — mobile con cornice nel colore
  scaffale, fondale scurito, mensole con ombra portata, dorsi
  bottom-aligned di larghezza e altezza deterministiche (`spineWidth`,
  `spineHeight`), spostamento da tastiera, annunci per screen reader.
- **Shell** (nelle app): sidebar + topbar su `--bk-chrome`; voce attiva =
  pillola su `--bk-surface` con icona in primary (niente barre laterali).
  Sul telefono la navigazione è una barra di schede in basso (`TabBar` nell’app mobile).
  Il lettore (`/read/:bookId`) sta fuori dalla shell: sul computer senza
  sidebar, sul telefono senza barra delle schede.
- **Stato nelle card** (Prestiti/Wishlist): MAI side-stripe; lo stato tinge
  l'intero bordo (`color-mix` col token del bordo) e il `Tag` resta
  l'indicatore esplicito.
- **Ricerca ISBN** (nelle app): intorno a `SourceList` ci sono solo usi
  del kit, piccoli e sotto il proprio campo, che non fanno concorrenza a
  «Salva».
  - «Altre versioni (N)» (`FieldChoices`): `Button` `ghost` `sm` sotto
    titolo, autori, editore, anno e pagine, che apre un `Menu` allineato
    all'inizio. Ogni voce è un valore, con la fonte accanto in
    `--bk-text-muted`; quella in uso ha l'icona `check`, le altre l'icona
    `blank` che tiene il testo sullo stesso filo. Il menu non supera
    `min(420px, larghezza disponibile)` e tronca il testo.
  - «Suggeriti:» (`SuggestedTags`): sotto il campo dei tag, l'etichetta in
    12px `--bk-text-faint` e fino a cinque soggetti da premere. Ognuno è
    una pillola alta almeno 24px con bordo di 1px `--bk-border-strong`,
    senza fondo, icona `plus` di 12px e nome in 11px 500; al passaggio
    `--bk-inset` e `--bk-text-strong`. Premuto, diventa un tag del libro
    e lascia la fila.
  - Genere suggerito: un `Button` `ghost` `sm` sotto «Genere», solo
    finché il campo è vuoto.
  - Impostazioni «Fonti ISBN» (`LookupSection`): un `SettingsBlock` a
    tutta larghezza con una `DataTable`. Lo stato è un `Tag`: `ok`
    «Attiva», `warn` «In pausa…», `neutral` «Chiave da configurare».
    «Trovati» e «Tempo medio» sono allineati a destra con cifre tabulari,
    e un trattino dove non ci sono chiamate. Sotto, una nota in 13px
    `--bk-text-muted`. Nell'attesa, tre `Skeleton` `line`. La sezione la
    vede solo chi può scrivere.
  - Telefono (`ResultSheet`): lo stesso `SourceList`, in fondo al foglio
    del risultato, sotto le azioni, sia quando il libro è trovato sia
    quando non lo è.

## Zona pericolosa

Decisione del proprietario: il rosso non resta sempre in vista. Compare quando
si preme per un'operazione pericolosa o irreversibile, nel pop-up di conferma.
L'unica eccezione sono le impostazioni, dove le operazioni pericolose stanno
fisse in una **zona pericolosa**. Modalità Operate: evidente, non urlata; il
rosso dice «attenzione», non «errore».

- **Dove sta la zona fissa**: solo in fondo alle sezioni delle Impostazioni del
  desktop (ripristino da file, esci da questo dispositivo, condivisione) e
  dell'Account del telefono (scollega questo telefono).
- **Altrove** (scheda del libro, selezione, mobili e stanze, prestiti,
  wishlist, tag, persone, dispositivi) l'azione resta al suo posto, in un menu o
  in un bottone normale, senza rosso; premendola si apre la conferma
  `tone="danger"`, che dice la conseguenza.
- **`DangerZone`** (`base`): `<section>` col nome dal titolo; contorno
  `1px solid --bk-danger`, fondo `--bk-danger-bg`, raggio `--bk-radius`; icona
  `alert` e titolo in `--bk-danger-strong`, descrizione facoltativa; livello del
  titolo a scelta (predefinito `h3`). Il kit non contiene testi.
- **`DangerAction`**: riga con titolo, conseguenza in una frase e a destra il
  comando (un `Button variant="danger"` passato da chi la usa). Righe separate
  da un filetto tinto di rosso; sotto i 480px il comando va sotto il testo, a
  tutta larghezza.
- **Menu**: le voci pericolose stanno sempre in fondo, separate da un divisore,
  in rosso.
- **Conferme**: un'operazione irreversibile si conferma con `Dialog
  tone="danger"` (contorno `2px --bk-danger`, icona `alert` prima del titolo) e
  dice la conseguenza. `ConfirmDialog` con `tone="danger"` lo fa da sé.
- **Toni `danger`**: `Button` (`ghost`, `secondary`) e `IconButton` hanno
  `tone="danger"`, ma i comandi che aprono una conferma restano neutri: il
  rosso sta nella conferma.
- **Quando NON si usa**: solo per ciò che distrugge, revoca, sostituisce o fa
  perdere l'accesso. Mai per azioni che si annullano senza danno.

## Lettore (`packages/reader`)

Decisione del proprietario: struttura **«Pannello compagno»**. Il lettore è
la pagina: mentre leggi ci sono solo il testo e una linea di 2px; al tocco
tornano la barra in alto, l'avanzamento con i capitoli e, a richiesta, il
pannello compagno con Indice, Note e Cerca. Modalità Operate. Lo stesso
codice sta in `packages/reader`, e le due app lo montano.

### Temi di lettura

Fonte: `model/themeColors.ts`. Variabili `--rd-*` (`themeVars`) sulla radice
del lettore: `--rd-page`, `--rd-ink`, `--rd-muted`, `--rd-faint`,
`--rd-rule`, `--rd-raised`, `--rd-inset`, `--rd-accent-text`,
`--rd-accent-soft`, `--rd-accent-strong`, `--rd-on-accent`,
`--rd-accent-control`, `--rd-accent-solid`.

| Tema | Pagina | Inchiostro | Rialzato | Filetto | Accento testo |
| --- | --- | --- | --- | --- | --- |
| Chiaro | `#fbfaf8` | `#27241f` | `#ffffff` | `#ebe7e0` | `#3b6953` |
| Seppia | `#f2e8d9` | `#3a3224` | `#f8f1e6` | `#e2d3ba` | `#3b6953` |
| Scuro | `#161512` | `#d8d6d2` | `#211f1b` | `#2c2a25` | `#92baa6` |
| Nero | `#000000` | `#b8b4ac` | `#0e0d0b` | `#1f1d1a` | `#92baa6` |

- **Da dove vengono**: Chiaro e Scuro sono i neutri caldi dell'app (pagina
  = `--bk-bg` di ciascun tema), Seppia viene dall'ambra dei mobili, Nero è
  il nero pieno con inchiostro smorzato. L'accento è la scala salvia:
  `--rd-accent-solid` `#3b6953` (gradino 600) in ogni tema, per il
  riempimento dell'avanzamento.
- **Auto** = Chiaro o Scuro, come l'app. È il tema di partenza.
- **Gli strati prendono il tema**: finché il lettore è aperto
  `useDocumentTheme` mette su `<html>` le `--rd-*` e, con `overlayVars`, i
  token `--bk-*` delle superfici, del testo e dell'accento ricolorati dal
  tema (più `color-scheme`); all'uscita rimette i valori di prima. Così
  popover, fogli, menu e dialog, che vanno in portale su `body`, non
  restano mai bianchi su una pagina scura. Il pannello compagno fa lo
  stesso per le `PillTabs` del kit.
- **Contrasto**: testo a 4,5:1 in ogni tema, anche sopra le quattro
  velature; lo verifica `model/themes.test.ts`.

### Evidenziazioni

- **Quattro colori, quelli dei mobili** (`model/highlightColors.ts`):
  Ambra `#c9954a`, Salvia `#7c8f6a`, Terracotta `#b8704f`, Notte `#3a4a6b`
  (`#858fa3` sui temi scuri). Il colore pieno è il pallino negli elenchi.
- **Velatura sul testo**: il colore mescolato nella pagina (sui temi chiari
  50, 45, 42, 30%; su quelli scuri 42, 48, 44, 46%), disegnato con fusione
  `darken` sulle pagine chiare e `lighten` su quelle scure: l'inchiostro
  resta esattamente quello del tema.
- Un'evidenziazione con nota ha sotto un filetto di 1px nel colore
  dell'inchiostro.
- **La selezione è quella del sistema** (`::selection` non toccato), così
  non si confonde con un'evidenziazione.

### La pagina

- **Carattere** (`frame/bookCss.ts`, `fallbackFont.ts`): Editore (di
  partenza), Lora, Inter, Serif (`ui-serif, Georgia`), Sans (`system-ui`).
  Con «Editore» resta il carattere del libro; se il libro non ne ha uno
  (il `body` nomina solo una famiglia generica e non c'è un `@font-face`
  suo), Lora. Un carattere scelto arriva a tutto il libro, qualunque cosa
  dica l'editore, tranne immagini e testo a larghezza fissa (`code`, `pre`,
  `kbd`, `samp`, `tt`).
- **Stili dell'editore** (accesi di partenza): il foglio di stile del libro
  resta, ma mai i suoi colori: inchiostro e fondo sono sempre quelli del
  tema, i collegamenti in `--rd-accent-text`. Spenti, valgono solo
  carattere, allineamento e spaziature del lettore.
- **Misure**: dimensione da 12 a 32px a passi di 1 (partenza 18px, `−` e
  `+`); interlinea 1,4, 1,6 o 1,8 (partenza 1,6); margini stretti, medi,
  ampi = 4%, 7%, 10% della pagina per lato, e la distanza fra le due pagine
  è il doppio; colonna al massimo 720px. Due pagine affiancate da 1000px di
  finestra, se la regolazione è accesa. Giustifica e sillabazione accese di
  partenza.
- **PDF**: contano solo tema, zoom («Adatta alla larghezza» o «alla
  pagina») e due pagine; le altre righe sono spente.
- Le regolazioni valgono per tutti i libri su quel dispositivo
  (`bookeeper.reader.settings`).

### Struttura e misure

- **Computer**: griglia di tre righe, barra in alto 52px, pagina, barra in
  basso 56px; tutto sul `--rd-page`, barre separate da un filetto di 1px
  `--rd-rule`. Le barre nascoste tengono la loro riga, così la pagina non
  si sposta mai. La barra in alto è anche la barra della finestra (si
  trascina; a destra i pulsanti della finestra).
- **Pannello compagno**: 360px a destra, filetto `--rd-rule` a sinistra.
  Da 1100px di finestra spinge la pagina, sotto la copre come un cassetto.
  Aperto o chiuso, resta com'era la volta prima.
- **Telefono**: la pagina prende tutto lo schermo dentro le aree sicure; le
  barre stanno sopra la pagina senza spostarla. Barra in alto 52px più
  l'area sicura.
- **Linea sottile**: 2px, tutta la larghezza, binario `--rd-rule` con il
  riempimento `--rd-accent-solid`. Sul telefono rientra di 16px per lato e
  sta 8px sopra l'area sicura. Si vede solo a controlli nascosti.
- **Fogli del telefono** (`Sheet`): dal bordo basso, raggio `--bk-radius-lg`
  sopra, maniglia 36×4px. Il pannello si apre al 70% dell'altezza e si tira
  fino in cima; Aspetto si apre alto quanto il contenuto (al massimo 92%).
  Chiudi 44×48px.
- **Bersagli**: pulsanti delle barre 36px sul computer, 44×48px sul
  telefono; la barra di avanzamento è alta 32px, 48px al tatto.

### Controlli

- **Barra in alto**: a sinistra «Indietro» (icona e parola sul computer,
  solo icona sul telefono); al centro il titolo (Inter 14, 500) e
  «· Capitolo» in `--rd-muted`, sul computer; a destra Cerca, Segnalibro,
  Aspetto e Pannello sul computer, Aspetto e «⋯» sul telefono. Pulsanti
  trasparenti in `--rd-muted`; al passaggio `--rd-inset` e `--rd-ink`;
  attivo (pannello aperto) `--rd-accent-soft` con `--rd-accent-text`. Ogni
  icona ha il nome accessibile e, sul computer, il tooltip.
- **Barra in basso**: Inter 13. La barra di avanzamento, poi «4% · 9 min
  alla fine del capitolo · 11 h 20 min al libro»: percentuale 600 in
  `--rd-ink`, tempi in `--rd-muted`, `tabular-nums`. Sul telefono solo
  «4% · 9 min», e sotto Indice, Note, Cerca, Segna, icona con didascalia di
  12px, a colonne uguali. I tempi compaiono solo quando c'è una velocità
  misurata su quel dispositivo.
- **Barra di avanzamento** (`ProgressSlider`, un cursore): binario di 6px
  `--rd-rule`, riempimento `--rd-accent-solid`, tacche dei capitoli di
  1×10px in `--rd-faint` (passate: `--rd-on-accent`). La manopola (14px,
  bordo 2px nel colore della pagina) compare al passaggio, al fuoco e
  trascinando; trascinando compare «Capitolo VIII · 21%» su
  `--rd-ink`. Al rilascio si salta lì.
- **Percentuali** (`ui/view/format.ts`): un decimale sotto il 10%, con la
  virgola («0,4%»). Tempi «9 min», «11 h 20 min», «meno di 1 min».
- **Fuoco**: anello di 2px in `--rd-accent-text`, scostato di 2px.
- **I controlli spariscono** alla prima pagina girata e tornano col tocco
  al centro (telefono), col mouse nella fascia alta (64px) o bassa (72px)
  della finestra (computer), o con Esc. Restano mentre c'è una domanda o un
  popover aperto. Sul computer il clic gira pagina solo nel terzo esterno;
  al centro serve per selezionare.

### Domande e salti

- **Le domande stanno nella barra in basso, mai sopra il testo**: tutta la
  barra passa su `--rd-accent-soft`, con l'icona del dispositivo in
  `--rd-accent-text`, la domanda in grassetto e a destra un comando piano e
  uno primario (`--rd-accent-strong`, contorno `--rd-accent-text`). Si
  annunciano (`aria-live="polite"`) e aspettano la scelta.
  - «Continua da dove eri sul telefono?» (o «sul computer», «su
    KOReader», «sul Kobo»), con percentuale, capitolo e quando («adesso»,
    «alle 15:49», «ieri alle 22:40»); «Resta qui» e «Vai al 45%». Girare
    pagina o Esc vale «Resta qui».
  - Fine del libro: «Hai finito il libro. Segnarlo come letto?», con «Non
    ancora» e «Segna come letto».
- **«Torna al …»**: dopo ogni salto (indice, nota, risultato, barra, «Vai
  al …») la barra in basso mostra una pillola con contorno di 1px in
  `--rd-accent-text`. Sparisce dopo due pagine girate in avanti, o quando
  la si usa.
- **L'articolo segue il numero scritto**: «allo 0%», «allo 0,4%»,
  «all'1%», «all'8%», «all'11%», «all'80%»…«all'89%», «al» per gli altri
  («al 45%», «al 100%»). Vale per «Torna» e per «Vai».

### Pannello compagno

- `PillTabs` del kit su Indice, Note, Cerca, nei colori del tema. Sul
  telefono le stesse schede in un foglio, «Pannello del libro», con il
  contenuto allineato al titolo.
- **Indice**: righe di almeno 40px, rientro di 16px per livello, a destra
  la percentuale dove comincia (12px, `tabular-nums`); il capitolo
  corrente su `--rd-accent-soft`, in `--rd-accent-text` 600.
- **Note**: filtri a pillola alti 32px con contorno `--rd-rule` («Tutte»,
  «Segnalibri», i quattro colori col pallino; scelto: `--rd-accent-soft`
  senza contorno); voci separate da un filetto, con capitolo e percentuale,
  il testo in Lora 16/1,5 e la nota su `--rd-inset`. In fondo «Visibili
  solo a te» ed «Esporta in Markdown», bottone con contorno.
- **Cerca**: campo alto 44px (fuoco: anello di 2px `--rd-accent-control`),
  almeno 2 caratteri; risultati raggruppati per capitolo, con il pezzo di
  frase in Lora 15/1,5 e la parola su `--rd-accent-strong`; il risultato
  scelto su `--rd-accent-soft`; in fondo «Cerco nel resto del libro…
  60%» su un binario di 4px.
- **Segni della ricerca sulla pagina**, nel colore dei collegamenti del
  tema: il risultato scelto ha un contorno scostato di 2px dalle lettere,
  gli altri sono sottolineati. Ci sono solo mentre la ricerca è aperta.

### Selezione e note

- **Barra della selezione**: sopra la selezione sul computer, sotto sul
  telefono (per non coprire il menu del sistema). Superficie
  `--rd-raised`, filetto `--rd-rule`, raggio `--bk-radius-lg`,
  `--bk-shadow-2`. I quattro pallini da 18px (scelto: anello `--rd-raised`
  + `--rd-accent-solid`), poi «Nota», «Copia», «Cerca sul web»; su
  un'evidenziazione anche «Togli». Sul telefono le azioni sono solo icone,
  e le parole restano per le tecnologie assistive.
- **Nota**: una finestrella sul computer, un foglio sul telefono.

### Aspetto

- Popover di 360px dal pulsante Aa sul computer, foglio alto quanto il
  contenuto sul telefono. I cambi si vedono subito.
- **Tema**: cinque tessere «Aa» in Lora nei colori del tema (48px di
  altezza, 56px sul telefono); Auto è divisa in diagonale fra Chiaro e
  Scuro; la scelta ha un anello di 2px `--bk-accent-control`.
- **Carattere**: ogni nome è scritto nel suo carattere («Editore» in Lora).
- Le altre righe sono controlli segmentati (fondo `--bk-inset`, scelto
  `--bk-accent-surface-strong`), il − / + per la dimensione e tre
  interruttori. Sul telefono Interlinea e Margini stanno sulla stessa riga.
  In fondo «Vale per tutti i libri su questo computer» (o «telefono») e
  «Ripristina».

### Stati

- **Caricamento**: la copertina (120px) e «Apro il libro…», solo dopo
  300ms; sale di 4px entrando.
- **Errori**, al posto della pagina, centrati (al massimo 420px): titolo
  18px 600, una frase in `--rd-muted`, un'azione.
  - «Questo file non si apre» → «Scarica il file»;
  - «Il file manca sul server» → «Torna alla scheda del libro»;
  - «Sei offline e questo libro non è sul telefono» → «Torna alla scheda
    del libro».

  Senza strumenti di lettura: la barra in alto ha solo «Indietro» e il
  titolo, e non c'è né la barra in basso né la linea.
- **Offline sul telefono** (`OfflineControl`, sotto «Leggi» nella scheda
  del libro e nel menu «⋯»): «Scarica per leggere offline»; «Scarico…
  40%» con «Annulla»; «✓ Sul telefono · 2,4 MB» con «Togli dal telefono».
  Sotto «Leggi» il formato e il peso («EPUB · 2,4 MB»), solo il formato
  quando il libro è già sul telefono.
- **Su iPhone da Safari** il pulsante apre la spiegazione
  (`InstallSheet`): perché, su un riquadro tenue; i tre passi numerati in
  cerchi `--bk-accent-surface`, con le icone Condividi e Aggiungi dentro
  la frase e i nomi delle azioni in grassetto; «Si legge comunque online»;
  «Ho capito» primario a tutta larghezza, alto 48px.

## Etichette

Decisione del proprietario: struttura **«A · Coda da etichettare»**. Le
etichette sono una coda che si riempie da sola (libri senza etichetta, libri
spostati dopo la stampa, ripiani nuovi); si stampa quando il foglio conviene,
e solo la risposta a «Le hai stampate?» svuota la coda. Ogni PDF è un lotto
nel server: domanda, annullamento, storico e ristampa vengono da lì. Modalità Operate. Codice:
`apps/desktop/src/modules/labels` (computer), `crates/bookeeper-core/src/labels.rs`
e `labels/` (il PDF), `apps/mobile/src/modules/scan` (telefono). Nessun token
nuovo: tutto viene dalla palette e dai componenti del kit.

### Colore

- **Salvia = «questa stampa»**: `--bk-accent-control` colora il tratto della
  stampa nel misuratore, la casella di partenza nell'anteprima e il contorno
  delle caselle al passaggio; il chip «Si comincia da qui» è
  `--bk-primary-fill` con `--bk-on-primary`.
- **L'ambra dice due cose**: la freccia della riga spostata (`--bk-warn`) e
  ciò che è da rifare in «Quali sono da rifare?» (`--bk-warn-strong` su
  `--bk-warn-bg`). Il conteggio delle etichette nella barra laterale è
  salvia, non ambra.
- **La carta è carta**: ogni foglio disegnato (anteprima, «Cambia foglio»,
  «Quali sono da rifare?») è `#ffffff` in entrambi i temi, come il PDF. La
  classe `.paper` di `SheetGrid.module.css` rimette lì i valori del tema
  chiaro, scritti per esteso: le scale dei neutri si rovesciano nel tema
  scuro. Sono gli unici colori letterali ammessi qui.
- **Le etichette stampate** sono nero pieno su bianco; i bordi delle
  caselle, solo a richiesta per la prova su carta normale, sono grigi
  `#9a9a9a`, 0,25 pt, tratteggiati.

### Badge della barra laterale

- `NavItem.badgeTone` (`apps/desktop/src/app/types.ts`, disegnato in
  `shell/Sidebar.tsx`): pillola alta 20px (larga almeno 20px), Inter 11 600,
  nome accessibile da `badgeLabelKey` con il plurale.
  - `warn` (predefinito): `--bk-warn-bg` con `--bk-warn-strong`. Per ciò che
    è in ritardo: i prestiti scaduti.
  - `accent`: `--bk-accent-surface-strong` con `--bk-on-accent-surface`. Per
    un lavoro che aspetta senza urgenza: le etichette da stampare.
- Una nuova voce con conteggio sceglie il tono per significato: ambra solo
  se qualcosa è scaduto.

### Coda (`LabelsPage`, `QueueList`)

- Titolo «Etichette» in Lora (`PageHeader`), sotto «23 da stampare · ultima
  stampa il 14 novembre». A destra «Ristampa un mobile» (`printer`) e
  «Calibra la stampante» (`ruler`), `Button variant="secondary"`. Sotto, le
  schede «Da stampare · 23» e «Stampe fatte» (`PillTabs`), poi il filtro
  «Mobile» (`Select` del kit, «4 · Libreria grande»).
- **Fino a quattro gruppi**, in quest'ordine: Senza etichetta, Spostati dopo
  la stampa, Senza posto (non spuntato), Ripiani nuovi. L'intestazione è il titolo del gruppo (`h2`, 12px 600,
  maiuscolo spaziato 0,06em, `--bk-text-muted`) con la casella a tre stati
  (`aria-checked="mixed"`), il conteggio e a destra un suggerimento (13px,
  `--bk-text-faint`). Ogni gruppo mostra 3 righe, poi «Altri N» in
  `--bk-accent-text`.
- **Lista**: `--bk-surface`, bordo `--bk-border`, raggio 12px; righe di 46px
  separate da un filetto. Colonne: casella 18px (`accent-color`
  `--bk-accent-control`) · titolo (14 500 `--bk-text-strong`) e autore (13
  `--bk-text-muted`), con ellissi · collocazione · numero «N. 412» (13
  tabellare, `--bk-text-muted`, colonna `minmax(72px, auto)`, mai a capo).
- **Tutta la riga si tocca** per spuntarla. Davanti alla collocazione c'è il
  nome del mobile (400, `--bk-text-muted`): si tronca per primo, il codice mai.
- **Collocazione**: «12 · 3» = codice del mobile e ripiano, U+00B7 fra due
  spazi; Inter 600 14 con cifre tabellari, `--bk-text-strong`. Senza posto:
  400 in `--bk-text-faint`.
- **Riga spostata**: vecchio posto barrato (400, `--bk-text-muted`) → icona
  `arrowRight` in `--bk-warn` → nuovo posto in 600. Si legge «era lì, ora è
  qui»; da tenere esattamente così.
- **Scelti da Libri**: pillola `--bk-accent-surface` con «Scelti da Libri ·
  2» (600 `--bk-accent-text`) e ✕; un solo gruppo, «Nell'ordine in cui li
  hai scelti». Un mobile o una stampa di prima usano la stessa pillola:
  «Libreria grande, ripiani 1 e 2 · 48».
- **Primo uso**: card «Un mobile alla volta» (titolo Lora 20 600, testo al
  massimo 72ch) con una card per mobile: tre e «Altri N mobili», mai «Altro
  1»; quella scelta va su
  `--bk-accent-surface` con contorno `--bk-accent-control`.

### Barra del foglio (`SheetBar`)

- **Piede appiccicato**: `position: sticky; bottom: 0`, fondo `--bk-bg` che
  copre anche lo spazio sotto, sfumatura di 24px verso `--bk-bg` sopra. Sotto
  la barra la lista non si vede mai. La barra: `--bk-surface`, bordo
  `--bk-border`, `--bk-shadow-2`, padding 14×18px.
- **Stato «coda»**: a sinistra Formato (didascalia 12px muted e `Select`
  «Dorso · 38 × 21 mm · 65 per foglio»), al centro il misuratore, a destra
  «Anteprima» primario con icona `printer` (spento senza spunte).
- **Misuratore a tre tratti**: binario alto 14px, raggio 7px, su
  `--bk-inset`; tre tratti in fila, larghi in proporzione alle caselle del
  foglio:
  - già usate: tratteggio a 135° di `--bk-border-strong` (2px ogni 5px) su
    `--bk-inset`;
  - questa stampa: `--bk-accent-control` pieno;
  - libere: `--bk-inset` con contorno interno di 1px `--bk-border-strong`
    (così il tratto si vede anche nel tema scuro).

  Sopra: «22 etichette, dalla casella 25» (600 `--bk-text-strong`) e «46 di
  65 caselle» (600 tabellare). Sotto: la legenda, con tasselli 12×8px
  uguali ai tratti, e «Ne mancano 19 per finire il foglio». È un
  `role="meter"` con `aria-valuetext`. Con più fogli mostra l'ultimo. I tratti
  seguono le spunte animando la larghezza in `--bk-dur` `--bk-ease` (deroga
  propria del misuratore: i tre tratti si spartiscono una riga); con
  `reduce` cambiano di colpo.
- **Stretta** (la larghezza della barra, non della finestra): formato e
  «Anteprima» su una riga, il misuratore sotto a tutta larghezza.
- **«Cambia foglio»**, accanto al conteggio, apre «Il foglio che hai in mano»
  (`SheetPopover`): il foglio in piccolo (140px), lo stepper, «Ho un foglio
  nuovo», e chi l'ha cambiato per ultimo. La scelta si salva subito e vale
  per tutti i computer della libreria.
- **Stato «Le hai stampate?»** (`PendingQuestion`), la stessa barra finché
  qualcuno risponde, da qualunque computer: tessera 40×40px
  `--bk-accent-surface` con icona `file` in `--bk-accent-text`; domanda in
  Lora 18 600; sotto «20 etichette, PDF di Paola, ieri alle 18:40», le
  caselle e «Apri il PDF» (13px muted); poi «···», «Non ancora», «Sì, ma
  alcune da rifare» e «Sì, tutte», primario con icona `check`. Dopo «Non
  ancora» resta una riga su `--bk-accent-surface` con «Rispondi».
- **Il fuoco segue la domanda**: va lì dopo il PDF e dopo «Annulla», a
  «Rispondi» dopo «Non ancora», alla lista dopo la risposta. Senza far
  scorrere la pagina.
- **Gli avvisi stanno sopra la barra** (`--bk-toast-bottom`, `useToastLift`):
  non coprono mai «Anteprima» né le risposte.

### Da rifare, stampe fatte, ristampa

- **«Quali sono da rifare?»** (`RedoDialog`): l'impianto dell'anteprima. Una
  casella da rifare ha fondo `--bk-warn-bg`, bordo di 3px `--bk-warn-strong`
  e una ✕ in basso a destra: non è solo un colore, e il codice si legge. Un
  foglio non uscito sbiadisce al 35%.
- **«Stampe fatte»** (`HistoryList`): righe con quando e chi, quante e quante
  da rifare, caselle e formato; quella che aspetta sta in cima con
  «Rispondi».
- **«Ristampa un mobile»** (`ReprintDialog`): mobile, ripiani a chip, che
  cosa stampare con i conteggi; nel piede il totale in etichette e fogli.

### Anteprima (`PreviewDialog`)

- `Dialog` allargato a `min(1040px, 100vw - 32px)`; due colonne
  (`minmax(0, 1.15fr)` e `minmax(280px, 1fr)`), una sola sotto 760px.
- **Il foglio è il PDF vero**, disegnato da pdf.js su un A4 (`aspect-ratio:
  210 / 297`) dimensionato dall'altezza (`clamp(260px, 100vh - 230px,
  700px)`), in una nicchia `--bk-inset` con 12px di margine e
  `--bk-shadow-2`. Il foglio intero si vede a 1280×800 e a 960×600.
- **Caselle cliccabili** (`SheetGrid`, una per tutti i fogli disegnati):
  sopra il PDF, un bottone trasparente per casella, messo con le misure del formato in mm più lo scostamento della
  calibrazione. Già usata: tratteggio fisso e filetto tratteggiato (vedi «La
  carta è carta»). Libera: al passaggio contorno di 1px `--bk-accent-control`.
  Partenza: contorno di 2px `--bk-accent-control`. Fuoco: un doppio anello
  fuori dalla casella, diverso dalla partenza. Il foglio è una fermata sola
  di Tab: le frecce, Inizio e Fine spostano e basta (si fermano a fine riga),
  Invio sceglie; ogni casella dice il suo stato a voce.
- **Chip «Si comincia da qui»**: `--bk-primary-fill`, `--bk-on-primary`,
  12px 600, raggio 6px, padding 3×9px, mai a capo, non cliccabile. Sta 4px
  sopra la casella di partenza, allineato al suo bordo destro; se la casella
  è nella metà sinistra del foglio si allinea a sinistra (`data-h`), sta
  sopra anche in prima riga, per non coprire l'etichetta sotto.
- Colonna a destra: «Prima casella libera» con lo stepper − / +, «Sul
  foglio» (caselle di questa stampa «8 – 28», libere), la casella «Disegna i
  bordi delle caselle», la nota «Stampa al 100%…» su `--bk-inset` con il
  collegamento «calibra la stampante», poi Annulla e «Crea il PDF» (icona
  `file`). I bottoni restano in vista quando la finestra è bassa
  (`position: sticky`).

### Calibrazione (`CalibrateDialog`)

- Tre passi numerati in cerchi di 28px `--bk-accent-surface` con
  `--bk-accent-text`.
- **Disegno a due strati**: il contorno pieno dell'etichetta (1px
  `--bk-border-strong`, raggio 3px) e sopra la cornice stampata, tratteggiata
  in `--bk-accent-control`, spostata di 2px; sei caselle su `--bk-inset`. Il
  disegno spiega la prova.
- Due stepper, orizzontale e verticale («+ sposta a destra / in basso»):
  bottoni 38px, valore «0,0 mm» tabellare, passi di 0,5 mm fino a ±5 mm.
  Azzera, Annulla, Salva.
- Formato e scostamento valgono per quel computer (`labelsDevice.ts`,
  `bookeeper.labels.device`); la prima casella libera è della libreria.

### Coda vuota (`StartedSheet`)

`EmptyState` del kit (icona `tags`); se c'è un foglio avviato, sotto una
riga con bordo su `--bk-surface`: il foglio in miniatura (56px, le colonne
del formato, celle alte 5px: usate piene `--bk-border-strong`, libere solo
col contorno) e «Sul foglio avviato Dorso · 38 × 21 mm restano 58 caselle:
la prossima stampa parte dalla 8.»

### Etichette stampate (PDF)

- A4 (595×842 pt), nero su bianco, da stampare al 100%. Inter 4.1 Regular,
  SemiBold e Bold incorporati ridotti ai caratteri usati
  (`crates/bookeeper-core/assets/fonts`).

| Formato | Etichetta | Foglio | Data Matrix | Collocazione (Bold) | N. (SemiBold) | Titolo (Regular) |
| --- | --- | --- | --- | --- | --- | --- |
| Dorso | 38,1 × 21,2 mm | 5 × 13 = 65 | 9 mm | 25 → 12 pt | 8 pt | 7 pt |
| Striscia | 46 × 11,1 mm | 4 × 21 = 84 | 8,4 mm | 15 → 9 pt | 7,5 pt, in riga | 6,5 pt |
| Grande | 48 × 25 mm | 4 × 11 = 44 | 12 mm | 28 → 12 pt | 9 pt | 7,5 pt |

- **Composizione**: Data Matrix a sinistra, centrato in altezza; a destra la
  collocazione «12 · 3» in grande, ridotta solo quanto serve a starci (dal
  massimo al minimo della tabella), poi «N. 412» e il titolo troncato con
  «…». Sulla striscia il numero sta sulla riga della collocazione, 1,6 mm
  dopo. Un libro senza posto ha «N. 415» in grande. Un ripiano ha la
  collocazione, il nome del mobile (SemiBold) e «ripiano 3» (sulla striscia
  in riga: «Libreria grande · ripiano 3»). Un mobile ha il suo codice in
  grande, il nome (SemiBold) e la stanza.
- **Codici**: `BK:{numero}` per i libri, `SH:{codice}.{ripiano}` per i
  ripiani (ripiano 1–12), `SH:{codice}` per i mobili; nient'altro è
  un'etichetta.

### Telefono

- **Foglio del ripiano** (`RowSheet`): titolo «Ripiano», poi la collocazione
  «1 · 1» in Inter 700 40px tabellare, interlinea 1,1; «Libreria grande,
  ripiano 1» in Lora 18; «Soggiorno · 1 libro» 14px muted; «Riempi questo
  ripiano» primario (solo a chi può scrivere) e «Vedi i libri».
- **Foglio del mobile** (`RowSheet`, da `SH:{codice}`): titolo «Mobile», il
  codice in grande, il nome, «Soggiorno · 6 ripiani · 39 libri»; «Apri il
  mobile» primario e, per chi può scrivere, «Riempi un ripiano» coi numeri
  dei ripiani (bottoni da 44px).
- **Sessione «Riempi un ripiano»** (`ShelfSession`): l'intestazione comincia
  dalla collocazione «1 · 1» (Inter 700 tabellare), poi il nome del ripiano,
  a destra i libri collocati.
- **Card di conferma** (`SessionFeedback`): alta almeno 56px, padding
  10×12px, `--bk-surface`, raggio `--bk-radius`, `role="status"`; cerchio di
  32px `--bk-accent-surface-strong` con `check` 16px in
  `--bk-on-accent-surface`; titolo del libro 14 700; seconda riga 14px muted:
  «Già su questo ripiano», o per uno spostamento letto dall'etichetta
  «~~3 · 1~~ → 1 · 1 · l'etichetta va rifatta». Gli errori restano una riga
  semplice con «Riprova».
- **Mirino** (`Scan.module.css`): cornice di 2px in `--bk-on-primary` al 90%,
  raggio `--bk-radius`, 3:2, larga `min(80%, 320px)`; chiara sulla
  fotocamera in entrambi i temi.

### Icone del kit

`tags` (Etichette), `printer`, `ruler`, `file`, `minus`, `arrowRight`, nel
set a tratto unico di `Icon`.

### Da tenere

- Il misuratore a tre tratti con «N di 65 caselle».
- La riga spostata: vecchio posto barrato → freccia ambra → nuovo posto.
- L'ambra solo su quella freccia e su ciò che è da rifare; il badge delle etichette in salvia.
- La carta bianca in entrambi i temi, il foglio intero in vista, il chip
  dentro la carta.
- Nelle etichette, vietati: l'ambra su qualsiasi altro elemento · token del
  tema sopra la carta · la lista visibile sotto la barra del foglio · un
  soprattitolo sopra la collocazione (il foglio del ripiano ha il titolo, non
  un'etichetta in maiuscolo).

## Bookeeper Admin (`apps/admin`)

Decisione del proprietario: struttura **«B · I tuoi server»**. L'app è
l'elenco dei tuoi server: ogni scheda dice in una frase come sta il server e
porta l'azione che serve. Niente pannello di controllo tecnico. Modalità
Operate. Codice: `apps/admin/src` (kit dell'app in `kit/`, `shell/`, `list/`,
`install/`, `server/`). Nessun token nuovo: tutto viene dalla palette e dal
kit di `packages/ui`.

### Finestra e shell

- **Finestra** (`src-tauri/tauri.conf.json`): 1120×720 senza cornice
  (`decorations: false`), al minimo 880×600, centrata.
- **Fuori da un server** (`TitleBar`): barra di 36px a tutta larghezza su
  `--bk-chrome`, padding 0 8px 0 16px; trascina la finestra. A sinistra il
  segno (18px, raggio 5px) e «Bookeeper Admin» in Lora 15 600. A destra
  «Impostazioni» (alto 28px, 13px `--bk-text-muted`; al passaggio
  `--bk-accent-surface-strong` e `--bk-text-strong`) e i comandi della
  finestra in `--bk-text-faint`. Sotto, la pagina su `--bk-bg`.
- **Dentro un server** (`ServerLayout`) la barra del titolo non c'è: la
  barra laterale sale fino in cima. Barra laterale di 224px su
  `--bk-chrome`, padding 16px 12px, trascina la finestra. Dall'alto: «Tutti
  i server» (32px), il pallino col nome in Lora 18 600 e sotto dove sta
  (12px `--bk-text-faint`), le sette aree, in fondo «Impostazioni del
  server» e «Controllato alle 21:14» (12px tabellare `--bk-text-faint`).
- **Voci**: alte 36px, 13px `--bk-text-muted`, icona `--bk-text-faint`; al
  passaggio `--bk-inset`. Attiva: pillola su `--bk-surface` con
  `--bk-shadow-1`, 500 `--bk-text-strong`, icona in `--bk-accent-text`
  (come la shell dell'app).
- **Segni sulle voci**: Panoramica porta il numero dei problemi (pillola di
  20px `--bk-warn-bg` con `--bk-warn-strong`, Inter 11 600). Le altre aree un
  pallino di 8px: `--bk-warn` se lì c'è un problema, `--bk-accent-control`
  se c'è un aggiornamento. Ogni segno ha il suo nome a voce.
- **Colonna a destra**: una barra di 36px con i soli comandi della finestra,
  sul fondo della pagina, che trascina; sotto l'area, padding 24px 32px
  32px. Il titolo sta a 60px dal bordo alto.

### Elenco dei server (`ServersView`)

- Colonna di 960px centrata, padding 24px 24px 40px. `PageTitle` «I tuoi
  server», sotto «2 server · uno ha un aggiornamento».
- Griglia `repeat(auto-fill, minmax(300px, 1fr))`, spazio 16px, 24px sotto
  il titolo: tre schede per riga a 1120px.
- **Ultima casella** (`AddCard`): alta almeno 196px, contorno tratteggiato di
  1,5px `--bk-border-strong`, raggio `--bk-radius-lg`; «+», «Aggiungi un
  server» (14 600 `--bk-accent-text`) e «su questo computer o su una VPS»
  (`--bk-text-faint`). Al passaggio `--bk-accent-surface`.
- **Primo avvio** (`FirstRun`): colonna di 720px centrata, titolo Lora 28, due
  card di scelta su `--bk-surface` (`--bk-radius-lg`, `--bk-shadow-1`) con
  una tessera di 40px `--bk-accent-surface` per l'icona, titolo Lora 18.

### Scheda del server (`ServerCard`)

- `--bk-surface`, filetto `--bk-border`, raggio `--bk-radius-lg`,
  `--bk-shadow-1`, padding 16px 18px, alta almeno 196px.
- **Testata**: pallino (`StatusDot`) e nome in Lora 18 600, collegamento alla
  Panoramica. Sotto, rientrato di 19px sotto il nome, dove sta: icona
  `monitor` e «Questo computer», o la nuvola e l'host (13px
  `--bk-text-faint`).
- **La frase**: una sola, 14px 500 `--bk-text-strong` («Va tutto bene»,
  «C'è la versione 2.5.1»). Se il server chiede attenzione è in
  `--bk-warn-strong`. Durante un lavoro, sotto, il passo (13px tabellare
  `--bk-text-muted`) e la `FillBar`.
- **Quattro fatti**: lista a due colonne (`auto 1fr`, spazi 5px 14px), 13px
  tabellare; nome in `--bk-text-faint`, valore in `--bk-text`. Versione,
  Indirizzo o HTTPS, Disco, Chiavi. Un fatto mancante è «—».
- **L'azione della scheda**, in fondo (`margin-top: auto`), bottoni `sm`:
  primaria solo per «Aggiorna alla 2.5.1» (icona di scarico) e «Riavvia il
  server»; le altre correzioni sono secondarie; «Novità», «Segui», «Log» e
  «Lascia perdere» sono `ghost`. Senza azione, al loro posto «Controllato 2
  minuti fa» (13px `--bk-text-faint`).
- **Bordo ambra**: una scheda che chiede attenzione tinge tutto il bordo,
  `color-mix(in srgb, --bk-warn 55%, --bk-border)`. Mai una striscia di lato
  (vedi «Stato nelle card»).
- «Lascia perdere» un'installazione a metà apre la conferma `tone="danger"`.

### Pallino di stato (`StatusDot`)

10px, tondo. Quattro toni, mai il rosso:

- `ok`: pieno `--bk-ok`.
- `warn`: pieno `--bk-warn`.
- `work`: pieno `--bk-accent-control` con l'alone `--bk-accent-surface-strong`
  (4px fermo; respira con il movimento, vedi sotto).
- `unknown`: vuoto, anello interno di 1,5px `--bk-border-strong`. Si usa
  mentre il server si controlla.

Senza `label` è decorativo: la frase accanto dice lo stato. Il colore non lo
dice mai da solo.

### Kit dell'app (`apps/admin/src/kit`)

- **`PageTitle`**: titolo `h1` in Lora 28 600, interlinea 1,2,
  `--bk-text-strong`; sotto una riga di 13px `--bk-text-faint`. Le azioni
  stanno a destra, allineate in basso (`align-items: flex-end`), spazio
  8px; vanno a capo se manca posto.
- **`SectionTitle`**: `h2` di gruppo, 12px 600, maiuscolo spaziato 0,06em,
  `--bk-text-muted`, come i gruppi delle Etichette e «Fonti». Sta sopra un
  gruppo di card, mai sopra un titolo.
- **`Panel`**: la card dell'app. `--bk-surface`, filetto `--bk-border`,
  `--bk-radius`, `--bk-shadow-1`, padding 20px. Le righe a tutta larghezza
  la portano a 4px 20px.
- **`StepList`**: i passi di un'operazione come un registro. Righe in
  griglia `20px 1fr auto`, spazio 12px, padding 10px 0, separate da un
  filetto `--bk-border`; 14px. A sinistra il segno (spunta `--bk-ok`;
  `Spinner` di 16px; `alert` in `--bk-warn`; in attesa un anello vuoto di
  12px `--bk-border-strong`), al centro la frase, a destra il fatto del passo
  (13px tabellare `--bk-text-muted`, mai a capo: «/opt/bookeeper», «31 di 41
  MB»). Il passo in corso è `--bk-text-strong` e, se sa quanto manca, ha
  sotto la `FillBar` dalla seconda colonna in poi. Fatti in `--bk-text`, in
  attesa in `--bk-text-muted`, fallito in `--bk-warn-strong`. Il passo
  corrente si annuncia (`aria-live="polite"`).
- **`TechDetails`**: «Dettagli tecnici», chiuso all'inizio. Il comando è un
  bottone piano (13px `--bk-text-muted`, chevron di 14px). Aperto, un
  registro in monospazio 12/1,5 (`--bk-font-mono`) su `--bk-inset` con filetto `--bk-border`
  e `--bk-radius-sm`, alto al massimo 220px, padding 12px, fermo in fondo,
  ultime 200 righe. Righe: comando `$` in `--bk-text-strong`, uscita in
  `--bk-text-muted`, `✓` in `--bk-ok-strong`, `✗` in `--bk-warn-strong`.
- **`CopyField`**: una riga sola su `--bk-inset`, contorno di 1px
  `--bk-border-strong`, `--bk-radius-sm`, padding 4px 4px 4px 12px. Il valore
  in monospazio 13px `--bk-text-strong`, troncato con i puntini (intero nel
  `title`); il «Copia» (`Button` `ghost` `sm`) sta dentro la riga, a destra.
  Dopo il clic «Copiata» con la spunta per 2 secondi. Taglia `lg` per il
  codice del proprietario: 16px, spaziato 0,08em, padding 8px 8px 8px 16px.
  Etichetta facoltativa sopra, 13px `--bk-text-muted`.
- **`QrCode`**: un solo path SVG, moduli scuri su fondo chiaro in entrambi i
  temi (colori fissi, come «La carta è carta»), 200px, `--bk-radius-sm`.
  Nell'invito sta a 132px dentro una cornice di filetto `--bk-border` e
  `--bk-radius`; il bianco della cornice è la zona di rispetto del QR stesso,
  non un token.

### Procedura guidata (`WizardLayout`)

- Sotto la barra del titolo un filetto `--bk-border`. Griglia `232px 1fr`.
- **Binario dei passi**, a sinistra: padding 28px 24px, filetto
  `--bk-border` a destra. In alto «Nuovo server» in Lora 20 600 e sotto dove
  (13px `--bk-text-faint`). Poi i passi, uno sotto l'altro a 12px: cerchio di
  24px e nome (14px `--bk-text-muted`).
  - fatto: cerchio `--bk-ok-bg` con spunta `--bk-ok-strong`;
  - corrente: cerchio `--bk-primary-fill` col numero in `--bk-on-primary`,
    nome 600 `--bk-text-strong` (`aria-current="step"`);
  - da fare: anello di 1,5px `--bk-border-strong` col numero.
- **Pannello del passo**: padding 28px 36px; titolo Lora 24 600; una frase
  (14/1,5 `--bk-text-muted`, al massimo 560px); in fondo le azioni a destra.
  Sotto 960px di finestra il padding scende a 24px 28px.
- **Scelte**: card su `--bk-surface`, `--bk-radius`; scelta su
  `--bk-accent-surface` con contorno `--bk-accent-control` di 2px (bordo e
  anello). Spenta su `--bk-inset`.
- **Il problema che conta** sta in un riquadro `--bk-warn-bg` col titolo in
  `--bk-warn-strong`; la nota tenue su `--bk-accent-surface`.
- **Fatto**: una colonna di 620px, senza binario; cerchio di 48px
  `--bk-ok-bg` con spunta, titolo Lora 32.

### Colore

- **Un guasto è ambra**: ciò che non va, fallisce o chiede una mossa usa
  `--bk-warn` e la sua famiglia (pallino, bordo della scheda, frase, passo
  fallito, `✗` nel registro, verdetto sotto un campo, badge dei problemi).
  Il rosso dice «attenzione, si distrugge», non «errore».
- **Il rosso** compare solo nelle conferme `tone="danger"` (lasciare
  un'installazione, revocare un invito, togliere una persona, passare la
  proprietà, dimenticare o disinstallare un server), nelle voci pericolose
  dei menu e nella `DangerZone` in fondo alle Impostazioni del server. Mai
  sul pallino, mai nell'elenco.
- **Il lavoro è salvia**: il pallino `work`, il pallino degli aggiornamenti
  sulle voci, il passo corrente del binario.
- **Monospazio solo per ciò che si copia o si legge come macchina**:
  `CopyField`, il registro di `TechDetails`, i log e le chiavi.

### Movimento

- **Il pallino che lavora respira**: l'alone va da 3 a 6px e torna,
  `2.4s` `--bk-ease` `infinite`. È il terzo movimento senza fine dopo
  `Skeleton` e il pallino in attesa di `SourceList`, e finisce col lavoro.
- **La frase cambia in dissolvenza**: la frase della scheda e i quattro
  fatti, quando cambiano, entrano con opacità da 0 e 4px di salita,
  `--bk-dur` `--bk-ease`. Al primo disegno restano fermi (`useSwap`).
- **«Dettagli tecnici» compare** con opacità e 4px di discesa, `--bk-dur`
  `--bk-ease`.
- Solo `transform`, `opacity` e l'ombra dell'alone. Tutto sta dentro
  `prefers-reduced-motion: no-preference`; con `reduce` l'alone resta fermo a
  4px e ogni cambio è immediato.

### Da tenere

- Una frase per scheda, quattro fatti, un'azione primaria solo dove serve.
- Il pallino a quattro toni, senza rosso; `unknown` vuoto.
- Il bordo intero ambra, mai la striscia.
- La barra del titolo solo fuori dai server; dentro, la barra laterale fino
  in cima.
- `StepList` come registro, il fatto del passo a destra.
- `CopyField` su una riga, «Copia» dentro.
- Il registro tecnico chiuso all'inizio; comandi e log solo lì e nei Log.

### Decisioni sui valori

- **Caratteri**: la scala di Admin segue quella dell'app (11, 12, 13, 14px per
  il testo). Nessun mezzo pixel: 13,5 → 14, 12,5 → 13, 14,5 → 15, 11,5 → 12.
  La frase dello stato è 14px 500.
- **Monospazio** e **respiro**: `--bk-font-mono` e `--bk-dur-breath`; nessuna
  pila e nessuna durata scritte a mano.
- **Raggi**: 5px sul segno della barra del titolo (come `apps/setup`) e 10px
  sui conteggi (come la barra laterale dell'app) vengono dal mondo e restano.
- **QR**: nero su bianco (`#1a1a1a` su `#ffffff`) anche nel tema scuro, perché
  il telefono lo deve leggere. I colori stanno in `QrCode.module.css`, che è
  fra le eccezioni di `adminStyles.test.ts`; la cornice non usa
  `--bk-on-primary`.
- **`TechDetails`** sta su `--bk-inset`, come dice il contratto della
  direzione.

## Decisioni approvate

Una revisione automatica (inclusi i comandi Impeccable del run 7B) NON deve
cambiare:

- **Palette**: verde-salvia (`--bk-primary-*`, 500 = `#4d8369`) e neutri
  caldi (`--bk-neutral-*`, ombre con inchiostro caldo). Nessuna deriva verso
  blu/viola/grigi freddi.
- **Caratteri**: Inter Variable per la UI, Lora Variable per i titoli e i
  valori editoriali, come in `fonts.css`.
- **Curve elastiche dei movimenti approvati**: `--bk-ease-spring` su
  `PillTabs`, `Tooltip` e dorso estratto in `ShelfUnit`; libro 3D, anello di
  avanzamento e sollevamento della copertina come descritti in Motion. Non
  vanno sostituiti con curve piatte.
- **Scheda del libro**: il soprattitolo sta sotto il titolo.
- **Frontespizio**: la pagina d'apertura dell'app ha a sinistra la citazione
  di uno scrittore. Ne esce una nuova a ogni apertura, e resta ferma mentre
  la pagina è aperta. Il Setup ha lo stesso frontespizio. Per chi torna,
  sopra «Bentornato» non c'è un titolo.
- **Bersagli**: minimo 24×24px sul desktop, 44×44px sul telefono. Eccezione
  dichiarata: i dorsi dei mobili (`ShelfUnit`), perché la larghezza dice il
  numero di pagine.
- **Lettore**:
  - struttura «Pannello compagno», scelta dal proprietario fra pannello
    compagno, barra del tempo e binario nel margine;
  - i controlli spariscono mentre leggi e tornano al tocco, col mouse ai
    bordi o con Esc; resta solo la linea di 2px;
  - la posizione non salta mai da sola: il lettore chiede nella barra in
    basso e aspetta, e ogni salto lascia «Torna al …»;
  - la pagina scorre di lato e segue il dito;
  - temi che vengono dalla palette dell'app, e strati che prendono il tema;
  - il carattere dell'editore di partenza, Lora quando manca;
  - la selezione del sistema, separata dalle evidenziazioni nei colori dei
    mobili.
- Registro product, direzione "biblioteca moderna", il libro protagonista.

## Anti-pattern (vietati qui)

Side-stripe border-left colorati · gradient text · glassmorphism decorativo ·
hero-metric template · animazioni su proprietà di layout · dark mode
duplicato per componente quando i token bastano · colori letterali fuori da
`tokens.css`, `clothTone.ts`, `shelf/colors.ts` e, nel lettore,
`themeColors.ts` e `highlightColors.ts`.

Nel lettore, in più: una barra o uno strato chiaro su una pagina scura ·
vetro e sfocature · ombre sul testo · icone senza nome accessibile · salti
senza «Torna al …» · un lettore che sposta la posizione da solo · domande
sopra il testo invece che nella barra in basso · una selezione colorata come
un'evidenziazione · strumenti di lettura in uno stato d'errore · un
cruscotto pieno di icone sempre in vista.
