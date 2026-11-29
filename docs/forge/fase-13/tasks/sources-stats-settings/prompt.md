Leggi prima `docs/forge/fase-13/CONTRATTO.md`.

# Impostazioni: il rendimento delle fonti ISBN

## Cosa fare
Il punto «Impostazioni, «Fonti ISBN»» della sezione «Computer e telefono» del contratto: una sezione nuova in `sections/lookup/` (`section.tsx` e i suoi file), come le altre sezioni.
- I nomi delle fonti sono quelli di `books.lookup.sources.names.*`.
- La tabella usa i componenti del kit dell'app (`DataTable` o le righe di `SettingsBlock`), senza colori nuovi.
- Caricamento ed errore come nelle altre sezioni.

## Test
`sections/lookup/lookupStats.test.tsx`:
- `lists_each_source_with_found_and_average_time` («12 su 30», «0,8 s»);
- `a_paused_source_says_until_when`;
- `an_unconfigured_source_says_key_to_configure`;
- `a_source_never_called_shows_a_dash`.

I test delle sezioni che contano o elencano le sezioni si aggiornano.

## Acceptance criteria
- `npm test -w @bookeeper/desktop -- src/modules/settings` e `npm test -w @bookeeper/i18n` passano.
- `npm run typecheck -w @bookeeper/desktop` passa.
