---
version: 1
slug: "src-main-tsx"
primary_target: "src/main.tsx"
related_targets: []
---

# Bookeeper Admin

Modalità: **Operate**. Una nuova app Tauri, `apps/admin`, che installa i server Bookeeper e li tiene in ordine: su questo computer con Docker, o su una VPS con SSH e l'API del server. La specifica è in `docs/superpowers/specs/2026-11-30-bookeeper-admin-design.md`, gli stati disegnati in `docs/superpowers/specs/2026-11-30-bookeeper-admin/`.

- **Chi:** chi prepara e tiene acceso un server Bookeeper, in casa o su una VPS. A volte è esperto, spesso no.
- **Compito:** installare un server senza comandi; capire in cinque secondi come sta ogni server; aggiornarlo con un tasto, con il ritorno indietro se va male; gestire persone e inviti, chiavi delle fonti, dominio e accesso.
- **Vincoli:** il mondo visivo è quello dell'app (`DESIGN.md`), senza colori nuovi; il rosso solo nelle conferme; italiano e inglese; tema chiaro e scuro; WCAG 2.2 AA; finestra da 1120×720 fino a 880×600; i segreti stanno nel portachiavi del sistema; Admin tocca solo le risorse di Bookeeper.
- **Momento da ricordare:** la scheda del server che lavora. Mentre si aggiorna, la frase cambia a ogni passo e la barra si riempie; alla fine la versione cambia sotto gli occhi.

## Direction contract

THESIS: Bookeeper Admin è l'elenco dei tuoi server: ogni scheda dice in una frase come sta il server e porta l'azione che serve. Rifiuta il pannello di controllo tecnico (terminale aperto, grafici della CPU, menu di servizi) e la guida «copia questo comando».

OWN-WORLD: Il mondo dell'app, senza colori nuovi. Barra laterale e barra del titolo su `--bk-chrome`; schede su `--bk-surface` con filetto `--bk-border` e `--bk-shadow-1`. Il pallino: `--bk-ok` va, `--bk-warn` chiede attenzione, `--bk-accent-control` con l'alone `--bk-accent-surface-strong` lavora, vuoto se non si sa. Nomi dei server e titoli in Lora, fatti in Inter a cifre tabellari, comandi e log in monospazio su `--bk-inset`, solo dentro «Dettagli tecnici». Controlli del kit: `Button`, `IconButton`, `Field`, `Input`, `Tag`, `FillBar`, `EmptyState`, `Dialog`, `Menu`, `Select`, `Tooltip`, `Toast`, `DangerZone`; icone Lucide a 1,75.

STORY: Chi apre vede i suoi server. Una scheda ambra dice cosa non va e ha il bottone per sistemarlo; una verde con la versione nuova ha «Aggiorna». «Aggiungi un server» chiede dove, controlla Docker, porte e spazio, chiede il dominio (Caddy di serie) o usa l'indirizzo di casa, installa l'immagine presa da neokeeper.dev, prepara il primo invito, quello del proprietario, e chiede la chiave di Google Books. Dentro un server ci sono Panoramica, Aggiornamenti, Persone e inviti, Chiavi delle fonti, Dominio e HTTPS, Accesso e Log. Ogni azione racconta i suoi passi a frasi; «Dettagli tecnici» mostra i comandi e il loro esito.

FIRST VIEWPORT: Finestra 1120×720 senza cornice. Barra del titolo di 36 px: segno e «Bookeeper Admin» (Lora 15) a sinistra; «Impostazioni» e i comandi della finestra a destra. Colonna centrale di 960 px. «I tuoi server» (Lora 28), sotto «2 server · uno ha un aggiornamento» (13 px, `--bk-text-faint`). Griglia di schede da almeno 300 px, tre per riga: pallino, nome (Lora 18), dove sta, la frase dello stato (13,5 px, 500), quattro fatti (Versione, Indirizzo o HTTPS, Disco, Chiavi) e in fondo l'azione della scheda, primaria solo dove serve. L'ultima casella è tratteggiata: «Aggiungi un server».

FORM: «B · I tuoi server», scelta dal proprietario fra tre strutture: il registro del server, i tuoi server, stato e dettagli. Posizione nella lista: 7. seed: seed:43614968e3eb43ce.

SIGNATURE: La scheda che lavora. Durante un'installazione o un aggiornamento il pallino prende l'alone, la frase del passo cambia in dissolvenza (`--bk-dur` `--bk-ease`) e la `FillBar` avanza; si può entrare in un altro server e tornare. Alla fine i fatti cambiano in dissolvenza e il pallino torna verde, oppure ambra con «Sono tornato alla 2.5.0». «Dettagli tecnici» compare in dissolvenza con un piccolo `translateY`: solo `transform` e `opacity`. Con il movimento ridotto ogni cambio è immediato.

FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance
