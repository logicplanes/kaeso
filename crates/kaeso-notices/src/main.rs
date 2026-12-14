//! `cargo metadata --format-version 1 --locked | kaeso-notices <title> <package>…` writes the third-party notices of
//! the named workspace packages to standard output.

use std::io::{Read, Write};
use std::path::Path;
use std::process::ExitCode;

fn read_dir(dir: &Path) -> Vec<(String, String)> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            if !kaeso_notices::is_licence_file(&name) {
                return None;
            }
            let text = std::fs::read_to_string(e.path()).ok()?;
            Some((name, text))
        })
        .collect()
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some((title, roots)) = args.split_first().filter(|(_, roots)| !roots.is_empty()) else {
        let _ = writeln!(
            std::io::stderr(),
            "usage: cargo metadata --format-version 1 --locked | kaeso-notices <title> <package>…"
        );
        return ExitCode::from(2);
    };
    let mut input = String::new();
    if let Err(e) = std::io::stdin().read_to_string(&mut input) {
        let _ = writeln!(std::io::stderr(), "error: reading the metadata: {e}");
        return ExitCode::FAILURE;
    }
    let metadata: kaeso_notices::Metadata = match serde_json::from_str(&input) {
        Ok(m) => m,
        Err(e) => {
            let _ = writeln!(
                std::io::stderr(),
                "error: the input isn't cargo metadata: {e}"
            );
            return ExitCode::FAILURE;
        }
    };
    let roots: Vec<&str> = roots.iter().map(String::as_str).collect();
    let text = kaeso_notices::shipped(&metadata, &roots)
        .and_then(|packages| kaeso_notices::render(title, &packages, &read_dir));
    match text {
        Ok(text) => {
            let _ = std::io::stdout().write_all(text.as_bytes());
            ExitCode::SUCCESS
        }
        Err(e) => {
            let _ = writeln!(std::io::stderr(), "error: {e}");
            ExitCode::FAILURE
        }
    }
}
