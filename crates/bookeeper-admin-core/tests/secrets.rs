use bookeeper_admin_core::error::AdminError;
use bookeeper_admin_core::secrets::{
    account, forget_all, probe, MemorySecrets, SecretKind, Secrets,
};
use zeroize::Zeroizing;

#[test]
fn account_names() {
    let id = "abc123def456".to_string();
    assert_eq!(account(&id, SecretKind::SshKey), "abc123def456/ssh-key");
    assert_eq!(account(&id, SecretKind::Access), "abc123def456/access");
    assert_eq!(account(&id, SecretKind::Refresh), "abc123def456/refresh");
    assert_eq!(
        account(&id, SecretKind::SetupCode),
        "abc123def456/setup-code"
    );
    assert_eq!(
        account(&id, SecretKind::GoogleKey),
        "abc123def456/google-key"
    );
}

#[test]
fn memory_secrets_keep_and_forget() {
    let s = MemorySecrets::new();
    assert!(s.get("a").unwrap().is_none());
    s.set("a", "1").unwrap();
    assert_eq!(s.get("a").unwrap().unwrap().as_str(), "1");
    s.set("a", "2").unwrap();
    assert_eq!(s.get("a").unwrap().unwrap().as_str(), "2");
    s.delete("a").unwrap();
    s.delete("a").unwrap();
    assert!(s.get("a").unwrap().is_none());
}

#[test]
fn forget_all_removes_the_five_secrets_and_only_them() {
    let s = MemorySecrets::new();
    let id = "abc123def456".to_string();
    for kind in [
        SecretKind::SshKey,
        SecretKind::Access,
        SecretKind::Refresh,
        SecretKind::SetupCode,
        SecretKind::GoogleKey,
    ] {
        s.set(&account(&id, kind), "x").unwrap();
    }
    s.set("other/access", "keep").unwrap();
    forget_all(&s, &id).unwrap();
    assert_eq!(s.accounts(), vec!["other/access".to_string()]);
}

#[test]
fn probe_works_on_a_keychain_that_answers_and_not_on_one_that_does_not() {
    let s = MemorySecrets::new();
    assert!(probe(&s));
    assert!(s.accounts().is_empty());

    struct Silent;
    impl Secrets for Silent {
        fn get(&self, _: &str) -> Result<Option<Zeroizing<String>>, AdminError> {
            Ok(None)
        }
        fn set(&self, _: &str, _: &str) -> Result<(), AdminError> {
            Err(AdminError::new(
                bookeeper_admin_core::error::ErrorCode::KeychainUnavailable,
                None,
            ))
        }
        fn delete(&self, _: &str) -> Result<(), AdminError> {
            Ok(())
        }
    }
    assert!(!probe(&Silent));
}
