# Richiesta

Il proprietario, sulle idee per migliorare la ricerca ISBN: «Mi convince, genera task per tutti i suggerimenti e avvia (includi anche gli utili ma dopo) e cerca di capire perché SBN non va e sistemalo in ogni modo».

## Perché SBN non andava
Il 28 novembre, di sera, il catalogo SBN rispondeva a ogni ricerca con HTTP 200 e un errore del suo motore (`SolrServerException: Error executing query`). Il 29 novembre risponde di nuovo. Era un guasto loro, passeggero. Da noi restano tre debolezze:
- una sola prova, senza riprovare;
- nessun modo di completare più tardi un libro entrato mentre SBN era giù;
- una sola strada. Le altre non servono: l'SRU di SBN dà 404, la pagina del catalogo è disegnata da JavaScript e Z39.50 non passa per HTTP.

## Cosa entra (versione 2.5.0)
1. Completare più tardi i libri entrati mentre una fonte non rispondeva.
2. Le fonti scelte dal prefisso dell'ISBN, con tre biblioteche nazionali nuove: DNB (Germania), BnF (Francia) e BNE (Spagna). Gli indirizzi sono provati il 29 novembre; le risposte vere sono in `crates/bookeeper-core/tests/fixtures/{dnb,bnf,bne,sbn}/`.
3. I campi uniti per qualità, con la provenienza e le versioni alternative.
4. SBN più solido: riprova, e la scheda completa per pagine, lingua, collana e classificazione.
5. Il primo risultato subito: il riquadro «Fonti» si riempie man mano.
6. Una fonte che fallisce di continuo si salta per qualche minuto.
7. Quando le fonti discordano, si sceglie.
8. Soggetti e classificazione per proporre tag e genere.
9. Il rendimento delle fonti in Impostazioni.
