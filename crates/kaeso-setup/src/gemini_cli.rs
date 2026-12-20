use crate::json::Json;
use crate::{Change, Error, Layout, Plan, Scope, Target, Tool};

// Gemini CLI takes a custom endpoint from `GOOGLE_GEMINI_BASE_URL` and the key from
// `GEMINI_API_KEY`, both of which it also reads from `~/.gemini/.env`; it runs no command for a
// key, so the file holds it and only the person may read it. `security.auth.selectedType`
// skips its sign-in choice (https://geminicli.com/docs/get-started/authentication).
pub(crate) fn plan(layout: &Layout, target: &Target) -> Result<Plan, Error> {
    let settings_path = layout.settings_file(Tool::GeminiCli, &Scope::User)?;
    let before = crate::read(&settings_path)?;
    let mut settings = Json::parse_file(before.as_deref(), &settings_path)?;
    settings
        .entry("security")
        .entry("auth")
        .set("selectedType", Json::string("gemini-api-key"));
    let mut changes = vec![Change {
        path: settings_path,
        before,
        after: settings.to_bytes(),
        private: false,
    }];

    let env_path = layout.gemini_dir().join(".env");
    let env_before = crate::read(&env_path)?;
    let text = match env_before.as_deref() {
        Some(b) => std::str::from_utf8(b).map_err(|_| Error::Unreadable {
            path: env_path.clone(),
            format: ".env",
        })?,
        None => "",
    };
    let mut values = vec![("GOOGLE_GEMINI_BASE_URL", target.origin.clone())];
    if let Some(key) = &target.key {
        values.push(("GEMINI_API_KEY", key.expose().to_owned()));
    }
    changes.push(Change {
        path: env_path,
        before: env_before.clone(),
        after: set_env_lines(text, &values).into_bytes(),
        private: true,
    });
    Ok(Plan {
        tool: Tool::GeminiCli,
        scope: Scope::User,
        changes,
        removed: Vec::new(),
        replaced_model: None,
    })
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
        let trimmed = line.trim_start();
        let name = trimmed
            .strip_prefix("export ")
            .unwrap_or(trimmed)
            .split('=')
            .next()
            .unwrap_or("")
            .trim();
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
    use crate::tests_support::{target, temp_home};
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
    fn a_name_set_twice_keeps_one_line() {
        assert_eq!(set_env_lines("A=1\nA=2\n", &[("A", "3".into())]), "A=3\n");
    }
}
