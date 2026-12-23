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
// folder the command runs in. Settings that point at this same instance aren't named, nor files
// kaeso can't read, which are the tool's to complain about.
pub fn overrides(
    tool: Tool,
    layout: &Layout,
    here: Option<&Path>,
    origins: &[&str],
) -> Vec<Override> {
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
                claude(&file, origins, &mut found);
            }
        }
        Tool::Codex => {
            let user = toml(&layout.codex_dir().join("config.toml"));
            if let Some(r) = here {
                let path = r.join(".codex").join("config.toml");
                if let Some(repo) = toml(&path) {
                    codex(&path, &repo, user.as_ref(), origins, &mut found);
                }
            }
        }
        Tool::OpenCode => {
            let user = crate::opencode::settings_file(&crate::Scope::User, layout)
                .ok()
                .and_then(|p| json(&p));
            if let Some(r) = here {
                for file in [
                    r.join("opencode.json"),
                    r.join("opencode.jsonc"),
                    r.join(".opencode").join("opencode.json"),
                    r.join(".opencode").join("opencode.jsonc"),
                ] {
                    opencode(&file, user.as_ref(), origins, &mut found);
                }
            }
        }
        Tool::GeminiCli => {
            if let Some(r) = here {
                gemini(&r.join(".gemini").join("settings.json"), &mut found);
                gemini_env(r, layout, &mut found);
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
    if tool == Tool::Codex
        && let Some(user) = toml(&layout.codex_dir().join("config.toml"))
    {
        let mut profile = Vec::new();
        codex_profile(
            &layout.codex_dir().join("config.toml"),
            &user,
            origins,
            &mut profile,
        );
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

fn claude(path: &Path, origins: &[&str], found: &mut Vec<Override>) {
    let Some(file) = json(path) else {
        return;
    };
    let root = file.root();
    if let Ok(Some(env)) = root.existing_object("env") {
        if let Ok(Some(url)) = env.string("ANTHROPIC_BASE_URL")
            && !crate::same_instance(&url, origins)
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

// Whether Codex's provider `name` sends to this instance: its `base_url` in the first file
// that defines it, or, defined nowhere, the `kaeso` provider kaeso setup writes.
fn codex_points_here(
    name: &str,
    docs: &[Option<&toml_edit::DocumentMut>],
    origins: &[&str],
) -> bool {
    let defined = docs.iter().flatten().find_map(|d| {
        d.get("model_providers").and_then(|p| p.get(name)).map(|p| {
            p.get("base_url")
                .and_then(toml_edit::Item::as_str)
                .map(str::to_owned)
        })
    });
    match defined {
        Some(url) => url.is_some_and(|u| crate::same_instance(&u, origins)),
        None => name == crate::codex::PROVIDER,
    }
}

fn codex(
    path: &Path,
    repo: &toml_edit::DocumentMut,
    user: Option<&toml_edit::DocumentMut>,
    origins: &[&str],
    found: &mut Vec<Override>,
) {
    if let Some(p) = repo.get("model_provider").and_then(toml_edit::Item::as_str)
        && !codex_points_here(p, &[Some(repo), user], origins)
    {
        note(found, path, "model_provider");
    }
    let ours = repo
        .get("model_providers")
        .and_then(|p| p.get(crate::codex::PROVIDER));
    if ours.is_some() && !codex_points_here(crate::codex::PROVIDER, &[Some(repo)], origins) {
        note(found, path, "model_providers.kaeso");
    }
}

// A profile Codex starts with names its own provider, which wins over `model_provider`.
fn codex_profile(
    path: &Path,
    doc: &toml_edit::DocumentMut,
    origins: &[&str],
    found: &mut Vec<Override>,
) {
    let Some(profile) = doc.get("profile").and_then(toml_edit::Item::as_str) else {
        return;
    };
    if let Some(p) = doc
        .get("profiles")
        .and_then(|p| p.get(profile))
        .and_then(|p| p.get("model_provider"))
        .and_then(toml_edit::Item::as_str)
        && !codex_points_here(p, &[Some(doc)], origins)
    {
        note(found, path, &format!("profiles.{profile}.model_provider"));
    }
}

fn opencode_points_here(name: &str, files: &[Option<&JsonFile>], origins: &[&str]) -> bool {
    let defined = files.iter().flatten().find_map(|f| {
        let provider = f
            .root()
            .existing_object("provider")
            .ok()
            .flatten()?
            .existing_object(name)
            .ok()
            .flatten()?;
        Some(
            provider
                .existing_object("options")
                .ok()
                .flatten()
                .and_then(|o| o.string("baseURL").ok().flatten()),
        )
    });
    match defined {
        Some(url) => url.is_some_and(|u| crate::same_instance(&u, origins)),
        None => name == crate::opencode::PROVIDER,
    }
}

fn opencode(path: &Path, user: Option<&JsonFile>, origins: &[&str], found: &mut Vec<Override>) {
    let Some(file) = json(path) else {
        return;
    };
    let files = [Some(&file), user];
    if let Ok(Some(model)) = file.root().string("model")
        && !model
            .split_once('/')
            .is_some_and(|(p, _)| opencode_points_here(p, &files, origins))
    {
        note(found, path, "model");
    }
    let ours = file
        .root()
        .existing_object("provider")
        .ok()
        .flatten()
        .and_then(|p| p.existing_object(crate::opencode::PROVIDER).ok().flatten())
        .is_some();
    if ours && !opencode_points_here(crate::opencode::PROVIDER, &[Some(&file)], origins) {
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

// Gemini CLI reads only the first `.env` it finds from the folder it starts in upwards, a
// folder's `.gemini/.env` before its `.env`, so any of them hides `~/.gemini/.env` whatever it
// holds (https://geminicli.com/docs/get-started/authentication).
fn gemini_env(here: &Path, layout: &Layout, found: &mut Vec<Override>) {
    let own = layout.gemini_dir().join(".env");
    for dir in here.ancestors() {
        if dir == layout.home {
            return;
        }
        for file in [dir.join(".gemini").join(".env"), dir.join(".env")] {
            if file != own && file.is_file() {
                note(found, &file, "");
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Os;
    use crate::tests_support::temp_home;

    const ORIGIN: &[&str] = &["https://kaeso.example.com"];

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
    fn settings_that_point_at_this_instance_are_no_override() {
        let home = temp_home();
        let layout = Layout::plain(Os::Linux, &home);
        let repo = home.join("src/shop");
        put(
            repo.join(".codex/config.toml"),
            "model_provider = \"kaeso\"\n[model_providers.kaeso]\nbase_url = \"https://kaeso.example.com/v1\"\n",
        );
        put(
            repo.join("opencode.json"),
            r#"{"model": "kaeso/gpt-5.6", "provider": {"kaeso": {"options": {"baseURL": "https://KAESO.example.com/v1"}}}}"#,
        );
        put(
            repo.join(".claude/settings.json"),
            r#"{"env": {"ANTHROPIC_BASE_URL": "https://Kaeso.Example.com/"}}"#,
        );
        for tool in [Tool::Codex, Tool::OpenCode, Tool::ClaudeCode] {
            assert!(
                overrides(tool, &layout, Some(&repo), ORIGIN).is_empty(),
                "{tool:?}"
            );
        }
        put(
            home.join(".codex/config.toml"),
            "profile = \"work\"\n[profiles.work]\nmodel_provider = \"mygw\"\n[model_providers.mygw]\nbase_url = \"https://kaeso.example.com/v1\"\n",
        );
        assert!(overrides(Tool::Codex, &layout, None, ORIGIN).is_empty());
    }

    #[test]
    fn settings_at_either_address_of_the_instance_are_no_override() {
        let home = temp_home();
        let layout = Layout::plain(Os::Linux, &home);
        let repo = home.join("src/shop");
        let both = &["https://llm.example.com", "https://kaeso.example.com"][..];
        for address in ["https://llm.example.com", "https://kaeso.example.com"] {
            put(
                repo.join(".codex/config.toml"),
                &format!(
                    "model_provider = \"gw\"\n[model_providers.gw]\nbase_url = \"{address}/v1\"\n"
                ),
            );
            put(
                repo.join("opencode.json"),
                &format!(
                    r#"{{"model": "gw/gpt-5.6", "provider": {{"gw": {{"options": {{"baseURL": "{address}/v1"}}}}}}}}"#
                ),
            );
            put(
                repo.join(".claude/settings.json"),
                &format!(r#"{{"env": {{"ANTHROPIC_BASE_URL": "{address}"}}}}"#),
            );
            for tool in [Tool::Codex, Tool::OpenCode, Tool::ClaudeCode] {
                assert!(
                    overrides(tool, &layout, Some(&repo), both).is_empty(),
                    "{tool:?} {address}"
                );
                assert_eq!(
                    overrides(tool, &layout, Some(&repo), &["https://other.example.com"]).len(),
                    1,
                    "{tool:?} {address}"
                );
            }
        }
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
        put(repo.join(".env"), "DATABASE_URL=postgres://localhost/x\n");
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
            ["security.auth.selectedType", ""],
            "any .env Gemini CLI finds first hides ~/.gemini/.env"
        );
        put(repo.join("opencode.json"), "{ not json");
        assert_eq!(
            overrides(Tool::OpenCode, &layout, Some(&repo), ORIGIN).len(),
            1,
            "a file kaeso can't read is the tool's to report"
        );
    }
}
