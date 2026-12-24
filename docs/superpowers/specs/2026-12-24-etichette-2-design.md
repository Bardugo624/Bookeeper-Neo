# Le etichette, secondo giro: il foglio, la conferma, le ristampe — design

Data: 2026-12-24. Stato: approvato dal proprietario («Procedi»).

Completa `2026-11-28-etichette-design.md`: quello che qui non è scritto resta com'è. Gli stati disegnati sono in `2026-12-24-etichette-2/`.

## Perché

La revisione della sezione (27/40) ha trovato cinque problemi. Il proprietario li ha scelti tutti, con due gruppi di funzioni nuove: «Foglio e conferma» e «Ristampa e mobili». Il contenuto dell'etichetta a scelta è il giro dopo.

I cinque problemi:

1. «Le hai stampate?» si perde uscendo dalla pagina. La coda resta piena e la stampa dopo ricomincia da caselle già usate.
2. A 960×600 la barra del foglio si rompe: «Anteprima» copre il testo.
3. Con la tastiera il fuoco finisce sotto la barra; il salvataggio non viene annunciato; il foglio ha 65 fermate di Tab.
4. Il foglio che si ha in mano è ricordato da un computer solo, e «Annulla» butta la casella scelta.
5. I libri senza posto sono spuntati da soli, e un intervallo su due fogli si legge «30 – 8».

Un sesto, trovato leggendo il codice: «Sì, sono stampate» registra il posto che il libro ha **in quel momento**, non quello scritto sull'etichetta. Se la domanda può aspettare un giorno, un libro spostato nel frattempo risulterebbe a posto con un'etichetta sbagliata.

## Obiettivi

1. Una stampa in attesa non si perde: la ritrovi domani, e da un altro computer.
2. Il foglio iniziato è uno per la famiglia, non uno per computer.
3. Un foglio inceppato costa solo le etichette rovinate.
4. Un errore su «Sì» si annulla.
5. Si rifanno le etichette di un mobile, di un ripiano o di una stampa passata senza cercare i libri uno a uno.
6. Il telefono apre un mobile dalla sua etichetta.
7. La pagina funziona a 960×600 e con la sola tastiera.

## Non obiettivi

- Contenuto dell'etichetta a scelta: giro 2.
- Controllo dei ripiani col telefono, azioni rapide dopo la scansione, guida all'acquisto dei fogli, stampanti a rotolo: non scelti.
- Ricerca nella coda e scorciatoie nuove.
- Più fogli iniziati dello stesso formato.

## Cosa sarebbe un fallimento anche se funziona

- Una domanda che insegue: si risponde una volta, e «Non ancora» la lascia in pace.
- Un'etichetta che mente: la conferma registra ciò che è stampato, non ciò che è vero oggi.
- Due computer che si contraddicono sul foglio.

## Come si usa

### La coda (`01-coda.png`)

- **Due schede:** «Da stampare · 23» e «Stampe fatte».
- **In alto a destra:** «Ristampa un mobile» e «Calibra la stampante».
- **Il nome del mobile accanto al codice:** «Libreria grande  4 · 1». Il nome si tronca per primo, il codice mai. Il filtro elenca «4 · Libreria grande».
- **Un gruppo nuovo, «Senza posto»**, dopo «Spostati»: i libri mai stampati e non collocati. Parte non spuntato, con «Mettili prima su un ripiano: l'etichetta dirà dove vanno». Chi vuole li spunta lo stesso. Il conteggio della barra laterale li comprende.
- **Tutta la riga si tocca** per spuntarla, non solo la casella.

### Il foglio che hai in mano (`02-foglio.png`)

«Cambia foglio», accanto al conteggio, apre un riquadro:

- il foglio in piccolo, dove si tocca la prima casella libera; il selettore − 25 +;
- «Ho un foglio nuovo», che riparte da 1;
- «Vale per tutti i computer della libreria. Ultima modifica: Paola, ieri alle 18:40.»

La scelta si salva subito, qui e nell'anteprima: «Annulla» chiude l'anteprima e non tocca il foglio. C'è un foglio iniziato per formato. Il formato scelto e la calibrazione restano del computer, perché dipendono dalla stampante.

### «Le hai stampate?» (`03-domanda.png`)

Creare il PDF apre un **lotto**: resta in attesa finché qualcuno risponde, da qualunque computer.

- **La domanda:** «20 etichette, PDF di Paola, ieri alle 18:40», «50–65 sul foglio iniziato, 1–4 su un foglio nuovo».
- **«Apri il PDF»** lo rifà identico, anche su un altro computer, con la calibrazione di quel computer, e lo apre nel lettore di sistema.
- **«Sì, tutte»:** le righe escono dalla coda e il foglio avanza. Il messaggio di conferma ha «Annulla».
- **«Sì, ma alcune da rifare»:** vedi sotto.
- **«Non ancora»:** torna il misuratore, con sopra una riga: «Un PDF aspetta una risposta · 20 etichette · Rispondi». Su quel computer, per quel lotto, da lì in poi resta solo la riga. Chi esce senza rispondere ritrova la domanda.
- **Nel menu «···»:** «Non le stampo più» butta il lotto. La coda e il foglio restano come sono.

C'è **un solo lotto in attesa** per libreria. Con un lotto in attesa «Anteprima» riporta prima alla domanda: altrimenti le stesse etichette uscirebbero due volte.

### Alcune da rifare (`04-da-rifare.png`)

Il foglio del lotto: si toccano le etichette uscite male, oppure «Tutto questo foglio». «Conferma le altre 17» registra le buone.

- Quelle da rifare restano nella coda.
- Le caselle rovinate contano come usate.
- **«Questo foglio non è uscito»** (la stampante si è fermata prima): le sue etichette restano com'erano e le sue caselle non contano. Il foglio in mano diventa l'ultimo uscito; se non ne è uscito nessuno, non cambia.
- Se non ce n'è nemmeno una buona, il bottone dice «Nessuna è buona»: vale la stessa regola, senza niente da confermare.

### Annullare

«Annulla» riporta il lotto in attesa, con la coda e il foglio di prima. Si trova nel messaggio di conferma e, per l'ultima stampa soltanto, in «Stampe fatte». Non c'è più quando si crea un altro lotto.

### Ristampa un mobile (`05-ristampa.png`)

- **Mobile**, poi i **ripiani** («Tutti», oppure uno o più), poi **che cosa**: i libri, i ripiani, il mobile. I primi due sono spuntati.
- **«Continua»** apre la coda con quelle etichette sole, come oggi «Scelti da Libri»: «Libreria grande, ripiani 1 e 2 · 48», con ✕ per tornare. Ogni ripiano viene prima dei suoi libri.
- Si apre anche da Scaffali, dal pannello del mobile: «Etichette», col mobile già scelto.

### Stampe fatte (`06-stampe.png`)

- **Ogni riga:** quando, chi, quante (e quante da rifare), le caselle e il formato.
- **Il lotto in attesa** sta in cima, con «Rispondi».
- **Nel menu «···»:** «Apri il PDF di allora», per ogni stampa; «Annulla la conferma», solo per l'ultima e solo se nessun lotto aspetta.
- **«Ristampa questo lotto»** apre la coda con quelle etichette, nell'ordine di allora e **col posto di oggi**. I libri eliminati si saltano, e la pagina dice quanti.
- Si tengono le ultime 50. Le stampe fatte prima di questa versione non ci sono.
- **Vuota:** «Nessuna stampa finora», con «Qui trovi ogni PDF che crei, per ristamparlo se un foglio si rovina.»

### L'etichetta del mobile (`08-mobile-telefono.png`)

Il numero del mobile in grande, il nome, la stanza. Il codice è `SH:12`, senza ripiano. Sulla striscia: «12» e «Libreria grande · Soggiorno».

**Non entra nella coda da sola:** si chiede da «Ristampa un mobile». Altrimenti il giorno dell'aggiornamento ogni libreria si troverebbe un'etichetta da stampare per ogni mobile.

Sul telefono apre un foglio con numero, nome, stanza, ripiani e libri; «Apri il mobile»; e per chi può modificare «Riempi un ripiano», coi numeri dei ripiani. Mentre si riempie un ripiano, risponde come l'etichetta di un altro ripiano: «finisci prima questo».

### La finestra stretta (`07-finestra-stretta.png`)

Quando la barra è stretta, formato e «Anteprima» stanno su una riga e il misuratore va sotto, a tutta larghezza. Decide la larghezza della barra, non della finestra. La domanda fa lo stesso: testo sopra, risposte sotto. La scheda del primo uso resta raggiungibile scorrendo.

### Le parole del misuratore

- **Su più fogli:** «30–44 sul foglio iniziato, 1–8 su un foglio nuovo»; con più di due, «30–65 sul foglio iniziato, poi 3 fogli, l'ultimo fino alla 8». Senza foglio iniziato: «3 fogli nuovi, l'ultimo fino alla 8».
- **La legenda** torna ad avere i numeri e tace le voci a zero.
- **Senza niente di spuntato** dice solo «Nessuna etichetta scelta».

### Tastiera e lettori di schermo

- Il fuoco non finisce mai sotto la barra.
- Dopo il salvataggio il fuoco va alla domanda, che viene annunciata. Dopo la risposta torna alla lista.
- Ogni foglio disegnato è una fermata sola di Tab: frecce, Inizio e Fine per muoversi, Invio per scegliere. Oggi le frecce scelgono subito; con la scelta che si salva sarebbe una scrittura a ogni passo.
- Il segno del fuoco si distingue dal contorno di «Si comincia da qui» e da quello «da rifare», che non è solo un colore.
- Le righe degli spostati si leggono una volta.

### Rifiniture

- Le caselle libere si vedono sul foglio senza passarci sopra.
- «Si comincia da qui» non copre l'etichetta sotto, nella prima riga.
- Sul foglio 2 l'anteprima non parla della prima casella, e «Foglio 2 di 2» compare una volta.
- La scheda del primo uso conta anche le etichette dei ripiani.
- La calibrazione è larga come nel disegno, e la pagina di prova ha una scala in millimetri.
- «Ristampa l'etichetta» usa l'icona delle etichette.
- Il caricamento mostra la forma della lista; il movimento del misuratore rispetta il movimento ridotto; niente righe finali di una parola sola.
- Server vecchio: «Queste etichette chiedono un server più recente. Chi gestisce il server lo aggiorna da Bookeeper Admin.»

## Approcci

| | Come | Contro |
|---|---|---|
| **A. Il lotto sta nel server** (scelto) | Ogni PDF è un lotto con dentro ciò che è stampato. Domanda, annullamento, storico e ristampa sono la stessa cosa. | Tocca server e copie di sicurezza; finisce con un deploy. |
| B. Il lotto sta nel computer | Solo l'app per computer. | Niente foglio condiviso, già scelto dal proprietario. Lo storico si perde cambiando computer. |
| C. Dedurre dalle tabelle di oggi | Nessuna tabella nuova. | Tengono solo l'ultima stampa di ogni libro: niente storico, niente annullamento. |

## Come è fatto

### I dati

Una migrazione `0009_label_batches.sql`:

- **Il foglio iniziato:** per libreria e formato, la prossima casella, quando e chi.
- **Il lotto:** chi, quando, formato, prima casella, lingua, bordi, stato (in attesa o risposto), chi ha risposto e quando. Al massimo uno in attesa per libreria, garantito dal database.
- **Le voci del lotto**, in ordine: il libro, il ripiano o il mobile, con **tutto ciò che è stampato** (numero, titolo, codice, ripiano, nomi), com'è uscita (buona, da rifare, non uscita), e la registrazione che c'era prima, per annullare. Una voce sopravvive al libro eliminato.

Il backup comprende le tre tabelle. Un backup di prima si ripristina con le tabelle vuote.

### Le regole

- **Confermare** registra il posto **stampato**. Un libro spostato dopo il PDF finisce subito fra gli «Spostati».
- **Da rifare:** un'etichetta che risultava a posto perde la registrazione e torna nella coda, anche se sono tutte; una nuova o spostata resta dov'era.
- **Non uscita:** non cambia niente, nemmeno per una ristampa. L'etichetta del mobile non ha coda: si richiede.
- **Il foglio** avanza fino all'ultima casella usata sull'ultimo foglio uscito. Se qualcuno lo ha cambiato a mano dopo il PDF, vale la mano.
- **Rispondere due volte**, da due computer: il secondo riceve «Ha già risposto Paola» e la pagina si aggiorna.
- **Annullare la finestra di salvataggio** butta il lotto. I numeri d'inventario assegnati restano, come oggi.
- **Se il salvataggio fallisce o l'app si chiude**, il lotto resta in attesa: «Apri il PDF» lo recupera.

### L'API

Sotto `/api/v1/labels/`: leggere e cambiare i fogli; creare, elencare, rispondere, annullare e buttare un lotto; il suo PDF; le etichette di un mobile. `resolve` impara `SH:12`. Tutto chiede il ruolo di membro, tranne `resolve`. I dettagli sono nel contratto del piano.

`sheet` e `printed` restano: un'app non ancora aggiornata continua a stampare, senza lotti né foglio condiviso.

### Il passaggio

La prima volta, se il server non ha un foglio per un formato e il computer ne ricorda uno iniziato, lo passa al server. Se due computer ne ricordano due, vale il primo che apre la pagina.

## Scelte mie, da controllare

1. L'etichetta del mobile non entra nella coda da sola.
2. Un solo lotto in attesa per libreria.
3. Ristampare usa il posto di oggi; «Apri il PDF di allora» ridà il foglio com'era.
4. Si annulla solo l'ultima conferma.
5. I libri senza posto contano ancora nella barra laterale.
6. Cinquanta stampe nello storico.
7. «Non ancora» vale per quel computer; gli altri vedono ancora la domanda.
8. Con un server vecchio la pagina chiede di aggiornarlo, invece di funzionare a metà.

## Come si prova

- **Nucleo:** libro spostato fra PDF e conferma; da rifare su nuova, spostata e a posto; primo, ultimo e ogni foglio non uscito; annullare; due risposte insieme; due lotti insieme; libro e mobile eliminati; backup vecchio e nuovo.
- **App:** uscire e rientrare con la domanda aperta; annullare il salvataggio; un secondo computer; solo tastiera; 960×600 e 1280×800, chiaro e scuro, italiano e inglese.
- **Sulla carta:** il PDF riaperto è uguale al primo; il telefono legge `SH:12` nei tre formati.
- **Alla fine:** di nuovo la critica, da confrontare col 27/40.
