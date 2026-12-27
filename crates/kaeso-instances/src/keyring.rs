use std::sync::{Arc, LazyLock};

use keyring_core::CredentialStore;
pub use keyring_core::{Entry, Error};

use crate::sign_in::KEYRING_SERVICE;

// The OS store kaeso's sign-ins are in, opened once; None when the system has none to use.
static STORE: LazyLock<Option<Arc<CredentialStore>>> = LazyLock::new(|| open().ok());

#[cfg(target_os = "macos")]
fn open() -> Result<Arc<CredentialStore>, Error> {
    Ok(apple_native_keyring_store::keychain::Store::new()?)
}

#[cfg(windows)]
fn open() -> Result<Arc<CredentialStore>, Error> {
    Ok(windows_native_keyring_store::Store::new()?)
}

#[cfg(not(any(target_os = "macos", windows)))]
fn open() -> Result<Arc<CredentialStore>, Error> {
    Ok(zbus_secret_service_keyring_store::Store::new()?)
}

pub fn entry(account: &str) -> Result<Entry, Error> {
    STORE
        .as_ref()
        .ok_or(Error::NoDefaultStore)?
        .build(KEYRING_SERVICE, account, None)
}
