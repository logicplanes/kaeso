use toml_edit::{Array, DocumentMut, InlineTable, Item, Table, value};

use crate::{Change, Error, Layout, Plan, Scope, Target, Tool};

pub(crate) const PROVIDER: &str = "kaeso";

// Settings that give Codex another credential for the provider, which `auth` replaces
// (codex-rs/core/config.schema.json, `ModelProviderInfo`).
const OTHER_CREDENTIALS: [&str; 2] = ["env_key", "experimental_bearer_token"];

// https://developers.openai.com/codex/config-advanced#custom-model-providers: a provider of its
// own that speaks the Responses API, and `auth.command`, which Codex runs for a bearer token
// and runs again before it gets old.
pub(crate) fn plan(scope: &Scope, layout: &Layout, target: &Target) -> Result<Plan, Error> {
    let path = layout.settings_file(Tool::Codex, scope)?;
    let before = crate::read(&path)?;
    let unreadable = || Error::Unreadable {
        path: path.clone(),
        format: "TOML",
    };
    let text = match before.as_deref() {
        Some(bytes) => std::str::from_utf8(bytes).map_err(|_| unreadable())?,
        None => "",
    };
    let mut doc: DocumentMut = text.parse().map_err(|_| unreadable())?;
    doc.insert("model_provider", value(PROVIDER));
    // Codex otherwise asks for its own default model, which the project may not offer.
    let current = doc.get("model").and_then(Item::as_str).map(str::to_owned);
    let offered = |m: &str| target.models.iter().any(|o| o.id == m);
    let mut replaced_model = None;
    if let Some(default) = &target.default_model
        && current.as_deref().is_none_or(|m| !offered(m))
    {
        doc.insert("model", value(default.as_str()));
        replaced_model = current.map(|old| (old, default.clone()));
    }
    if !target.web_search {
        doc.insert("web_search", value("disabled"));
    }

    let providers = doc
        .entry("model_providers")
        .or_insert_with(|| {
            let mut t = Table::new();
            t.set_implicit(true);
            Item::Table(t)
        })
        .as_table_like_mut()
        .ok_or_else(unreadable)?;
    let provider = providers
        .entry(PROVIDER)
        .or_insert(Item::Table(Table::new()))
        .as_table_like_mut()
        .ok_or_else(unreadable)?;
    provider.insert("name", value("Kaeso"));
    provider.insert("base_url", value(format!("{}/v1", target.origin)));
    provider.insert("wire_api", value("responses"));
    let mut removed = Vec::new();
    for name in OTHER_CREDENTIALS {
        if provider.remove(name).is_some() {
            removed.push(format!("model_providers.{PROVIDER}.{name}"));
        }
    }
    let mut auth = InlineTable::new();
    let mut args = Array::new();
    let (program, rest) = target
        .key_command
        .split_first()
        .map_or(("kaeso", &[][..]), |(p, r)| (p.as_str(), r));
    for a in rest {
        args.push(a.as_str());
    }
    auth.insert("command", program.into());
    auth.insert("args", toml_edit::Value::Array(args));
    provider.insert("auth", value(auth));

    Ok(Plan {
        tool: Tool::Codex,
        scope: scope.clone(),
        changes: vec![Change {
            path,
            before,
            after: doc.to_string().into_bytes(),
            private: false,
        }],
        removed,
        replaced_model,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests_support::temp_home;
    use crate::{Os, Scope};

    fn target() -> Target {
        let mut t = super::super::tests_support::target();
        t.key_command[3] = "codex".into();
        t
    }

    #[test]
    fn codex_gets_a_provider_of_its_own_and_keeps_the_rest_of_its_file_as_written() {
        let home = temp_home();
        let file = home.join(".codex/config.toml");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(
            &file,
            "# my settings\nmodel = \"gpt-5.6\"   # the default\n\n[model_providers.kaeso]\nenv_key = \"KAESO_KEY\"\nstream_idle_timeout_ms = 600000\n\n[profiles.fast]\nmodel = \"gpt-5.4-mini\"\n",
        )
        .unwrap();
        let plan = plan(&Scope::User, &Layout::plain(Os::Linux, &home), &target()).unwrap();
        assert_eq!(plan.removed, ["model_providers.kaeso.env_key"]);
        assert_eq!(
            String::from_utf8(plan.changes[0].after.clone()).unwrap(),
            "# my settings\nmodel = \"gpt-5.6\"   # the default\nmodel_provider = \"kaeso\"\n\n[model_providers.kaeso]\nstream_idle_timeout_ms = 600000\nname = \"Kaeso\"\nbase_url = \"https://kaeso.example.com/v1\"\nwire_api = \"responses\"\nauth = { command = \"kaeso\", args = [\"setup\", \"key\", \"codex\", \"--instance\", \"0190c3b8-0000-7000-8000-000000000001\"] }\n\n[profiles.fast]\nmodel = \"gpt-5.4-mini\"\n"
        );
    }

    #[test]
    fn a_model_the_key_cant_call_gives_way_to_one_it_can() {
        let home = temp_home();
        let file = home.join(".codex/config.toml");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let mut t = target();
        t.models = ["gpt-5.6", "gpt-5.4-mini"]
            .map(|id| crate::Model {
                id: id.into(),
                name: id.into(),
            })
            .to_vec();
        t.default_model = Some("gpt-5.6".into());
        let layout = Layout::plain(Os::Linux, &home);
        for (had, has, replaced) in [
            (
                Some("o4-mini"),
                "gpt-5.6",
                Some(("o4-mini".to_owned(), "gpt-5.6".to_owned())),
            ),
            (Some("gpt-5.4-mini"), "gpt-5.4-mini", None),
            (None, "gpt-5.6", None),
        ] {
            match had {
                Some(m) => std::fs::write(&file, format!("model = \"{m}\"\n")).unwrap(),
                None => {
                    let _ = std::fs::remove_file(&file);
                }
            }
            let plan = plan(&Scope::User, &layout, &t).unwrap();
            let after: toml_edit::DocumentMut = String::from_utf8(plan.changes[0].after.clone())
                .unwrap()
                .parse()
                .unwrap();
            assert_eq!(after["model"].as_str(), Some(has), "{had:?}");
            assert_eq!(plan.replaced_model, replaced, "{had:?}");
        }
    }

    #[test]
    fn a_new_file_holds_only_what_codex_needs() {
        let home = temp_home();
        let plan = plan(&Scope::User, &Layout::plain(Os::MacOs, &home), &target()).unwrap();
        assert_eq!(
            String::from_utf8(plan.changes[0].after.clone()).unwrap(),
            "model_provider = \"kaeso\"\n\n[model_providers.kaeso]\nname = \"Kaeso\"\nbase_url = \"https://kaeso.example.com/v1\"\nwire_api = \"responses\"\nauth = { command = \"kaeso\", args = [\"setup\", \"key\", \"codex\", \"--instance\", \"0190c3b8-0000-7000-8000-000000000001\"] }\n"
        );
    }

    #[test]
    fn web_search_goes_off_only_when_asked() {
        let home = temp_home();
        let mut t = target();
        t.web_search = false;
        let plan = plan(&Scope::User, &Layout::plain(Os::Linux, &home), &t).unwrap();
        let after = String::from_utf8(plan.changes[0].after.clone()).unwrap();
        assert!(
            after.starts_with("model_provider = \"kaeso\"\nweb_search = \"disabled\"\n"),
            "{after}"
        );
    }

    #[test]
    fn a_file_codex_couldnt_read_either_is_left_alone() {
        let home = temp_home();
        let file = home.join(".codex/config.toml");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "model = \n").unwrap();
        assert!(matches!(
            plan(&Scope::User, &Layout::plain(Os::Linux, &home), &target()),
            Err(Error::Unreadable { format: "TOML", .. })
        ));
        std::fs::write(&file, "model_providers = \"nope\"\n").unwrap();
        assert!(matches!(
            plan(&Scope::User, &Layout::plain(Os::Linux, &home), &target()),
            Err(Error::Unreadable { .. })
        ));
    }
}
