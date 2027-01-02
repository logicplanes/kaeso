#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::print_stdout,
    unreachable_pub
)]

use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::exit;
use std::sync::Arc;
use std::time::{Duration, Instant};

use kaeso_desktop::host::{Host, Name, Task};
use serde_json::{Value, json};

// Plays the kaeso command for the tests: `stand-in.json` in the folder of the instance list says, for each of its commands,
// what every call in turn prints and how it ends.
fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let folder = PathBuf::from(std::env::var_os("KAESO_CONFIG_DIR").unwrap());
    match arguments.first().map(String::as_str) {
        Some("hold") => hold(&folder.join(&arguments[1]), || {
            println!("held");
            let _ = std::io::stdout().flush();
        }),
        Some("app-that-crashes") => crash(&folder),
        _ => play(&folder, &arguments),
    }
}

fn play(folder: &Path, arguments: &[String]) {
    let known = [
        "check", "list", "up", "down", "restart", "update", "remove", "logs", "servers",
    ];
    let command = known
        .into_iter()
        .find(|known| arguments.iter().any(|argument| argument == known))
        .unwrap();
    let before = std::fs::read_to_string(folder.join(format!("{command}.calls")))
        .map(|calls| calls.lines().count())
        .unwrap_or_default();
    let variables: Vec<String> = std::env::vars_os()
        .map(|(name, _)| name.to_string_lossy().into_owned())
        .collect();
    let call = json!({
        "arguments": arguments,
        "variables": variables,
        "language": std::env::var("KAESO_LANG").ok(),
        "folder": std::env::current_dir().unwrap(),
    });
    let mut calls = OpenOptions::new()
        .create(true)
        .append(true)
        .open(folder.join(format!("{command}.calls")))
        .unwrap();
    writeln!(calls, "{call}").unwrap();

    let script: Value =
        serde_json::from_slice(&std::fs::read(folder.join("stand-in.json")).unwrap()).unwrap();
    let turns = script[command].as_array().unwrap();
    let turn = &turns[before.min(turns.len() - 1)];
    if let Some(name) = turn["starts"].as_str() {
        start(
            name,
            turn["outside"].as_bool().unwrap_or(false),
            turn["inherits"].as_bool().unwrap_or(false),
        );
    }
    let mut out = std::io::stdout().lock();
    if let Some(file) = turn["play"].as_str() {
        let pause = Duration::from_millis(turn["pause"].as_u64().unwrap_or_default());
        for line in std::fs::read(file)
            .unwrap()
            .split_inclusive(|byte| *byte == b'\n')
        {
            out.write_all(line).unwrap();
            out.flush().unwrap();
            std::thread::sleep(pause);
        }
    }
    if let Some(text) = turn["print"].as_str() {
        out.write_all(text.as_bytes()).unwrap();
    }
    out.flush().unwrap();
    match turn["ends"].as_str() {
        Some("waits") => {
            std::io::stdin().read_to_end(&mut Vec::new()).unwrap();
            File::create(folder.join(format!("{command}.stopped"))).unwrap();
            writeln!(
                out,
                r#"{{"event":"failed","error":{{"message":"Stopped.","reason":"cancelled"}}}}"#
            )
            .unwrap();
            exit(11);
        }
        // A word more would end it of itself once nobody reads.
        Some("hangs") => hold(&folder.join(format!("{command}.held")), || {}),
        _ => {}
    }
}

fn start(name: &str, outside: bool, inherits: bool) {
    let mut command = std::process::Command::new(std::env::current_exe().unwrap());
    command.args(["hold", name]);
    #[cfg(windows)]
    if outside {
        use std::os::windows::process::CommandExt;
        const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
        command.creation_flags(CREATE_BREAKAWAY_FROM_JOB);
    }
    #[cfg(unix)]
    if outside {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    command.stdin(std::process::Stdio::null());
    if inherits {
        let mut child = command.spawn().unwrap();
        std::thread::spawn(move || child.wait());
        return;
    }
    let mut child = command
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    // It holds the file once it says so.
    child
        .stdout
        .take()
        .unwrap()
        .read_exact(&mut [0; 4])
        .unwrap();
    std::thread::spawn(move || child.wait());
}

// Whoever locks the file learns when this program ends, however it ends.
fn hold(path: &Path, held: impl Fn()) -> ! {
    let file = File::create(path).unwrap();
    file.lock().unwrap();
    held();
    let leave = path.with_extension("leave");
    let until = Instant::now() + Duration::from_secs(120);
    while Instant::now() < until && !leave.exists() {
        std::thread::sleep(Duration::from_millis(20));
    }
    exit(1);
}

fn crash(folder: &Path) {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let host = Arc::new(Host::new(
        Some(std::env::current_exe().unwrap()),
        std::env::vars_os().collect(),
    ));
    let task = Task::SetUp {
        name: Name::try_from("local".to_owned()).unwrap(),
        port: None,
        local_servers: false,
    };
    let held = folder.join("up.held");
    runtime.block_on(async {
        let job = host.begin(task).unwrap();
        tokio::select! {
            _ = job.run(|| {}) => {}
            () = crash_once_held(&held) => {}
        }
    });
}

// It crashes in here, while the job is still running: a job that is dropped ends its command in an orderly way.
async fn crash_once_held(path: &Path) {
    while !File::open(path).is_ok_and(|file| file.try_lock().is_err()) {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    std::process::abort();
}
