use std::process::{Command, Stdio};

// The address goes to the system's opener as one argument, never through a shell; on Windows
// `rundll32` takes it as it is, where `cmd /c start` would read `&` as a second command.
pub fn open(address: &str) -> bool {
    let mut command = if cfg!(target_os = "macos") {
        Command::new("open")
    } else if cfg!(windows) {
        let mut command = Command::new("rundll32");
        command.arg("url.dll,FileProtocolHandler");
        command
    } else {
        Command::new("xdg-open")
    };
    crate::programs::of_the_system(&mut command);
    command
        .arg(address)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .is_ok()
}
