//! The Jira API token: only in the OS keychain (macOS Keychain, Windows
//! Credential Manager), keyed by site and email (J-R1 item 2). It is never
//! written to a file, logged, or put in an error or a view.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

use crate::settings::Settings;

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

// ---------------------------------------------------------------- accounts (E4)

/// The list of accounts with a saved token, in the user data folder
/// (K-R1 item 17: the keychain can't list its entries). Holds no secret.
pub(crate) const ACCOUNTS_FILE: &str = "jira-token-accounts.json";

/// One account with a token in the keychain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct TokenAccount {
    pub site: String,
    pub email: String,
}

impl TokenAccount {
    fn key(&self) -> String {
        account(&self.site, &self.email)
    }
}

/// `jiraTokenAccounts`: which site + email pairs have a token. Tokens are
/// deleted only on request (E4): editing the site or email keeps them, and
/// an old one is offered for removal.
#[derive(Debug, Default)]
pub(crate) struct Accounts {
    path: Option<PathBuf>,
    list: Mutex<Vec<TokenAccount>>,
}

impl Accounts {
    /// Read the list; a missing or damaged file is an empty list (it holds
    /// no data that can't be rebuilt: a token for the current account is
    /// added back when it is seen).
    pub(crate) fn load(path: &Path) -> Accounts {
        let list = std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Accounts {
            path: Some(path.to_path_buf()),
            list: Mutex::new(list),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<TokenAccount>> {
        self.list.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn save(&self, list: &[TokenAccount]) {
        if let Some(p) = &self.path {
            let body = serde_json::to_vec_pretty(list).unwrap_or_default();
            if let Err(e) = crate::storage::write_file_atomic(p, &body, true) {
                eprintln!("warning: the Jira token list could not be saved: {e}");
            }
        }
    }

    /// Note that `site` + `email` has a token.
    pub(crate) fn remember(&self, site: &str, email: &str) {
        if site.trim().is_empty() || email.trim().is_empty() {
            return;
        }
        let a = TokenAccount {
            site: site.trim().to_lowercase(),
            email: email.trim().to_lowercase(),
        };
        let mut list = self.lock();
        if !list.iter().any(|x| x.key() == a.key()) {
            list.push(a);
            self.save(&list);
        }
    }

    /// Accounts with a token that the settings no longer use.
    pub(crate) fn unused(&self, s: &Settings) -> Vec<TokenAccount> {
        let current = account(&s.jira_site, &s.jira_email);
        self.lock().iter().filter(|a| a.key() != current).cloned().collect()
    }

    /// Emails of [`Self::unused`], once each.
    pub(crate) fn unused_emails(&self, s: &Settings) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for a in self.unused(s) {
            if !out.contains(&a.email) {
                out.push(a.email);
            }
        }
        out
    }

    /// Delete the tokens of unused accounts with this email (`jira_token_forget`).
    /// The account the settings use is never touched. Returns how many went.
    pub(crate) fn forget_email(&self, store: &dyn TokenStore, email: &str, s: &Settings) -> Result<usize, String> {
        let email = email.trim().to_lowercase();
        let gone: Vec<TokenAccount> = self.unused(s).into_iter().filter(|a| a.email == email).collect();
        for a in &gone {
            store.delete(&a.key())?;
        }
        let mut list = self.lock();
        list.retain(|a| !gone.contains(a));
        self.save(&list);
        Ok(gone.len())
    }

    /// The current account's token was removed (`jira_remove`).
    pub(crate) fn forget(&self, site: &str, email: &str) {
        let key = account(site, email);
        let mut list = self.lock();
        let before = list.len();
        list.retain(|a| a.key() != key);
        if list.len() != before {
            self.save(&list);
        }
    }
}

/// The app's account list, for [`unused_accounts`]; set when the Jira
/// service starts (not in unit tests, which run in parallel).
static ACCOUNTS: Mutex<Option<Arc<Accounts>>> = Mutex::new(None);

#[cfg_attr(test, allow(dead_code))]
pub(crate) fn register(a: Arc<Accounts>) {
    *ACCOUNTS.lock().unwrap_or_else(|p| p.into_inner()) = Some(a);
}

/// Emails with a saved token that the settings no longer use (E4,
/// `jiraUnusedTokens`, notice `tokenUnused` / e4.unused).
pub(crate) fn unused_accounts(s: &Settings) -> Vec<String> {
    ACCOUNTS
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .as_ref()
        .map(|a| a.unused_emails(s))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// E4-1 ★: editing the email keeps the old token and offers it for
    /// removal; only Remove deletes it (2de3510 deleted it on the edit).
    #[test]
    fn e4_1_an_old_token_survives_an_edit_and_is_removed_on_request() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(ACCOUNTS_FILE);
        let store = MemoryStore::default();
        let accounts = Accounts::load(&path);
        let site = "https://acme.atlassian.net";
        store.set(&account(site, "ana@x.io"), "old").unwrap();
        accounts.remember(site, "Ana@x.io");
        let mut s = Settings {
            jira_site: site.into(),
            jira_email: "ana@x.io".into(),
            ..Settings::default()
        };
        assert!(accounts.unused_emails(&s).is_empty(), "in use");
        s.jira_email = "bo@x.io".into();
        // The list survives a restart.
        let accounts = Accounts::load(&path);
        assert_eq!(accounts.unused_emails(&s), ["ana@x.io"]);
        assert_eq!(store.get(&account(site, "ana@x.io")).unwrap().as_deref(), Some("old"));
        assert_eq!(
            token_unused_text(&accounts, &s),
            ["A saved token for ana@x.io isn't used any more."]
        );
        // Remove never touches the account in use.
        store.set(&account(site, "bo@x.io"), "new").unwrap();
        accounts.remember(site, "bo@x.io");
        assert_eq!(accounts.forget_email(&store, "bo@x.io", &s).unwrap(), 0);
        assert!(store.get(&account(site, "bo@x.io")).unwrap().is_some());
        assert_eq!(accounts.forget_email(&store, " ANA@x.io", &s).unwrap(), 1);
        assert_eq!(store.get(&account(site, "ana@x.io")).unwrap(), None);
        assert!(Accounts::load(&path).unused_emails(&s).is_empty());
    }

    fn token_unused_text(a: &Accounts, s: &Settings) -> Vec<String> {
        a.unused_emails(s)
            .iter()
            .map(|e| testmate_core::jira::bug::token_unused(e))
            .collect()
    }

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
