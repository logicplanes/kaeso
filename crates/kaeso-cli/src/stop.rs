use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use tokio::sync::watch;

use crate::error::{Code, Failure, Reason};
use crate::i18n::tr;

/// How Ctrl+C reaches a command with a step that must not end halfway. Without one it ends the
/// command at once. `kaeso setup` makes a key and then writes the settings that use it: cut off
/// between the two, a working key stays on the instance that nobody knows of.
pub struct Stop {
    asked: watch::Sender<bool>,
    listening: AtomicBool,
    step: Mutex<Step>,
    told: Mutex<Vec<String>>,
}

#[derive(Clone, Default)]
pub enum Step {
    /// Nothing is half done.
    #[default]
    Free,
    /// The instance makes the key of this name, and nothing uses it yet.
    Making(String),
    /// The settings are written. The key of this id, which nothing uses any more, is being
    /// archived.
    Finishing(Option<String>),
    /// The updater of the local install of this name is stopped, so that it installs nothing
    /// while the command changes the install.
    Updater(String),
}

pub struct Listening<'a>(&'a Stop);

impl Drop for Listening<'_> {
    fn drop(&mut self) {
        self.0.listening.store(false, Ordering::SeqCst);
    }
}

impl Default for Stop {
    fn default() -> Stop {
        Stop {
            asked: watch::Sender::new(false),
            listening: AtomicBool::new(false),
            step: Mutex::default(),
            told: Mutex::default(),
        }
    }
}

impl Stop {
    /// While this is held, the first Ctrl+C is the command's own to answer.
    pub fn listen(&self) -> Listening<'_> {
        self.listening.store(true, Ordering::SeqCst);
        Listening(self)
    }

    /// Ctrl+C came. Whether the command ends by itself, so it gets the time to.
    pub fn ask(&self) -> bool {
        self.asked.send_replace(true);
        self.listening.load(Ordering::SeqCst)
    }

    pub fn is_asked(&self) -> bool {
        *self.asked.borrow()
    }

    pub async fn asked(&self) {
        // Fails only when the sender is gone, which `self` holds.
        let _ = self.asked.subscribe().wait_for(|asked| *asked).await;
    }

    pub fn enter(&self, step: Step) {
        *self.step.lock().unwrap_or_else(PoisonError::into_inner) = step;
    }

    pub fn step(&self) -> Step {
        self.step
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// What became of one tool, which a second Ctrl+C would otherwise leave unsaid.
    pub fn tell(&self, result: &str) {
        self.told
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(result.to_owned());
    }

    /// Why the command goes on for a moment after the first Ctrl+C.
    pub fn notice(&self) -> Option<String> {
        match self.step() {
            Step::Free | Step::Finishing(None) => None,
            Step::Making(name) => Some(tr!(
                "Stopping as soon as the key \"{name}\" is archived; Ctrl+C once more stops now.",
                "Bricht ab, sobald der Schlüssel „{name}“ archiviert ist; ein weiteres Strg+C bricht sofort ab.",
                "密钥“{name}”归档后即停止；再按一次 Ctrl+C 立即停止。"
            )),
            Step::Finishing(Some(_)) => Some(tr!(
                "Stopping as soon as the key that was replaced or undone is archived; Ctrl+C once more stops now.",
                "Bricht ab, sobald der ersetzte oder nicht mehr gebrauchte Schlüssel archiviert ist; ein weiteres Strg+C bricht sofort ab.",
                "被替换或不再使用的密钥归档后即停止；再按一次 Ctrl+C 立即停止。"
            )),
            Step::Updater(_) => Some(tr!(
                "Stopping as soon as the updater runs again; Ctrl+C once more stops now.",
                "Bricht ab, sobald der Updater wieder läuft; ein weiteres Strg+C bricht sofort ab.",
                "更新器恢复运行后即停止；再按一次 Ctrl+C 立即停止。"
            )),
        }
    }

    /// The end after the second Ctrl+C: what was done by then, and the key that may be left.
    pub fn cut_off(&self) -> Failure {
        let mut hint = self
            .told
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        match self.step() {
            Step::Free | Step::Finishing(None) => {}
            Step::Making(name) => hint.push(archive_it(&name, None)),
            Step::Finishing(Some(id)) => hint.push(archive_id(&id)),
            Step::Updater(name) => hint.push(tr!(
                "The updater of Kaeso \"{name}\" stands still; `kaeso up {name}` starts it and everything else that is missing.",
                "Der Updater von Kaeso „{name}“ steht still; `kaeso up {name}` startet ihn und alles andere, was fehlt.",
                "Kaeso“{name}”的更新器已停止；可用 `kaeso up {name}` 启动它及其他缺少的服务。"
            )),
        }
        if hint.is_empty() {
            stopped()
        } else {
            stopped().hint(hint.join("\n"))
        }
    }
}

/// What ends a command: Ctrl+C, and for a command that must not be cut off or leave Docker at work also the signals that
/// `kill`, a time limit or a terminal that closes send.
/// For a program that watches the command, also the end of its standard input.
pub struct Ends {
    #[cfg(unix)]
    others: Vec<tokio::signal::unix::Signal>,
    closed: Option<tokio::sync::oneshot::Receiver<()>>,
}

// A thread of its own: the runtime waits for its own reads of standard input when it ends, and
// this one may never return.
fn input_closed() -> tokio::sync::oneshot::Receiver<()> {
    #[cfg(windows)]
    crate::programs::on_a_terminal();
    let (told, closed) = tokio::sync::oneshot::channel();
    std::thread::spawn(move || {
        let _ = std::io::copy(&mut std::io::stdin().lock(), &mut std::io::sink());
        let _ = told.send(());
    });
    closed
}

async fn until(closed: &mut Option<tokio::sync::oneshot::Receiver<()>>) {
    match closed {
        Some(closed) => {
            let _ = closed.await;
        }
        None => std::future::pending().await,
    }
}

impl Ends {
    #[cfg(unix)]
    pub fn listen(careful: bool, watched: bool) -> Ends {
        use tokio::signal::unix::{SignalKind, signal};
        let mut kinds = Vec::new();
        if careful {
            kinds.push(SignalKind::terminate());
            if !hang_ups_are_ignored() {
                kinds.push(SignalKind::hangup());
            }
        }
        Ends {
            others: kinds
                .into_iter()
                .filter_map(|kind| signal(kind).ok())
                .collect(),
            closed: watched.then(input_closed),
        }
    }

    #[cfg(not(unix))]
    pub fn listen(_careful: bool, watched: bool) -> Ends {
        Ends {
            closed: watched.then(input_closed),
        }
    }

    pub async fn next(&mut self) {
        #[cfg(unix)]
        {
            let other = std::future::poll_fn(|cx| {
                if self
                    .others
                    .iter_mut()
                    .any(|signal| signal.poll_recv(cx).is_ready())
                {
                    std::task::Poll::Ready(())
                } else {
                    std::task::Poll::Pending
                }
            });
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {}
                () = other => {}
                () = until(&mut self.closed) => {}
            }
        }
        #[cfg(not(unix))]
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            () = until(&mut self.closed) => {}
        }
    }
}

// `nohup` has them ignored, and listening would end that. A program started from here inherits
// it, so a shell that lives through one tells.
#[cfg(unix)]
fn hang_ups_are_ignored() -> bool {
    std::process::Command::new("sh")
        .args(["-c", "kill -HUP $$; echo ignored"])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .is_ok_and(|ran| ran.stdout.starts_with(b"ignored"))
}

pub fn stopped() -> Failure {
    Failure::new(Code::Cancelled, tr!("Stopped.", "Abgebrochen.", "已停止。"))
        .because(Reason::Cancelled)
}

/// A key without a name at hand that nothing uses and that may still work.
pub fn archive_id(id: &str) -> String {
    tr!(
        "The key {id}, which nothing uses any more, may still work: `kaeso key archive {id} --mine` archives it.",
        "Der Schlüssel {id}, den nichts mehr verwendet, funktioniert möglicherweise noch: `kaeso key archive {id} --mine` archiviert ihn.",
        "已不再使用的密钥 {id} 可能仍然有效：`kaeso key archive {id} --mine` 可将其归档。"
    )
}

/// What to do about a key that may be left on the instance with nothing that uses it. By its id
/// where that is known: another setup's key on this machine has the same name.
pub fn archive_it(name: &str, id: Option<&str>) -> String {
    let id = id.unwrap_or("ID");
    tr!(
        "A key named \"{name}\" that nothing uses may be left: `kaeso key list --mine` shows it with its id, and `kaeso key archive {id} --mine` archives it.",
        "Möglicherweise bleibt ein Schlüssel namens „{name}“ zurück, den nichts verwendet: `kaeso key list --mine` zeigt ihn mit seiner ID, und `kaeso key archive {id} --mine` archiviert ihn.",
        "可能留下了一个名为“{name}”且无人使用的密钥：`kaeso key list --mine` 会显示它及其 ID，`kaeso key archive {id} --mine` 可将其归档。"
    )
}
