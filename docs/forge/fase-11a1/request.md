# Richiesta

Dalla revisione del riquadro «Fonti» sulla 11A integrata. Il 28 novembre il catalogo SBN risponde a ogni ricerca con HTTP 200 e `{"error":{"code":0,"msg":"org.apache.solr.client.solrj.SolrServerException: Error executing query"}}`. La fonte SBN lo prende per «nessun dato»: il riquadro mostra «Nessun dato» invece di «Errore», e il «non trovato» si mette in memoria anche se SBN non ha risposto davvero. La Library of Congress ha lo stesso difetto con le risposte SRU che portano `diagnostics`.

Nello stesso file della Library of Congress c'è un P3 della 11A: «Austen, Jane.» diventa «Jane. Austen».

Va corretto prima della release 2.3.1.
