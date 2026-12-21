use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::Error;

// Far above any settings file a tool writes; a larger one is read neither whole nor at all.
pub(crate) const MAX_SETTINGS_BYTES: u64 = 4 * 1024 * 1024;

// What a file holds, `None` when there is none. A link to nothing, a folder where the file
// belongs, a file on the way where a folder belongs, or a file too large are told apart, so
// the person learns which.
pub(crate) fn read(path: &Path) -> Result<Option<Vec<u8>>, Error> {
    let meta = match std::fs::metadata(path) {
        Ok(meta) => meta,
        Err(e) if e.kind() == ErrorKind::NotFound => {
            if std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink()) {
                return Err(Error::BrokenLink {
                    path: path.to_owned(),
                });
            }
            if let Some(file) = file_on_the_way(path) {
                return Err(Error::NotAFolder { path: file });
            }
            return Ok(None);
        }
        Err(e) => return Err(classify(path, e)),
    };
    if meta.is_dir() {
        return Err(Error::IsAFolder {
            path: path.to_owned(),
        });
    }
    if meta.len() > MAX_SETTINGS_BYTES {
        return Err(Error::TooLarge {
            path: path.to_owned(),
            bytes: meta.len(),
        });
    }
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(classify(path, e)),
    }
}

// The nearest existing step on the way to `path` when it is a file rather than a folder, such
// as a `~/.codex` file where Codex keeps a folder.
pub(crate) fn file_on_the_way(path: &Path) -> Option<PathBuf> {
    path.ancestors()
        .skip(1)
        .filter(|a| !a.as_os_str().is_empty())
        .find_map(|a| match std::fs::metadata(a) {
            Ok(m) if m.is_dir() => Some(None),
            Ok(_) => Some(Some(a.to_owned())),
            Err(_) => None,
        })
        .flatten()
}

pub(crate) fn classify(path: &Path, e: std::io::Error) -> Error {
    let path = path.to_owned();
    match e.kind() {
        _ if in_use(&e) => Error::InUse { path },
        ErrorKind::PermissionDenied => Error::NoAccess { path },
        ErrorKind::ReadOnlyFilesystem => Error::ReadOnly { path },
        ErrorKind::IsADirectory => Error::IsAFolder { path },
        ErrorKind::NotADirectory => Error::NotAFolder {
            path: file_on_the_way(&path).unwrap_or(path),
        },
        _ if is_link_loop(&e) => Error::BrokenLink { path },
        ErrorKind::StorageFull => Error::Full { path },
        _ => Error::File { path, source: e },
    }
}

// ELOOP: a link that leads back to itself (Linux 40, macOS 62).
fn is_link_loop(e: &std::io::Error) -> bool {
    match e.raw_os_error() {
        Some(40) => cfg!(target_os = "linux"),
        Some(62) => cfg!(target_os = "macos"),
        _ => false,
    }
}

// Windows refuses to replace a file another program has open: ERROR_SHARING_VIOLATION (32)
// and ERROR_LOCK_VIOLATION (33).
pub(crate) fn in_use(e: &std::io::Error) -> bool {
    cfg!(windows) && matches!(e.raw_os_error(), Some(32 | 33))
}

// Before anything is written: a file the person made read-only stays so, and a folder kaeso
// can't write in is found before the first file of a tool changes.
pub(crate) fn check_writable(path: &Path) -> Result<(), Error> {
    if let Some(file) = file_on_the_way(path) {
        return Err(Error::NotAFolder { path: file });
    }
    match std::fs::metadata(path) {
        Ok(m) if m.is_dir() => {
            return Err(Error::IsAFolder {
                path: path.to_owned(),
            });
        }
        Ok(m) if m.permissions().readonly() => {
            return Err(Error::ReadOnly {
                path: path.to_owned(),
            });
        }
        _ => {}
    }
    let Some(dir) = path
        .ancestors()
        .skip(1)
        .find(|a| !a.as_os_str().is_empty() && a.is_dir())
    else {
        return Ok(());
    };
    let probe = dir.join(format!(".kaeso-{}.probe", uuid::Uuid::now_v7().simple()));
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
    {
        Ok(file) => {
            drop(file);
            let _ = std::fs::remove_file(&probe);
            Ok(())
        }
        Err(e) => Err(classify(dir, e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests_support::temp_home;

    #[test]
    fn a_folder_a_file_on_the_way_a_huge_file_and_a_link_to_nothing_are_told_apart() {
        let home = temp_home();
        std::fs::write(home.join(".codex"), "not a folder").unwrap();
        assert!(matches!(
            read(&home.join(".codex/config.toml")),
            Err(Error::NotAFolder { path }) if path == home.join(".codex")
        ));
        std::fs::create_dir_all(home.join(".claude/settings.json")).unwrap();
        assert!(matches!(
            read(&home.join(".claude/settings.json")),
            Err(Error::IsAFolder { .. })
        ));
        let big = home.join("big.json");
        let file = std::fs::File::create(&big).unwrap();
        file.set_len(MAX_SETTINGS_BYTES + 1).unwrap();
        assert!(matches!(read(&big), Err(Error::TooLarge { .. })));
        assert_eq!(read(&home.join("nothing.json")).unwrap(), None);
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(home.join("gone.json"), home.join("dangling.json")).unwrap();
            assert!(matches!(
                read(&home.join("dangling.json")),
                Err(Error::BrokenLink { .. })
            ));
            std::os::unix::fs::symlink(home.join("loop.json"), home.join("loop.json")).unwrap();
            assert!(matches!(
                read(&home.join("loop.json")),
                Err(Error::BrokenLink { .. })
            ));
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_read_only_file_or_folder_is_found_before_anything_is_written() {
        use std::os::unix::fs::PermissionsExt;
        let home = temp_home();
        let file = home.join("settings.json");
        std::fs::write(&file, "{}").unwrap();
        check_writable(&file).unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o444)).unwrap();
        assert!(matches!(check_writable(&file), Err(Error::ReadOnly { path }) if path == file));
        let locked = home.join("locked");
        std::fs::create_dir_all(&locked).unwrap();
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o500)).unwrap();
        let inside = locked.join("sub/settings.json");
        let refused = check_writable(&inside);
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o700)).unwrap();
        // Root writes anywhere; the check only matters for everyone else.
        if !is_root() {
            assert!(matches!(refused, Err(Error::NoAccess { path }) if path == locked));
        }
        assert!(
            std::fs::read_dir(&locked).unwrap().next().is_none(),
            "no probe left"
        );
    }

    #[cfg(unix)]
    fn is_root() -> bool {
        std::process::Command::new("id")
            .arg("-u")
            .output()
            .is_ok_and(|o| o.stdout.starts_with(b"0\n"))
    }
}
