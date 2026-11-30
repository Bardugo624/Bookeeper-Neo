Leggi prima `docs/forge/fase-14/CONTRATTO.md` (§11) e la specifica `docs/superpowers/specs/2026-11-30-bookeeper-admin-design.md` («L'immagine del server sul sito», «Rilascio e aggiornamenti di Admin»). Studia `.github/workflows/release.yml` (lavori `check`, `docker`, `desktop`, `release`, `publish-updates`), `scripts/updates-r2.mjs`, `scripts/r2/*.mjs`, `scripts/update-manifest.mjs` e `scripts/workflows.test.mjs`.

# Rilascio: l'immagine del server firmata sul sito e Bookeeper Admin

## Cosa fare

Il repository è pubblico: nessun passo stampa un segreto o lo mette in un argomento.

### L'immagine del server

- **`scripts/server-manifest.mjs`:**
  - `buildServerManifest({ dir, version, notes, now })` e la riga di comando `--dir --version --notes-file --out`;
  - il manifest del §11, con `CADDY_IMAGE = "caddy:2-alpine"`, e dimensione e SHA-256 di ogni `bookeeper-server-<v>-linux-<arch>.tar.gz` della cartella;
  - un'immagine che manca è un errore: servono amd64 e arm64.
- **Il lavoro `docker`, dopo «Image reports the version»:**
  - esporta le due architetture con `docker buildx build --platform linux/<arch> --output type=docker,dest=… -t bookeeper-server:${VERSION}` dallo stesso contesto, poi `gzip -9`;
  - controlla che `docker load` dell'amd64 dia `bookeeper-server:${VERSION}`;
  - scrive il manifest con le note del CHANGELOG (`scripts/release-notes.mjs`);
  - lo firma come dice il §11, solo se `TAURI_SIGNING_PRIVATE_KEY` c'è (le variabili nell'`env` del passo, dai segreti; nessun `echo`);
  - carica l'artefatto `server-images` (immagini, manifest, `.sig`) solo con la firma. Senza: `::warning::` e niente artefatto.
  - Servono `actions/setup-node` e il checkout (c'è già).
- **`publish-updates`:**
  - scarica `server-images` in `server-images/`, se c'è (`continue-on-error` o un controllo prima);
  - con R2 pronto, esegue `node scripts/updates-r2.mjs publish-server --version "$VERSION" --dir server-images --base "$UPDATES_BASE"`;
  - niente copia sulla VPS.
- **`scripts/r2/commands.mjs`:** `publishServer({ bucket, base, version, dir, log })`, come il §11.
  - Il puntatore si sposta con la stessa regola «il più nuovo vince» (`shouldReplace`) e gli stessi canali (`manifestChannels`).
  - La pulizia guarda solo `server/<v>/`, con `versionsToKeep`.
- **`scripts/r2/plan.mjs`:** `cacheControl` dà `no-cache` a `server/stable.json` e `server/beta.json`; `server-manifest.json` resta immutabile.
- **`scripts/updates-r2.mjs`:** il comando `publish-server` nello `SPEC`, nella guida in cima e con `--dry-run`.

### Bookeeper Admin

- **Nel lavoro `desktop`, dopo «Collect»:** «Build Bookeeper Admin» e «Collect Bookeeper Admin».
  - Si costruisce come l'app: con la chiave pubblica nella configurazione quando ci sono chiave e segreto, altrimenti con `createUpdaterArtifacts: false`. Niente sfondo del DMG; sul Mac, un nuovo tentativo come per l'app.
  - **Collect Bookeeper Admin:**
    - cerca nel `bundle` di `apps/admin/src-tauri` (o in `target/<TARGET>/release/bundle`);
    - copia installer e artefatti di aggiornamento in `out/admin-installers` e `out/admin-updates`;
    - toglie lo spazio dei nomi di Tauri: `Bookeeper Admin_…` diventa `Bookeeper-Admin_…`, anche per i `.sig`;
    - l'archivio del Mac prende l'architettura nel nome, come l'app.
  - Gli artefatti sono `admin-installers-${{ matrix.name }}` e `admin-updates-${{ matrix.name }}`.
- **`release`:** scarica `admin-installers-*` in `dist`; `SHA256SUMS` e i file della release comprendono `Bookeeper-Admin_*`.
- **`publish-updates`:**
  - scarica `admin-updates-*` e `admin-installers-*` in `admin-updates/` e `admin-installers/`;
  - pubblica con `publish --base "$UPDATES_BASE/admin"`, solo se `admin-updates` ha dei `.sig`;
  - le cartelle di Admin non vanno mai nei passi della VPS.
- **`check`:** confronta anche `apps/admin/package.json` con la versione del workspace, come per Setup.

### CI e versioni

- **`ci.yml`,** nel lavoro Windows (`desktop-build`):
  - `npm run build -w @bookeeper/admin`;
  - `cargo clippy -p bookeeper-admin-core -p bookeeper-admin --all-targets -- -D warnings`;
  - `cargo test -p bookeeper-admin-core`.
- **`scripts/bk/version.mjs`** (`PKGS`) e **`scripts/bk/commands/_testkit.mjs`** (`VERSION_FILES`): `apps/admin`. Aggiorna i test di `version.test.mjs` che contano i file.

## Test

- `scripts/server-manifest.test.mjs`:
  - `builds the manifest with size and sha256`;
  - `fails without both architectures`;
  - `uses the caddy image constant`.
- `scripts/r2/plan.test.mjs`: `server pointers are not cached`.
- `scripts/updates-r2.test.mjs`, sul secchio finto (`fake-aws.mjs`):
  - `publish-server uploads files and moves the pointers`;
  - `publish-server keeps a newer pointer`;
  - `publish-server cleanup keeps three versions and the pointed ones`;
  - `publish with an admin base writes under admin/`.
- `scripts/workflows.test.mjs`:
  - il lavoro `docker` esporta, firma senza stampare la chiave, e carica `server-images` solo con la firma;
  - `desktop` costruisce Admin e carica `admin-installers-*` e `admin-updates-*`;
  - `publish-updates` chiama `publish-server` e la `publish` di Admin, e non manda niente di Admin o dell'immagine alla VPS;
  - `release` firma i checksum anche di Admin;
  - `check` confronta `apps/admin`;
  - nessun passo nuovo fa `echo` di `TAURI_SIGNING_PRIVATE_KEY`.

## Acceptance criteria

- `npm run test:scripts` passa.
- `actionlint` non c'è nel container: niente `${{ }}` dentro `run:` dove serve una variabile d'ambiente, come nel resto del file.
- `git diff` non mostra segreti o valori nuovi di variabili.
