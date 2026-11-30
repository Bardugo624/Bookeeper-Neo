use bookeeper_admin_core::error::{AdminError, ErrorCode};

const ORDER: &[&str] = &[
    "keychain_unavailable",
    "not_found",
    "busy",
    "invalid_input",
    "ssh_unreachable",
    "ssh_auth_refused",
    "ssh_host_key_unknown",
    "ssh_host_key_changed",
    "ssh_key_file_invalid",
    "ssh_key_passphrase",
    "not_root",
    "unsupported_os",
    "unsupported_arch",
    "docker_missing",
    "docker_off",
    "compose_missing",
    "port_busy",
    "disk_low",
    "dns_mismatch",
    "release_unavailable",
    "signature_invalid",
    "update_older",
    "download_failed",
    "checksum_mismatch",
    "image_load_failed",
    "start_failed",
    "certificate_timeout",
    "health_timeout",
    "command_failed",
    "not_admin_managed",
    "api_unreachable",
    "api_auth",
    "api_forbidden",
    "api_session_expired",
    "setup_closed",
    "setup_code_invalid",
    "rate_limited",
    "google_unreachable",
    "io",
    "not_ready",
];

fn all() -> Vec<ErrorCode> {
    ORDER
        .iter()
        .map(|s| {
            serde_json::from_value(serde_json::json!(s))
                .unwrap_or_else(|_| panic!("{s} is not a code"))
        })
        .collect()
}

#[test]
fn codes_serialize_with_the_strings_of_the_contract_in_order() {
    let codes = all();
    assert_eq!(codes.len(), ORDER.len());
    for (code, name) in codes.iter().zip(ORDER) {
        assert_eq!(serde_json::to_value(code).unwrap(), serde_json::json!(name));
        assert_eq!(code.as_str(), *name);
    }
    // Same order as the enum: its variants were declared in the contract's order.
    let serialized: Vec<String> = codes
        .iter()
        .map(|c| {
            serde_json::to_value(c)
                .unwrap()
                .as_str()
                .unwrap()
                .to_string()
        })
        .collect();
    assert_eq!(serialized, ORDER);
}

#[test]
fn an_error_keeps_its_code_and_detail() {
    for code in all() {
        let e = AdminError::new(code, Some("why".into()));
        assert_eq!(e.code(), code);
        assert_eq!(e.detail().as_deref(), Some("why"));
        assert_eq!(AdminError::new(code, None).detail(), None);
    }
    assert_eq!(AdminError::new(ErrorCode::Busy, None).to_string(), "busy");
}
