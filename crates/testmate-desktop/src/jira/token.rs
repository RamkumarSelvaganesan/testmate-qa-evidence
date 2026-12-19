//! The Jira API token: only in the OS keychain (macOS Keychain, Windows
//! Credential Manager), keyed by site and email (J-R1 item 2). It is never
//! written to a file, logged, or put in an error or a view.

use std::collections::HashMap;
use std::sync::Mutex;

/// Keychain service name (the app identifier).
pub(crate) const SERVICE: &str = "io.github.testmate.qaevidence.jira";

/// The keychain account for a site and email.
pub(crate) fn account(site: &str, email: &str) -> String {
    format!("{} {}", email.trim().to_lowercase(), site.trim().to_lowercase())
}

/// Where tokens are kept. Tests and `--selftest` use [`MemoryStore`].
pub(crate) trait TokenStore: Send + Sync {
    fn get(&self, account: &str) -> Result<Option<String>, String>;
    fn set(&self, account: &str, token: &str) -> Result<(), String>;
    fn delete(&self, account: &str) -> Result<(), String>;
}

/// The OS keychain through the `keyring` crate.
pub(crate) struct Keychain;

fn entry(account: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(SERVICE, account).map_err(|e| format!("The keychain could not be opened ({e})."))
}

impl TokenStore for Keychain {
    fn get(&self, account: &str) -> Result<Option<String>, String> {
        match entry(account)?.get_password() {
            Ok(t) => Ok(Some(t)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(format!("The keychain could not be read ({e}).")),
        }
    }

    fn set(&self, account: &str, token: &str) -> Result<(), String> {
        entry(account)?
            .set_password(token)
            .map_err(|e| format!("The token could not be saved in the keychain ({e})."))
    }

    fn delete(&self, account: &str) -> Result<(), String> {
        match entry(account)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(format!("The token could not be removed from the keychain ({e}).")),
        }
    }
}

/// An in-memory store for tests and the self-test.
#[derive(Default)]
pub(crate) struct MemoryStore(Mutex<HashMap<String, String>>);

impl TokenStore for MemoryStore {
    fn get(&self, account: &str) -> Result<Option<String>, String> {
        Ok(self.0.lock().unwrap_or_else(|p| p.into_inner()).get(account).cloned())
    }

    fn set(&self, account: &str, token: &str) -> Result<(), String> {
        self.0
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .insert(account.into(), token.into());
        Ok(())
    }

    fn delete(&self, account: &str) -> Result<(), String> {
        self.0.lock().unwrap_or_else(|p| p.into_inner()).remove(account);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_keyed_by_site_and_email() {
        let s = MemoryStore::default();
        let a = account("https://acme.atlassian.net", "Ana@x.io");
        assert_eq!(a, account("https://ACME.atlassian.net", " ana@x.io"));
        assert_ne!(a, account("https://other.atlassian.net", "ana@x.io"));
        s.set(&a, "secret").unwrap();
        assert_eq!(s.get(&a).unwrap().as_deref(), Some("secret"));
        assert_eq!(s.get(&account("https://acme.atlassian.net", "bo@x.io")).unwrap(), None);
        s.delete(&a).unwrap();
        assert_eq!(s.get(&a).unwrap(), None);
    }
}
