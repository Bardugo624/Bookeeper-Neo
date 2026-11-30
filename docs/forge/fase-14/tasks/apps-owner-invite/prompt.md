Leggi prima `docs/forge/fase-14/CONTRATTO.md` (§14) e la specifica `docs/superpowers/specs/2026-11-30-bookeeper-admin-design.md` («Il primo invito», «Le app accettano il primo invito»). Il modello è il modulo `apps/mobile/src/modules/pair/` (`LinkPage.tsx`, `usePairing.ts`, `AlreadyPaired.tsx`, `routes.tsx`).

# Telefono e computer: la libreria nasce dal primo invito

## Cosa fare

### Telefono: `apps/mobile/src/modules/setup/`

Un modulo nuovo, raccolto da solo (`routes.tsx` con `public: [{ path: '/setup', element: <SetupRoute /> }]`).

- **`SetupRoute`:**
  - legge `code` dalla query;
  - senza codice, una pagina che spiega che serve il link del primo invito;
  - con una sessione già aperta, come `AlreadyPaired`: questo telefono è già collegato a una libreria.
- **`SetupPage`,** nel guscio `Screen` del telefono:
  - il titolo «Crea la tua libreria»;
  - la frase «Diventi il proprietario: potrai invitare gli altri.»;
  - il codice mascherato, `K7Q2-••••-••••`;
  - i campi: nome della libreria, il tuo nome, email, password, «Ripeti la password»;
  - il bottone «Crea la libreria», con `loading`.
  - **I limiti** di `apps/desktop/src/modules/welcome/validate.ts`: nomi fino a 80 caratteri, password da 8 a 256, email con la stessa regola. Gli errori stanno sotto i campi.
- **`useSetup`:**
  1. `client.setupStatus()`: con `needs_setup` falso, «Questa libreria esiste già. Chiedi un invito a chi la gestisce.»;
  2. `client.setup({ setup_code, library_name, display_name, email, password, device_name: platform.deviceName(), device_kind: 'mobile' })`;
  3. la sessione come in `usePairing` (`signIn`), poi `AFTER_PAIR`.
  - Gli errori: `setup_code_invalid`, 429 e la rete, con le frasi del §14 e di `apiErrorMessage`.
- **Copia** in `msetup.json` (it, en), con gli apostrofi tipografici.
- **`apps/mobile/src/app/SessionGate.tsx`:** oggi una sessione aperta salta ogni rotta pubblica tranne `/pair?code=…`. Anche `/setup` resta raggiungibile con una sessione, perché la pagina possa dire che il telefono è già collegato. Il test va in `apps/mobile/src/app/app.test.tsx`.

### Computer

**`apps/desktop/src/modules/welcome/setupLink.ts`:** `parseSetupLink(text) -> { address: string; code: string } | null`.
- Accetta `https://…/#/setup?code=XXXX-XXXX-XXXX`, con o senza la barra prima del `#`, e con spazi intorno.
- L'indirizzo è l'origine (`https://host[:porta]`).

**In `useCreateOnServer` / `CreateServerCard`:** quando il campo dell'indirizzo riceve un link così (scritto o incollato), l'indirizzo diventa l'origine e il codice di setup si riempie da solo. Il resto del modulo non cambia.

## Test

- `apps/mobile/src/modules/setup/Setup.test.tsx`:
  - `without_code_explains`;
  - `masks_the_code`;
  - `validates_the_fields`;
  - `an_existing_library_is_explained`;
  - `creates_the_library_and_signs_in`;
  - `an_invalid_code_is_explained`;
  - `an_open_session_shows_already_paired`.
- `apps/desktop/src/modules/welcome/setupLink.test.ts`:
  - `parses_the_link`;
  - `accepts_a_port_and_spaces`;
  - `rejects_other_links`.
- In `welcome.test.tsx`: `pasting_the_owner_link_fills_address_and_code`.

## Acceptance criteria

- `npm test -w @bookeeper/mobile` e `npm test -w @bookeeper/desktop` passano.
- `npm run typecheck -w @bookeeper/mobile -w @bookeeper/desktop` passa.
- `npm test -w @bookeeper/i18n` passa.
