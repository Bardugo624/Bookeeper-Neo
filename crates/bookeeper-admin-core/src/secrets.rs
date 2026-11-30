//! The secrets: in the system keychain, never in a file (`CONTRATTO.md` §9).

use crate::error::{AdminError, ErrorCode};
use crate::model::ServerId;
use std::collections::HashMap;
use std::sync::Mutex;
use zeroize::Zeroizing;

pub const SERVICE: &str = "org.bookeeper.admin";

pub trait Secrets: Send + Sync {
    fn get(&self, account: &str) -> Result<Option<Zeroizing<String>>, AdminError>;
    fn set(&self, account: &str, value: &str) -> Result<(), AdminError>;
    /// A missing entry is not an error.
    fn delete(&self, account: &str) -> Result<(), AdminError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretKind {
    SshKey,
    Access,
    Refresh,
    SetupCode,
    GoogleKey,
}

impl SecretKind {
    pub const ALL: [SecretKind; 5] = [
        SecretKind::SshKey,
        SecretKind::Access,
        SecretKind::Refresh,
        SecretKind::SetupCode,
        SecretKind::GoogleKey,
    ];

    fn name(self) -> &'static str {
        match self {
            SecretKind::SshKey => "ssh-key",
            SecretKind::Access => "access",
            SecretKind::Refresh => "refresh",
            SecretKind::SetupCode => "setup-code",
            SecretKind::GoogleKey => "google-key",
        }
    }
}

/// `<id>/ssh-key`, `<id>/access`, `<id>/refresh`, `<id>/setup-code`, `<id>/google-key`.
pub fn account(id: &ServerId, kind: SecretKind) -> String {
    format!("{id}/{}", kind.name())
}

/// Removes the five secrets of a server.
pub fn forget_all(s: &dyn Secrets, id: &ServerId) -> Result<(), AdminError> {
    let mut first_err = None;
    for kind in SecretKind::ALL {
        if let Err(e) = s.delete(&account(id, kind)) {
            first_err.get_or_insert(e);
        }
    }
    first_err.map_or(Ok(()), Err)
}

/// Whether the keychain answers: writes, reads and deletes `probe/check`.
pub fn probe(s: &dyn Secrets) -> bool {
    const ACCOUNT: &str = "probe/check";
    let ok =
        s.set(ACCOUNT, "ok").is_ok() && matches!(s.get(ACCOUNT), Ok(Some(v)) if v.as_str() == "ok");
    let _ = s.delete(ACCOUNT);
    ok
}

/// The system keychain (Keychain, Credential Manager, Secret Service).
pub struct KeyringSecrets;

impl KeyringSecrets {
    fn entry(account: &str) -> Result<keyring::Entry, AdminError> {
        keyring::Entry::new(SERVICE, account)
            .map_err(|_| AdminError::new(ErrorCode::KeychainUnavailable, None))
    }
}

impl Secrets for KeyringSecrets {
    fn get(&self, account: &str) -> Result<Option<Zeroizing<String>>, AdminError> {
        match Self::entry(account)?.get_password() {
            Ok(v) => Ok(Some(Zeroizing::new(v))),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(_) => Err(AdminError::new(ErrorCode::KeychainUnavailable, None)),
        }
    }

    fn set(&self, account: &str, value: &str) -> Result<(), AdminError> {
        Self::entry(account)?
            .set_password(value)
            .map_err(|_| AdminError::new(ErrorCode::KeychainUnavailable, None))
    }

    fn delete(&self, account: &str) -> Result<(), AdminError> {
        match Self::entry(account)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err(AdminError::new(ErrorCode::KeychainUnavailable, None)),
        }
    }
}

/// In memory only: for tests, and the stand-in when the keychain does not answer.
#[derive(Default)]
pub struct MemorySecrets {
    map: Mutex<HashMap<String, String>>,
}

impl MemorySecrets {
    pub fn new() -> Self {
        Self::default()
    }

    /// The accounts held, sorted.
    pub fn accounts(&self) -> Vec<String> {
        let mut v: Vec<String> = self.lock().keys().cloned().collect();
        v.sort();
        v
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, String>> {
        self.map.lock().unwrap_or_else(|p| p.into_inner())
    }
}

impl Secrets for MemorySecrets {
    fn get(&self, account: &str) -> Result<Option<Zeroizing<String>>, AdminError> {
        Ok(self.lock().get(account).map(|v| Zeroizing::new(v.clone())))
    }

    fn set(&self, account: &str, value: &str) -> Result<(), AdminError> {
        self.lock().insert(account.to_string(), value.to_string());
        Ok(())
    }

    fn delete(&self, account: &str) -> Result<(), AdminError> {
        self.lock().remove(account);
        Ok(())
    }
}
