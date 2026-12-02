#!/usr/bin/env bash
# Executed on the VPS by .github/workflows/vps-ops.yml. Empties the library «Ufficio», as its owner asked,
# after a consistent copy of the database. The other libraries are not touched.
set -euo pipefail
stamp=$(date -u +%Y%m%dT%H%M%SZ)
copy="/data/pre-pulizia-ufficio-$stamp.sqlite"
docker exec bookeeper bookeeper-server snapshot --to "$copy" >/dev/null
echo "copy: $copy"
vol=$(docker inspect -f '{{range .Mounts}}{{if eq .Destination "/data"}}{{.Source}}{{end}}{{end}}' bookeeper)
[ -n "$vol" ] && [ -f "$vol/bookeeper.sqlite" ] || { echo "data folder not found: nothing changed"; exit 1; }
python3 - "$vol" <<'PY'
# Removes every book of the library «Ufficio», as the server's batch delete does: index row, book
# (the rest goes by cascade), one audit line, then the cover files. Anything unexpected: nothing changes.
import glob, json, os, sqlite3, sys, time

data = sys.argv[1]
db = sqlite3.connect(os.path.join(data, "bookeeper.sqlite"), timeout=30, isolation_level=None)
print("sqlite", sqlite3.sqlite_version)
if tuple(int(x) for x in sqlite3.sqlite_version.split(".")) < (3, 43, 0):
    sys.exit("sqlite too old for the contentless index: nothing changed")
db.execute("PRAGMA foreign_keys = ON")
libs = db.execute("SELECT id FROM libraries WHERE name = 'Ufficio'").fetchall()
if len(libs) != 1:
    sys.exit(f"libraries named Ufficio: {len(libs)}: nothing changed")
lib = libs[0][0]
db.execute("BEGIN IMMEDIATE")
try:
    rows = db.execute("SELECT rowid, id FROM books WHERE library_id = ?", (lib,)).fetchall()
    files = db.execute(
        "SELECT COUNT(*) FROM book_files WHERE book_id IN (SELECT id FROM books WHERE library_id = ?)", (lib,)
    ).fetchone()[0]
    if files:
        raise SystemExit(f"{files} e-book files in Ufficio: nothing changed")
    others = lambda: db.execute("SELECT COUNT(*) FROM books WHERE library_id <> ?", (lib,)).fetchone()[0]
    before = others()
    for rowid, _ in rows:
        db.execute("DELETE FROM books_fts WHERE rowid = ?", (rowid,))
        db.execute("DELETE FROM books WHERE rowid = ?", (rowid,))
    db.execute(
        "INSERT INTO audit_log (library_id, user_id, device_id, action, entity_type, entity_id, detail_json, ip, at)"
        " VALUES (?, NULL, NULL, 'library.cleanup', 'library', ?, ?, NULL, ?)",
        (lib, lib, json.dumps({"deleted": len(rows), "by": "maintenance"}), int(time.time())),
    )
    left = db.execute("SELECT COUNT(*) FROM books WHERE library_id = ?", (lib,)).fetchone()[0]
    if left != 0 or others() != before:
        raise SystemExit("unexpected counts: nothing changed")
    db.execute("COMMIT")
except BaseException:
    db.execute("ROLLBACK")
    raise
print("deleted:", len(rows), "left in Ufficio:", left, "books in the other libraries:", before)
removed = 0
for _, book_id in rows:
    for f in glob.glob(os.path.join(data, "covers", glob.escape(book_id) + "*")):
        os.remove(f)
        removed += 1
print("cover files removed:", removed)
PY
curl -fsS -o /dev/null -w 'health: %{http_code}\n' http://127.0.0.1:7842/api/v1/health
