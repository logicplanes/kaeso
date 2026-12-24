use crate::json::JsonFile;
use crate::{Change, Error, Layout, Plan, Scope, Target, Tool, text};

// Gemini CLI takes a custom endpoint from `GOOGLE_GEMINI_BASE_URL` and the key from
// `GEMINI_API_KEY`, both of which it also reads from `~/.gemini/.env`; it runs no command for a
// key, so the file holds it and only the person may read it. `security.auth.selectedType`
// skips its sign-in choice (https://geminicli.com/docs/get-started/authentication).
pub(crate) fn plan(layout: &Layout, target: &Target) -> Result<Plan, Error> {
    let settings_path = layout.settings_file(Tool::GeminiCli, &Scope::User)?;
    let before = crate::read(&settings_path)?;
    let file = JsonFile::parse(before.as_deref(), &settings_path)?;
    let mut removed = Vec::new();
    let auth = file.root().object("security")?.object("auth")?;
    if let Some(was) = auth
        .string("selectedType")?
        .filter(|t| t != "gemini-api-key")
    {
        removed.push(format!("security.auth.selectedType = \"{was}\""));
    }
    auth.set_string("selectedType", "gemini-api-key")?;
    let mut changes = vec![Change {
        path: settings_path,
        before,
        after: file.to_bytes(),
        private: false,
    }];

    let env_path = layout.gemini_dir().join(".env");
    let env_before = crate::read(&env_path)?;
    let original = text::decode(env_before.as_deref(), &env_path)?;
    let (bom, body) = text::split_bom(&original);
    let mut replaced = Vec::new();
    if let Some(was) = env_value(body, "GOOGLE_GEMINI_BASE_URL")
        && !target.is_already_at(&was)
    {
        replaced.push((
            format!(
                "{}: GOOGLE_GEMINI_BASE_URL",
                crate::layout::display(&env_path, layout)
            ),
            crate::without_credentials(&was),
        ));
    }
    // Gemini CLI takes these over `GEMINI_API_KEY`, sending another credential or to Vertex AI.
    let (body, taken) = without_env(body, &["GOOGLE_API_KEY", "GOOGLE_GENAI_USE_VERTEXAI"]);
    removed.extend(
        taken
            .into_iter()
            .map(|name| format!("{}: {name}", crate::layout::display(&env_path, layout))),
    );
    let mut values = vec![("GOOGLE_GEMINI_BASE_URL", target.origin.clone())];
    if let Some(key) = &target.key {
        values.push(("GEMINI_API_KEY", key.expose().to_owned()));
    }
    let after = format!(
        "{bom}{}",
        text::line_endings_of(&original, set_env_lines(&body, &values))
    );
    changes.push(Change {
        path: env_path,
        before: env_before.clone(),
        after: after.into_bytes(),
        private: true,
    });
    Ok(Plan {
        tool: Tool::GeminiCli,
        scope: Scope::User,
        changes,
        removed,
        replaced,
        replaced_model: None,
        provider: None,
    })
}

// The value a `.env` line gives `name`, without the quotes dotenv takes off.
pub(crate) fn env_value(text: &str, name: &str) -> Option<String> {
    text.lines()
        .rev()
        .find(|line| env_name(line) == name)
        .and_then(|line| line.split_once('='))
        .map(|(_, v)| v.trim().trim_matches(['"', '\'']).to_owned())
}

fn env_name(line: &str) -> &str {
    let trimmed = line.trim_start();
    trimmed
        .strip_prefix("export ")
        .unwrap_or(trimmed)
        .split('=')
        .next()
        .unwrap_or("")
        .trim()
}

fn without_env(text: &str, names: &[&'static str]) -> (String, Vec<&'static str>) {
    let mut taken = Vec::new();
    let kept: Vec<&str> = text
        .lines()
        .filter(|line| match names.iter().find(|n| **n == env_name(line)) {
            Some(name) => {
                if !taken.contains(name) {
                    taken.push(*name);
                }
                false
            }
            None => true,
        })
        .collect();
    let mut out = kept.join("\n");
    if text.ends_with('\n') && !out.is_empty() {
        out.push('\n');
    }
    (out, taken)
}

// Each name's line is replaced where it is, or added at the end; every other line stays as it
// was, comments and `export` included.
fn set_env_lines(text: &str, values: &[(&str, String)]) -> String {
    let mut pending: Vec<Option<String>> = values
        .iter()
        .map(|(name, v)| Some(format!("{name}={v}")))
        .collect();
    let mut out = Vec::new();
    for line in text.lines() {
        let name = env_name(line);
        match values.iter().position(|(n, _)| *n == name) {
            Some(i) => out.extend(pending.get_mut(i).and_then(Option::take)),
            None => out.push(line.to_owned()),
        }
    }
    out.extend(pending.into_iter().flatten());
    let mut s = out.join("\n");
    s.push('\n');
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests_support::{moved_target, target, temp_home};
    use crate::{Os, Secret};

    #[test]
    fn gemini_cli_gets_the_endpoint_and_key_in_its_env_file_and_skips_its_sign_in_choice() {
        let home = temp_home();
        let dir = home.join(".gemini");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join(".env"),
            "# mine\nexport GEMINI_API_KEY=AIza-old\nOTHER=1",
        )
        .unwrap();
        let mut t = target();
        t.key = Some(Secret::new("sk-kso-gemini"));
        let plan = plan(&Layout::plain(Os::Linux, &home), &t).unwrap();
        let settings: serde_json::Value = serde_json::from_slice(&plan.changes[0].after).unwrap();
        assert_eq!(
            settings["security"]["auth"]["selectedType"],
            "gemini-api-key"
        );
        assert_eq!(
            String::from_utf8(plan.changes[1].after.clone()).unwrap(),
            "# mine\nGEMINI_API_KEY=sk-kso-gemini\nOTHER=1\nGOOGLE_GEMINI_BASE_URL=https://kaeso.example.com\n"
        );
        assert!(plan.changes[1].private);
        assert!(!plan.changes[0].private);
    }

    #[test]
    fn settings_that_win_over_kaesos_key_are_taken_out_and_named() {
        let home = temp_home();
        let dir = home.join(".gemini");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join(".env"),
            "GOOGLE_API_KEY=AIza-mine\nexport GOOGLE_GENAI_USE_VERTEXAI=true\nOTHER=1\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("settings.json"),
            r#"{"security": {"auth": {"selectedType": "oauth-personal"}}}"#,
        )
        .unwrap();
        let layout = Layout::plain(Os::Linux, &home);
        let plan = plan(&layout, &target()).unwrap();
        let env = crate::layout::display(&home.join(".gemini").join(".env"), &layout);
        assert_eq!(
            plan.removed,
            [
                "security.auth.selectedType = \"oauth-personal\"".to_owned(),
                format!("{env}: GOOGLE_API_KEY"),
                format!("{env}: GOOGLE_GENAI_USE_VERTEXAI")
            ]
        );
        assert_eq!(
            String::from_utf8(plan.changes[1].after.clone()).unwrap(),
            "OTHER=1\nGOOGLE_GEMINI_BASE_URL=https://kaeso.example.com\n"
        );
    }

    #[test]
    fn an_endpoint_at_the_instances_address_moves_to_its_model_apis() {
        let home = temp_home();
        let env = home.join(".gemini/.env");
        std::fs::create_dir_all(env.parent().unwrap()).unwrap();
        for (was, replaced) in [
            ("https://kaeso.example.com", 0),
            ("https://other.example.com", 1),
        ] {
            std::fs::write(&env, format!("GOOGLE_GEMINI_BASE_URL={was}\n")).unwrap();
            let plan = plan(&Layout::plain(Os::Linux, &home), &moved_target()).unwrap();
            assert_eq!(
                String::from_utf8(plan.changes[1].after.clone()).unwrap(),
                "GOOGLE_GEMINI_BASE_URL=https://llm.example.com\n"
            );
            assert_eq!(plan.replaced.len(), replaced, "{was}");
        }
    }

    #[test]
    fn a_name_set_twice_keeps_one_line() {
        assert_eq!(set_env_lines("A=1\nA=2\n", &[("A", "3".into())]), "A=3\n");
    }
}
