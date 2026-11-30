Leggi prima `docs/forge/fase-14/CONTRATTO.md` (§6.1, §6.3, §7, §9) e la specifica `docs/superpowers/specs/2026-11-30-bookeeper-admin-design.md` («Accesso», «Accesso (solo VPS)»).

# Admin: SSH, le chiavi e l'impronta della VPS

## Cosa fare

**`crates/bookeeper-admin-core/src/ssh.rs`,** come il §6.3, con `russh` 0.65 (la dipendenza c'è già).

- **`connect`:**
  - connessione TCP in 10 s, altrimenti `ssh_unreachable`;
  - **l'impronta** della chiave del server è SHA-256 in base64 senza `=`, col prefisso `SHA256:`, come `ssh-keygen -l`:
    - senza `known`: `ssh_host_key_unknown`, con l'impronta nel dettaglio, e la connessione si chiude;
    - con un `known` diverso: `ssh_host_key_changed`;
  - autenticazione con password o chiave; il rifiuto è `ssh_auth_refused`.
- **`SshHost` realizza `Host`:**
  - **`run`:** un canale `exec` per comando. La riga è `cmd.display()`, con `sudo -n ` davanti se serve. Lo stdin si manda e poi si chiude (EOF). Rispetta `cmd.timeout`.
  - **`run_streaming`:** passa lo stderr man mano.
  - **`write_file`:** il contenuto passa dallo standard input di `sh -c 'umask 077; mkdir -p "$(dirname "$1")"; cat > "$1"' sh <percorso>`, poi `chmod <modo> <percorso>`. Mai il contenuto negli argomenti.
  - **`read_file`:** `cat`; un file che manca è `None`.
- **`generate`:** ed25519, con il commento dato. L'impronta è nel formato sopra.
- **`load_private`:** OpenSSH, ed25519, rsa ed ecdsa. Una chiave cifrata senza frase, o con quella sbagliata, è `ssh_key_passphrase`. Un file che non è una chiave è `ssh_key_file_invalid`.
- **`install_public_key`** e **`remove_public_key`:** `~/.ssh` (700) e `authorized_keys` (600) dell'utente collegato. Una riga uguale non si aggiunge due volte; le altre righe restano.
- **`testing::TestServer`:** un server `russh::server` in processo, su `127.0.0.1` e una porta libera.
  - Ha una sua chiave ed25519, una password, e un `authorized_keys` in memoria, che la sua autenticazione rispetta.
  - Ha un piccolo file system in memoria, per `cat >`, `cat`, `chmod`, `mkdir -p`, `dirname`.
  - Ha una tabella di risposte per gli altri comandi, e `executed()`.
  - È nel crate, dietro `#[cfg(any(test, feature = "testing"))]`. La feature `testing` c'è già, e `apps/admin/src-tauri` la usa nei test.

**`apps/admin/src-tauri/src/hosts.rs`,** il ramo VPS di `HostPool::get`:
- la chiave dal portachiavi (`ssh-key`), l'impronta da `host_key`, `sudo` dal `Layout` (o dal controllo `id -u` / `sudo -n true` se il layout non c'è);
- tiene una connessione per server e la riapre una volta se è caduta;
- `drop_conn(id)` la chiude.

**`apps/admin/src-tauri/src/cmd/ssh.rs`:**
- **`ssh_public_key`:** crea la chiave del server se non c'è (portachiavi più `ssh_key` nel record), e ne restituisce la riga pubblica.
- **`vps_connect`:**
  - `password`: si collega con la password; con l'impronta già fidata, mette la chiave di questo computer (`install_public_key`); poi si ricollega con la chiave per provarla. La password si cancella alla fine del comando;
  - `thisKey`: si collega con la chiave;
  - `keyFile`: legge il file, lo carica con la frase, lo salva nel portachiavi al posto della chiave del server, e si collega;
  - un'impronta sconosciuta risponde `{ state: 'hostKey', fingerprint }`, non un errore;
  - alla fine controlla `id -u`, e con un utente non root `sudo -n true`: senza, `not_root`;
  - il passo `access` del record diventa fatto.
- **`vps_trust_host_key`:** salva `host_key` (impronta e data).
- **`access_info`.**
- **`ssh_rotate_key`:** passi `generate`, `addKey`, `testKey` (nuova connessione con la chiave nuova), `removeKey` (toglie la vecchia riga). Poi il portachiavi e il diario (`sshKeyRotated`). Se la prova fallisce, la vecchia chiave resta e quella nuova si toglie.
- **`ssh_reinstall_key`:** con la password, rimette la chiave di questo computer.
- **`ssh_use_key_file`.**

## Test

`crates/bookeeper-admin-core/tests/ssh.rs`, con `TestServer`:
- `connect_with_password_runs_a_command`;
- `first_connection_reports_the_host_key`;
- `a_changed_host_key_is_refused`;
- `wrong_password_is_auth_refused`;
- `key_auth_works_after_install_public_key`;
- `install_public_key_does_not_duplicate`;
- `remove_public_key_keeps_other_lines`;
- `write_file_goes_through_stdin` (contenuto e permessi giusti, e nessun comando eseguito contiene il contenuto);
- `sudo_prefixes_commands`;
- `generate_makes_an_ed25519_key_with_comment`;
- `load_private_with_passphrase`;
- `load_private_wrong_passphrase_is_reported`;
- `a_closed_port_is_unreachable`.

`apps/admin/src-tauri/tests/ssh_commands.rs`:
- `vps_connect_asks_for_the_host_key_then_installs_the_key`;
- `rotate_key_adds_tests_and_removes`;
- `rotate_key_keeps_the_old_key_when_the_test_fails`;
- `reinstall_key_with_password`;
- `access_info_reports_fingerprints`.

## Acceptance criteria

- `cargo test -p bookeeper-admin-core --test ssh` e `cargo test -p bookeeper-admin --test ssh_commands` passano.
- `cargo clippy -p bookeeper-admin-core -p bookeeper-admin --all-targets -- -D warnings` e `cargo fmt --check` passano.
- `cargo tree -p bookeeper-admin-core -i aws-lc-sys` non trova niente.
