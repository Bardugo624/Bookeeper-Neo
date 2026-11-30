use std::path::PathBuf;

use bookeeper_core::lookup::google::KeyCheck;
use bookeeper_server::snapshot::check_source_line;
use bookeeper_server::{Cli, Command, SourceName};
use clap::Parser;

#[test]
fn the_new_commands_parse() {
    let cli = Cli::try_parse_from([
        "s",
        "snapshot",
        "--to",
        "/b/pre-1.sqlite",
        "--keep",
        "3",
        "--data-dir",
        "/d",
    ])
    .unwrap();
    match cli.command {
        Some(Command::Snapshot { to, keep, data_dir }) => {
            assert_eq!(to, PathBuf::from("/b/pre-1.sqlite"));
            assert_eq!(keep, Some(3));
            assert_eq!(data_dir, Some(PathBuf::from("/d")));
        }
        other => panic!("{other:?}"),
    }
    let cli = Cli::try_parse_from(["s", "restore-snapshot", "--from", "/b/x.sqlite"]).unwrap();
    assert!(matches!(cli.command, Some(Command::RestoreSnapshot { .. })));
    let cli =
        Cli::try_parse_from(["s", "check-source", "google", "--google-books-key", "K"]).unwrap();
    assert!(matches!(
        cli.command,
        Some(Command::CheckSource {
            source: SourceName::Google
        })
    ));
    assert_eq!(cli.config.google_books_key.as_deref(), Some("K"));
    assert!(Cli::try_parse_from(["s", "check-source", "nope"]).is_err());
}

#[test]
fn check_source_line_formats() {
    let cases = [
        (Some(KeyCheck::Ok), "ok"),
        (Some(KeyCheck::InvalidKey), "invalid_key"),
        (Some(KeyCheck::Quota), "quota"),
        (Some(KeyCheck::Unreachable), "unreachable"),
        (None, "not_configured"),
    ];
    for (check, word) in cases {
        assert_eq!(
            check_source_line("google", check),
            format!(r#"{{"source":"google","status":"{word}"}}"#)
        );
    }
}
