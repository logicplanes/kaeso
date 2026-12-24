use crate::json::JsonFile;
use crate::{Change, Error, Layout, Plan, Scope, Target, Tool, shell_line};

// https://code.claude.com/docs/en/llm-gateway-connect: the base URL in `env`, and `apiKeyHelper`
// for a key the tool asks a command for, which it sends as both `x-api-key` and a bearer token.
// A static `ANTHROPIC_API_KEY` or `ANTHROPIC_AUTH_TOKEN` beside it would be sent instead.
const OTHER_CREDENTIALS: [&str; 2] = ["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN"];
const HEADERS_HELPER: &str = "customHeadersHelper";
const STATUS_LINE: &str = "statusLine";

pub(crate) fn plan(scope: &Scope, layout: &Layout, target: &Target) -> Result<Plan, Error> {
    let path = layout.settings_file(Tool::ClaudeCode, scope)?;
    let before = crate::read(&path)?;
    let file = JsonFile::parse(before.as_deref(), &path)?;
    let settings = file.root();
    let mut removed = Vec::new();
    let mut replaced = Vec::new();
    let env = settings.object("env")?;
    if let Some(was) = env.string("ANTHROPIC_BASE_URL")?
        && !target.is_already_at(&was)
    {
        replaced.push((
            "env.ANTHROPIC_BASE_URL".to_owned(),
            crate::without_credentials(&was),
        ));
    }
    env.set_string("ANTHROPIC_BASE_URL", &target.origin)?;
    // Claude Code then fills its `/model` picker from the instance's `/v1/models`, which lists
    // the models the key may call (https://code.claude.com/docs/en/llm-gateway-protocol#model-discovery).
    env.set_string("CLAUDE_CODE_ENABLE_GATEWAY_MODEL_DISCOVERY", "1")?;
    for name in OTHER_CREDENTIALS {
        if env.remove(name)? {
            removed.push(format!("env.{name}"));
        }
    }
    settings.set_string("apiKeyHelper", &shell_line(&target.key_command, layout.os))?;
    // https://code.claude.com/docs/en/settings-reference#customheadershelper: read only from user
    // and managed settings, rerun every five minutes, so the branch follows `git checkout`. It
    // runs in `~/.claude`, so the command reads the folder of Claude Code itself. A helper the
    // person set up for another gateway stays.
    if !target.headers_program.is_empty()
        && !matches!(scope, Scope::Repository(_))
        && !settings.has(HEADERS_HELPER)?
    {
        let command = [
            target.headers_program.clone(),
            "setup".into(),
            "headers".into(),
            "--parent".into(),
        ];
        settings.set_string(HEADERS_HELPER, &shell_line(&command, layout.os))?;
    }
    // https://code.claude.com/docs/en/statusline: a command whose first line of output shows
    // under the prompt. One the person set up stays; chained, it runs before Kaeso's part.
    if !target.status_line.is_empty() {
        let here = settings
            .existing_object(STATUS_LINE)?
            .map(|line| line.string("command"))
            .transpose()?
            .flatten();
        let command = match (here.as_deref(), status_line(scope, layout)?) {
            // A line an earlier setup chained stays; it already runs the person's first.
            (Some(here), _) if is_kaesos(here) && here.contains(" --then ") => None,
            (_, None) => Some(target.status_line.clone()),
            (_, Some(theirs)) if target.chain_status_line => {
                let mut argv = target.status_line.clone();
                argv.extend(["--then".to_owned(), theirs]);
                Some(argv)
            }
            _ => None,
        };
        if let Some(argv) = command {
            let line = settings.object(STATUS_LINE)?;
            line.set_string("type", "command")?;
            line.set_string("command", &shell_line(&argv, layout.os))?;
        }
    }
    Ok(Plan {
        tool: Tool::ClaudeCode,
        scope: scope.clone(),
        changes: vec![Change {
            path,
            before,
            after: file.to_bytes(),
            private: false,
        }],
        removed,
        replaced,
        replaced_model: None,
        provider: None,
    })
}

// The person's own status line that Claude Code would show, Kaeso's own left out: for a
// repository its local settings, then its shared ones, then the user's, as Claude Code reads them.
pub(crate) fn status_line(scope: &Scope, layout: &Layout) -> Result<Option<String>, Error> {
    let mut files = vec![layout.settings_file(Tool::ClaudeCode, scope)?];
    if let Scope::Repository(root) = scope {
        files.push(root.join(".claude").join("settings.json"));
        files.push(layout.settings_file(Tool::ClaudeCode, &Scope::User)?);
    }
    for path in files {
        let before = crate::read(&path)?;
        let file = JsonFile::parse(before.as_deref(), &path)?;
        let command = file
            .root()
            .existing_object(STATUS_LINE)?
            .map(|line| line.string("command"))
            .transpose()?
            .flatten();
        if let Some(command) = command {
            return Ok((!is_kaesos(&command)).then_some(command));
        }
    }
    Ok(None)
}

fn is_kaesos(command: &str) -> bool {
    command.contains(" setup status --line ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests_support::{moved_target, target, temp_home};
    use crate::{Os, Scope};

    #[test]
    fn claude_code_gets_kaesos_status_line_and_keeps_one_the_person_has_unless_chained() {
        let home = temp_home();
        let layout = Layout::plain(Os::Linux, &home);
        let mut t = target();
        t.status_line = kaeso_line();
        let planned = plan(&Scope::User, &layout, &t).unwrap();
        let after: serde_json::Value = serde_json::from_slice(&planned.changes[0].after).unwrap();
        assert_eq!(
            after["statusLine"],
            serde_json::json!({"type": "command", "command": "/usr/local/bin/kaeso setup status --line claude-code"})
        );

        let file = home.join(".claude/settings.json");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "{\"statusLine\": {\"type\": \"command\", \"command\": \"~/bin/my line.sh\", \"padding\": 1}}").unwrap();
        assert_eq!(
            status_line(&Scope::User, &layout).unwrap().as_deref(),
            Some("~/bin/my line.sh")
        );
        let kept = plan(&Scope::User, &layout, &t).unwrap();
        let after: serde_json::Value = serde_json::from_slice(&kept.changes[0].after).unwrap();
        assert_eq!(after["statusLine"]["command"], "~/bin/my line.sh");
        t.chain_status_line = true;
        let chained = plan(&Scope::User, &layout, &t).unwrap();
        let after: serde_json::Value = serde_json::from_slice(&chained.changes[0].after).unwrap();
        assert_eq!(
            after["statusLine"]["command"],
            "/usr/local/bin/kaeso setup status --line claude-code --then '~/bin/my line.sh'"
        );
    }

    fn kaeso_line() -> Vec<String> {
        [
            "/usr/local/bin/kaeso",
            "setup",
            "status",
            "--line",
            "claude-code",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn written(plan: &Plan) -> serde_json::Value {
        serde_json::from_slice(&plan.changes[0].after).unwrap()
    }

    #[test]
    fn a_new_setup_replaces_kaesos_own_line_and_keeps_one_it_chained() {
        let home = temp_home();
        let layout = Layout::plain(Os::Linux, &home);
        let file = home.join(".claude/settings.json");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let mut t = target();
        t.status_line = kaeso_line();
        t.chain_status_line = true;
        std::fs::write(&file, r#"{"statusLine": {"type": "command", "command": "/opt/old/kaeso setup status --line claude-code"}}"#).unwrap();
        assert_eq!(status_line(&Scope::User, &layout).unwrap(), None);
        assert_eq!(
            written(&plan(&Scope::User, &layout, &t).unwrap())["statusLine"]["command"],
            "/usr/local/bin/kaeso setup status --line claude-code"
        );
        let chained = "/opt/old/kaeso setup status --line claude-code --then '~/bin/mine.sh'";
        std::fs::write(
            &file,
            format!(r#"{{"statusLine": {{"type": "command", "command": "{chained}"}}}}"#),
        )
        .unwrap();
        assert_eq!(
            written(&plan(&Scope::User, &layout, &t).unwrap())["statusLine"]["command"],
            chained
        );
    }

    #[test]
    fn a_repositorys_setup_sees_the_status_line_claude_code_would_show() {
        let home = temp_home();
        let layout = Layout::plain(Os::Linux, &home);
        let user = home.join(".claude/settings.json");
        std::fs::create_dir_all(user.parent().unwrap()).unwrap();
        std::fs::write(
            &user,
            r#"{"statusLine": {"type": "command", "command": "~/bin/mine.sh"}}"#,
        )
        .unwrap();
        let root = home.join("src/shop");
        let repo = Scope::Repository(root.clone());
        let mut t = target();
        t.status_line = kaeso_line();
        assert_eq!(
            status_line(&repo, &layout).unwrap().as_deref(),
            Some("~/bin/mine.sh")
        );
        assert!(
            written(&plan(&repo, &layout, &t).unwrap())
                .get("statusLine")
                .is_none()
        );
        t.chain_status_line = true;
        assert_eq!(
            written(&plan(&repo, &layout, &t).unwrap())["statusLine"]["command"],
            "/usr/local/bin/kaeso setup status --line claude-code --then '~/bin/mine.sh'"
        );
        std::fs::create_dir_all(root.join(".claude")).unwrap();
        std::fs::write(
            root.join(".claude/settings.json"),
            r#"{"statusLine": {"type": "command", "command": "./team-line.sh"}}"#,
        )
        .unwrap();
        assert_eq!(
            status_line(&repo, &layout).unwrap().as_deref(),
            Some("./team-line.sh")
        );
    }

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
            "{\n  \"model\": \"opus\",\n  \"env\": {\n    \"DISABLE_TELEMETRY\": \"1\",\n    \"ANTHROPIC_BASE_URL\": \"https://kaeso.example.com\",\n    \"CLAUDE_CODE_ENABLE_GATEWAY_MODEL_DISCOVERY\": \"1\"\n  },\n  \"apiKeyHelper\": \"kaeso setup key claude-code --instance 0190c3b8-0000-7000-8000-000000000001\"\n}"
        );
        assert!(!plan.changes[0].private);
    }

    #[test]
    fn settings_at_the_instances_address_move_to_its_model_apis() {
        let home = temp_home();
        let layout = Layout::plain(Os::Linux, &home);
        let file = home.join(".claude/settings.json");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        for (was, replaced) in [
            ("https://kaeso.example.com/", vec![]),
            ("https://llm.example.com", vec![]),
            (
                "https://other.example.com",
                vec![(
                    "env.ANTHROPIC_BASE_URL".to_owned(),
                    "https://other.example.com".to_owned(),
                )],
            ),
        ] {
            std::fs::write(
                &file,
                format!(r#"{{"env": {{"ANTHROPIC_BASE_URL": "{was}"}}}}"#),
            )
            .unwrap();
            let plan = plan(&Scope::User, &layout, &moved_target()).unwrap();
            assert_eq!(
                written(&plan)["env"]["ANTHROPIC_BASE_URL"],
                "https://llm.example.com"
            );
            assert_eq!(plan.replaced, replaced, "{was}");
        }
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
