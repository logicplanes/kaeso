use crate::json::{JsonFile, Obj};
use crate::{Change, Error, Layout, Plan, Scope, Target, Tool};

pub(crate) const PROVIDER: &str = "kaeso";

// https://opencode.ai/docs/providers#custom-provider: an OpenAI-compatible provider with its
// models, and the key read from a file through `{file:…}`, since OpenCode runs no command for it.
pub(crate) fn plan(scope: &Scope, layout: &Layout, target: &Target) -> Result<Plan, Error> {
    let path = settings_file(scope, layout)?;
    let before = crate::read(&path)?;
    let file = JsonFile::parse(before.as_deref(), &path)?;
    let config = file.root();
    if file.is_empty() {
        config.set_string("$schema", "https://opencode.ai/config.json")?;
    }

    let provider_name = existing_provider(&config, &target.origins())?;
    let name = provider_name.as_deref().unwrap_or(PROVIDER);
    let provider = config.object("provider")?.object(name)?;
    provider.set_string("npm", "@ai-sdk/openai-compatible")?;
    if provider_name.is_none() {
        provider.set_string("name", "Kaeso")?;
    }
    let options = provider.object("options")?;
    options.set_string("baseURL", &format!("{}/v1", target.origin))?;
    options.set_string("apiKey", &format!("{{file:{}}}", target.key_file.display()))?;
    if !target.models.is_empty() {
        let models = provider.object("models")?;
        // Options the person gave a model stay; a model only kaeso listed goes when the key
        // can no longer call it.
        for id in models.member_names() {
            if provider_name.is_some() {
                break;
            }
            let offered = target.models.iter().any(|m| m.id == id);
            let only_named = models
                .existing_object(&id)
                .ok()
                .flatten()
                .is_some_and(|m| m.member_names() == ["name"]);
            if !offered && only_named {
                models.remove(&id)?;
            }
        }
        for m in &target.models {
            models.object(&m.id)?.set_string("name", &m.name)?;
        }
    }

    if let Some(enabled) = config.array("enabled_providers")?
        && !enabled.contains(name)
    {
        enabled.push(name);
    }
    if let Some(disabled) = config.array("disabled_providers")? {
        disabled.remove_all(name);
    }
    if !config.has("model")?
        && let Some(model) = &target.default_model
    {
        config.set_string("model", &format!("{name}/{model}"))?;
    }

    let mut changes = vec![Change {
        path,
        before,
        after: file.to_bytes(),
        private: false,
    }];
    if !target.headers_program.is_empty() {
        let file = plugin_file(scope, layout)?;
        changes.push(Change {
            before: crate::read(&file)?,
            after: plugin(&target.headers_program, name).into_bytes(),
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
        replaced: Vec::new(),
        replaced_model: None,
        provider: provider_name,
    })
}

// A provider the person added by hand for this instance: it is changed in place, rather than a
// second one beside it.
fn existing_provider(config: &Obj<'_>, origins: &[&str]) -> Result<Option<String>, Error> {
    let Some(providers) = config.existing_object("provider")? else {
        return Ok(None);
    };
    if providers.has(PROVIDER)? {
        return Ok(None);
    }
    // Only an OpenAI-compatible provider of the person's own: a built-in one speaks its maker's
    // API and would be turned into another kind.
    for name in providers.member_names() {
        let Some(provider) = providers.existing_object(&name).ok().flatten() else {
            continue;
        };
        let compatible =
            provider.string("npm").ok().flatten().as_deref() == Some("@ai-sdk/openai-compatible");
        let url = provider
            .existing_object("options")
            .ok()
            .flatten()
            .and_then(|o| o.string("baseURL").ok().flatten());
        if compatible && url.is_some_and(|u| crate::same_instance(&u, origins)) {
            return Ok(Some(name));
        }
    }
    Ok(None)
}

// OpenCode reads `opencode.jsonc` after `opencode.json` in the same folder, so the commented file,
// when there is one, is the one whose settings win; its comments stay.
pub(crate) fn settings_file(scope: &Scope, layout: &Layout) -> Result<std::path::PathBuf, Error> {
    let path = layout.settings_file(Tool::OpenCode, scope)?;
    let commented = path.with_extension("jsonc");
    if std::fs::symlink_metadata(&commented).is_ok() {
        return Ok(commented);
    }
    Ok(path)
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

fn plugin(program: &str, provider: &str) -> String {
    let program = serde_json::to_string(program).unwrap_or_default();
    let provider = serde_json::to_string(provider).unwrap_or_default();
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
      if (input.model?.providerID !== {provider}) return;
      if (Date.now() - cached.at > 60_000) cached = {{ at: Date.now(), headers: await read(directory) }};
      Object.assign(output.headers, cached.headers);
    }},
  }};
}};
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests_support::{moved_target, target, temp_home};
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
                "{{\n  \"$schema\": \"https://opencode.ai/config.json\",\n  \"provider\": {{\n    \"kaeso\": {{\n      \"npm\": \"@ai-sdk/openai-compatible\",\n      \"name\": \"Kaeso\",\n      \"options\": {{\n        \"baseURL\": \"https://kaeso.example.com/v1\",\n        \"apiKey\": {}\n      }},\n      \"models\": {{\n        \"claude-sonnet-5-5\": {{\n          \"name\": \"Claude Sonnet 5.5\"\n        }},\n        \"gpt-5.6\": {{\n          \"name\": \"GPT-5.6\"\n        }}\n      }}\n    }}\n  }},\n  \"model\": \"kaeso/claude-sonnet-5-5\"\n}}\n",
                serde_json::to_string(&format!("{{file:{}}}", t.key_file.display())).unwrap()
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
    fn a_commented_opencode_jsonc_is_changed_in_place_and_keeps_its_comments() {
        let home = temp_home();
        let dir = home.join(".config/opencode");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("opencode.json"), "{\"theme\": \"x\"}").unwrap();
        let mine = "{\n  // my theme\n  \"theme\": \"tokyonight\",\n  \"provider\": {\n    /* local models */\n    \"ollama\": {\"npm\": \"@ai-sdk/openai-compatible\"},\n  },\n}\n";
        std::fs::write(dir.join("opencode.jsonc"), mine).unwrap();
        let planned = plan(&Scope::User, &Layout::plain(Os::Linux, &home), &target()).unwrap();
        assert_eq!(planned.changes[0].path, dir.join("opencode.jsonc"));
        let after = String::from_utf8(planned.changes[0].after.clone()).unwrap();
        assert!(after.starts_with("{\n  // my theme\n  \"theme\": \"tokyonight\",\n  \"provider\": {\n    /* local models */\n    \"ollama\": {\"npm\": \"@ai-sdk/openai-compatible\"},\n    \"kaeso\": {"), "{after}");
        let value = crate::json::to_value(&after).unwrap();
        assert_eq!(
            value["provider"]["kaeso"]["options"]["baseURL"],
            "https://kaeso.example.com/v1"
        );
    }

    #[test]
    fn a_provider_setting_of_another_type_is_left_to_the_person() {
        let home = temp_home();
        let dir = home.join(".config/opencode");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("opencode.json"),
            "{\"provider\": {\"kaeso\": \"mine\"}}",
        )
        .unwrap();
        assert!(matches!(
            plan(&Scope::User, &Layout::plain(Os::Linux, &home), &target()),
            Err(Error::WrongType { ref key, .. }) if key == "provider.kaeso"
        ));
        std::fs::write(
            dir.join("opencode.json"),
            "{\"enabled_providers\": \"kaeso\"}",
        )
        .unwrap();
        assert!(matches!(
            plan(&Scope::User, &Layout::plain(Os::Linux, &home), &target()),
            Err(Error::WrongType {
                expected: crate::Kind::Array,
                ..
            })
        ));
    }

    #[test]
    fn a_provider_at_the_instances_address_moves_to_its_model_apis_and_another_stays() {
        let home = temp_home();
        let dir = home.join(".config/opencode");
        std::fs::create_dir_all(&dir).unwrap();
        let provider = |url: &str| {
            format!(
                r#"{{"npm": "@ai-sdk/openai-compatible", "options": {{"baseURL": "{url}/v1"}}}}"#
            )
        };
        std::fs::write(
            dir.join("opencode.json"),
            format!(
                r#"{{"provider": {{"other": {}, "gw": {}}}}}"#,
                provider("https://other.example.com"),
                provider("https://kaeso.example.com")
            ),
        )
        .unwrap();
        let planned = plan(
            &Scope::User,
            &Layout::plain(Os::Linux, &home),
            &moved_target(),
        )
        .unwrap();
        assert_eq!(planned.provider.as_deref(), Some("gw"));
        let after =
            crate::json::to_value(&String::from_utf8(planned.changes[0].after.clone()).unwrap())
                .unwrap();
        let base_url = |name: &str| after["provider"][name]["options"]["baseURL"].clone();
        assert_eq!(base_url("gw"), "https://llm.example.com/v1");
        assert_eq!(base_url("other"), "https://other.example.com/v1");
    }

    #[test]
    fn options_the_person_gave_a_model_stay() {
        let home = temp_home();
        let dir = home.join(".config/opencode");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("opencode.json"),
            r#"{"provider": {"kaeso": {"models": {"gpt-5.6": {"name": "Old", "limit": {"context": 1000}}, "gone-1": {"name": "Gone"}, "mine-2": {"name": "Mine", "options": {}}}}}}"#,
        )
        .unwrap();
        let mut t = target();
        t.models = vec![Model {
            id: "gpt-5.6".into(),
            name: "GPT-5.6".into(),
        }];
        let planned = plan(&Scope::User, &Layout::plain(Os::Linux, &home), &t).unwrap();
        let after =
            crate::json::to_value(&String::from_utf8(planned.changes[0].after.clone()).unwrap())
                .unwrap();
        assert_eq!(
            after["provider"]["kaeso"]["models"],
            serde_json::json!({"gpt-5.6": {"name": "GPT-5.6", "limit": {"context": 1000}}, "mine-2": {"name": "Mine", "options": {}}})
        );
    }

    #[test]
    fn a_provider_added_by_hand_for_this_instance_is_changed_in_place() {
        let home = temp_home();
        let dir = home.join(".config/opencode");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("opencode.json"),
            r#"{"provider": {"anthropic": {"options": {"baseURL": "https://kaeso.example.com/v1"}}, "gw": {"npm": "@ai-sdk/openai-compatible", "name": "My gateway", "options": {"baseURL": "https://kaeso.example.com/v1", "apiKey": "{env:GW}"}, "models": {"mine": {"name": "Mine"}}}}}"#,
        )
        .unwrap();
        let mut t = target();
        t.headers_program = "/usr/local/bin/kaeso".into();
        t.default_model = Some("gpt-5.6".into());
        t.models = vec![Model {
            id: "gpt-5.6".into(),
            name: "GPT-5.6".into(),
        }];
        let planned = plan(&Scope::User, &Layout::plain(Os::Linux, &home), &t).unwrap();
        assert_eq!(planned.provider.as_deref(), Some("gw"));
        let after =
            crate::json::to_value(&String::from_utf8(planned.changes[0].after.clone()).unwrap())
                .unwrap();
        assert!(after["provider"].get("kaeso").is_none(), "{after}");
        assert!(
            after["provider"]["gw"]["options"]["apiKey"]
                .as_str()
                .unwrap()
                .starts_with("{file:")
        );
        assert_eq!(after["model"], "gw/gpt-5.6");
        assert_eq!(after["provider"]["gw"]["name"], "My gateway");
        assert_eq!(
            after["provider"]["gw"]["models"],
            serde_json::json!({"mine": {"name": "Mine"}, "gpt-5.6": {"name": "GPT-5.6"}})
        );
        assert_eq!(
            after["provider"]["anthropic"],
            serde_json::json!({"options": {"baseURL": "https://kaeso.example.com/v1"}}),
            "a built-in provider stays as it is"
        );
        let plugin = String::from_utf8(planned.changes[1].after.clone()).unwrap();
        assert!(plugin.contains("providerID !== \"gw\""), "{plugin}");
    }
}
