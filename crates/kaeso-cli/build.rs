use std::process::Command;

fn said(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    let text = text.trim();
    (output.status.success() && !text.is_empty()).then(|| text.to_owned())
}

// The Release workflow names the commit it builds; a checkout asks git, and a source archive
// without git has neither, so `kaeso version` leaves the commit out.
fn main() {
    for name in ["KAESO_BUILD_COMMIT", "KAESO_BUILD_DATE"] {
        println!("cargo:rerun-if-env-changed={name}");
    }
    println!("cargo:rerun-if-changed=build.rs");
    if let Some(head) = said("git", &["rev-parse", "--git-path", "HEAD"]) {
        println!("cargo:rerun-if-changed={head}");
    }
    let given = |name: &str| std::env::var(name).ok().filter(|v| !v.trim().is_empty());
    let commit = given("KAESO_BUILD_COMMIT")
        .or_else(|| said("git", &["rev-parse", "HEAD"]))
        .unwrap_or_default();
    let date = given("KAESO_BUILD_DATE")
        .or_else(|| said("git", &["show", "-s", "--format=%cs", "HEAD"]))
        .unwrap_or_default();
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_owned());
    let rustc = said(&rustc, &["--version"])
        .and_then(|v| v.split_whitespace().nth(1).map(str::to_owned))
        .unwrap_or_default();
    let target = std::env::var("TARGET").unwrap_or_default();
    println!("cargo:rustc-env=KAESO_BUILD_COMMIT={commit}");
    println!("cargo:rustc-env=KAESO_BUILD_DATE={date}");
    println!("cargo:rustc-env=KAESO_BUILD_RUSTC={rustc}");
    println!("cargo:rustc-env=KAESO_BUILD_TARGET={target}");
}
