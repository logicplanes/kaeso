use std::path::{Path, PathBuf};

use crate::json::JsonFile;
use crate::{Layout, Tool, text};

// A setting outside the files kaeso setup writes that the tool reads after them, so it wins:
// a repository's own settings, the administrator's, or a Codex profile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Override {
    pub file: PathBuf,
    pub setting: String,
}

// What would win over the user's settings for `tool` when it runs in `here`, the repository or
// folder the command runs in. Files kaeso can't read are the tool's to complain about, not this.
pub fn overrides(tool: Tool, layout: &Layout, here: Option<&Path>, origin: &str) -> Vec<Override> {
    let mut found = Vec::new();
    match tool {
        Tool::ClaudeCode => {
            let mut files: Vec<PathBuf> = here
                .map(|r| {
                    vec![
                        r.join(".claude").join("settings.json"),
                        r.join(".claude").join("settings.local.json"),
                    ]
                })
                .unwrap_or_default();
            files.extend(layout.managed_file(Tool::ClaudeCode));
            for file in files {
                claude(&file, origin, &mut found);
            }
        }
        Tool::Codex => {
            if let Some(r) = here {
                codex(&r.join(".codex").join("config.toml"), &mut found);
            }
        }
        Tool::OpenCode => {
            if let Some(r) = here {
                for file in [
                    r.join("opencode.json"),
                    r.join("opencode.jsonc"),
                    r.join(".opencode").join("opencode.json"),
                    r.join(".opencode").join("opencode.jsonc"),
                ] {
                    opencode(&file, &mut found);
                }
            }
        }
        Tool::GeminiCli => {
            if let Some(r) = here {
                gemini(&r.join(".gemini").join("settings.json"), &mut found);
                for file in [r.join(".env"), r.join(".gemini").join(".env")] {
                    env(&file, &mut found);
                }
            }
        }
    }
    // Run from the home folder, a tool's "repository" settings are the user's own, which kaeso
    // writes itself.
    let own = [
        layout.settings_file(tool, &crate::Scope::User).ok(),
        crate::opencode::settings_file(&crate::Scope::User, layout).ok(),
        Some(layout.gemini_dir().join(".env")),
    ];
    found.retain(|o| !own.iter().flatten().any(|f| *f == o.file));
    if tool == Tool::Codex {
        let mut profile = Vec::new();
        codex_profile(&layout.codex_dir().join("config.toml"), &mut profile);
        found.splice(0..0, profile);
    }
    found
}

fn json(path: &Path) -> Option<JsonFile> {
    let bytes = crate::read(path).ok()??;
    JsonFile::parse(Some(&bytes), path).ok()
}

fn note(found: &mut Vec<Override>, file: &Path, setting: &str) {
    found.push(Override {
        file: file.to_owned(),
        setting: setting.to_owned(),
    });
}

fn claude(path: &Path, origin: &str, found: &mut Vec<Override>) {
    let Some(file) = json(path) else {
        return;
    };
    let root = file.root();
    if let Ok(Some(env)) = root.existing_object("env") {
        if let Ok(Some(url)) = env.string("ANTHROPIC_BASE_URL")
            && url.trim_end_matches('/') != origin
        {
            note(found, path, "env.ANTHROPIC_BASE_URL");
        }
        for name in [
            "ANTHROPIC_API_KEY",
            "ANTHROPIC_AUTH_TOKEN",
            "CLAUDE_CODE_USE_BEDROCK",
            "CLAUDE_CODE_USE_VERTEX",
        ] {
            if env.has(name).unwrap_or(false) {
                note(found, path, &format!("env.{name}"));
            }
        }
    }
    if let Ok(Some(helper)) = root.string("apiKeyHelper")
        && !helper.contains(" setup key ")
    {
        note(found, path, "apiKeyHelper");
    }
}

fn toml(path: &Path) -> Option<toml_edit::DocumentMut> {
    let bytes = crate::read(path).ok()??;
    let text = String::from_utf8(bytes).ok()?;
    text::split_bom(&text).1.parse().ok()
}

fn codex(path: &Path, found: &mut Vec<Override>) {
    let Some(doc) = toml(path) else {
        return;
    };
    if doc
        .get("model_provider")
        .and_then(toml_edit::Item::as_str)
        .is_some_and(|p| p != crate::codex::PROVIDER)
    {
        note(found, path, "model_provider");
    }
    if doc
        .get("model_providers")
        .and_then(|p| p.get(crate::codex::PROVIDER))
        .is_some()
    {
        note(found, path, "model_providers.kaeso");
    }
}

// A profile Codex starts with names its own provider, which wins over `model_provider`.
fn codex_profile(path: &Path, found: &mut Vec<Override>) {
    let Some(doc) = toml(path) else {
        return;
    };
    let Some(profile) = doc.get("profile").and_then(toml_edit::Item::as_str) else {
        return;
    };
    if doc
        .get("profiles")
        .and_then(|p| p.get(profile))
        .and_then(|p| p.get("model_provider"))
        .and_then(toml_edit::Item::as_str)
        .is_some_and(|p| p != crate::codex::PROVIDER)
    {
        note(found, path, &format!("profiles.{profile}.model_provider"));
    }
}

fn opencode(path: &Path, found: &mut Vec<Override>) {
    let Some(file) = json(path) else {
        return;
    };
    let root = file.root();
    if let Ok(Some(model)) = root.string("model")
        && !model.starts_with(&format!("{}/", crate::opencode::PROVIDER))
    {
        note(found, path, "model");
    }
    let kaeso = root
        .existing_object("provider")
        .ok()
        .flatten()
        .and_then(|p| p.existing_object(crate::opencode::PROVIDER).ok().flatten());
    if kaeso.is_some() {
        note(found, path, "provider.kaeso");
    }
}

fn gemini(path: &Path, found: &mut Vec<Override>) {
    let Some(file) = json(path) else {
        return;
    };
    let selected = file
        .root()
        .existing_object("security")
        .ok()
        .flatten()
        .and_then(|s| s.existing_object("auth").ok().flatten())
        .and_then(|a| a.string("selectedType").ok().flatten());
    if selected.is_some_and(|t| t != "gemini-api-key") {
        note(found, path, "security.auth.selectedType");
    }
}

fn env(path: &Path, found: &mut Vec<Override>) {
    let Some(text) = crate::read(path)
        .ok()
        .flatten()
        .and_then(|b| String::from_utf8(b).ok())
    else {
        return;
    };
    for name in [
        "GEMINI_API_KEY",
        "GOOGLE_API_KEY",
        "GOOGLE_GEMINI_BASE_URL",
        "GOOGLE_GENAI_USE_VERTEXAI",
    ] {
        if crate::gemini_cli::env_value(&text, name).is_some() {
            note(found, path, name);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Os;
    use crate::tests_support::temp_home;

    const ORIGIN: &str = "https://kaeso.example.com";

    fn put(path: PathBuf, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn settings(found: &[Override]) -> Vec<&str> {
        found.iter().map(|o| o.setting.as_str()).collect()
    }

    #[test]
    fn a_repositorys_own_claude_code_settings_that_win_are_named() {
        let home = temp_home();
        let layout = Layout::plain(Os::Linux, &home);
        let repo = home.join("src/shop");
        put(
            repo.join(".claude/settings.json"),
            r#"{"env": {"ANTHROPIC_BASE_URL": "https://gw.example.com", "ANTHROPIC_API_KEY": "sk-ant-x"}}"#,
        );
        put(
            repo.join(".claude/settings.local.json"),
            r#"{"env": {"ANTHROPIC_BASE_URL": "https://kaeso.example.com/"}, "apiKeyHelper": "/usr/bin/kaeso setup key claude-code"}"#,
        );
        let found = overrides(Tool::ClaudeCode, &layout, Some(&repo), ORIGIN);
        assert_eq!(
            settings(&found),
            ["env.ANTHROPIC_BASE_URL", "env.ANTHROPIC_API_KEY"]
        );
        assert_eq!(found[0].file, repo.join(".claude/settings.json"));
        assert!(overrides(Tool::ClaudeCode, &layout, None, ORIGIN).is_empty());
        put(
            home.join(".claude/settings.json"),
            r#"{"apiKeyHelper": "my-helper"}"#,
        );
        assert!(
            overrides(Tool::ClaudeCode, &layout, Some(&home), ORIGIN).is_empty(),
            "run from home, the user's own settings are no override"
        );
    }

    #[test]
    fn a_codex_profile_with_its_own_provider_and_a_repositorys_codex_settings_are_named() {
        let home = temp_home();
        let layout = Layout::plain(Os::Linux, &home);
        put(
            home.join(".codex/config.toml"),
            "profile = \"work\"\n[profiles.work]\nmodel_provider = \"azure\"\n",
        );
        let repo = home.join("src/shop");
        put(
            repo.join(".codex/config.toml"),
            "model_provider = \"openai\"\n",
        );
        assert_eq!(
            settings(&overrides(Tool::Codex, &layout, Some(&repo), ORIGIN)),
            ["profiles.work.model_provider", "model_provider"]
        );
    }

    #[test]
    fn opencode_and_gemini_cli_settings_of_the_folder_they_start_in_are_named() {
        let home = temp_home();
        let layout = Layout::plain(Os::Linux, &home);
        let repo = home.join("src/shop");
        put(
            repo.join("opencode.jsonc"),
            "{ // team\n \"model\": \"anthropic/claude-opus-5-5\" }",
        );
        put(repo.join(".env"), "GEMINI_API_KEY=AIza-x\nOTHER=1\n");
        put(
            repo.join(".gemini/settings.json"),
            r#"{"security": {"auth": {"selectedType": "oauth-personal"}}}"#,
        );
        assert_eq!(
            settings(&overrides(Tool::OpenCode, &layout, Some(&repo), ORIGIN)),
            ["model"]
        );
        assert_eq!(
            settings(&overrides(Tool::GeminiCli, &layout, Some(&repo), ORIGIN)),
            ["security.auth.selectedType", "GEMINI_API_KEY"]
        );
        put(repo.join("opencode.json"), "{ not json");
        assert_eq!(
            overrides(Tool::OpenCode, &layout, Some(&repo), ORIGIN).len(),
            1,
            "a file kaeso can't read is the tool's to report"
        );
    }
}
