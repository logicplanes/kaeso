use crate::json::Json;
use crate::{Change, Error, Layout, Plan, Scope, Target, Tool};

pub(crate) const PROVIDER: &str = "kaeso";

// https://opencode.ai/docs/providers#custom-provider: an OpenAI-compatible provider with its
// models, and the key read from a file through `{file:…}`, since OpenCode runs no command for it.
pub(crate) fn plan(scope: &Scope, layout: &Layout, target: &Target) -> Result<Plan, Error> {
    let path = layout.settings_file(Tool::OpenCode, scope)?;
    // OpenCode also reads `opencode.jsonc` beside it, whose comments a rewrite would lose.
    let commented = path.with_extension("jsonc");
    if commented.exists() {
        return Err(Error::Unsupported { path: commented });
    }
    let before = crate::read(&path)?;
    let mut config = Json::parse_file(before.as_deref(), &path)?;
    if config.is_empty_object() {
        config.set("$schema", Json::string("https://opencode.ai/config.json"));
    }

    let provider = config.entry("provider").entry(PROVIDER);
    provider.set("npm", Json::string("@ai-sdk/openai-compatible"));
    provider.set("name", Json::string("Kaeso"));
    let options = provider.entry("options");
    options.set("baseURL", Json::string(&format!("{}/v1", target.origin)));
    options.set(
        "apiKey",
        Json::string(&format!("{{file:{}}}", target.key_file.display())),
    );
    if !target.models.is_empty() {
        let mut models = Json::object();
        for m in &target.models {
            let mut entry = Json::object();
            entry.set("name", Json::string(&m.name));
            models.set(&m.id, entry);
        }
        provider.set("models", models);
    }

    if let Some(Json::Array(enabled)) = config_array(&mut config, "enabled_providers")
        && !enabled
            .iter()
            .any(|p| p.as_str().as_deref() == Some(PROVIDER))
    {
        enabled.push(Json::string(PROVIDER));
    }
    if let Some(Json::Array(disabled)) = config_array(&mut config, "disabled_providers") {
        disabled.retain(|p| p.as_str().as_deref() != Some(PROVIDER));
    }
    if config.get("model").is_none()
        && let Some(model) = &target.default_model
    {
        config.set("model", Json::string(&format!("{PROVIDER}/{model}")));
    }

    let mut changes = vec![Change {
        path,
        before,
        after: config.to_bytes(),
        private: false,
    }];
    if !target.headers_program.is_empty() {
        let file = plugin_file(scope, layout)?;
        changes.push(Change {
            before: crate::read(&file)?,
            after: plugin(&target.headers_program).into_bytes(),
            path: file,
            private: false,
        });
    }
    if let Some(key) = &target.key {
        changes.push(Change {
            path: target.key_file.clone(),
            before: crate::read(&target.key_file)?,
            after: key.expose().as_bytes().to_vec(),
            private: true,
        });
    }
    Ok(Plan {
        tool: Tool::OpenCode,
        scope: scope.clone(),
        changes,
        removed: Vec::new(),
        replaced_model: None,
    })
}

// OpenCode 1 loads `plugin/*.js` beside its settings (https://opencode.ai/docs/plugins), and the
// `chat.headers` hook adds headers to a model request. OpenCode 2 loads no such file.
fn plugin_file(scope: &Scope, layout: &Layout) -> Result<std::path::PathBuf, Error> {
    let dir = match scope {
        Scope::Repository(root) => root.join(".opencode"),
        _ => layout
            .settings_file(Tool::OpenCode, scope)?
            .parent()
            .map(std::path::Path::to_path_buf)
            .unwrap_or_default(),
    };
    Ok(dir.join("plugin").join(PLUGIN_FILE))
}

pub(crate) const PLUGIN_FILE: &str = "kaeso-repository.js";

fn plugin(program: &str) -> String {
    let program = serde_json::to_string(program).unwrap_or_default();
    format!(
        r#"// Written by `kaeso setup`: sends the repository and branch OpenCode works in to Kaeso.
import {{ execFile }} from "node:child_process";

const KAESO = {program};

function read(dir) {{
  return new Promise((done) => {{
    execFile(KAESO, ["setup", "headers", "--dir", dir], {{ timeout: 5000 }}, (error, stdout) => {{
      try {{
        done(error ? {{}} : JSON.parse(stdout));
      }} catch {{
        done({{}});
      }}
    }});
  }});
}}

export const KaesoRepository = async ({{ directory }}) => {{
  let cached = {{ at: 0, headers: {{}} }};
  return {{
    "chat.headers": async (input, output) => {{
      if (input.model?.providerID !== "{PROVIDER}") return;
      if (Date.now() - cached.at > 60_000) cached = {{ at: Date.now(), headers: await read(directory) }};
      Object.assign(output.headers, cached.headers);
    }},
  }};
}};
"#
    )
}

fn config_array<'a>(config: &'a mut Json, key: &str) -> Option<&'a mut Json> {
    match config {
        Json::Object(map) => map.get_mut(key).filter(|v| matches!(v, Json::Array(_))),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests_support::{target, temp_home};
    use crate::{Model, Os, Secret};

    #[test]
    fn opencode_gets_a_provider_with_the_keys_models_and_the_key_in_a_private_file() {
        let home = temp_home();
        let mut t = target();
        t.key = Some(Secret::new("sk-kso-opencode"));
        t.key_file = home.join(".config/kaeso/keys/opencode.key");
        t.models = vec![
            Model {
                id: "claude-sonnet-5-5".into(),
                name: "Claude Sonnet 5.5".into(),
            },
            Model {
                id: "gpt-5.6".into(),
                name: "GPT-5.6".into(),
            },
        ];
        t.default_model = Some("claude-sonnet-5-5".into());
        let plan = plan(&Scope::User, &Layout::plain(Os::Linux, &home), &t).unwrap();
        let after = String::from_utf8(plan.changes[0].after.clone()).unwrap();
        assert_eq!(
            after,
            format!(
                "{{\n  \"$schema\": \"https://opencode.ai/config.json\",\n  \"provider\": {{\n    \"kaeso\": {{\n      \"npm\": \"@ai-sdk/openai-compatible\",\n      \"name\": \"Kaeso\",\n      \"options\": {{\n        \"baseURL\": \"https://kaeso.example.com/v1\",\n        \"apiKey\": \"{{file:{}}}\"\n      }},\n      \"models\": {{\n        \"claude-sonnet-5-5\": {{\n          \"name\": \"Claude Sonnet 5.5\"\n        }},\n        \"gpt-5.6\": {{\n          \"name\": \"GPT-5.6\"\n        }}\n      }}\n    }}\n  }},\n  \"model\": \"kaeso/claude-sonnet-5-5\"\n}}\n",
                t.key_file.display()
            )
        );
        assert_eq!(plan.changes[1].path, t.key_file);
        assert_eq!(plan.changes[1].after, b"sk-kso-opencode");
        assert!(plan.changes[1].private);
        assert!(!after.contains("sk-kso-opencode"));
    }

    #[test]
    fn opencode_gets_a_plugin_that_sends_the_repository_and_branch_to_kaeso_only() {
        let home = temp_home();
        let layout = Layout::plain(Os::Linux, &home);
        let mut t = target();
        t.headers_program = "/usr/local/bin/kaeso".into();
        let planned = plan(&Scope::User, &layout, &t).unwrap();
        let plugin = &planned.changes[1];
        assert_eq!(
            plugin.path,
            home.join(".config/opencode/plugin/kaeso-repository.js")
        );
        let text = String::from_utf8(plugin.after.clone()).unwrap();
        assert!(
            text.contains("const KAESO = \"/usr/local/bin/kaeso\";"),
            "{text}"
        );
        assert!(
            text.contains("[\"setup\", \"headers\", \"--dir\", dir]"),
            "{text}"
        );
        assert!(
            text.contains("input.model?.providerID !== \"kaeso\""),
            "{text}"
        );
        assert!(!plugin.private);

        let repo = home.join("src/checkout-api");
        let planned = plan(&Scope::Repository(repo.clone()), &layout, &t).unwrap();
        assert_eq!(
            planned.changes[1].path,
            repo.join(".opencode/plugin/kaeso-repository.js")
        );

        t.headers_program = "C:\\Program Files\\Kaeso\\kaeso.exe".into();
        let planned = plan(&Scope::User, &layout, &t).unwrap();
        let text = String::from_utf8(planned.changes[1].after.clone()).unwrap();
        assert!(
            text.contains(r#"const KAESO = "C:\\Program Files\\Kaeso\\kaeso.exe";"#),
            "{text}"
        );
    }

    #[test]
    fn the_persons_model_and_provider_lists_are_respected() {
        let home = temp_home();
        let file = home.join(".config/opencode/opencode.json");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(
            &file,
            "{\"model\": \"anthropic/claude-opus-5-5\", \"enabled_providers\": [\"anthropic\"], \"disabled_providers\": [\"kaeso\", \"openai\"]}",
        )
        .unwrap();
        let mut t = target();
        t.default_model = Some("gpt-5.6".into());
        let plan = plan(&Scope::User, &Layout::plain(Os::Linux, &home), &t).unwrap();
        let after: serde_json::Value = serde_json::from_slice(&plan.changes[0].after).unwrap();
        assert_eq!(after["model"], "anthropic/claude-opus-5-5");
        assert_eq!(
            after["enabled_providers"],
            serde_json::json!(["anthropic", "kaeso"])
        );
        assert_eq!(after["disabled_providers"], serde_json::json!(["openai"]));
        assert!(after["provider"]["kaeso"].get("models").is_none());
        assert_eq!(plan.changes.len(), 1, "no key file without a key");
    }

    #[test]
    fn a_commented_opencode_jsonc_beside_it_is_left_to_the_person() {
        let home = temp_home();
        let dir = home.join(".config/opencode");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("opencode.jsonc"), "{ // mine\n}").unwrap();
        assert!(matches!(
            plan(&Scope::User, &Layout::plain(Os::Linux, &home), &target()),
            Err(Error::Unsupported { .. })
        ));
    }
}
