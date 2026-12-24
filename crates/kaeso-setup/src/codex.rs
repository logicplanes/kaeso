use toml_edit::{Array, InlineTable, Item, Table, value};

use crate::{At, Change, Error, Kind, Layout, Plan, Scope, Target, Tool, text};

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
    let original = text::decode(before.as_deref(), &path)?;
    let (bom, body) = text::split_bom(&original);
    let parsed = toml_edit::Document::parse(body).map_err(|e| Error::Unreadable {
        path: path.clone(),
        format: "TOML",
        at: e.span().map(|s| text::position(body, s.start)),
    })?;
    // Positions for messages come from the parse as read; the copy that changes has none.
    let read = parsed.as_table();
    let at = |key: &str| {
        read.get(key)
            .and_then(Item::span)
            .map(|s| text::position(body, s.start))
    };
    let wrong = |key: &str, expected: Kind, at: Option<At>| Error::WrongType {
        path: path.clone(),
        key: key.to_owned(),
        expected,
        at,
    };
    let provider_name = existing_provider(read, &target.origins());
    let name = provider_name.as_deref().unwrap_or(PROVIDER);
    let mut replaced = Vec::new();
    match read.get("model_provider") {
        None => {}
        Some(item) => match item.as_str() {
            Some(p) if p == name => {}
            Some(other) => replaced.push(("model_provider".to_owned(), other.to_owned())),
            None => return Err(wrong("model_provider", Kind::String, at("model_provider"))),
        },
    }
    // Codex otherwise asks for its own default model, which the project may not offer.
    let current = match read.get("model") {
        None => None,
        Some(item) => Some(
            item.as_str()
                .map(str::to_owned)
                .ok_or_else(|| wrong("model", Kind::String, at("model")))?,
        ),
    };
    if read
        .get("model_providers")
        .is_some_and(|p| p.as_table_like().is_none())
    {
        return Err(wrong("model_providers", Kind::Table, at("model_providers")));
    }
    let provider_at = read
        .get("model_providers")
        .and_then(Item::as_table_like)
        .and_then(|p| p.get(name))
        .map(|p| (p.as_table_like().is_some(), p.span()));
    if let Some((false, span)) = provider_at {
        return Err(wrong(
            &format!("model_providers.{name}"),
            Kind::Table,
            span.map(|s| text::position(body, s.start)),
        ));
    }
    let mut doc = parsed.clone().into_mut();

    doc.insert("model_provider", value(name));
    let offered = |m: &str| target.models.iter().any(|o| o.id == m);
    let mut replaced_model = None;
    if let Some(default) = &target.default_model
        && current.as_deref().is_none_or(|m| !offered(m))
    {
        doc.insert("model", value(default.as_str()));
        replaced_model = current.map(|old| (old, default.clone()));
    }
    if !target.web_search {
        match read.get("web_search").map(Item::as_str) {
            None | Some(Some("disabled")) => {}
            Some(Some(was)) => replaced.push(("web_search".to_owned(), was.to_owned())),
            Some(None) => return Err(wrong("web_search", Kind::String, at("web_search"))),
        }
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
        .ok_or_else(|| wrong("model_providers", Kind::Table, None))?;
    let provider = providers
        .entry(name)
        .or_insert(Item::Table(Table::new()))
        .as_table_like_mut()
        .ok_or_else(|| wrong(&format!("model_providers.{name}"), Kind::Table, None))?;
    if provider_name.is_none() {
        provider.insert("name", value("Kaeso"));
    }
    provider.insert("base_url", value(format!("{}/v1", target.origin)));
    provider.insert("wire_api", value("responses"));
    let mut removed = Vec::new();
    for credential in OTHER_CREDENTIALS {
        if provider.remove(credential).is_some() {
            removed.push(format!("model_providers.{name}.{credential}"));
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

    let after = format!("{bom}{}", text::line_endings_of(&original, doc.to_string()));
    Ok(Plan {
        tool: Tool::Codex,
        scope: scope.clone(),
        changes: vec![Change {
            path,
            before,
            after: after.into_bytes(),
            private: false,
        }],
        removed,
        replaced,
        replaced_model,
        provider: provider_name,
    })
}

// A provider the person added by hand for this instance: it is changed in place, rather than a
// second one beside it.
fn existing_provider(read: &toml_edit::Table, origins: &[&str]) -> Option<String> {
    let providers = read.get("model_providers")?.as_table_like()?;
    if providers.get(PROVIDER).is_some() {
        return None;
    }
    // Codex keeps these ids for its own providers and ignores a table that reuses one.
    const BUILT_IN: [&str; 4] = ["openai", "oss", "ollama", "lmstudio"];
    providers
        .iter()
        .filter(|(name, _)| !BUILT_IN.contains(name))
        .find(|(_, p)| {
            p.get("base_url")
                .and_then(Item::as_str)
                .is_some_and(|u| crate::same_instance(u, origins))
        })
        .map(|(name, _)| name.to_owned())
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
            Err(Error::WrongType { .. })
        ));
    }

    #[test]
    fn a_provider_added_by_hand_for_this_instance_is_changed_in_place() {
        let home = temp_home();
        let file = home.join(".codex/config.toml");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(
            &file,
            "model_provider = \"mygw\"\n\n[model_providers.mygw]\nname = \"My gateway\"\nbase_url = \"https://kaeso.example.com/v1/\"\nenv_key = \"KAESO_KEY\"\n",
        )
        .unwrap();
        let plan = plan(&Scope::User, &Layout::plain(Os::Linux, &home), &target()).unwrap();
        assert_eq!(plan.provider.as_deref(), Some("mygw"));
        assert!(plan.replaced.is_empty(), "{:?}", plan.replaced);
        let after: toml_edit::DocumentMut = String::from_utf8(plan.changes[0].after.clone())
            .unwrap()
            .parse()
            .unwrap();
        assert_eq!(after["model_provider"].as_str(), Some("mygw"));
        assert!(after["model_providers"].get("kaeso").is_none());
        assert!(after["model_providers"]["mygw"].get("auth").is_some());
        assert_eq!(
            after["model_providers"]["mygw"]["name"].as_str(),
            Some("My gateway")
        );
        assert_eq!(plan.removed, ["model_providers.mygw.env_key"]);
    }

    #[test]
    fn a_provider_at_the_instances_address_moves_to_its_model_apis_and_another_stays() {
        let home = temp_home();
        let file = home.join(".codex/config.toml");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let mut t = target();
        t.origin = "https://llm.example.com".into();
        t.other_origins = vec!["https://kaeso.example.com".into()];
        std::fs::write(
            &file,
            "[model_providers.other]\nbase_url = \"https://other.example.com/v1\"\n\n[model_providers.mygw]\nbase_url = \"https://kaeso.example.com/v1\"\n",
        )
        .unwrap();
        let plan = plan(&Scope::User, &Layout::plain(Os::Linux, &home), &t).unwrap();
        assert_eq!(plan.provider.as_deref(), Some("mygw"));
        let after: toml_edit::DocumentMut = String::from_utf8(plan.changes[0].after.clone())
            .unwrap()
            .parse()
            .unwrap();
        let base_url = |name: &str| after["model_providers"][name]["base_url"].as_str();
        assert_eq!(base_url("mygw"), Some("https://llm.example.com/v1"));
        assert_eq!(base_url("other"), Some("https://other.example.com/v1"));
    }

    #[test]
    fn a_provider_id_codex_keeps_for_itself_is_never_taken_over() {
        let home = temp_home();
        let file = home.join(".codex/config.toml");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(
            &file,
            "[model_providers.openai]\nbase_url = \"https://kaeso.example.com/v1\"\n",
        )
        .unwrap();
        let plan = plan(&Scope::User, &Layout::plain(Os::Linux, &home), &target()).unwrap();
        assert_eq!(plan.provider, None);
    }

    #[test]
    fn another_provider_codex_used_is_named_as_replaced() {
        let home = temp_home();
        let file = home.join(".codex/config.toml");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "model_provider = \"litellm\"\n").unwrap();
        let plan = plan(&Scope::User, &Layout::plain(Os::Linux, &home), &target()).unwrap();
        assert_eq!(
            plan.replaced,
            [("model_provider".to_owned(), "litellm".to_owned())]
        );
        assert_eq!(plan.provider, None);
    }
}
