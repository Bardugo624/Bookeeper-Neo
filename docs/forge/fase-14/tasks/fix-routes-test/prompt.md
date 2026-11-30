Leggi prima `docs/forge/fase-14/CONTRATTO.md` (§13).

# Admin: il test delle rotte segue le aree vere

## Cosa fare

`apps/admin/src/app/App.test.tsx` è stato scritto quando l'area delle persone era ancora uno stub. Dopo l'unione dei compiti, la verifica completa fallisce su un caso solo:

```
FAIL  src/app/App.test.tsx > routes > /server/x/people shows its area inside the server layout
TestingLibraryElementError: Unable to find role="heading" and name "Persone"
```

L'area vera (`src/server/areas/people/PeopleArea.tsx`) ha il titolo `apeople.people.title`, «Persone e inviti».

- Nella tabella `AREAS`, il titolo atteso per `/server/x/people` diventa «Persone e inviti».
- Controlla che anche gli altri titoli della tabella siano quelli delle aree vere, letti dalle chiavi i18n che le aree usano. Oggi passano; cambiali solo se non coincidono.
- Non toccare altro: è un test, e le aree sono giuste.

## Test

Il file stesso.

## Acceptance criteria

- `npx vitest run src/app` in `apps/admin` passa.
- `npm test -w @bookeeper/admin` passa.
