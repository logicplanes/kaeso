use std::path::Path;

pub use kaeso_instances::files::Locked;

use crate::error::{Failure, Outcome};

pub fn lock(dir: &Path, name: &str) -> Outcome<Locked> {
    Ok(kaeso_instances::files::lock(dir, name)?)
}

// Beside the command, which can so be cancelled while another one holds the lock.
pub async fn lock_beside(dir: &Path, name: &'static str) -> Outcome<Locked> {
    let (send, taken) = tokio::sync::oneshot::channel();
    let folder = dir.to_path_buf();
    std::thread::Builder::new()
        .name("kaeso-lock".to_owned())
        .spawn(move || {
            let _ = send.send(lock(&folder, name));
        })
        .map_err(|e| Failure::file(dir, &e))?;
    taken
        .await
        .map_err(|_| Failure::file(dir, &std::io::ErrorKind::Other.into()))?
}

pub fn replace(path: &Path, content: &[u8]) -> Outcome<()> {
    Ok(kaeso_instances::files::replace(path, content)?)
}

pub fn read(path: &Path) -> Outcome<Option<Vec<u8>>> {
    Ok(kaeso_instances::files::read(path)?)
}
