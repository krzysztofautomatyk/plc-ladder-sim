//! Secrets in the keychain of the system: Keychain Services, the Credential Manager or the
//! Secret Service. They are never in a file.

use keyring_core::Entry;
use once_cell::sync::OnceCell;
use parking_lot::Mutex;

/// The identifier of the application, so that a build for tests has secrets of its own.
static SERVICE: OnceCell<String> = OnceCell::new();

/// Before the first secret is read.
pub fn belong_to(identifier: &str) {
    let _ = SERVICE.set(identifier.to_string());
}

fn open_keychain() -> keyring_core::Result<()> {
    #[cfg(target_os = "macos")]
    keyring_core::set_default_store(apple_native_keyring_store::keychain::Store::new()?);
    #[cfg(windows)]
    keyring_core::set_default_store(windows_native_keyring_store::Store::new()?);
    #[cfg(target_os = "linux")]
    keyring_core::set_default_store(zbus_secret_service_keyring_store::Store::new()?);
    Ok(())
}

pub fn entry(user: &str) -> Result<Entry, String> {
    // Tried again after a failure: on Linux the service may start later than this application.
    static OPEN: Mutex<bool> = Mutex::new(false);
    let mut open = OPEN.lock();
    if !*open {
        open_keychain().map_err(|e| e.to_string())?;
        *open = true;
    }
    let service = SERVICE.get().ok_or("the keychain is not ready yet")?;
    Entry::new(service, user).map_err(|e| e.to_string())
}

/// The key for the seal of the audit log, made at the first start.
///
/// On Windows only. The installers have no certificate, so macOS would ask the user at every
/// start of a new version whether it may read the key, and Linux may ask for a password.
#[cfg(windows)]
pub fn audit_key() -> Option<crate::audit::Key> {
    const USER: &str = "audit-log";
    let found = entry(USER).and_then(|e| match e.get_password() {
        Ok(secret) => Ok(crate::audit::Key {
            secret,
            fresh: false,
        }),
        Err(keyring_core::Error::NoEntry) => {
            // 244 bits from the generator of the system.
            let [a, b] = [(); 2].map(|()| uuid::Uuid::new_v4().simple());
            let secret = format!("{a}{b}");
            e.set_password(&secret).map_err(|e| e.to_string())?;
            Ok(crate::audit::Key {
                secret,
                fresh: true,
            })
        }
        Err(e) => Err(e.to_string()),
    });
    found
        .inspect_err(|e| tracing::warn!(error = %e, "the audit log has no seal"))
        .ok()
}

#[cfg(not(windows))]
pub fn audit_key() -> Option<crate::audit::Key> {
    None
}
