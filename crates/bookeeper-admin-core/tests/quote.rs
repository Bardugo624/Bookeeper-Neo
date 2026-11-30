use bookeeper_admin_core::quote::sh;

#[test]
fn simple_words_have_no_quotes() {
    for w in [
        "docker",
        "-f",
        "/opt/bookeeper/compose.yaml",
        "a=b",
        "x@y:1,2",
        "50%+1",
    ] {
        assert_eq!(sh(w), w);
    }
}

#[test]
fn everything_else_is_quoted() {
    assert_eq!(sh(""), "''");
    assert_eq!(sh("a b"), "'a b'");
    assert_eq!(sh("$HOME"), "'$HOME'");
    assert_eq!(sh("it's"), r"'it'\''s'");
    assert_eq!(sh("a\nb"), "'a\nb'");
    assert_eq!(sh("{{.Server.Version}}"), "'{{.Server.Version}}'");
}
