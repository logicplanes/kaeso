#![allow(unsafe_code)]

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use tokio::process::{ChildStdin, ChildStdout, Command};

// The command cleans up after itself within a few seconds of its input closing; one that doesn't is ended.
const TO_FINISH: Duration = Duration::from_secs(15);

#[derive(Debug)]
pub(super) struct Child {
    process: tokio::process::Child,
    input: Option<ChildStdin>,
    #[cfg(windows)]
    job: Option<job::Job>,
}

impl Child {
    pub(super) async fn start(
        program: &Path,
        arguments: Vec<String>,
        environment: Vec<(OsString, OsString)>,
    ) -> io::Result<(Self, ChildStdout)> {
        let mut command = Command::new(program);
        command
            .args(arguments)
            .env_clear()
            .envs(environment)
            .current_dir(outside())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        let mut process = system::spawn(command).await?;
        let input = process.stdin.take();
        let output = process
            .stdout
            .take()
            .ok_or_else(|| io::Error::from(io::ErrorKind::BrokenPipe))?;
        #[cfg(windows)]
        let job = job::Job::holding(&process).ok();
        Ok((
            Self {
                process,
                input,
                #[cfg(windows)]
                job,
            },
            output,
        ))
    }

    pub(super) async fn ended(&mut self) {
        let _ = self.process.wait().await;
    }

    // Closing its input is how the command hears that it shall stop, on every system.
    pub(super) fn ask_to_stop(&mut self) {
        self.input = None;
    }

    pub(super) async fn finish(mut self) {
        if tokio::time::timeout(TO_FINISH, self.process.wait())
            .await
            .is_err()
        {
            self.end().await;
        }
    }

    // Reading its output to the end no longer matters, so the command and what it started go at once.
    pub(super) async fn end(mut self) {
        #[cfg(unix)]
        if let Some(id) = self.process.id() {
            system::end_group(id);
        }
        #[cfg(windows)]
        drop(self.job.take());
        let _ = self.process.kill().await;
    }
}

// A program keeps the folder it runs in from being moved or deleted: the app's own folder during its removal, or an
// AppImage's mount.
fn outside() -> PathBuf {
    std::env::home_dir()
        .filter(|home| home.is_dir())
        .unwrap_or_else(std::env::temp_dir)
}

#[cfg(unix)]
mod system {
    use std::io;
    use std::sync::OnceLock;
    use std::sync::mpsc::{Sender, channel};

    use tokio::process::{Child, Command};
    use tokio::runtime::Handle;

    type Task = Box<dyn FnOnce() + Send>;

    // Linux sends the signal below when the thread that started the program ends, not when the app does, and the runtime ends
    // threads it no longer needs. This one stays as long as the app.
    fn starter() -> Option<&'static Sender<Task>> {
        static STARTER: OnceLock<Option<Sender<Task>>> = OnceLock::new();
        STARTER
            .get_or_init(|| {
                let (sender, tasks) = channel::<Task>();
                std::thread::Builder::new()
                    .name("kaeso-command".to_owned())
                    .spawn(move || tasks.into_iter().for_each(|task| task()))
                    .ok()
                    .map(|_| sender)
            })
            .as_ref()
    }

    pub(super) async fn spawn(mut command: Command) -> io::Result<Child> {
        // A group of its own, so that ending it reaches what the command started, and a terminal's Ctrl+C doesn't.
        command.process_group(0);
        let app = std::process::id();
        // SAFETY: between fork and exec only prctl and getppid run, both async-signal-safe.
        unsafe {
            command.pre_exec(move || {
                if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM) != 0 {
                    return Err(io::Error::last_os_error());
                }
                // The app may have ended before the line above took hold.
                if u32::try_from(libc::getppid()) != Ok(app) {
                    return Err(io::Error::from_raw_os_error(libc::ESRCH));
                }
                Ok(())
            });
        }
        let (answer, started) = tokio::sync::oneshot::channel();
        let runtime = Handle::current();
        let gone = || io::Error::from(io::ErrorKind::BrokenPipe);
        starter()
            .ok_or_else(gone)?
            .send(Box::new(move || {
                let _runtime = runtime.enter();
                let _ = answer.send(command.spawn());
            }))
            .map_err(|_| gone())?;
        started.await.map_err(|_| gone())?
    }

    pub(super) fn end_group(leader: u32) {
        if let Ok(group) = i32::try_from(leader)
            && group > 1
        {
            // SAFETY: a plain system call. The leader hasn't been waited for yet, so its id can't be another program's.
            unsafe { libc::kill(-group, libc::SIGKILL) };
        }
    }
}

#[cfg(windows)]
mod system {
    use std::io;

    use tokio::process::{Child, Command};
    use windows::Win32::System::Threading::CREATE_NO_WINDOW;

    // The command's console exists without a window, and docker, which it starts, shares it.
    pub(super) async fn spawn(mut command: Command) -> io::Result<Child> {
        command.creation_flags(CREATE_NO_WINDOW.0);
        command.spawn()
    }
}

// Windows ends everything in a job when its last handle closes, and it closes the app's handles however the app ends.
#[cfg(windows)]
mod job {
    use std::io;
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_BREAKAWAY_OK,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JobObjectExtendedLimitInformation, SetInformationJobObject,
    };
    use windows::core::PCWSTR;

    #[derive(Debug)]
    pub(super) struct Job(#[allow(dead_code)] OwnedHandle);

    impl Job {
        pub(super) fn holding(process: &tokio::process::Child) -> io::Result<Self> {
            let process = process
                .raw_handle()
                .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            // Docker Desktop, which the command may start, has to outlive the app, so the command may start it outside the job.
            limits.BasicLimitInformation.LimitFlags =
                JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_BREAKAWAY_OK;
            let size = u32::try_from(size_of_val(&limits)).map_err(io::Error::other)?;
            // SAFETY: the job's handle is new and owned here, `limits` outlives the call that reads it, and the process's
            // handle is open while its `Child` is borrowed.
            unsafe {
                let job = CreateJobObjectW(None, PCWSTR::null())?;
                let owned = OwnedHandle::from_raw_handle(job.0);
                let job = HANDLE(owned.as_raw_handle());
                SetInformationJobObject(
                    job,
                    JobObjectExtendedLimitInformation,
                    (&raw const limits).cast(),
                    size,
                )?;
                AssignProcessToJobObject(job, HANDLE(process))?;
                Ok(Self(owned))
            }
        }
    }
}
