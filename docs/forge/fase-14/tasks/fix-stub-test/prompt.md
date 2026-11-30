Leggi prima `docs/forge/fase-14/CONTRATTO.md` (§3).

# Admin: il test dei comandi non cerca più gli stub

## Cosa fare

In `apps/admin/src-tauri/tests/commands.rs`, il test `a_stub_answers_not_ready` è dell'impalcatura. Controllava che `server_restart` e il ramo VPS di `HostPool::get` rispondessero `not_ready`. Ora sono veri, e la verifica completa fallisce:

```
thread 'a_stub_answers_not_ready' panicked at apps/admin/src-tauri/tests/commands.rs:232:5:
  left: NotFound
 right: NotReady
```

- Togli `a_stub_answers_not_ready`.
- Al suo posto, `an_unknown_server_is_not_found`: `server_restart_impl` con un id che non esiste risponde `not_found`.
- Controlla che nessun altro test di questo file aspetti uno stub. Se ce n'è uno, aggiornalo allo stesso modo.
- Non toccare altri file.

## Test

Il file stesso.

## Acceptance criteria

- `cargo test -p bookeeper-admin --test commands` passa.
