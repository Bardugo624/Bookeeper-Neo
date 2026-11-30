Leggi prima `docs/forge/fase-14/CONTRATTO.md` (§6.5, §6.6, §7, §12) e la specifica `docs/superpowers/specs/2026-11-30-bookeeper-admin-design.md` («Aggiornamenti», «L'aggiornamento»).

# Admin: l'aggiornamento con la copia del database e il ritorno indietro

## Cosa fare

**`crates/bookeeper-admin-core/src/update.rs`:** `UpdateCtx` (i campi di `InstallCtx`), `run(ctx, version)` e `retry_rollback(ctx)`.

**Prima di cominciare:**
- serve un `Layout`, anche di un server collegato;
- la versione chiesta deve essere più nuova di quella che gira (`net.health` o `health_via`), altrimenti `update_older`;
- il manifest viene da `release::fetch_latest` del canale del server, e la versione deve essere quella.

**I passi** (`op: update`), ognuno scritto in `operation` nel record prima di farlo:
1. `download` e `verify`: `docker::download_image` in `D/images` (in casa nella cartella del server).
2. `load`: `docker::load_image`.
3. `snapshot`: `exec -T S bookeeper-server snapshot --to /data/snapshots/pre-<v>.sqlite --keep 3`.
4. `switch`: l'id dell'immagine di `R` (`docker image inspect`), che prende l'etichetta `bookeeper-server:previous`; poi `docker tag bookeeper-server:<v> R` e `up -d S`.
5. `health`: fino a `timeouts.health`, la risposta deve avere la versione `<v>`.

**Il nome della copia del database** è unico per ogni tentativo: `/data/snapshots/pre-<v>-<started_at>.sqlite`, con `started_at` di `operation` in forma compatta (`AAAAMMGGThhmmssZ`).
- Ogni volta che il passo `snapshot` comincia, anche ripreso, `started_at` si rinnova e si scrive nel record **prima** del comando: una copia vecchia o scritta a metà non si riusa mai.
- Il ritorno indietro ricava il nome dallo stesso `started_at`.
- Le copie vecchie le toglie `--keep 3`.

**Se `health` non arriva,** si torna indietro (`op: rollback`):
- `stop`: `stop S`;
- `restore`: `docker tag bookeeper-server:previous R`, poi `run --rm --no-deps -T S restore-snapshot --from /data/snapshots/pre-<v>.sqlite`;
- `restart`: `up -d S`;
- `health`: la versione di prima.
- L'esito è `{ ok: false, error: 'health_timeout', step: 'health', rolledBack: true }`.
- Nel record: `history` con `rolledBack`, il diario `rolledBack`, e `status.problems` aggiornato dal compito del controllo. Il `Probe` legge `rolled_back` dalla storia: (versione di prima, versione tentata, ora).

**Se il ritorno fallisce:**
- `{ ok: false, error, step, rolledBack: false }`;
- `operation` resta, con `op: rollback` e il passo;
- `retry_rollback` riprende da lì;
- il `Probe` vede `rollback_failed` dalla `operation` rimasta.

**Alla fine di un aggiornamento riuscito:**
- `history` con `ok` e i secondi, il diario `updated`, `operation = null`;
- la pulizia:
  - restano `D/images` con le ultime due immagini;
  - fra le etichette `bookeeper-server:<versione>` restano la nuova e quella di prima; le altre si tolgono con `docker image rm`, solo per `bookeeper-server`.

**Se Admin si chiude a metà:** alla riapertura, `run` con la stessa versione riprende dal passo scritto in `operation`.
- Dopo `switch`, prima controlla la salute: se risponde la versione nuova, finisce bene.
- Altrimenti torna indietro.

**`apps/admin/src-tauri/src/cmd/update.rs`:**
- `release_info`: la versione che gira, l'ultima del canale se è più nuova (con data e note), il canale;
- `update_run` e `rollback_retry`, dentro `OpGuard`;
- `update_history`: `history`, dalla più recente.

## Test

`crates/bookeeper-admin-core/tests/update.rs`, con `FakeHost`, `FakeNet` (salute in sequenza), `MemorySecrets`, uno `Store` temporaneo e tempi di pochi millisecondi:
- `update_runs_snapshot_switch_and_health` (comandi in ordine ed eventi);
- `an_older_version_is_update_older`;
- `a_health_timeout_rolls_back_and_restores_the_snapshot`;
- `a_failed_rollback_is_reported_and_retryable`;
- `retry_rollback_finishes_the_rollback`;
- `resume_after_switch_finishes_when_health_answers`;
- `resume_after_switch_rolls_back_when_health_does_not_answer`;
- `history_records_ok_and_rolled_back`;
- `cleanup_keeps_two_images_and_two_tags`;
- `an_adopted_layout_retags_its_image_ref` (`bookeeper-server:deploy`, servizio `bookeeper`);
- `sudo_layout_prefixes_every_command`.

`apps/admin/src-tauri/tests/update_commands.rs`:
- `release_info_reports_a_newer_version_only`;
- `update_run_is_busy_while_running`.

## Acceptance criteria

- `cargo test -p bookeeper-admin-core --test update` e `cargo test -p bookeeper-admin --test update_commands` passano.
- `cargo clippy -p bookeeper-admin-core -p bookeeper-admin --all-targets -- -D warnings` e `cargo fmt --check` passano.
