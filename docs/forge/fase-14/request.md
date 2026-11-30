# Richiesta

Il proprietario: «Ora dobbiamo creare una nuova utility /impeccable stesso stile UI/UX e stessa stack (Tauri). Lo scopo è una semplice da usare ma potente e completa Dashboard/admin tool, per semplificare e migliorare l'esperienza di setup e gestione di un server bookeeper/neokeeper sulla propria macchina (essa sia in locale o VPS).»

Dopo un giro di domande ha confermato il brief, con tre aggiunte: «il sistema di gestione persone e inviti (compreso il primo invito master alla creazione) deve essere incluso nella prima release / Caddy è privilegiato come setup, normalmente si sceglie quello (opt out) / Immagine server arriva direttamente dal nostro sito .dev».

## Cosa entra (versione 2.6.0)

La specifica è `docs/superpowers/specs/2026-11-30-bookeeper-admin-design.md`. Gli stati disegnati sono in `docs/superpowers/specs/2026-11-30-bookeeper-admin/`. Il brief della superficie, col contratto della direzione, è `apps/admin/.impeccable/surfaces/src-main-tsx.md`.

1. Una nuova app Tauri, `apps/admin` («Bookeeper Admin»), con il nucleo in `crates/bookeeper-admin-core`.
2. L'installazione guidata, in casa con Docker o su una VPS con SSH. Caddy è la scelta di serie.
3. Lo stato di ogni server, gli aggiornamenti con la copia del database e il ritorno indietro, i log.
4. Persone e inviti, con il primo invito del proprietario.
5. Le chiavi delle fonti, dominio e HTTPS, l'accesso SSH.
6. Il server: tre comandi nuovi (`snapshot`, `restore-snapshot`, `check-source`).
7. Il rilascio: l'immagine del server firmata su `updates.neokeeper.dev`, e Admin costruito e aggiornato come l'app.
8. Il telefono crea la libreria dal primo invito. Il computer accetta il link intero.
