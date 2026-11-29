-- Books that entered while an ISBN source was down: completed later by a background job.
CREATE TABLE lookup_retries (
  book_id    TEXT PRIMARY KEY REFERENCES books(id) ON DELETE CASCADE,
  isbn_13    TEXT NOT NULL,
  attempts   INTEGER NOT NULL DEFAULT 0,
  next_at    INTEGER NOT NULL,   -- secondi unix
  created_at INTEGER NOT NULL
);
