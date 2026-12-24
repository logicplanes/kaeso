use std::path::PathBuf;

use crate::Target;

pub(crate) fn temp_home() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kaeso-setup-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

// The instance's model API has a hostname of its own.
pub(crate) fn moved_target() -> Target {
    Target {
        origin: "https://llm.example.com".into(),
        other_origins: vec!["https://kaeso.example.com".into()],
        ..target()
    }
}

pub(crate) fn target() -> Target {
    Target {
        origin: "https://kaeso.example.com".into(),
        other_origins: Vec::new(),
        key_command: [
            "kaeso",
            "setup",
            "key",
            "claude-code",
            "--instance",
            "0190c3b8-0000-7000-8000-000000000001",
        ]
        .iter()
        .map(|s| (*s).to_owned())
        .collect(),
        headers_program: String::new(),
        status_line: Vec::new(),
        chain_status_line: false,
        key: None,
        key_file: PathBuf::from("/home/ada/.config/kaeso/keys/tool.key"),
        models: Vec::new(),
        default_model: None,
        web_search: true,
    }
}
