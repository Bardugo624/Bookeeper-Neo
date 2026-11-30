//! POSIX shell quoting for the commands shown in «Dettagli tecnici» and sent to a VPS.

/// An argument as a POSIX shell reads it: bare when it only has safe characters, otherwise in
/// single quotes with every `'` written as `'\''`.
pub fn sh(arg: &str) -> String {
    let safe = !arg.is_empty()
        && arg
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_./:@%+=,-".contains(c));
    if safe {
        arg.to_string()
    } else {
        format!("'{}'", arg.replace('\'', "'\\''"))
    }
}
