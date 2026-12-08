use std::path::Path;

use serde_json::Value;
use uuid::Uuid;

use crate::paths::{CREDENTIALS_FILE, CREDENTIALS_LOCK};
use crate::{Error, files};

pub const KEYRING_SERVICE: &str = "app.kaeso.cli";

// Deletes the sign-in the kaeso command keeps for an instance, in the OS store and in its file,
// without asking the instance to end it: for a program that removes an instance and has no
// right to speak for the command there. A store that can't be reached is left as it is.
pub fn forget(dir: &Path, instance: Uuid) -> Result<(), Error> {
    if let Ok(entry) = keyring::Entry::new(KEYRING_SERVICE, &instance.to_string()) {
        let _ = entry.delete_credential();
    }
    let path = dir.join(CREDENTIALS_FILE);
    if !path.exists() {
        return Ok(());
    }
    let _lock = files::lock(dir, CREDENTIALS_LOCK)?;
    let Some(bytes) = files::read(&path)? else {
        return Ok(());
    };
    let Ok(mut content) = serde_json::from_slice::<Value>(&bytes) else {
        return Ok(());
    };
    let Some(kept) = content
        .get_mut("credentials")
        .and_then(Value::as_object_mut)
    else {
        return Ok(());
    };
    if kept.remove(&instance.to_string()).is_none() {
        return Ok(());
    }
    if kept.is_empty() {
        return std::fs::remove_file(&path).map_err(|e| Error::file(&path, e));
    }
    let mut bytes = serde_json::to_vec_pretty(&content)
        .map_err(|e| Error::file(&path, std::io::Error::other(e)))?;
    bytes.push(b'\n');
    files::replace(&path, &bytes)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use serde_json::json;

    use super::*;

    #[test]
    fn a_sign_in_in_the_file_is_deleted_and_the_others_stay() {
        let dir = std::env::temp_dir().join(format!("kaeso-instances-sign-in-{}", Uuid::now_v7()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(CREDENTIALS_FILE);
        let (gone, kept) = (Uuid::now_v7(), Uuid::now_v7());
        let entry = json!({ "client_id": "client_1", "access_token": "kso_at_a" });
        let file = json!({ "version": 1, "credentials": { gone.to_string(): entry, kept.to_string(): entry } });
        std::fs::write(&path, file.to_string()).unwrap();

        forget(&dir, gone).unwrap();
        let left: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(
            left,
            json!({ "version": 1, "credentials": { kept.to_string(): entry } })
        );

        forget(&dir, gone).unwrap();
        forget(&dir, kept).unwrap();
        assert!(!path.exists());
        forget(&dir, kept).unwrap();
    }
}
