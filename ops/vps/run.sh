#!/usr/bin/env bash
# Executed on the VPS by .github/workflows/vps-ops.yml. Read-only: counts what the library «Ufficio» holds.
set -euo pipefail
snap=/tmp/bk-check-$$.sqlite
docker exec bookeeper bookeeper-server snapshot --to "$snap" >/dev/null
docker cp "bookeeper:$snap" "$snap" >/dev/null
python3 - "$snap" <<'PY'
import sqlite3, sys
db = sqlite3.connect(f"file:{sys.argv[1]}?mode=ro", uri=True)
q = lambda sql, *a: db.execute(sql, a).fetchone()[0]
print("libraries:", q("SELECT COUNT(*) FROM libraries"))
rows = db.execute("SELECT id FROM libraries WHERE name = 'Ufficio'").fetchall()
print("libraries named Ufficio:", len(rows))
for (lib,) in rows:
    print("  books:", q("SELECT COUNT(*) FROM books WHERE library_id = ?", lib))
    print("  books with 'Categoria:' notes:", q("SELECT COUNT(*) FROM books WHERE library_id = ? AND notes LIKE 'Categoria:%'", lib))
    print("  users:", q("SELECT COUNT(*) FROM users WHERE library_id = ?", lib))
    for t in ("tags", "shelves", "loans"):
        try:
            print(f"  {t}:", q(f"SELECT COUNT(*) FROM {t} WHERE library_id = ?", lib))
        except sqlite3.Error as e:
            print(f"  {t}: n/a ({e.__class__.__name__})")
others = q("SELECT COUNT(*) FROM books WHERE library_id NOT IN (SELECT id FROM libraries WHERE name = 'Ufficio')")
print("books in the other libraries:", others)
PY
rm -f "$snap"
