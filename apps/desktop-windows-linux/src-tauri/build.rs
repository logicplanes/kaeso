#[path = "src/commands.rs"]
#[allow(unreachable_pub)]
mod commands;

fn main() {
    let attributes = tauri_build::Attributes::new()
        .app_manifest(tauri_build::AppManifest::new().commands(commands::COMMANDS));
    #[allow(clippy::expect_used)]
    tauri_build::try_build(attributes).expect("the Tauri build step failed");
}
