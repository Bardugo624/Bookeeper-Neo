mod common;

use std::io::{Cursor, Read, Write};

use bookeeper_core::auth::guard::AuthUser;
use bookeeper_core::auth::Role;
use bookeeper_core::backup::{analyze_archive, build_archive, read_snapshot, restore_archive};
use bookeeper_core::AppState;
use common::*;
use serde_json::{json, Value};

const SHA: &str = "aa11aa11aa11aa11aa11aa11aa11aa11aa11aa11aa11aa11aa11aa11aa11aa11";

async fn attach_file(s: &Seeded, book: &str) -> String {
    let id = uuid::Uuid::now_v7().to_string();
    let (i, b, l, u) = (
        id.clone(),
        book.to_string(),
        s.library_id.clone(),
        s.user_id.clone(),
    );
    s.state
        .db
        .run(move |c| {
            c.execute(
                "INSERT INTO book_files (id, library_id, book_id, format, sha256, size_bytes, \
                 original_name, koreader_hash, uploaded_by, created_at) \
                 VALUES (?1, ?2, ?3, 'epub', ?4, 1234, 'a.epub', 'md5', ?5, 1)",
                rusqlite::params![i, l, b, SHA, u],
            )?;
            c.execute(
                "INSERT INTO reading_positions (id, library_id, user_id, file_id, kind, value, \
                 percent, device_id, updated_at) VALUES (?1, ?2, ?3, ?4, 'cfi', 'epubcfi(/6/2)', 42.5, NULL, 5)",
                rusqlite::params![uuid::Uuid::now_v7().to_string(), l, u, i],
            )?;
            Ok(())
        })
        .await
        .unwrap();
    id
}

async fn archive_of(s: &Seeded) -> Vec<u8> {
    let lib = s.library_id.clone();
    let snap = s
        .state
        .db
        .run(move |c| Ok(read_snapshot(c, &lib)))
        .await
        .unwrap()
        .unwrap();
    build_archive(snap, &s.state.files, 10).unwrap()
}

fn entry(bytes: &[u8], name: &str) -> Value {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut buf = String::new();
    z.by_name(name).unwrap().read_to_string(&mut buf).unwrap();
    serde_json::from_str(&buf).unwrap()
}

fn who(s: &Seeded) -> AuthUser {
    AuthUser {
        library_id: s.library_id.clone(),
        user_id: s.user_id.clone(),
        device_id: "d".into(),
        role: Role::Owner,
    }
}

async fn restore(state: &AppState, s: &Seeded, bytes: Vec<u8>) {
    let parsed = analyze_archive(&bytes).unwrap();
    let (state, w) = (state.clone(), who(s));
    state
        .db
        .run(move |c| Ok(restore_archive(c, &state.files, &w, parsed, 20)))
        .await
        .unwrap()
        .unwrap();
}

async fn count(state: &AppState, table: &'static str) -> i64 {
    state
        .db
        .run(move |c| c.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0)))
        .await
        .unwrap()
}

#[tokio::test]
async fn archive_lists_files_but_does_not_contain_them() {
    let s = seed(Role::Owner, None, None).await;
    let book = insert_book(&s.state, &s.library_id, "Libro").await;
    attach_file(&s, &book).await;
    // A real file on disk, which must not end up in the archive.
    std::fs::create_dir_all(&s.state.files.ebooks_dir).unwrap();
    std::fs::write(s.state.files.ebooks_dir.join(format!("{SHA}.epub")), b"x").unwrap();

    let bytes = archive_of(&s).await;
    let data = entry(&bytes, "data.json");
    assert_eq!(data["book_files"].as_array().unwrap().len(), 1);
    assert_eq!(data["reading_positions"].as_array().unwrap().len(), 1);
    assert_eq!(data["book_files"][0]["sha256"], SHA);
    let manifest = entry(&bytes, "manifest.json");
    assert_eq!(
        manifest["ebooks"],
        json!({ "count": 1, "total_bytes": 1234 })
    );

    let z = zip::ZipArchive::new(Cursor::new(&bytes)).unwrap();
    assert!(z.file_names().all(|n| !n.starts_with("ebooks")));
}

#[tokio::test]
async fn restore_brings_back_rows_even_without_the_files() {
    let s = seed(Role::Owner, None, None).await;
    let book = insert_book(&s.state, &s.library_id, "Libro").await;
    let file = attach_file(&s, &book).await;
    let bytes = archive_of(&s).await;

    // Files folder absent: only the rows come back.
    let _ = std::fs::remove_dir_all(&s.state.files.ebooks_dir);
    restore(&s.state, &s, bytes.clone()).await;
    assert_eq!(count(&s.state, "book_files").await, 1);
    assert_eq!(count(&s.state, "reading_positions").await, 1);
    assert!(!s
        .state
        .files
        .ebooks_dir
        .join(format!("{SHA}.epub"))
        .exists());

    // File present on disk: it is untouched and readable.
    std::fs::create_dir_all(&s.state.files.ebooks_dir).unwrap();
    let path = s.state.files.ebooks_dir.join(format!("{SHA}.epub"));
    std::fs::write(&path, b"content").unwrap();
    restore(&s.state, &s, bytes).await;
    assert_eq!(count(&s.state, "book_files").await, 1);
    assert_eq!(std::fs::read(&path).unwrap(), b"content");
    let id: String = s
        .state
        .db
        .run(|c| c.query_row("SELECT id FROM book_files", [], |r| r.get(0)))
        .await
        .unwrap();
    assert_eq!(id, file);
}

#[tokio::test]
async fn old_archive_without_the_new_tables_restores() {
    let s = seed(Role::Owner, None, None).await;
    insert_book(&s.state, &s.library_id, "Libro").await;
    let bytes = archive_of(&s).await;

    // Rewrite the archive with the new tables removed from data.json.
    let mut data = entry(&bytes, "data.json");
    let obj = data.as_object_mut().unwrap();
    obj.remove("book_files");
    obj.remove("reading_positions");
    let manifest = entry(&bytes, "manifest.json");
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    w.start_file("manifest.json", opts).unwrap();
    w.write_all(manifest.to_string().as_bytes()).unwrap();
    w.start_file("data.json", opts).unwrap();
    w.write_all(data.to_string().as_bytes()).unwrap();
    let old = w.finish().unwrap().into_inner();

    restore(&s.state, &s, old).await;
    assert_eq!(count(&s.state, "books").await, 1);
    assert_eq!(count(&s.state, "book_files").await, 0);
}

fn rewrite(bytes: &[u8], edit: impl FnOnce(&mut Value)) -> Vec<u8> {
    let mut data = entry(bytes, "data.json");
    edit(&mut data);
    let manifest = entry(bytes, "manifest.json");
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    w.start_file("manifest.json", opts).unwrap();
    w.write_all(manifest.to_string().as_bytes()).unwrap();
    w.start_file("data.json", opts).unwrap();
    w.write_all(data.to_string().as_bytes()).unwrap();
    w.finish().unwrap().into_inner()
}

#[tokio::test]
async fn reading_progress_columns_survive_a_round_trip() {
    let s = seed(Role::Owner, None, None).await;
    let book = insert_book(&s.state, &s.library_id, "Libro").await;
    let (b, l, u) = (book.clone(), s.library_id.clone(), s.user_id.clone());
    s.state
        .db
        .run(move |c| {
            c.execute(
                "INSERT INTO reading (id, library_id, user_id, book_id, status, updated_at, \
                 progress_percent, progress_at, progress_device_id) \
                 VALUES ('r1', ?1, ?2, ?3, 'reading', 1, 50, 100, 'dev')",
                rusqlite::params![l, u, b],
            )?;
            Ok(())
        })
        .await
        .unwrap();
    let bytes = archive_of(&s).await;
    assert_eq!(
        entry(&bytes, "data.json")["reading"][0]["progress_percent"],
        50.0
    );
    s.state
        .db
        .run(|c| c.execute("DELETE FROM reading", []))
        .await
        .unwrap();
    restore(&s.state, &s, bytes).await;
    let (p, at, dev): (f64, i64, String) = s
        .state
        .db
        .run(|c| {
            c.query_row(
                "SELECT progress_percent, progress_at, progress_device_id FROM reading",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
        })
        .await
        .unwrap();
    assert_eq!((p, at, dev.as_str()), (50.0, 100, "dev"));
}

#[tokio::test]
async fn out_of_range_percent_is_rejected() {
    let s = seed(Role::Owner, None, None).await;
    let book = insert_book(&s.state, &s.library_id, "Libro").await;
    attach_file(&s, &book).await;
    let bytes = archive_of(&s).await;
    let bad = rewrite(&bytes, |d| {
        d["reading_positions"][0]["percent"] = json!(1e300);
    });
    let parsed = analyze_archive(&bad).unwrap();
    let (state, w) = (s.state.clone(), who(&s));
    let res = state
        .db
        .run(move |c| Ok(restore_archive(c, &state.files, &w, parsed, 20)))
        .await
        .unwrap();
    assert!(res.is_err());
    assert_eq!(count(&s.state, "reading_positions").await, 1);
}

#[tokio::test]
async fn position_of_a_skipped_duplicate_file_is_skipped() {
    let s = seed(Role::Owner, None, None).await;
    let book = insert_book(&s.state, &s.library_id, "Libro").await;
    attach_file(&s, &book).await;
    let bytes = archive_of(&s).await;
    let dup = rewrite(&bytes, |d| {
        let mut f = d["book_files"][0].clone();
        f["id"] = json!("dup-file");
        d["book_files"].as_array_mut().unwrap().push(f);
        let mut p = d["reading_positions"][0].clone();
        p["id"] = json!("dup-pos");
        p["file_id"] = json!("dup-file");
        p["kind"] = json!("other");
        d["reading_positions"].as_array_mut().unwrap().push(p);
    });
    restore(&s.state, &s, dup).await;
    assert_eq!(count(&s.state, "book_files").await, 1);
    assert_eq!(count(&s.state, "reading_positions").await, 1);
}

async fn add_annotations(s: &Seeded, book: &str) {
    let (l, u, b) = (s.library_id.clone(), s.user_id.clone(), book.to_string());
    s.state
        .db
        .run(move |c| {
            for (id, kind, note, deleted) in [
                ("an-1", "highlight", Some("nota"), None),
                ("an-2", "bookmark", None, Some(9_i64)),
            ] {
                c.execute(
                    "INSERT INTO annotations (id, library_id, user_id, book_id, file_sha256, kind, \
                     cfi, text, color, note, percent, chapter, created_at, updated_at, deleted_at) \
                     VALUES (?1, ?2, ?3, ?4, 'abc', ?5, 'epubcfi(/6/2)', 'testo', NULL, ?6, 12.5, \
                     'I', 1, 2, ?7)",
                    rusqlite::params![id, l, u, b, kind, note, deleted],
                )?;
            }
            Ok(())
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn backup_round_trips_annotations() {
    let s = seed(Role::Owner, None, None).await;
    let book = insert_book(&s.state, &s.library_id, "Libro").await;
    add_annotations(&s, &book).await;
    let bytes = archive_of(&s).await;
    let data = entry(&bytes, "data.json");
    assert_eq!(data["annotations"].as_array().unwrap().len(), 2);
    assert_eq!(entry(&bytes, "manifest.json")["counts"]["annotations"], 2);

    s.state
        .db
        .run(|c| c.execute("DELETE FROM annotations", []))
        .await
        .unwrap();
    restore(&s.state, &s, bytes).await;
    assert_eq!(count(&s.state, "annotations").await, 2);
    let (note, deleted): (Option<String>, Option<i64>) = s
        .state
        .db
        .run(|c| {
            c.query_row(
                "SELECT note, deleted_at FROM annotations WHERE id = 'an-2'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
        })
        .await
        .unwrap();
    assert_eq!((note, deleted), (None, Some(9)));
}

#[tokio::test]
async fn restore_replaces_the_annotations() {
    let s = seed(Role::Owner, None, None).await;
    let book = insert_book(&s.state, &s.library_id, "Libro").await;
    add_annotations(&s, &book).await;
    let bytes = archive_of(&s).await;
    s.state
        .db
        .run(|c| {
            c.execute("UPDATE annotations SET note = 'cambiata'", [])?;
            c.execute(
                "INSERT INTO annotations (id, library_id, user_id, book_id, file_sha256, kind, cfi, \
                 percent, created_at, updated_at) SELECT 'extra', library_id, user_id, book_id, \
                 'abc', 'bookmark', 'x', 1, 1, 1 FROM annotations LIMIT 1",
                [],
            )
        })
        .await
        .unwrap();
    assert_eq!(count(&s.state, "annotations").await, 3);
    restore(&s.state, &s, bytes).await;
    assert_eq!(count(&s.state, "annotations").await, 2);
    let note: Option<String> = s
        .state
        .db
        .run(|c| {
            c.query_row("SELECT note FROM annotations WHERE id = 'an-1'", [], |r| {
                r.get(0)
            })
        })
        .await
        .unwrap();
    assert_eq!(note.as_deref(), Some("nota"));
}

#[tokio::test]
async fn restore_accepts_device_chosen_annotation_ids() {
    let s = seed(Role::Owner, None, None).await;
    let book = insert_book(&s.state, &s.library_id, "Libro").await;
    add_annotations(&s, &book).await;
    s.state
        .db
        .run(|c| c.execute("UPDATE annotations SET id = 'note_1' WHERE id = 'an-1'", []))
        .await
        .unwrap();
    let bytes = archive_of(&s).await;
    s.state
        .db
        .run(|c| c.execute("DELETE FROM annotations", []))
        .await
        .unwrap();
    restore(&s.state, &s, bytes).await;
    assert_eq!(count(&s.state, "annotations").await, 2);
}

#[tokio::test]
async fn label_prints_survive_a_backup_round_trip() {
    let s = seed(Role::Owner, None, None).await;
    let shelf = insert_shelf(&s.state, &s.library_id, "Uno", 2, 10).await;
    let book = insert_book(&s.state, &s.library_id, "Libro").await;
    let (l, b) = (s.library_id.clone(), book.clone());
    s.state
        .db
        .run(move |c| {
            c.execute(
                "INSERT INTO shelf_books (book_id, shelf_id, row_index, slot_index, updated_at) \
                 SELECT ?1, id, 1, 0, 1 FROM shelves WHERE library_id = ?2",
                rusqlite::params![b, l],
            )?;
            bookeeper_core::label_queue::record_printed(c, &l, &[b], &[(1, 2)], 77)
        })
        .await
        .unwrap();
    let bytes = archive_of(&s).await;
    let data = entry(&bytes, "data.json");
    assert_eq!(data["book_label_prints"].as_array().unwrap().len(), 1);
    assert_eq!(data["row_label_prints"].as_array().unwrap().len(), 1);
    s.state
        .db
        .run(|c| {
            c.execute("DELETE FROM book_label_prints", [])?;
            c.execute("DELETE FROM row_label_prints", [])
        })
        .await
        .unwrap();
    restore(&s.state, &s, bytes).await;
    let got: (i64, i64, i64, i64, String) = s
        .state
        .db
        .run(|c| {
            c.query_row(
                "SELECT b.label_code, b.shelf_row, b.printed_at, r.shelf_row, r.shelf_id \
                 FROM book_label_prints b, row_label_prints r",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
        })
        .await
        .unwrap();
    assert_eq!(got, (1, 2, 77, 2, shelf));
}

#[tokio::test]
async fn an_archive_without_label_prints_restores() {
    let s = seed(Role::Owner, None, None).await;
    let book = insert_book(&s.state, &s.library_id, "Libro").await;
    let (l, b) = (s.library_id.clone(), book);
    s.state
        .db
        .run(move |c| bookeeper_core::label_queue::record_printed(c, &l, &[b], &[], 5))
        .await
        .unwrap();
    let bytes = archive_of(&s).await;
    let mut data = entry(&bytes, "data.json");
    let obj = data.as_object_mut().unwrap();
    obj.remove("book_label_prints");
    obj.remove("row_label_prints");
    let manifest = entry(&bytes, "manifest.json");
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    w.start_file("manifest.json", opts).unwrap();
    w.write_all(manifest.to_string().as_bytes()).unwrap();
    w.start_file("data.json", opts).unwrap();
    w.write_all(data.to_string().as_bytes()).unwrap();
    let old = w.finish().unwrap().into_inner();
    restore(&s.state, &s, old).await;
    assert_eq!(count(&s.state, "books").await, 1);
    assert_eq!(count(&s.state, "book_label_prints").await, 0);
    assert_eq!(count(&s.state, "row_label_prints").await, 0);
}

#[tokio::test]
async fn lookup_retries_stay_out_of_the_backup() {
    let s = seed(Role::Owner, None, None).await;
    let book = insert_book(&s.state, &s.library_id, "Libro").await;
    let b = book.clone();
    s.state
        .db
        .run(move |c| bookeeper_core::lookup_queue::enqueue(c, &b, "9780306406157", 1))
        .await
        .unwrap();
    let bytes = archive_of(&s).await;
    let data = entry(&bytes, "data.json");
    assert!(data.get("lookup_retries").is_none());
    assert!(!data.to_string().contains("lookup_retries"));
    restore(&s.state, &s, bytes).await;
    assert_eq!(count(&s.state, "lookup_retries").await, 0);
}
