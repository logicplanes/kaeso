use std::collections::{BTreeMap, VecDeque};
use std::fs::{File, OpenOptions, TryLockError};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError, mpsc};
use std::time::{Duration, Instant};

use crate::Error;

const LOCK_WAIT: Duration = Duration::from_secs(10);

#[derive(Debug)]
pub struct Locked {
    // Declared first, so the file is let go before the next thread's turn comes.
    _file: File,
    _turn: Turn,
}

// Windows may release a lock some time after its handle is closed, so it is let go explicitly.
impl Drop for Locked {
    fn drop(&mut self) {
        let _ = self._file.unlock();
    }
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
//
// Waiters take their turn in the order they came, so a writer that takes the lock again as soon
// as it lets go can't keep another one out until it gives up: threads of one program queue for a
// turn, and programs wait in the system's lock. Windows hands the lock to the program that asked
// first; Unix wakes the waiters when the lock is let go, and they then race a writer that asks
// again. Polling instead lost to such a writer on every round when writes were slow.
pub fn lock(dir: &Path, name: &str) -> Result<Locked, Error> {
    lock_within(dir, name, LOCK_WAIT)
}

fn lock_within(dir: &Path, name: &str, wait: Duration) -> Result<Locked, Error> {
    let deadline = Instant::now() + wait;
    private_dir(dir).map_err(|e| Error::file(dir, e))?;
    let path = dir.join(name);
    let turn = Turn::wait(&path, deadline)?;
    let file = private_file(OpenOptions::new().create(true).truncate(false).write(true))
        .open(&path)
        .map_err(|e| Error::file(&path, e))?;
    let file = lock_file(file, path, deadline)?;
    Ok(Locked {
        _file: file,
        _turn: turn,
    })
}

// The system's lock waits without a limit, so a helper thread waits for it. A caller that gives
// up leaves the lock to that thread, which lets it go as soon as it has it: nobody takes it. While
// another program holds the lock that long, each such caller leaves one waiting thread behind.
fn lock_file(file: File, path: PathBuf, deadline: Instant) -> Result<File, Error> {
    match file.try_lock() {
        Ok(()) => return Ok(file),
        Err(TryLockError::Error(e)) => return Err(Error::file(&path, e)),
        Err(TryLockError::WouldBlock) => {}
    }
    let left = deadline.saturating_duration_since(Instant::now());
    if left.is_zero() {
        return Err(Error::Busy { path });
    }
    let (send, taken) = mpsc::sync_channel(1);
    std::thread::Builder::new()
        .name("kaeso-instances-lock".to_owned())
        .stack_size(64 * 1024)
        .spawn(move || {
            let locked = loop {
                match file.lock() {
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                    locked => break locked,
                }
            };
            if let Err(mpsc::SendError(Ok(file))) = send.send(locked.map(|()| file)) {
                let _ = file.unlock();
            }
        })
        .map_err(|e| Error::file(&path, e))?;
    match taken.recv_timeout(left) {
        Ok(Ok(file)) => Ok(file),
        Ok(Err(e)) => Err(Error::file(&path, e)),
        Err(mpsc::RecvTimeoutError::Timeout) => Err(Error::Busy { path }),
        Err(mpsc::RecvTimeoutError::Disconnected) => Err(Error::file(
            &path,
            std::io::Error::other("the thread waiting for the lock ended"),
        )),
    }
}

// The threads of this program waiting for each lock file, first come first: the first one holds
// the turn until its `Locked` is dropped.
static TURNS: Mutex<BTreeMap<PathBuf, VecDeque<u64>>> = Mutex::new(BTreeMap::new());
static TURN_CHANGED: Condvar = Condvar::new();
static TICKETS: AtomicU64 = AtomicU64::new(0);

#[derive(Debug)]
struct Turn {
    path: PathBuf,
    ticket: u64,
}

fn turns() -> MutexGuard<'static, BTreeMap<PathBuf, VecDeque<u64>>> {
    TURNS.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Turn {
    fn wait(path: &Path, deadline: Instant) -> Result<Turn, Error> {
        let ticket = TICKETS.fetch_add(1, Ordering::Relaxed);
        let mut waiting = turns();
        waiting
            .entry(path.to_owned())
            .or_default()
            .push_back(ticket);
        let turn = Turn {
            path: path.to_owned(),
            ticket,
        };
        loop {
            if waiting.get(path).and_then(VecDeque::front) == Some(&ticket) {
                drop(waiting);
                return Ok(turn);
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                drop(waiting);
                drop(turn);
                return Err(Error::Busy {
                    path: path.to_owned(),
                });
            }
            waiting = TURN_CHANGED
                .wait_timeout(waiting, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        let mut waiting = turns();
        if let Some(queue) = waiting.get_mut(&self.path) {
            queue.retain(|&ticket| ticket != self.ticket);
            if queue.is_empty() {
                waiting.remove(&self.path);
            }
        }
        drop(waiting);
        TURN_CHANGED.notify_all();
    }
}

// Readers never see half a file: the new content is written beside the old one, flushed to disk
// and renamed over it, which every supported system does in one step.
pub fn replace(path: &Path, content: &[u8]) -> Result<(), Error> {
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
        Error::file(path, e)
    })
}

pub fn read(path: &Path) -> Result<Option<Vec<u8>>, Error> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Error::file(path, e)),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    use super::*;

    fn folder(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("kaeso-instances-{name}-{}", uuid::Uuid::now_v7()))
    }

    // A writer that takes the lock again as soon as it lets go, as the app and the kaeso command
    // do when they change the list several times in a row.
    fn busy_writer(dir: &Path, hold: Duration, stop: &AtomicBool, writes: &AtomicUsize) {
        while !stop.load(Ordering::Relaxed) {
            let held = lock_within(dir, "test.lock", Duration::from_secs(10)).unwrap();
            writes.fetch_add(1, Ordering::Relaxed);
            std::thread::sleep(hold);
            drop(held);
        }
    }

    #[test]
    fn a_waiter_gets_its_turn_between_the_writes_of_a_busy_writer() {
        let dir = folder("turn");
        let stop = Arc::new(AtomicBool::new(false));
        let writes = Arc::new(AtomicUsize::new(0));
        let writer = {
            let (dir, stop, writes) = (dir.clone(), Arc::clone(&stop), Arc::clone(&writes));
            std::thread::spawn(move || busy_writer(&dir, Duration::from_millis(5), &stop, &writes))
        };
        while writes.load(Ordering::Relaxed) < 3 {
            std::thread::sleep(Duration::from_millis(1));
        }

        let started = Instant::now();
        let turn = lock_within(&dir, "test.lock", Duration::from_secs(2));
        let waited = started.elapsed();
        let got = turn.map(drop);
        stop.store(true, Ordering::Relaxed);
        writer.join().unwrap();
        let _ = std::fs::remove_dir_all(&dir);

        assert!(got.is_ok(), "{got:?} after {waited:?}");
        // Its turn comes after the write in progress, not after some lucky poll.
        assert!(waited < Duration::from_millis(500), "waited {waited:?}");
    }

    const BUSY_DIR: &str = "KAESO_INSTANCES_TEST_BUSY_DIR";

    // Run by the test below as a program of its own: writes until the test ends or 5 s passed.
    #[test]
    fn busy_writer_program() {
        let Some(dir) = std::env::var_os(BUSY_DIR) else {
            return;
        };
        let dir = PathBuf::from(dir);
        let stop = AtomicBool::new(false);
        let writes = AtomicUsize::new(0);
        std::thread::scope(|scope| {
            scope.spawn(|| busy_writer(&dir, Duration::from_millis(5), &stop, &writes));
            let started = Instant::now();
            while !dir.join("done").exists() && started.elapsed() < Duration::from_secs(5) {
                std::thread::sleep(Duration::from_millis(5));
            }
            stop.store(true, Ordering::Relaxed);
        });
    }

    // Windows hands the lock over in order. Unix only wakes the waiter, which can lose the race to
    // a writer that asks again on a runner with few cores; run it there with --ignored.
    #[test]
    #[cfg_attr(
        not(windows),
        ignore = "Unix wakes a waiting program but doesn't hand it the lock"
    )]
    fn a_waiter_gets_its_turn_between_the_writes_of_another_busy_program() {
        let dir = folder("program");
        std::fs::create_dir_all(&dir).unwrap();
        let mut program = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "files::tests::busy_writer_program",
                "--nocapture",
            ])
            .env(BUSY_DIR, &dir)
            .spawn()
            .unwrap();
        // Until the other program holds the lock.
        let started = Instant::now();
        let held_there = loop {
            if let Ok(file) = OpenOptions::new()
                .create(true)
                .truncate(false)
                .write(true)
                .open(dir.join("test.lock"))
            {
                match file.try_lock() {
                    Ok(()) => file.unlock().unwrap(),
                    Err(TryLockError::WouldBlock) => break true,
                    Err(TryLockError::Error(e)) => panic!("{e}"),
                }
            }
            if started.elapsed() > Duration::from_secs(5) {
                break false;
            }
            std::thread::sleep(Duration::from_millis(1));
        };
        std::thread::sleep(Duration::from_millis(50));

        let started = Instant::now();
        let got = lock_within(&dir, "test.lock", Duration::from_secs(2)).map(drop);
        let waited = started.elapsed();
        std::fs::write(dir.join("done"), b"").unwrap();
        assert!(program.wait().unwrap().success());
        let _ = std::fs::remove_dir_all(&dir);

        assert!(held_there, "the other program never held the lock");
        assert!(got.is_ok(), "{got:?} after {waited:?}");
        assert!(waited < Duration::from_millis(500), "waited {waited:?}");
    }
}
