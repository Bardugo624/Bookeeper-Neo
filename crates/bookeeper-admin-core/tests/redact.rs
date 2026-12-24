use bookeeper_admin_core::redact::redact;

#[test]
fn setup_codes_become_placeholders() {
    assert_eq!(
        redact("codice ABCD-EFGH-JKMN ok; 2345-6789-ABCD", &[]),
        "codice ‹codice› ok; ‹codice›"
    );
    // 0, 1, I, L, O are not in the alphabet.
    assert_eq!(redact("ABCD-EFGH-JKM0", &[]), "ABCD-EFGH-JKM0");
}

#[test]
fn key_params_are_hidden() {
    assert_eq!(
        redact("curl 'https://x/y?a=1&key=AIzaSy123&b=2'", &[]),
        "curl 'https://x/y?a=1&key=‹segreto›&b=2'"
    );
    assert_eq!(redact("monkey=banana", &[]), "monkey=banana");
}

#[test]
fn authorization_and_bearer_are_hidden() {
    assert_eq!(
        redact("Authorization: Bearer abc.def\nnext", &[]),
        "Authorization: ‹segreto›\nnext"
    );
    assert_eq!(
        redact("curl -H 'x: Bearer tok123' url", &[]),
        "curl -H 'x: Bearer ‹segreto›' url"
    );
}

#[test]
fn extra_literals_are_hidden() {
    assert_eq!(
        redact("password hunter2 and hunter2!", &["hunter2", ""]),
        "password ‹segreto› and ‹segreto›!"
    );
}

#[test]
fn ordinary_text_is_untouched() {
    for t in [
        "ISBN 978-3-16-148410-0",
        "alle 12:30:45 in /srv/bookeeper/compose.yml",
        "abcdefghijklm… done ✔",
    ] {
        assert_eq!(redact(t, &[]), t);
    }
    assert_eq!(
        redact("Authorization: x è", &[]),
        "Authorization: ‹segreto›"
    );
}

#[test]
fn authorization_hides_only_the_value() {
    assert_eq!(
        redact("curl -H 'Authorization: Bearer x' https://host/api", &[]),
        "curl -H 'Authorization: ‹segreto›' https://host/api"
    );
    assert_eq!(
        redact("Authorization: Basic dXNlcjpwdw== tail", &[]),
        "Authorization: ‹segreto› tail"
    );
}

#[test]
fn a_quoted_authorization_value_is_hidden() {
    assert_eq!(
        redact("Authorization: Bearer \"tok en\" next", &[]),
        "Authorization: ‹segreto› next"
    );
    assert_eq!(
        redact("Authorization: Bearer 'tok'\nnext", &[]),
        "Authorization: ‹segreto›\nnext"
    );
}

#[test]
fn an_unclosed_quoted_authorization_value_is_hidden() {
    let out = redact("Authorization: Bearer \"tok", &[]);
    assert!(!out.contains("tok"), "{out}");
    // A quote further down is not its closing quote: the next lines stay readable.
    assert_eq!(
        redact("Authorization: \"tok\nerror: \"disk full\"\r\nend", &[]),
        "Authorization: ‹segreto›\nerror: \"disk full\"\r\nend"
    );
}
