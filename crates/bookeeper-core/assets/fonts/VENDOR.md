# Inter 4.1

Copia **non modificata** dei tre pesi statici di [Inter](https://github.com/rsms/inter) (SIL Open Font License 1.1), usati dal nucleo per le etichette in PDF (`src/labels.rs`). Il PDF li incorpora ridotti ai caratteri usati.

- **Versione:** 4.1.
- **Presa il:** 28 novembre 2026, da `https://github.com/rsms/inter/releases/download/v4.1/Inter-4.1.zip` (SHA-256 `9883fdd4a49d4fb66bd8177ba6625ef9a64aa45899767dde3d36aa425756b11e`), cartella `extras/ttf/`.
- **Licenza:** `OFL.txt` è il `LICENSE.txt` dello stesso archivio.

| File | SHA-256 |
|---|---|
| `Inter-Regular.ttf` | `40d692fce188e4471e2b3cba937be967878f631ad3ebbbdcd587687c7ebe0c82` |
| `Inter-SemiBold.ttf` | `78a843fade9d4612a5567302fb595b56976eb5fcebf4fea5a5912d638bafcde3` |
| `Inter-Bold.ttf` | `288316099b1e0a47a4716d159098005eef7c0066921f34e3200393dbdb01947f` |
| `OFL.txt` | `262481e844521b326f5ecd053e59b98c8b2da78c8ee1bdbb6e8174305e54935a` |

## Come aggiornare

1. Scarica l'archivio della nuova versione dalle release di rsms/inter e prendi gli stessi tre file da `extras/ttf/`, senza toccarli.
2. Aggiorna la versione, gli SHA-256 di questa tabella e `OFL.txt`.
3. `cargo test -p bookeeper-core --test labels_render` controlla che i file corrispondano alla tabella.
