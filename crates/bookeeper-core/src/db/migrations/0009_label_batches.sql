-- Label batches: each PDF created, with what is printed in it, and the started sheet.
CREATE TABLE label_sheets (
  library_id TEXT NOT NULL REFERENCES libraries(id) ON DELETE CASCADE,
  format     TEXT NOT NULL CHECK (format IN ('dorso','striscia','grande')),
  next_cell  INTEGER NOT NULL CHECK (next_cell BETWEEN 1 AND 84),
  rev        INTEGER NOT NULL DEFAULT 1,   -- cresce a ogni scrittura
  updated_at INTEGER NOT NULL,
  updated_by TEXT REFERENCES users(id) ON DELETE SET NULL,
  PRIMARY KEY (library_id, format)
);
CREATE TABLE label_batches (
  id TEXT PRIMARY KEY,
  library_id  TEXT NOT NULL REFERENCES libraries(id) ON DELETE CASCADE,
  created_at  INTEGER NOT NULL,
  created_by  TEXT REFERENCES users(id) ON DELETE SET NULL,
  format      TEXT NOT NULL CHECK (format IN ('dorso','striscia','grande')),
  first_cell  INTEGER NOT NULL,
  outlines    INTEGER NOT NULL DEFAULT 0,
  lang        TEXT NOT NULL CHECK (lang IN ('it','en')),
  status      TEXT NOT NULL CHECK (status IN ('pending','answered')),
  answered_at INTEGER,
  answered_by TEXT REFERENCES users(id) ON DELETE SET NULL,
  sheet_rev   INTEGER NOT NULL,            -- rev del foglio alla creazione; 0 = nessuna riga
  undo_cell   INTEGER,                     -- casella da rimettere annullando; NULL = il foglio non è stato toccato
  undo_rev    INTEGER                      -- rev del foglio subito dopo la risposta
);
CREATE UNIQUE INDEX label_batches_one_pending ON label_batches(library_id) WHERE status = 'pending';
CREATE INDEX label_batches_recent ON label_batches(library_id, created_at DESC);
CREATE TABLE label_batch_items (
  batch_id    TEXT NOT NULL REFERENCES label_batches(id) ON DELETE CASCADE,
  pos         INTEGER NOT NULL,            -- da 0, nell'ordine di stampa
  kind        TEXT NOT NULL CHECK (kind IN ('book','row','shelf')),
  book_id     TEXT REFERENCES books(id) ON DELETE SET NULL,
  shelf_id    TEXT REFERENCES shelves(id) ON DELETE SET NULL,
  progressive INTEGER,                     -- solo i libri
  title       TEXT,                        -- solo i libri
  label_code  INTEGER,                     -- stampato; NULL = libro non collocato
  shelf_row   INTEGER,                     -- stampato, da 1; NULL per un mobile o un libro non collocato
  shelf_name  TEXT,
  room_name   TEXT,
  outcome     TEXT CHECK (outcome IN ('good','redo','not_out')),
  had_print   INTEGER,                     -- alla risposta: c'era già una registrazione?
  prev_code   INTEGER,
  prev_row    INTEGER,
  prev_at     INTEGER,
  PRIMARY KEY (batch_id, pos)
);
