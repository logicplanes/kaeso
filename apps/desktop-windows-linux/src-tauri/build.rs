fn main() {
    let commands = &[
        "snapshot",
        "check_address",
        "add_instance",
        "open_instance",
        "retry_instance",
        "rename_instance",
        "remove_instance",
        "move_instance",
        "show_selector",
        "close_selector",
        "open_in_browser",
        "copy_address",
        "shell_post",
    ];
    let attributes = tauri_build::Attributes::new()
        .app_manifest(tauri_build::AppManifest::new().commands(commands));
    #[allow(clippy::expect_used)]
    tauri_build::try_build(attributes).expect("the Tauri build step failed");
}
