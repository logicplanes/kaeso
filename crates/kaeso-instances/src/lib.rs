#![forbid(unsafe_code)]

pub mod address;
pub mod files;
pub mod keyring;
pub mod list;
pub mod paths;
pub mod sign_in;

use std::path::PathBuf;

pub use list::{Instance, List, Store, VERSION};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("can't use {}: {source}", path.display())]
    File {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("another program has held {} for more than ten seconds", path.display())]
    Busy { path: PathBuf },
    #[error("a newer Kaeso wrote {}", path.display())]
    Newer { path: PathBuf },
    #[error("{} can't be read", path.display())]
    Broken { path: PathBuf },
}

impl Error {
    pub(crate) fn file(path: &std::path::Path, source: std::io::Error) -> Error {
        Error::File {
            path: path.to_owned(),
            source,
        }
    }
}
