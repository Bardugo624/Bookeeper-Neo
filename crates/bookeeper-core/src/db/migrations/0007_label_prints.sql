-- Printed labels: what was printed for each book and each shelf row, and when.
CREATE TABLE book_label_prints (
  book_id    TEXT PRIMARY KEY REFERENCES books(id) ON DELETE CASCADE,
  label_code INTEGER,                 -- il mobile stampato sull'etichetta; NULL = il libro non era collocato
  shelf_row  INTEGER,                 -- il ripiano stampato, da 1; NULL insieme a label_code
  printed_at INTEGER NOT NULL,        -- secondi unix
  CHECK ((label_code IS NULL) = (shelf_row IS NULL))
);
CREATE TABLE row_label_prints (
  shelf_id   TEXT NOT NULL REFERENCES shelves(id) ON DELETE CASCADE,
  shelf_row  INTEGER NOT NULL CHECK (shelf_row BETWEEN 1 AND 12),
  printed_at INTEGER NOT NULL,
  PRIMARY KEY (shelf_id, shelf_row)
);
