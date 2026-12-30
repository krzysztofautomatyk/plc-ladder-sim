//! The token of GitHub. It is kept in the keychain of the system, never in a file, and is never given to the window.

use super::api::Account;
use super::Problem;
use crate::storage;
use keyring_core::Entry;
use parking_lot::Mutex;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use zeroize::Zeroizing;

const SERVICE: &str = "com.plc-ladder-sim.pro";
const USER: &str = "github.com";
/// Who is signed in, without the token: the keychain is asked only when GitHub is.
const ACCOUNT: &str = "account.json";
const MAX_TOKEN: usize = 512;

pub struct Keys {
    /// Off in tests, which must not touch the keychain of the person who runs them.
    keychain: bool,
    token: Mutex<Option<Zeroizing<String>>>,
    /// The token could not be saved, so it is gone after a restart.
    fleeting: AtomicBool,
}

/// The keychain of this system: Keychain Services, the Credential Manager or the Secret Service.
fn open_keychain() -> keyring_core::Result<()> {
    #[cfg(target_os = "macos")]
    keyring_core::set_default_store(apple_native_keyring_store::keychain::Store::new()?);
    #[cfg(windows)]
    keyring_core::set_default_store(windows_native_keyring_store::Store::new()?);
    #[cfg(target_os = "linux")]
    keyring_core::set_default_store(zbus_secret_service_keyring_store::Store::new()?);
    Ok(())
}

fn entry() -> Result<Entry, String> {
    // Tried again after a failure: on Linux the service may start later than this application.
    static OPEN: Mutex<bool> = Mutex::new(false);
    let mut open = OPEN.lock();
    if !*open {
        open_keychain().map_err(|e| e.to_string())?;
        *open = true;
    }
    Entry::new(SERVICE, USER).map_err(|e| e.to_string())
}

/// A token as it is copied from the page; anything else would end up in a header.
pub fn checked(token: &str) -> Result<String, Problem> {
    let token = token.trim();
    let plain = token
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_');
    match !token.is_empty() && token.len() <= MAX_TOKEN && plain {
        true => Ok(token.to_string()),
        false => Err(Problem::BadToken),
    }
}

impl Keys {
    pub fn new(keychain: bool) -> Self {
        Self {
            keychain,
            token: Mutex::new(None),
            fleeting: AtomicBool::new(false),
        }
    }

    /// Whether the token is there after a restart as well.
    pub fn keep(&self, token: &str) -> bool {
        *self.token.lock() = Some(Zeroizing::new(token.to_string()));
        if !self.keychain {
            return false;
        }
        let saved = entry().and_then(|e| e.set_password(token).map_err(|e| e.to_string()));
        if let Err(e) = &saved {
            tracing::warn!(error = %e, "the GitHub token stays only until the application closes");
        }
        self.fleeting.store(saved.is_err(), Ordering::SeqCst);
        if saved.is_err() {
            // Else the token of another account would come back with the next start.
            if let Err(e) = Self::erase() {
                tracing::warn!(error = ?e, "an older GitHub token may still be in the keychain");
            }
        }
        saved.is_ok()
    }

    /// Whether the user has to sign in again after a restart.
    pub fn fleeting(&self) -> bool {
        self.fleeting.load(Ordering::SeqCst)
    }

    pub fn token(&self) -> Result<Zeroizing<String>, Problem> {
        if let Some(token) = self.token.lock().clone() {
            return Ok(token);
        }
        if !self.keychain {
            return Err(Problem::SignedOut);
        }
        let token = entry().and_then(|e| e.get_password().map_err(|e| e.to_string()));
        let token = token.map_err(|e| {
            tracing::warn!(error = %e, "no GitHub token in the keychain");
            Problem::SignedOut
        })?;
        let token = Zeroizing::new(token);
        *self.token.lock() = Some(token.clone());
        Ok(token)
    }

    pub fn forget(&self) -> Result<(), Problem> {
        *self.token.lock() = None;
        self.fleeting.store(false, Ordering::SeqCst);
        match self.keychain {
            true => Self::erase(),
            false => Ok(()),
        }
    }

    fn erase() -> Result<(), Problem> {
        match entry().map(|e| e.delete_credential()) {
            Ok(Ok(()) | Err(keyring_core::Error::NoEntry)) => Ok(()),
            Ok(Err(e)) => Err(Problem::Other(e.to_string())),
            Err(e) => Err(Problem::Other(e)),
        }
    }
}

pub fn known(folder: &Path) -> Option<Account> {
    let text = storage::load_with_recovery(folder, ACCOUNT).ok()??;
    serde_json::from_str(&text).ok()
}

pub fn remember(folder: &Path, account: Option<&Account>) -> Result<(), Problem> {
    let text = serde_json::to_string(&account).map_err(|e| Problem::Other(e.to_string()))?;
    storage::save_atomic(folder, ACCOUNT, &text).map_err(Problem::Other)?;
    Ok(())
}

/// Where GitHub CLI is. An application started from the desktop does not have the PATH of a terminal.
fn tools() -> Vec<PathBuf> {
    let places = [
        "/opt/homebrew/bin/gh",
        "/usr/local/bin/gh",
        "/usr/bin/gh",
        r"C:\Program Files\GitHub CLI\gh.exe",
    ];
    places
        .iter()
        .map(PathBuf::from)
        .filter(|p| p.is_file())
        .collect()
}

pub fn has_tool() -> bool {
    !tools().is_empty()
}

/// The token of GitHub CLI, for a person who has signed in there already.
pub fn from_tool() -> Result<String, Problem> {
    let tool = tools().into_iter().next().ok_or(Problem::NoTool)?;
    let mut command = Command::new(tool);
    command.args(["auth", "token", "--hostname", USER]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let output = command
        .output()
        .map_err(|e| Problem::Other(e.to_string()))?;
    if !output.status.success() {
        return Err(Problem::NoTool);
    }
    checked(&String::from_utf8_lossy(&output.stdout))
}
