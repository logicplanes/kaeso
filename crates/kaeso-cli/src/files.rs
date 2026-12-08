use std::path::Path;

pub use kaeso_instances::files::Locked;

use crate::error::Outcome;

pub fn lock(dir: &Path, name: &str) -> Outcome<Locked> {
    Ok(kaeso_instances::files::lock(dir, name)?)
}

pub fn replace(path: &Path, content: &[u8]) -> Outcome<()> {
    Ok(kaeso_instances::files::replace(path, content)?)
}

pub fn read(path: &Path) -> Outcome<Option<Vec<u8>>> {
    Ok(kaeso_instances::files::read(path)?)
}
