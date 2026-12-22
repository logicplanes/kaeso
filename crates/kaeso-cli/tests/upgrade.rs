#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::{Path as Segment, State};
use axum::http::StatusCode;
use axum::response::Redirect;
use axum::routing::get;
use serde_json::Value;
use sha2::{Digest, Sha256};
use tokio::process::Command;

const VERSION: &str = env!("CARGO_PKG_VERSION");
const NEXT: &str = "99.0.0";
const EXE: &str = std::env::consts::EXE_SUFFIX;

type Files = Arc<Mutex<HashMap<String, Vec<u8>>>>;

async fn file(State(files): State<Files>, Segment(path): Segment<String>) -> (StatusCode, Vec<u8>) {
    match files.lock().unwrap().get(&path) {
        Some(body) => (StatusCode::OK, body.clone()),
        None => (StatusCode::NOT_FOUND, Vec::new()),
    }
}

// A copy of the releases page: `latest/download/<file>` redirects to the newest release's
// folder, as GitHub does.
async fn releases(latest: &'static str) -> (String, Files) {
    let files = Files::default();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}/releases", listener.local_addr().unwrap());
    let app = Router::new()
        .route(
            "/releases/latest/download/{name}",
            get(move |Segment(name): Segment<String>| async move {
                Redirect::temporary(&format!("/releases/download/v{latest}/{name}"))
            }),
        )
        .route("/releases/download/{*path}", get(file))
        .with_state(files.clone());
    tokio::spawn(async move { axum::serve(listener, app).await });
    (origin, files)
}

fn target() -> String {
    let said = std::process::Command::new(env!("CARGO_BIN_EXE_kaeso"))
        .args(["version", "--json"])
        .env("KAESO_CONFIG_DIR", temp("target"))
        .env("KAESO_CREDENTIAL_STORE", "file")
        .output()
        .unwrap();
    let said: Value = serde_json::from_slice(&said.stdout).unwrap();
    said["target"].as_str().unwrap().to_owned()
}

fn archive(version: &str, binary: &[u8]) -> (String, Vec<u8>) {
    let target = target();
    let folder = format!("kaeso-{version}-{target}");
    if cfg!(windows) {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file(format!("{folder}/LICENSE"), options)
            .unwrap();
        std::io::Write::write_all(&mut zip, b"MIT").unwrap();
        zip.start_file(format!("{folder}/kaeso.exe"), options)
            .unwrap();
        std::io::Write::write_all(&mut zip, binary).unwrap();
        (format!("{folder}.zip"), zip.finish().unwrap().into_inner())
    } else {
        let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        let mut tar = tar::Builder::new(gz);
        for (name, body, mode) in [("LICENSE", &b"MIT"[..], 0o644), ("kaeso", binary, 0o755)] {
            let mut header = tar::Header::new_gnu();
            header.set_size(body.len() as u64);
            header.set_mode(mode);
            header.set_cksum();
            tar.append_data(&mut header, format!("{folder}/{name}"), body)
                .unwrap();
        }
        (
            format!("{folder}.tar.gz"),
            tar.into_inner().unwrap().finish().unwrap(),
        )
    }
}

fn publish(files: &Files, version: &str, binary: &[u8]) -> String {
    let (name, body) = archive(version, binary);
    let sum: String = Sha256::digest(&body)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let mut files = files.lock().unwrap();
    files.insert(
        format!("v{version}/kaeso-checksums.txt"),
        format!("{sum}  {name}\n").into_bytes(),
    );
    files.insert(format!("v{version}/{name}"), body);
    name
}

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kaeso-cli-{name}-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

// A kaeso of its own in a folder of its own, as an install is.
fn installed(dir: &Path, folder: &str) -> PathBuf {
    let bin = dir.join(folder);
    std::fs::create_dir_all(&bin).unwrap();
    let binary = bin.join(format!("kaeso{EXE}"));
    std::fs::copy(env!("CARGO_BIN_EXE_kaeso"), &binary).unwrap();
    binary
}

struct Ran {
    code: i32,
    out: String,
    err: String,
}

impl Ran {
    fn json(&self) -> Value {
        serde_json::from_str(&self.out).unwrap_or_else(|_| panic!("not JSON: {}", self.out))
    }

    fn error(&self) -> Value {
        serde_json::from_str::<Value>(&self.err)
            .unwrap_or_else(|_| panic!("not JSON: {}", self.err))["error"]
            .clone()
    }
}

fn kaeso(binary: &Path, dir: &Path, origin: &str, args: &[&str]) -> Command {
    let mut command = Command::new(binary);
    command
        .args(args)
        .env_clear()
        .env("KAESO_CONFIG_DIR", dir.join("config"))
        .env("KAESO_CREDENTIAL_STORE", "file")
        .env("KAESO_DOWNLOAD_URL", origin)
        .env("KAESO_LANG", "en")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // Windows can't open a socket without it.
    if let Some(root) = std::env::var_os("SystemRoot") {
        command.env("SystemRoot", root);
    }
    command
}

fn ran(output: Output) -> Ran {
    Ran {
        code: output.status.code().unwrap(),
        out: String::from_utf8(output.stdout).unwrap(),
        err: String::from_utf8(output.stderr).unwrap(),
    }
}

async fn run(binary: &Path, dir: &Path, origin: &str, args: &[&str]) -> Ran {
    ran(output(&mut kaeso(binary, dir, origin, args)).await)
}

// Running a copy of kaeso another test thread wrote a moment ago can fail with "text file busy"
// (ETXTBSY, 26 on Linux and macOS): a process that thread forked still holds the copy open for
// writing until it runs its own program.
async fn output(command: &mut Command) -> Output {
    for _ in 0..50 {
        match command.output().await {
            Err(e) if cfg!(unix) && e.raw_os_error() == Some(26) => {
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            }
            done => return done.unwrap(),
        }
    }
    command.output().await.unwrap()
}

fn leftovers(binary: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(binary.parent().unwrap())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| *name != format!("kaeso{EXE}"))
        .collect();
    names.sort();
    names
}

#[tokio::test]
async fn version_names_the_build_and_where_it_is_installed() {
    let dir = temp("version");
    let binary = installed(&dir, "bin");
    let shown = run(&binary, &dir, "", &["version"]).await;
    assert_eq!(shown.code, 0, "{}", shown.err);
    let mut lines = shown.out.lines();
    assert_eq!(lines.next(), Some(format!("kaeso {VERSION}").as_str()));
    for label in [
        "Target",
        "Compiler  rustc ",
        "Path",
        "Updates   kaeso upgrade",
    ] {
        assert!(shown.out.contains(label), "{label} in:\n{}", shown.out);
    }
    assert!(shown.out.contains(&format!("kaeso{EXE}")), "{}", shown.out);
    assert!(!shown.out.contains(r"\\?\"), "{}", shown.out);

    let json = run(&binary, &dir, "", &["version", "--json"]).await.json();
    assert_eq!(json["version"], VERSION);
    // As a job without a home folder runs it.
    #[cfg(unix)]
    {
        let homeless = std::process::Command::new(&binary)
            .arg("version")
            .env_clear()
            .output()
            .unwrap();
        assert!(homeless.status.success(), "{homeless:?}");
    }
    assert_eq!(json["installed_by"], Value::Null);
    assert_eq!(json["upgrade_command"], "kaeso upgrade");
    assert_eq!(
        json["target"].as_str().unwrap().contains("windows"),
        cfg!(windows)
    );
    for key in ["commit", "commit_date", "rustc", "path"] {
        assert!(json.get(key).is_some(), "{key}");
    }

    let german = ran(output(kaeso(&binary, &dir, "", &["version"]).env("KAESO_LANG", "de")).await);
    assert!(german.out.contains("Zielsystem"), "{}", german.out);
    let chinese = ran(output(kaeso(&binary, &dir, "", &["version"]).env("KAESO_LANG", "zh")).await);
    assert!(chinese.out.contains("目标平台"), "{}", chinese.out);
}

#[tokio::test]
async fn the_manual_is_printed_or_written_one_page_per_command() {
    let dir = temp("man");
    let binary = installed(&dir, "bin");
    let page = run(&binary, &dir, "", &["man"]).await;
    assert_eq!(page.code, 0, "{}", page.err);
    assert!(page.out.contains(".TH kaeso 1"), "{}", page.out);
    assert!(page.out.contains("kaeso\\-upgrade(1)"), "{}", page.out);
    assert!(!page.out.contains('\u{1b}'), "{}", page.out);

    let pages = dir.join("pages");
    let written = run(
        &binary,
        &dir,
        "",
        &["man", "--dir", pages.to_str().unwrap(), "--json"],
    )
    .await;
    assert_eq!(written.code, 0, "{}", written.err);
    let names = written.json()["pages"].clone();
    for name in ["kaeso.1", "kaeso-instance-add.1", "kaeso-upgrade.1"] {
        assert!(names.as_array().unwrap().contains(&name.into()), "{names}");
        assert!(pages.join(name).is_file());
    }
}

#[tokio::test]
async fn a_check_says_whether_a_newer_release_is_out_and_changes_nothing() {
    let dir = temp("check");
    let binary = installed(&dir, "bin");
    let (origin, files) = releases(NEXT).await;
    publish(&files, NEXT, b"unused");
    let before = std::fs::read(&binary).unwrap();

    let newer = run(&binary, &dir, &origin, &["upgrade", "--check"]).await;
    assert_eq!(newer.code, 0, "{}", newer.err);
    assert_eq!(
        newer.out,
        format!("kaeso {NEXT} is out; this is {VERSION}.\nRun `kaeso upgrade` to install it.\n")
    );
    let json = run(&binary, &dir, &origin, &["upgrade", "--check", "--json"])
        .await
        .json();
    assert_eq!(json["current"], VERSION);
    assert_eq!(json["latest"], NEXT);
    assert_eq!(json["newer"], true);
    assert_eq!(json["upgrade_command"], "kaeso upgrade");

    let (same, files) = releases(VERSION).await;
    publish(&files, VERSION, b"unused");
    let newest = run(&binary, &dir, &same, &["upgrade", "--check"]).await;
    assert_eq!(
        newest.out,
        format!("kaeso {VERSION} is the newest release.\n")
    );
    let idle = run(&binary, &dir, &same, &["upgrade", "--json"]).await;
    assert_eq!(idle.json()["changed"], false);
    assert_eq!(std::fs::read(&binary).unwrap(), before);
    assert_eq!(leftovers(&binary), Vec::<String>::new());
}

#[tokio::test]
async fn an_upgrade_replaces_the_binary_with_the_release_that_runs() {
    let dir = temp("replace");
    let binary = installed(&dir, "bin");
    let (origin, files) = releases(VERSION).await;
    publish(&files, VERSION, &std::fs::read(&binary).unwrap());
    std::fs::write(dir.join("marker"), b"").unwrap();
    let before = std::fs::metadata(&binary).unwrap().modified().unwrap();

    let again = run(&binary, &dir, &origin, &["upgrade", "--force"]).await;
    assert_eq!(again.code, 0, "{}", again.err);
    assert!(
        again
            .err
            .starts_with(&format!("Downloading kaeso {VERSION} for ")),
        "{}",
        again.err
    );
    assert!(
        again
            .out
            .starts_with(&format!("✓ kaeso {VERSION} is installed again.\n")),
        "{}",
        again.out
    );
    let after = std::fs::metadata(&binary).unwrap();
    assert!(after.modified().unwrap() >= before);
    assert!(after.len() > 1_000_000);
    // Windows keeps the program that ran until the next upgrade removes it.
    let kept = if cfg!(windows) {
        vec![".kaeso-old.exe".to_owned()]
    } else {
        Vec::new()
    };
    assert_eq!(leftovers(&binary), kept);

    let second = run(&binary, &dir, &origin, &["upgrade", "--force", "--json"]).await;
    assert_eq!(second.code, 0, "{}", second.err);
    assert_eq!(second.err, "");
    let json = second.json();
    assert_eq!(json["changed"], true);
    assert_eq!(json["to"], VERSION);
    assert_eq!(leftovers(&binary), kept);
    let works = run(&binary, &dir, &origin, &["version", "--json"]).await;
    assert_eq!(works.json()["version"], VERSION);
}

#[cfg(unix)]
#[tokio::test]
async fn a_newer_release_takes_the_place_of_the_old_one_and_a_broken_one_never_does() {
    use std::os::unix::fs::PermissionsExt;

    let dir = temp("newer");
    let binary = installed(&dir, "bin");
    let original = std::fs::read(&binary).unwrap();
    let (origin, files) = releases(NEXT).await;
    let script = format!("#!/bin/sh\necho '{{\"version\":\"{NEXT}\"}}'\n");
    let name = publish(&files, NEXT, script.as_bytes());

    let key = format!("v{NEXT}/{name}");
    let good = files.lock().unwrap().get(&key).unwrap().clone();
    files
        .lock()
        .unwrap()
        .insert(key.clone(), b"tampered".to_vec());
    let tampered = run(&binary, &dir, &origin, &["upgrade"]).await;
    assert_eq!(tampered.code, 1);
    assert!(
        tampered.err.contains(&format!(
            "Error: {name} is not the archive the release lists"
        )),
        "{}",
        tampered.err
    );
    assert!(
        tampered.err.contains("Nothing was changed."),
        "{}",
        tampered.err
    );
    assert_eq!(std::fs::read(&binary).unwrap(), original);
    assert_eq!(leftovers(&binary), Vec::<String>::new());

    publish(&files, NEXT, b"#!/bin/sh\nexit 1\n");
    let broken = run(&binary, &dir, &origin, &["upgrade", "--json"]).await;
    assert_eq!(broken.code, 1);
    assert!(
        broken.error()["message"]
            .as_str()
            .unwrap()
            .contains("doesn't start on this machine"),
        "{}",
        broken.err
    );
    assert_eq!(std::fs::read(&binary).unwrap(), original);
    assert_eq!(leftovers(&binary), Vec::<String>::new());

    files.lock().unwrap().insert(key, good);
    publish(&files, NEXT, script.as_bytes());
    let upgraded = run(&binary, &dir, &origin, &["upgrade"]).await;
    assert_eq!(upgraded.code, 0, "{}", upgraded.err);
    assert_eq!(
        upgraded.out,
        format!("✓ kaeso {VERSION} is now {NEXT}.\n{}\n", binary.display())
    );
    assert_eq!(std::fs::read(&binary).unwrap(), script.as_bytes());
    assert_eq!(
        std::fs::metadata(&binary).unwrap().permissions().mode() & 0o777,
        0o755
    );
    assert_eq!(leftovers(&binary), Vec::<String>::new());
}

#[tokio::test]
async fn a_release_that_is_missing_unreachable_or_not_on_tls_says_so_with_its_exit_code() {
    let dir = temp("missing");
    let binary = installed(&dir, "bin");
    let (origin, files) = releases(NEXT).await;

    let none = run(&binary, &dir, &origin, &["upgrade", "--json"]).await;
    assert_eq!(none.code, 6);
    assert_eq!(none.error()["code"], "not_found");
    let named = run(&binary, &dir, &origin, &["upgrade", "--to", "v1.2.3"]).await;
    assert_eq!(named.code, 6);
    assert!(
        named
            .err
            .starts_with("Error: There is no kaeso 1.2.3 to download.\n"),
        "{}",
        named.err
    );

    files.lock().unwrap().insert(
        format!("v{NEXT}/kaeso-checksums.txt"),
        format!(
            "{}  kaeso-{NEXT}-riscv64gc-unknown-linux-gnu.tar.gz\n",
            "a".repeat(64)
        )
        .into_bytes(),
    );
    let other = run(&binary, &dir, &origin, &["upgrade"]).await;
    assert_eq!(other.code, 6);
    assert!(
        other.err.starts_with(&format!(
            "Error: This release has no kaeso for {}.\n",
            target()
        )),
        "{}",
        other.err
    );

    let wrong = run(&binary, &dir, &origin, &["upgrade", "--to", "newest"]).await;
    assert_eq!(wrong.code, 2);
    assert!(
        wrong.err.contains("\"newest\" is no version"),
        "{}",
        wrong.err
    );

    let clear = run(
        &binary,
        &dir,
        "http://kaeso.example.com/releases",
        &["upgrade"],
    )
    .await;
    assert_eq!(clear.code, 2);
    assert!(
        clear.err.contains("which is no https address"),
        "{}",
        clear.err
    );

    let closed = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let gone = format!("http://{}", closed.local_addr().unwrap());
    drop(closed);
    let unreachable = run(&binary, &dir, &gone, &["upgrade", "--json"]).await;
    assert_eq!(unreachable.code, 9);
    assert_eq!(unreachable.error()["code"], "unreachable");
}

#[tokio::test]
async fn a_kaeso_from_a_package_manager_is_left_to_it() {
    let dir = temp("managed");
    let binary = installed(&dir, "Cellar/kaeso/bin");
    let (origin, files) = releases(NEXT).await;
    publish(&files, NEXT, b"unused");
    let before = std::fs::read(&binary).unwrap();

    let refused = run(&binary, &dir, &origin, &["upgrade"]).await;
    assert_eq!(refused.code, 1);
    assert_eq!(
        refused.err,
        "Error: Homebrew installed this kaeso, so `kaeso upgrade` leaves it alone.\nRun `brew upgrade kaeso` instead.\n"
    );
    let german =
        ran(output(kaeso(&binary, &dir, &origin, &["upgrade"]).env("KAESO_LANG", "de")).await);
    assert!(
        german
            .err
            .contains("Führen Sie stattdessen `brew upgrade kaeso` aus."),
        "{}",
        german.err
    );
    let check = run(&binary, &dir, &origin, &["upgrade", "--check"]).await;
    assert_eq!(
        check.out,
        format!(
            "kaeso {NEXT} is out; this is {VERSION}.\nRun `brew upgrade kaeso` to install it.\n"
        )
    );
    let version = run(&binary, &dir, &origin, &["version", "--json"])
        .await
        .json();
    assert_eq!(version["installed_by"], "homebrew");
    assert_eq!(version["upgrade_command"], "brew upgrade kaeso");
    assert_eq!(std::fs::read(&binary).unwrap(), before);
}
