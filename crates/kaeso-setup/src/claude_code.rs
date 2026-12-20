use crate::json::Json;
use crate::{Change, Error, Layout, Plan, Scope, Target, Tool, shell_line};

// https://code.claude.com/docs/en/llm-gateway-connect: the base URL in `env`, and `apiKeyHelper`
// for a key the tool asks a command for, which it sends as both `x-api-key` and a bearer token.
// A static `ANTHROPIC_API_KEY` or `ANTHROPIC_AUTH_TOKEN` beside it would be sent instead.
const OTHER_CREDENTIALS: [&str; 2] = ["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN"];
const HEADERS_HELPER: &str = "customHeadersHelper";

pub(crate) fn plan(scope: &Scope, layout: &Layout, target: &Target) -> Result<Plan, Error> {
    let path = layout.settings_file(Tool::ClaudeCode, scope)?;
    let before = crate::read(&path)?;
    let mut settings = Json::parse_file(before.as_deref(), &path)?;
    let mut removed = Vec::new();
    let env = settings.entry("env");
    env.set("ANTHROPIC_BASE_URL", Json::string(&target.origin));
    // Claude Code then fills its `/model` picker from the instance's `/v1/models`, which lists
    // the models the key may call (https://code.claude.com/docs/en/llm-gateway-protocol#model-discovery).
    env.set(
        "CLAUDE_CODE_ENABLE_GATEWAY_MODEL_DISCOVERY",
        Json::string("1"),
    );
    for name in OTHER_CREDENTIALS {
        if env.remove(name) {
            removed.push(format!("env.{name}"));
        }
    }
    settings.set(
        "apiKeyHelper",
        Json::string(&shell_line(&target.key_command, layout.os)),
    );
    // https://code.claude.com/docs/en/settings-reference#customheadershelper: read only from user
    // and managed settings, rerun every five minutes, so the branch follows `git checkout`. It
    // runs in `~/.claude`, so the command reads the folder of Claude Code itself. A helper the
    // person set up for another gateway stays.
    if !target.headers_program.is_empty()
        && !matches!(scope, Scope::Repository(_))
        && settings.get(HEADERS_HELPER).is_none()
    {
        let command = [
            target.headers_program.clone(),
            "setup".into(),
            "headers".into(),
            "--parent".into(),
        ];
        settings.set(
            HEADERS_HELPER,
            Json::string(&shell_line(&command, layout.os)),
        );
    }
    Ok(Plan {
        tool: Tool::ClaudeCode,
        scope: scope.clone(),
        changes: vec![Change {
            path,
            before,
            after: settings.to_bytes(),
            private: false,
        }],
        removed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests_support::{target, temp_home};
    use crate::{Os, Scope};

    #[test]
    fn claude_code_asks_kaeso_for_the_repository_and_branch_unless_it_has_a_helper() {
        let home = temp_home();
        let layout = Layout::plain(Os::Linux, &home);
        let mut t = target();
        t.headers_program = "/usr/local/bin/kaeso".into();
        let planned = plan(&Scope::User, &layout, &t).unwrap();
        let after: serde_json::Value = serde_json::from_slice(&planned.changes[0].after).unwrap();
        assert_eq!(
            after["customHeadersHelper"],
            "/usr/local/bin/kaeso setup headers --parent"
        );

        let repo = Scope::Repository(home.join("src/checkout-api"));
        let planned = plan(&repo, &layout, &t).unwrap();
        let after: serde_json::Value = serde_json::from_slice(&planned.changes[0].after).unwrap();
        assert!(
            after.get("customHeadersHelper").is_none(),
            "only user and managed settings"
        );

        let file = home.join(".claude/settings.json");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(
            &file,
            "{\"customHeadersHelper\": \"/opt/gateway-token.sh\"}",
        )
        .unwrap();
        let planned = plan(&Scope::User, &layout, &t).unwrap();
        let after: serde_json::Value = serde_json::from_slice(&planned.changes[0].after).unwrap();
        assert_eq!(after["customHeadersHelper"], "/opt/gateway-token.sh");
    }

    #[test]
    fn claude_code_gets_the_base_url_and_a_key_command_beside_its_other_settings() {
        let home = temp_home();
        let layout = Layout::plain(Os::Linux, &home);
        let file = home.join(".claude/settings.json");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(
            &file,
            "{\"model\": \"opus\", \"env\": {\"DISABLE_TELEMETRY\": \"1\", \"ANTHROPIC_API_KEY\": \"sk-ant-old\"}}",
        )
        .unwrap();
        let plan = plan(&Scope::User, &layout, &target()).unwrap();
        assert_eq!(plan.removed, ["env.ANTHROPIC_API_KEY"]);
        let after = String::from_utf8(plan.changes[0].after.clone()).unwrap();
        assert_eq!(
            after,
            "{\n  \"model\": \"opus\",\n  \"env\": {\n    \"DISABLE_TELEMETRY\": \"1\",\n    \"ANTHROPIC_BASE_URL\": \"https://kaeso.example.com\",\n    \"CLAUDE_CODE_ENABLE_GATEWAY_MODEL_DISCOVERY\": \"1\"\n  },\n  \"apiKeyHelper\": \"kaeso setup key claude-code --instance 0190c3b8-0000-7000-8000-000000000001\"\n}\n"
        );
        assert!(!plan.changes[0].private);
    }

    #[test]
    fn a_repository_gets_the_local_settings_file_claude_code_keeps_out_of_git() {
        let home = temp_home();
        let repo = home.join("src/checkout-api");
        let plan = plan(
            &Scope::Repository(repo.clone()),
            &Layout::plain(Os::MacOs, &home),
            &target(),
        )
        .unwrap();
        assert_eq!(
            plan.changes[0].path,
            repo.join(".claude/settings.local.json")
        );
        assert!(plan.changes[0].before.is_none());
    }
}
