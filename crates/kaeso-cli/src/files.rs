use std::fs::{File, OpenOptions, TryLockError};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::error::{Failure, Outcome};
use crate::i18n::tr;

const LOCK_WAIT: Duration = Duration::from_secs(10);
const LOCK_RETRY: Duration = Duration::from_millis(25);

#[derive(Debug)]
pub struct Locked {
    _file: File,
}

fn private_dir(dir: &Path) -> std::io::Result<()> {
    if dir.is_dir() {
        return Ok(());
    }
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(dir)
}

fn private_file(options: &mut OpenOptions) -> &mut OpenOptions {
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(options, 0o600);
    options
}

// An exclusive advisory lock on a file beside the data (flock on Unix, LockFileEx on Windows),
// held for one read-change-write and released when the handle closes, also when a writer dies.
pub fn lock(dir: &Path, name: &str) -> Outcome<Locked> {
    private_dir(dir).map_err(|e| Failure::file(dir, &e))?;
    let path = dir.join(name);
    let file = private_file(OpenOptions::new().create(true).truncate(false).write(true))
        .open(&path)
        .map_err(|e| Failure::file(&path, &e))?;
    let started = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(Locked { _file: file }),
            Err(TryLockError::Error(e)) => return Err(Failure::file(&path, &e)),
            Err(TryLockError::WouldBlock) if started.elapsed() < LOCK_WAIT => {
                std::thread::sleep(LOCK_RETRY);
            }
            Err(TryLockError::WouldBlock) => {
                let path = path.display();
                return Err(Failure::failed(tr!(
                    "Another program has held {path} for more than ten seconds.",
                    "Ein anderes Programm hält {path} seit über zehn Sekunden.",
                    "另一个程序占用 {path} 已超过十秒。"
                ))
                .hint(tr!(
                    "Close other kaeso commands and Kaeso apps that hang, then try again.",
                    "Beenden Sie hängende kaeso-Befehle und Kaeso-Apps und versuchen Sie es erneut.",
                    "请关闭卡住的 kaeso 命令和 Kaeso 应用，然后重试。"
                )));
            }
        }
    }
}

// Readers never see half a file: the new content is written beside the old one, flushed to disk
// and renamed over it, which every supported system does in one step.
pub fn replace(path: &Path, content: &[u8]) -> Outcome<()> {
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(format!(".{}.tmp", std::process::id()));
    let temporary: PathBuf = path.with_file_name(name);
    let written = (|| {
        let mut file = private_file(OpenOptions::new().create(true).truncate(true).write(true))
            .open(&temporary)?;
        file.write_all(content)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&temporary, path)
    })();
    written.map_err(|e| {
        let _ = std::fs::remove_file(&temporary);
        Failure::file(path, &e)
    })
}

pub fn read(path: &Path) -> Outcome<Option<Vec<u8>>> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Failure::file(path, &e)),
    }
}
