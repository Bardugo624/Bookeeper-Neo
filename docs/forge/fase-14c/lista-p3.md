# P3 rimasti dopo la 14B (per la prima build di correzioni dopo la 2.6.0)

La regola del proprietario: con soli P3, il lavoro va in una build di correzioni successiva. Questa lista aspetta quella build, insieme a `docs/forge/fase-13b/request.md`.

## Dai revisori della 14B

1. **`crates/bookeeper-admin-core/src/probe.rs:531`:** il controllo `"port 80"` cerca solo la sottostringa, quindi un errore su `port 8080` diventa `port80`. Serve un confine di parola.
2. **`crates/bookeeper-admin-core/src/redact.rs:65`:** con un valore fra virgolette, `Authorization: Bearer "tok"` lascia vedere il segreto. La parola dopo lo schema deve comprendere le virgolette.
3. **`crates/bookeeper-server/src/main.rs:14`:** il commento nuovo ripete quello della riga 12. Ne resta uno solo, che dice anche perché l'ordine è diverso dal contratto.
4. **`apps/admin/src/bridge/hooks.tsx:156`:** quando parte un'operazione diversa dopo che la prima è finita, i suoi «Dettagli tecnici» mostrano ancora le righe tardive della precedente.
5. **`apps/admin/src/kit/text.ts:47`:** una `reason` fuori dalle cinque del contratto mostra la chiave grezza. Serve la frase generica `text` come ripiego. La scelta può tornare in `OverviewArea.tsx`, l'unico chiamante.
6. **`apps/admin/src/server/areas/logs/LogsArea.tsx:133`:** con tutti e due i filtri premuti, premere «Caddy» lascia «Caddy» premuto e spegne «Server». Un filtro premuto si spegne quando lo premi.

Il settimo, l'import inutile in `InstallWizard.test.tsx`, è già sistemato.

## Dalla documentazione (`DESIGN.md`, «Bookeeper Admin», «Osservazioni»)

7. **Il monospazio** è scritto a mano in 10 regole. Serve un token `--bk-font-mono` in `packages/ui/src/tokens.css`.
8. **Corpi fuori dalla scala:** 13,5 px (24 usi), 12,5 px (12), 14,5 e 11,5 px. Vanno portati sulla scala fissa.
9. **Il respiro del pallino** dura 2,4 s scritti a mano: serve un token.
10. **Raggi scritti a mano:** 5 px sul segno della barra del titolo, 10 px sul riquadro dell'icona del primo avvio e sul conteggio della barra laterale.
11. **`QrCode.tsx`** ha `#ffffff` e `#1a1a1a` scritti a mano. Nell'invito, la cornice usa `--bk-on-primary` per il bianco, un token con un altro significato.
12. **`TechDetails`** sta su `--bk-surface`. Il contratto della direzione vuole i comandi e i log su `--bk-inset`.
