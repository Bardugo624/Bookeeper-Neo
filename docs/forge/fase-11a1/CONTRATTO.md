# Contratto della fase 11A1 (versione 2.3.1)

Vale il contratto della 11A (`docs/forge/fase-11a/CONTRATTO.md`), in particolare «Stato delle fonti».

- **SBN:** se la risposta è un oggetto JSON con la chiave `error`, la fonte fallisce (`ProviderError`). Il messaggio contiene `error.msg`, se c'è. Lo stato è `error`, e il «non trovato» non si mette in memoria.
- **Library of Congress:** se la risposta SRU contiene `diagnostics` con almeno un `diagnostic`, la fonte fallisce. Il messaggio contiene `message`, se c'è.
- **Una risposta senza record** resta «nessun dato» per tutte e due: `briefRecords` vuoto o mancante senza `error`; `numberOfRecords` 0 senza diagnostica.
- **I nomi della Library of Congress:** `natural_name` toglie il punto finale dal nome. «Austen, Jane.» diventa «Jane Austen», «Smith, John.» diventa «John Smith». Le iniziali tengono il loro punto: «Banks, Iain M.» diventa «Iain M. Banks».
- **La nota del computer** «Dati trovati da: …» usa gli stessi nomi del riquadro «Fonti» (`books.lookup.sources.names.*`), mai l'id grezzo.
