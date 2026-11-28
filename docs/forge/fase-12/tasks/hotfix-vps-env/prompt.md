Leggi prima `docs/forge/fase-12/CONTRATTO.md`.

# VPS: la chiave di Google mai leggibile, neanche per un momento

## File
`.github/workflows/vps-deploy.yml` e `scripts/workflows.test.mjs`.

## Cosa fare
- Il passo «Deploy the server» scrive `/opt/bookeeper/.env` come dice il contratto («VPS, il file `.env`»).
- La chiave non compare mai in una riga di comando né nel registro.
- Non cambia nient'altro del flusso di lavoro, né `ops/vps/`.

## Test
`scripts/workflows.test.mjs`:
- `the_env_file_is_written_through_a_private_temporary_file` (il comando ssh usa `mktemp` nella cartella di `/opt/bookeeper` e `mv -f`);
- i test di oggi su `vps-deploy.yml` passano.

## Acceptance criteria
- `npm run test:scripts` passa.
