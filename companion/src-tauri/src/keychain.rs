// The device pairing key in the macOS keychain (docs/SECURITY.md). Never in
// the database, the log or the settings: whoever has it can sign key
// presses as the device.

use leitstand_core::pairing::{KEY_LEN, Key};
use security_framework::passwords::{delete_generic_password, get_generic_password, set_generic_password};

const SERVICE: &str = "io.github.lodlxd.leitstand";
const ACCOUNT: &str = "device-pairing";

pub fn load() -> Option<Key> {
    let bytes = get_generic_password(SERVICE, ACCOUNT).ok()?;
    (bytes.len() == KEY_LEN).then(|| bytes.try_into().ok()).flatten()
}

pub fn store(key: &Key) -> Result<(), String> {
    set_generic_password(SERVICE, ACCOUNT, key).map_err(|e| format!("Schlüsselbund: {e}"))
}

pub fn delete() -> Result<(), String> {
    match delete_generic_password(SERVICE, ACCOUNT) {
        Ok(()) => Ok(()),
        // Nothing stored is fine: then it is gone already
        Err(e) if e.code() == ERR_NOT_FOUND => Ok(()),
        Err(e) => Err(format!("Schlüsselbund: {e}")),
    }
}

/// errSecItemNotFound
const ERR_NOT_FOUND: i32 = -25300;
