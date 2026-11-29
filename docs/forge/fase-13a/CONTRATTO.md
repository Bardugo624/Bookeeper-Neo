# Contratto della fase 13A (versione 2.5.0)

Vale il contratto della fase 13 (`docs/forge/fase-13/CONTRATTO.md`). La revisione da correggere è in `docs/forge/fase-13a/REVISIONE.md`; «fix N» rimanda alla sua sezione «material_fixes».

## Kit: il riquadro «Fonti»

- **«In attesa» (fix 2):**
  - l'anello del pallino è `--bk-text-faint`, così si distingue da «Nessun dato» anche senza movimento;
  - pulsa come gli altri del kit: `1400ms var(--bk-ease) infinite alternate`, con i fotogrammi dentro `prefers-reduced-motion: no-preference`.
- **Una fonte che arriva:** il pallino nuovo entra con l'opacità in `--bk-dur`, solo dentro la stessa condizione sul movimento.

## Computer: il modulo del libro

- **Tag suggeriti (fix 1):**
  - ogni suggerimento è un bottone alto almeno 24 px, con il bordo di 1 px `--bk-border-strong` e l'icona `plus` davanti;
  - al passaggio: fondo `--bk-inset` e testo `--bk-text-strong`;
  - si legge come da premere nel tema chiaro e nello scuro.
- **«Altre versioni» (fix 5):**
  - la voce in uso ha l'icona `check`; le altre hanno lo stesso rientro;
  - il nome della fonte è in `--bk-text-muted`;
  - il menu è largo al massimo 420 px e i testi lunghi finiscono con «…».
- **La nota sopra il modulo (fix 7):** quando c'è il riquadro «Fonti», la nota non nomina le fonti: «Dati trovati. Controllali prima di salvare.» (`en`: «Details found. Check them before saving.»). Resta su una riga e non sposta il modulo mentre le fonti arrivano.
- **«In attesa» che resta (fix 6):** se la persona cambia l'ISBN mentre la ricerca è in corso, il riquadro della ricerca vecchia sparisce; non restano righe «In attesa».
- **Richieste che falliscono:** la ricerca man mano riprova dopo 400 ms, 800 ms, 1,6 s, poi ogni 3 s, e dopo 10 fallimenti di fila si ferma con l'errore di oggi e «Riprova».

## Impostazioni: «Fonti ISBN» (fix 3 e 8)

- La sezione si vede su ogni piattaforma, e solo a chi può leggere il rendimento (`roleCan`, come le altre sezioni).
- **Il caricamento:** tre `Skeleton` `shape="line"` con una larghezza.
- **La nota e l'errore** usano la classe delle note delle altre sezioni.
- **La tabella** riempie il blocco. «Trovati» e «Tempo medio» sono allineati a destra, con cifre tabellari.
- **Lo stato** è un `Tag` del kit: «Attiva» `ok`, «In pausa fino alle 14:35» `warn`, «Chiave da configurare» `neutral`.
- **I nomi** delle sette fonti vengono da `books.lookup.sources.names.*`.

## Nucleo (i P3 della fase 13)

- **`natural_name`:** toglie anche un ruolo dopo un punto: «Dupont, Jean. Auteur du texte» → «Jean Dupont»; «Michelin. Auteur du texte» → «Michelin».
- **`pages_from`:** legge i separatori delle migliaia («1.024 páginas» → 1024) e riconosce «pp.» («300 pp.» → 300).
- **MARC, campo 700:** vale se **uno qualsiasi** dei suoi `$4` è `aut`.
- **XML troppo annidato:** oltre 64 livelli la fonte dà un errore, in `marc.rs` e in `loc.rs`, senza ricorsione senza fondo.
- **SBN:** se la connessione cade mentre si legge il corpo, è un errore di rete e si riprova.
- **Il test `an_sbn_error_is_reported_and_not_cached_as_not_found`** torna a provare quello che dice: il server finto risponde con l'errore di SBN a ogni richiesta.
- **Una ricerca vecchia non sovrascrive una nuova:** se una ricerca non `fresh` finisce dopo la `fresh` che l'ha sostituita, non tocca la memoria né il ricordo delle fonti.
