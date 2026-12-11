//! Where secret values live: the OS keyring in the app, anything else in tests. The engine
//! reads a value back only to run an http source that references it (D-031).

pub const KEYRING_SERVICE: &str = "io.pharos.desktop";

/// Errors are short descriptions of the failure and must never contain the value.
pub trait SecretStore: Send {
    /// `None` when there is no entry.
    fn get(&self, account: &str) -> Result<Option<String>, String>;
    fn set(&self, account: &str, value: &str) -> Result<(), String>;
    /// Ok when the entry is already missing.
    fn delete(&self, account: &str) -> Result<(), String>;
}

/// macOS Keychain / Linux Secret Service under `service`: the app identifier, so a branded
/// build never shares secrets with plain Pharos (`KEYRING_SERVICE`) or another brand.
pub struct KeyringStore {
    service: String,
}

impl KeyringStore {
    pub fn new(service: impl Into<String>) -> Self {
        Self {
            service: service.into(),
        }
    }

    pub fn service(&self) -> &str {
        &self.service
    }
}

impl SecretStore for KeyringStore {
    fn get(&self, account: &str) -> Result<Option<String>, String> {
        match keyring::Entry::new(&self.service, account).and_then(|e| e.get_password()) {
            Ok(value) => Ok(Some(value)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }

    fn set(&self, account: &str, value: &str) -> Result<(), String> {
        keyring::Entry::new(&self.service, account)
            .and_then(|e| e.set_password(value))
            .map_err(|e| e.to_string())
    }

    fn delete(&self, account: &str) -> Result<(), String> {
        match keyring::Entry::new(&self.service, account).and_then(|e| e.delete_credential()) {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(e.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyring_store_keeps_its_service() {
        assert_eq!(
            KeyringStore::new("com.acme.pharos").service(),
            "com.acme.pharos"
        );
    }
}

/// `<platform>/<SECRET_NAME>`.
pub(crate) fn account(platform: &str, name: &str) -> String {
    format!("{platform}/{name}")
}
