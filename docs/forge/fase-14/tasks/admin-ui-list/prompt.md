Leggi prima `docs/forge/fase-14/CONTRATTO.md` (§2, §13), il brief `apps/admin/.impeccable/surfaces/src-main-tsx.md` (contratto della direzione: è la legge del primo colpo d'occhio), la specifica `docs/superpowers/specs/2026-11-30-bookeeper-admin-design.md` («I tuoi server», «Primo avvio»), `DESIGN.md` e gli schizzi `01-i-tuoi-server.png`, `02-primo-avvio.png`, `13-tanti-server.png`.

# Admin: i tuoi server e il primo avvio

## Cosa fare

**`src/list/ServersView.tsx`** (riempi lo stub):
- una colonna di 960 px al massimo, centrata;
- `PageTitle` «I tuoi server» con il riassunto (`summaryLine`);
- la griglia `repeat(auto-fill, minmax(300px, 1fr))` con 16 px di spazio;
- in fondo `AddCard`.
- Senza server rende `FirstRun`.
- **L'ordine** è alfabetico, con `Intl.Collator` della lingua, e non cambia con lo stato.

**`src/list/summary.ts`: `summaryLine(servers, working: Set<ServerId>, t)`.** I casi:
- «2 server · uno ha un aggiornamento»;
- «5 server · due chiedono attenzione · uno si sta aggiornando»;
- «1 server · va tutto bene».
- Contano: chi chiede attenzione (`tone: 'warn'`), chi lavora (da `useLiveOp` o `tone: 'work'`), chi ha un aggiornamento.
- I numeri da uno a dieci sono in lettere, come negli schizzi.

**`src/list/ServerCard.tsx`:** un `<article>`, come lo schizzo.
- **In alto:** `StatusDot`, poi il nome (Lora 18, un `Link` verso `/server/:id/overview` con `aria-label` «nome, frase»).
- **Sotto:** dove sta (icona monitor «Questo computer», o nuvola col dominio o l'IP).
- **La frase:** `admin.status.<headline>` (13,5 px, 500; in `--bk-warn-strong` con `warn`).
- **I fatti** in una `<dl>` a due colonne, 12,5 px:
  - Versione, e durante un aggiornamento «2.5.0 → 2.5.1»;
  - Indirizzo (casa) oppure HTTPS («valido fino al 27 febbraio»);
  - Disco («41 GB liberi»);
  - Chiavi («Google Books attiva», «non vale più», «quota finita», «nessuna»).
  - Per `vpsDown` e `serverStopped`, al posto dei fatti: «Ultima risposta», «SSH» e «Server», come in `13-tanti-server.png`.
  - Per `installHalf`: «Ultimo passo» e «Lasciata».
- **In fondo, l'azione del primo problema** (`kit/actions.ts`):
  - un bottone `primary` piccolo per `update` e `restartServer`, `secondary` per le altre;
  - accanto, `ghost`, «Novità» per `update` e «Log» per `serverStopped`;
  - per `installHalf`: «Riprendi» e «Lascia perdere» (`installAbandon`, dopo una conferma rossa: «Lasciare perdere l'installazione?»);
  - con tutto a posto, «Controllato N minuti fa» (`Intl.RelativeTimeFormat`).
- **Il bordo** è `color-mix(in srgb, var(--bk-warn) 55%, var(--bk-border))` con `warn`.
- **La scheda che lavora** (`useLiveOp`, la firma del brief):
  - il pallino in `work`;
  - la frase `admin.status.working.<op>`;
  - sotto, la riga del passo (`admin.steps.<step>` · «passo 4 di 5») e la `FillBar` del kit;
  - la frase cambia in dissolvenza (`--bk-dur` `--bk-ease`, solo `opacity` e `transform`, dentro `prefers-reduced-motion: no-preference`);
  - alla fine i fatti si aggiornano in dissolvenza.
  - «Segui» porta dentro il server.
- **Uno stato vecchio di più di 15 minuti,** o assente: pallino vuoto e «Controllo…».

**`src/list/AddCard.tsx`:** la casella tratteggiata «Aggiungi un server», con «su questo computer o su una VPS». Porta a `/add`.

**`src/list/FirstRun.tsx`,** come `02-primo-avvio.png`:
- il titolo «Il tuo primo server» e la frase sotto;
- due schede con l'icona in un quadrato `--bk-accent-surface`, il titolo, il testo e un bottone `secondary`:
  - «Su questo computer» → `/add?place=local`;
  - «Su una VPS» → `/add?place=vps`;
- sotto, «Hai già un server Bookeeper? Collegalo» → `/connect`.

**Copia** in `alist.json` (it, en). **Scenari:**
- `list`: i due server di `01`;
- `first-run`: nessun server;
- `many`: i cinque di `13`, con `live` per «Libreria Rossi» che si aggiorna al passo 4 di 5.

## Test

- `src/list/summary.test.ts`: le tre frasi dette sopra, più il singolare e l'inglese.
- `src/list/ServerCard.test.tsx`:
  - una scheda per ogni `HeadlineKey` che può arrivare (frase, pallino, azione);
  - la scheda che lavora segue `useLiveOp`;
  - lo stato vecchio mostra «Controllo…»;
  - il link ha il nome giusto per i lettori di schermo;
  - «Lascia perdere» chiede la conferma.
- `src/list/ServersView.test.tsx`:
  - ordine alfabetico;
  - riassunto;
  - senza server compare `FirstRun`;
  - «Aggiungi un server» porta a `/add`.
- `src/list/FirstRun.test.tsx`: le due strade e il collegamento.

## Acceptance criteria

- `npm test -w @bookeeper/admin` e `npm run typecheck -w @bookeeper/admin` passano.
- `npm test -w @bookeeper/i18n` passa.
- Con `npm run dev -w @bookeeper/admin`, `#scenario=list`, `#scenario=first-run` e `#scenario=many` somigliano a `01`, `02` e `13` a 1120×720, nei due temi.
