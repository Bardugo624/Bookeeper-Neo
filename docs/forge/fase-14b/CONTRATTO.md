# Contratto della fase 14B

Vale `docs/forge/fase-14/CONTRATTO.md`. Qui ci sono solo le decisioni nuove. Le misure vengono dagli schizzi in `docs/superpowers/specs/2026-11-30-bookeeper-admin/`; ogni schizzo ha il suo HTML con `kit.css`, da cui si leggono i valori.

## La finestra dentro un server (`fix-server-view`)

- In `/server/*` il guscio non disegna la barra del titolo su tutta la larghezza.
  - La barra laterale (`--bk-chrome`) sale fino in cima.
  - La colonna del contenuto ha la sua barra di 36 px, trasparente su `--bk-bg`, con i soli comandi della finestra, e si trascina.
  - È come l'app per computer: `apps/desktop/src/shell/Shell.tsx` e `TitleBar.module.css`.
- «Impostazioni» (quelle di Admin) compare solo fuori dai server. Dentro c'è «Impostazioni del server», nella barra laterale.
- Il titolo dell'area parte a 60 px dal bordo alto della finestra, come in `08-panoramica.png`.

## Il kit (`fix-kit`)

- **`PageTitle`:** le azioni a destra si allineano al fondo del blocco del titolo (`align-items: flex-end`), come `apps/desktop/src/kit/PageHeader.module.css`.
- **`CopyField`:**
  - il valore sta su una riga, tagliato con i puntini (`white-space: nowrap; overflow: hidden; text-overflow: ellipsis`);
  - il valore intero sta nell'attributo `title` e in «Copia»;
  - il campo è su `--bk-inset`, con bordo `--bk-border-strong`;
  - «Copia» (icona e parola) sta dentro il campo, a destra, come bottone `ghost` piccolo;
  - con `size: 'lg'` il valore è a 16 px, spaziato. Le props non cambiano.
- **`StepList`:** come i passi di `05-installazione.png`.
  - Ogni riga ha il filetto sopra, tranne la prima.
  - Il testo è a sinistra; `detail` è il fatto a destra (13 px, `--bk-text-muted`, cifre tabellari): «/opt/bookeeper», «31 di 41 MB».
  - La `FillBar` del passo in corso sta su una riga sua, sotto, allineata al testo.
  - Le props non cambiano: cambia solo dove va `detail`.

## La frase del certificato (`p3-core`, `fix-server-view`)

- **Nel nucleo:** il problema `certExpiring` ha due parametri, `days` e `reason`.
- **I valori di `reason`:**
  - `port80`: l'ultimo errore ACME di Caddy parla della porta 80, di `connection refused`, di `timeout during connect` o della sfida `http-01`;
  - `dns`: `NXDOMAIN`, `no such host` o `DNS problem`;
  - `other`: un altro errore ACME;
  - `renewing`: nessun errore, e il Caddy è di Admin;
  - `external`: il certificato non è di Admin.
- **Le frasi** (`admin.json`; `en` con lo stesso senso):
  - titolo: «Il certificato HTTPS scade fra {days} giorni»; con 1, «fra 1 giorno»;
  - `port80`: «Caddy prova a rinnovarlo, ma Let’s Encrypt non raggiunge la VPS sulla porta 80.»;
  - `dns`: «Caddy prova a rinnovarlo, ma il dominio non porta più a questa VPS.»;
  - `other`: «Caddy prova a rinnovarlo e non ci riesce. Il motivo è in Dominio e HTTPS.»;
  - `renewing`: «Caddy lo rinnova da solo nei prossimi giorni. Se non succede, te lo dico qui.»;
  - `external`: «Lo rinnova il server web che gestisce il dominio, non Bookeeper Admin.»

## Parole comuni

- **Il ruolo `admin`** si chiama «Admin», in italiano e in inglese, come nell'app per computer (`packages/i18n/src/locales/it/people.json`).
- **I tempi relativi** usano `Intl.RelativeTimeFormat(locale, { numeric: 'auto' })`: «oggi», «ieri», «fra 2 giorni».
- **Le citazioni dentro le frasi** usano «» in italiano e “” in inglese.
- **Le date nei fatti** sono minuscole: «valido fino al 6 dicembre».
