use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use clap::ArgMatches;
use serde_json::{Map, Value};

use crate::error::{Failure, Outcome};
use crate::output::Reply;

// Prints the repository and branch of a git checkout as the JSON object of headers Claude
// Code's `customHeadersHelper` and the OpenCode plugin `kaeso setup` writes read. Outside a
// checkout, or when git isn't there, it prints `{}`: a tool's request never fails for it.
pub(crate) fn print(m: &ArgMatches) -> Outcome<Reply> {
    let dir = match m.get_one::<String>("dir") {
        Some(d) => Some(PathBuf::from(d)),
        None if m.get_flag("parent") => parent_dir(),
        None => std::env::current_dir().ok(),
    };
    let headers = dir.as_deref().map(headers).unwrap_or_default();
    let mut out = std::io::stdout().lock();
    out.write_all(Value::Object(headers).to_string().as_bytes())
        .and_then(|()| out.write_all(b"\n"))
        .map_err(|e| Failure::failed(e.to_string()))?;
    Ok(Reply::nothing())
}

fn headers(dir: &Path) -> Map<String, Value> {
    let git = |args: &[&str]| -> Option<String> {
        let out = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        let text = String::from_utf8(out.stdout).ok()?.trim().to_owned();
        (out.status.success() && !text.is_empty()).then_some(text)
    };
    let mut headers = Map::new();
    let Some(top) = git(&["rev-parse", "--show-toplevel"]) else {
        return headers;
    };
    let remote = git(&["config", "--get", "remote.origin.url"]).or_else(|| {
        let first = git(&["remote"])?.lines().next()?.to_owned();
        git(&["remote", "get-url", &first])
    });
    let repository = match remote {
        Some(url) => without_credentials(&url),
        None => Path::new(&top)
            .file_name()
            .map(|f| f.to_string_lossy().into_owned())
            .unwrap_or_default(),
    };
    // A header carries visible ASCII only; a tool would fail its request on anything else.
    let carried = |v: &String| !v.is_empty() && v.bytes().all(|b| (0x20..0x7f).contains(&b));
    if carried(&repository) {
        headers.insert("kaeso-repository".into(), Value::String(repository));
    }
    if let Some(branch) = git(&["symbolic-ref", "--short", "-q", "HEAD"]).filter(carried) {
        headers.insert("kaeso-branch".into(), Value::String(branch));
    }
    headers
}

// A remote's address without user name, password or token, and without query or fragment;
// the instance keeps only its host and path. Of a remote on this machine only its folder's name
// leaves it.
pub(crate) fn without_credentials(url: &str) -> String {
    let url = url.split(['?', '#']).next().unwrap_or_default();
    if let Some(path) = local_path(url) {
        let last = path
            .rsplit(['/', '\\'])
            .find(|p| !p.is_empty())
            .unwrap_or_default();
        return last.strip_suffix(".git").unwrap_or(last).to_owned();
    }
    match url.split_once("://") {
        Some((scheme, rest)) => {
            let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
            let host = authority.rsplit('@').next().unwrap_or_default();
            format!("{scheme}://{host}/{path}")
        }
        // `git@host:owner/repo.git`: ssh never puts a password there, only the user.
        None => match url.split_once(':') {
            Some((authority, path)) if !authority.contains('/') => {
                let host = authority.rsplit('@').next().unwrap_or_default();
                format!("{host}:{path}")
            }
            _ => url.to_owned(),
        },
    }
}

fn local_path(url: &str) -> Option<&str> {
    let lower = url.get(..5).map(str::to_ascii_lowercase);
    if lower.as_deref() == Some("file:") {
        return url.get(5..);
    }
    let drive = url.as_bytes().get(1) == Some(&b':')
        && url.as_bytes().first().is_some_and(u8::is_ascii_alphabetic);
    (!url.contains("://") && (url.starts_with(['/', '\\', '~', '.']) || drive)).then_some(url)
}

// Claude Code runs its helper through a shell in its settings folder (`~/.claude`, or
// `CLAUDE_CONFIG_DIR`); the folder it works in is the first up the line that isn't that one.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn parent_dir() -> Option<PathBuf> {
    let settings = std::env::var_os("CLAUDE_CONFIG_DIR")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".claude")))
        .and_then(|d| std::fs::canonicalize(d).ok());
    let elsewhere = |dir: PathBuf| {
        let real = std::fs::canonicalize(&dir).unwrap_or_else(|_| dir.clone());
        (Some(&real) != settings.as_ref()).then_some(dir)
    };
    if let Some(own) = std::env::current_dir().ok().and_then(elsewhere) {
        return Some(own);
    }
    let mut pid = std::os::unix::process::parent_id();
    for _ in 0..4 {
        if let Some(dir) = elsewhere(cwd_of(pid)?) {
            return Some(dir);
        }
        pid = parent_of(pid)?;
    }
    None
}

#[cfg(target_os = "linux")]
fn cwd_of(pid: u32) -> Option<PathBuf> {
    std::fs::read_link(format!("/proc/{pid}/cwd")).ok()
}

#[cfg(target_os = "linux")]
fn parent_of(pid: u32) -> Option<u32> {
    // The fields after the command's closing parenthesis: state, then the parent's id.
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    stat.rsplit_once(')')?
        .1
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()
}

#[cfg(target_os = "macos")]
fn cwd_of(pid: u32) -> Option<PathBuf> {
    let out = Command::new("/usr/sbin/lsof")
        .args(["-a", "-p", &pid.to_string(), "-d", "cwd", "-Fn"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    String::from_utf8(out.stdout)
        .ok()?
        .lines()
        .find_map(|l| l.strip_prefix('n'))
        .map(PathBuf::from)
}

#[cfg(target_os = "macos")]
fn parent_of(pid: u32) -> Option<u32> {
    let out = Command::new("/bin/ps")
        .args(["-o", "ppid=", "-p", &pid.to_string()])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    String::from_utf8(out.stdout).ok()?.trim().parse().ok()
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn parent_dir() -> Option<PathBuf> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credentials_query_and_fragment_never_leave_the_machine() {
        assert_eq!(
            without_credentials("https://ada:ghp_example@git.example.com/acme/shop.git?x=1#y"),
            "https://git.example.com/acme/shop.git"
        );
        assert_eq!(
            without_credentials("ssh://git@git.example.com:2222/acme/shop.git"),
            "ssh://git.example.com:2222/acme/shop.git"
        );
        assert_eq!(
            without_credentials("git@git.example.com:acme/shop.git"),
            "git.example.com:acme/shop.git"
        );
    }

    #[test]
    fn a_remote_on_this_machine_leaves_only_its_folders_name() {
        for local in [
            "/home/ada/src/shop.git",
            "~/src/shop/",
            "./shop",
            "file:///home/ada/src/shop",
            "FILE:/home/ada/src/shop",
            "C:\\Users\\ada\\shop.git",
        ] {
            assert_eq!(without_credentials(local), "shop", "{local}");
        }
    }

    #[test]
    fn a_checkout_names_its_origin_and_branch_and_other_folders_nothing() {
        let dir = std::env::temp_dir().join(format!("kaeso-headers-{}", uuid::Uuid::now_v7()));
        let repo = dir.join("shop");
        std::fs::create_dir_all(&repo).unwrap();
        assert!(headers(&dir).is_empty());
        let git = |args: &[&str]| {
            assert!(
                Command::new("git")
                    .arg("-C")
                    .arg(&repo)
                    .args(args)
                    .status()
                    .unwrap()
                    .success()
            );
        };
        git(&["init", "-q", "-b", "feat/totals"]);
        assert_eq!(
            Value::Object(headers(&repo)),
            serde_json::json!({"kaeso-repository": "shop", "kaeso-branch": "feat/totals"})
        );
        git(&["checkout", "-q", "-b", "größe"]);
        assert_eq!(
            Value::Object(headers(&repo)),
            serde_json::json!({"kaeso-repository": "shop"}),
            "a branch a header can't carry is left out"
        );
        git(&["checkout", "-q", "-b", "feat/totals"]);
        git(&[
            "remote",
            "add",
            "origin",
            "https://ada:ghp_example@git.example.com/acme/shop.git",
        ]);
        assert_eq!(
            Value::Object(headers(&repo.join("."))),
            serde_json::json!({
                "kaeso-repository": "https://git.example.com/acme/shop.git",
                "kaeso-branch": "feat/totals",
            })
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
