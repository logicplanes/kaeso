#[cfg(test)]
mod api_paths;
pub mod catalog;
pub mod engine;
pub mod raw;
pub mod render;
pub mod spec;
pub mod stream;

use clap::{ArgMatches, Command};

use crate::commands::Ctx;
use crate::error::Outcome;
use crate::output::Reply;

// The commands `org` and `project` gain beside their `list`.
pub fn org_commands() -> Vec<Command> {
    engine::subcommands(&catalog::org())
}

pub fn project_commands() -> Vec<Command> {
    engine::subcommands(&catalog::project())
}

pub fn commands() -> Vec<Command> {
    catalog::groups()
        .iter()
        .map(engine::tree)
        .chain([raw::command()])
        .collect()
}

// `None` for a command that isn't one of these.
pub async fn run(ctx: &Ctx, matches: &ArgMatches) -> Option<Outcome<Reply>> {
    let (name, sub) = matches.subcommand()?;
    if name == "api" {
        return Some(raw::run(ctx, sub).await);
    }
    let mut groups = catalog::groups();
    groups.push(catalog::org());
    groups.push(catalog::project());
    let group = groups.iter().find(|g| g.name == name)?;
    engine::walk(ctx, group, sub).await
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use serde_json::Value;

    use super::catalog;
    use super::spec::{Cmd, Col, Group, To, View};

    fn document() -> Value {
        let text =
            std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../openapi.json"))
                .unwrap_or_default();
        serde_json::from_str(&text).unwrap_or_default()
    }

    fn commands<'a>(group: &'a Group, path: &str, into: &mut Vec<(String, &'a Cmd)>) {
        let path = format!("{path} {}", group.name);
        for cmd in &group.commands {
            into.push((format!("{path} {}", cmd.name), cmd));
        }
        for inner in &group.groups {
            commands(inner, &path, into);
        }
    }

    // A path with its placeholders' names taken out: the catalog names them after its arguments.
    fn shape(path: &str) -> String {
        path.split('/')
            .map(|part| if part.starts_with('{') { "{}" } else { part })
            .collect::<Vec<_>>()
            .join("/")
    }

    fn resolved<'a>(document: &'a Value, schema: &'a Value) -> &'a Value {
        schema
            .get("$ref")
            .and_then(Value::as_str)
            .and_then(|r| document.pointer(r.trim_start_matches('#')))
            .unwrap_or(schema)
    }

    fn properties(document: &Value, schema: &Value, into: &mut BTreeSet<String>) {
        let schema = resolved(document, schema);
        if let Some(fields) = schema.get("properties").and_then(Value::as_object) {
            into.extend(fields.keys().cloned());
        }
        for part in schema
            .get("allOf")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            properties(document, part, into);
        }
    }

    fn required(document: &Value, schema: &Value, into: &mut BTreeSet<String>) {
        let schema = resolved(document, schema);
        let named = schema.get("required").and_then(Value::as_array);
        into.extend(
            named
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_owned),
        );
        for part in schema
            .get("allOf")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            required(document, part, into);
        }
    }

    // Whether a reply of this schema can hold a value at the JSON pointer.
    fn reaches(document: &Value, schema: &Value, pointer: &str) -> bool {
        let schema = resolved(document, schema);
        let Some((part, rest)) = pointer
            .strip_prefix('/')
            .map(|p| p.split_once('/').map_or((p, ""), |(a, b)| (a, b)))
        else {
            return true;
        };
        let rest = if rest.is_empty() {
            String::new()
        } else {
            format!("/{rest}")
        };
        if schema.get("additionalProperties").is_some() && schema.get("properties").is_none() {
            return true;
        }
        if let Some(inner) = schema.pointer(&format!("/properties/{part}")) {
            return reaches(document, inner, &rest);
        }
        if part.parse::<usize>().is_ok()
            && let Some(items) = schema.get("items")
        {
            return reaches(document, items, &rest);
        }
        ["allOf", "oneOf", "anyOf"].iter().any(|key| {
            schema
                .get(key)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .any(|inner| reaches(document, inner, pointer))
        })
    }

    fn rows<'a>(document: &'a Value, schema: &'a Value) -> Option<&'a Value> {
        let schema = resolved(document, schema);
        let list = schema
            .pointer("/properties/data")
            .or_else(|| schema.pointer("/properties/groups"))
            .map_or(schema, |d| resolved(document, d));
        list.get("items")
    }

    // `kaeso login` signs the command in as an agent, which a session-only endpoint refuses.
    #[test]
    fn every_command_is_one_a_sign_in_of_the_command_can_run() {
        let document = document();
        let mut groups = catalog::groups();
        groups.push(catalog::org());
        groups.push(catalog::project());
        let mut all = Vec::new();
        for group in &groups {
            commands(group, "kaeso", &mut all);
        }
        let mut refused = Vec::new();
        for (name, cmd) in &all {
            for path in cmd.paths() {
                let method = cmd.method.as_str().to_lowercase();
                let described = document
                    .get("paths")
                    .and_then(Value::as_object)
                    .and_then(|paths| {
                        paths.iter().find(|(known, _)| {
                            shape(known) == shape(&format!("/platform/v1/{path}"))
                        })
                    })
                    .and_then(|(_, p)| p.get(&method))
                    .map(|operation| {
                        ["summary", "description"]
                            .iter()
                            .filter_map(|key| operation.get(key).and_then(Value::as_str))
                            .collect::<Vec<_>>()
                            .join("\n")
                    })
                    .unwrap_or_default();
                let access = described
                    .split_once("**Access:**")
                    .map_or("", |(_, access)| access);
                if described.contains("Agents can't use it")
                    || described.contains("a console session only")
                    || described.contains("Only with a console session")
                    || (access.contains("console session") && !access.contains("agent"))
                {
                    refused.push(format!("{name}: {path}"));
                }
            }
        }
        assert!(refused.is_empty(), "{}", refused.join("\n"));
    }

    // Whether an agent can ever get a right, by the gateway's own lists.
    fn an_agent_can_get(right: &str) -> bool {
        use kaeso_core::rights::{
            AgentPreset, InstancePreset, Right, grantable_org_rights, grantable_project_rights,
        };
        match right.parse::<Right>() {
            Ok(Right::Org(r)) => grantable_org_rights().contains(r),
            Ok(Right::Project(r)) => grantable_project_rights().contains(r),
            Ok(Right::Instance(r)) => InstancePreset::Admin.rights().contains(r),
            Ok(Right::Account(r)) => AgentPreset::Full.account_rights().contains(r),
            Err(_) => panic!("`{right}` is no right"),
        }
    }

    #[test]
    fn a_command_no_sign_in_can_run_says_where_the_console_does_it() {
        use kaeso_core::rights::{OrgPreset, OrgRight};
        let document = document();
        let mut groups = catalog::groups();
        groups.push(catalog::org());
        groups.push(catalog::project());
        let mut all = Vec::new();
        for group in &groups {
            commands(group, "kaeso", &mut all);
        }
        let mut wrong = Vec::new();
        let mut in_console = Vec::new();
        for (name, cmd) in &all {
            if cmd.console.is_some() {
                in_console.push(name.as_str());
            }
            let choices = cmd.params.iter().filter_map(|p| p.console.as_ref());
            for page in cmd.console.iter().chain(choices.map(|(_, page)| page)) {
                let route = page.path.replace("{org}", "$org");
                let file = format!(
                    "{}/../../apps/console/src/routes/_app/{route}.tsx",
                    env!("CARGO_MANIFEST_DIR")
                );
                assert!(
                    std::path::Path::new(&file).exists(),
                    "{name}: the console has no page {route}"
                );
            }
            for path in cmd.paths() {
                let method = cmd.method.as_str().to_lowercase();
                let operation = document
                    .get("paths")
                    .and_then(Value::as_object)
                    .and_then(|paths| {
                        paths.iter().find(|(known, _)| {
                            shape(known) == shape(&format!("/platform/v1/{path}"))
                        })
                    })
                    .and_then(|(_, p)| p.get(&method))
                    .unwrap_or_else(|| panic!("{name}: no {method} {path}"));
                let takes = |scheme: &str| {
                    operation["security"]
                        .as_array()
                        .is_some_and(|all| all.iter().any(|s| s.get(scheme).is_some()))
                };
                let access = operation["x-kaeso-access"]
                    .as_str()
                    .unwrap_or_else(|| panic!("{name}: {path} names no access"));
                let right = access.strip_prefix("right:");
                let runs =
                    access == "public" || takes("agent") && right.is_some_and(an_agent_can_get);
                if runs == cmd.console.is_some() {
                    wrong.push(format!(
                        "{name}: {path} needs {access}, which a sign-in of the command {}; {}",
                        if runs { "can get" } else { "never gets" },
                        if runs {
                            "it isn't only for the console"
                        } else {
                            "give it `in_console`, or leave it out"
                        }
                    ));
                }
                // The other way the help names has to work.
                let with_platform_key = takes("api_key")
                    && OrgRight::ALL
                        .iter()
                        .find(|r| Some(r.as_str()) == right)
                        .is_some_and(|r| OrgPreset::Admin.rights().contains(*r));
                if cmd.console.is_some() && !with_platform_key {
                    wrong.push(format!("{name}: a platform key can't do {path} either"));
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
        // The reference lists them under "Only in the console".
        assert_eq!(
            in_console,
            ["create", "update", "test", "secret", "delete"].map(|c| format!("kaeso webhook {c}"))
        );
    }

    #[test]
    fn the_rights_no_sign_in_gets_are_the_gateways() {
        use kaeso_core::rights::{OrgRight, ProjectRight};
        let never: BTreeSet<&str> = OrgRight::ALL
            .iter()
            .map(|r| r.as_str())
            .chain(ProjectRight::ALL.iter().map(|r| r.as_str()))
            .filter(|right| !an_agent_can_get(right))
            .collect();
        assert_eq!(never, BTreeSet::from(crate::api::NEVER_GRANTED));
    }

    // Every value of a described enum, and those of its parts.
    fn values(document: &Value, schema: &Value, into: &mut BTreeSet<String>) {
        let schema = resolved(document, schema);
        for value in schema
            .get("enum")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            into.extend(value.as_str().map(str::to_owned));
        }
        into.extend(
            schema
                .get("const")
                .and_then(Value::as_str)
                .map(str::to_owned),
        );
        if let Some(items) = schema.get("items") {
            values(document, items, into);
        }
        for key in ["oneOf", "anyOf", "allOf"] {
            for part in schema
                .get(key)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                values(document, part, into);
            }
        }
    }

    // A field of an object, also of one that may be null.
    fn property<'a>(document: &'a Value, schema: &'a Value, name: &str) -> Option<&'a Value> {
        let schema = resolved(document, schema);
        schema.pointer(&format!("/properties/{name}")).or_else(|| {
            ["oneOf", "anyOf", "allOf"]
                .iter()
                .filter_map(|key| schema.get(key).and_then(Value::as_array))
                .flatten()
                .find_map(|part| property(document, part, name))
        })
    }

    // The choices an option offers are ones the instance takes, as its document lists them.
    #[test]
    fn every_choice_is_one_the_platform_api_describes() {
        let document = document();
        let mut groups = catalog::groups();
        groups.push(catalog::org());
        groups.push(catalog::project());
        let mut all = Vec::new();
        for group in &groups {
            commands(group, "kaeso", &mut all);
        }
        let mut wrong = Vec::new();
        for (name, cmd) in &all {
            for param in cmd.params.iter().filter(|p| !p.choices.is_empty()) {
                for path in cmd.paths() {
                    let flag = cmd.alt.iter().find(|(_, p)| *p == path).map(|(f, _)| *f);
                    if param
                        .when
                        .is_some_and(|(f, with)| (flag == Some(f)) != with)
                    {
                        continue;
                    }
                    let method = cmd.method.as_str().to_lowercase();
                    let Some(operation) = document
                        .get("paths")
                        .and_then(Value::as_object)
                        .and_then(|paths| {
                            paths.iter().find(|(known, _)| {
                                shape(known) == shape(&format!("/platform/v1/{path}"))
                            })
                        })
                        .and_then(|(_, p)| p.get(&method))
                    else {
                        continue;
                    };
                    let described = match param.to {
                        To::Path => None,
                        To::Query(field) => operation["parameters"]
                            .as_array()
                            .and_then(|all| all.iter().find(|p| p["name"] == field)),
                        To::Body(field) => {
                            let body =
                                operation.pointer("/requestBody/content/application~1json/schema");
                            field.split('/').fold(body, |at, part| {
                                at.and_then(|schema| property(&document, schema, part))
                            })
                        }
                    };
                    let Some(described) = described else {
                        wrong.push(format!("{name} --{}: {path} doesn't describe it", param.id));
                        continue;
                    };
                    let mut known = BTreeSet::new();
                    values(
                        &document,
                        described.get("schema").unwrap_or(described),
                        &mut known,
                    );
                    if known.is_empty() {
                        // Without an enum, the description names them.
                        let text = described["description"].as_str().unwrap_or_default();
                        known.extend(text.split('`').skip(1).step_by(2).map(str::to_owned));
                    }
                    // Described as "Only this level."; the levels are those a limit is made with.
                    if name == "kaeso limit list" && param.id == "level" {
                        let made = all
                            .iter()
                            .find(|(name, _)| name == "kaeso limit create")
                            .and_then(|(_, c)| c.params.iter().find(|p| p.id == "level"))
                            .map(|p| p.choices);
                        assert_eq!(Some(param.choices), made);
                        continue;
                    }
                    for choice in param.choices.iter().filter(|c| !known.contains(**c)) {
                        wrong.push(format!(
                            "{name} --{}: {choice} isn't in {known:?}",
                            param.id
                        ));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn every_column_and_field_is_one_the_reply_has() {
        let document = document();
        let mut groups = catalog::groups();
        groups.push(catalog::org());
        groups.push(catalog::project());
        let mut all = Vec::new();
        for group in &groups {
            commands(group, "kaeso", &mut all);
        }
        let mut wrong = Vec::new();
        for (name, cmd) in &all {
            for path in cmd.paths() {
                let method = cmd.method.as_str().to_lowercase();
                let reply = document
                    .get("paths")
                    .and_then(Value::as_object)
                    .and_then(|paths| {
                        paths.iter().find(|(known, _)| {
                            shape(known) == shape(&format!("/platform/v1/{path}"))
                        })
                    })
                    .and_then(|(_, p)| p.pointer(&format!("/{method}/responses")))
                    .and_then(|r| r.get("200").or_else(|| r.get("201")))
                    .and_then(|r| r.pointer("/content/application~1json/schema"));
                let (schema, at, cols): (Option<&Value>, &str, &[Col]) = match &cmd.view {
                    View::List { columns, .. } => {
                        let items = reply.and_then(|r| rows(&document, r));
                        if items.is_none() {
                            wrong.push(format!("{name}: {path} answers no list"));
                            continue;
                        }
                        (items, "", columns)
                    }
                    View::Item { at, fields } => (reply, at, fields),
                    View::Secret { secret, at, fields } => {
                        match reply {
                            Some(reply) if reaches(&document, reply, secret) => {}
                            _ => wrong.push(format!("{name}: {path} answers no {secret}")),
                        }
                        (reply, at, fields)
                    }
                    View::Gone { .. } | View::Download | View::Follow => continue,
                };
                let Some(schema) = schema else {
                    if !cols.is_empty() {
                        wrong.push(format!("{name}: {path} answers nothing to show"));
                    }
                    continue;
                };
                if !reaches(&document, schema, at) {
                    wrong.push(format!("{name}: {path} answers nothing at {at}"));
                }
                for col in cols {
                    let pointer = format!("{at}{}", col.at);
                    if !reaches(&document, schema, &pointer) {
                        wrong.push(format!("{name}: {path} answers no {pointer}"));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    // The catalog is written by hand; the document is generated from the gateway. Every command
    // has to name an operation the gateway has, and only fields that operation takes.
    #[test]
    fn every_command_calls_an_operation_the_platform_api_has() {
        let document = document();
        let mut groups = catalog::groups();
        groups.push(catalog::org());
        groups.push(catalog::project());
        let mut all = Vec::new();
        for group in &groups {
            commands(group, "kaeso", &mut all);
        }
        assert!(all.len() > 150, "{} commands", all.len());
        let mut wrong = Vec::new();
        for (name, cmd) in &all {
            for path in cmd.paths() {
                let method = cmd.method.as_str().to_lowercase();
                let Some(operation) = document
                    .get("paths")
                    .and_then(Value::as_object)
                    .and_then(|paths| {
                        paths.iter().find(|(known, _)| {
                            shape(known) == shape(&format!("/platform/v1/{path}"))
                        })
                    })
                    .and_then(|(_, p)| p.get(&method))
                else {
                    wrong.push(format!("{name}: no {method} {path}"));
                    continue;
                };
                let query: BTreeSet<&str> = operation
                    .get("parameters")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter(|p| p.get("in").and_then(Value::as_str) == Some("query"))
                    .filter_map(|p| p.get("name").and_then(Value::as_str))
                    .collect();
                let mut body = BTreeSet::new();
                if let Some(schema) =
                    operation.pointer("/requestBody/content/application~1json/schema")
                {
                    properties(&document, schema, &mut body);
                }
                let paged = matches!(cmd.view, View::List { paged: true, .. });
                if paged && !(query.contains("limit") && query.contains("after")) {
                    wrong.push(format!("{name}: {path} has no pages"));
                }
                let top = |field: &str| field.split('/').next().unwrap_or_default().to_owned();
                let fixed = cmd.fixed.iter().map(|(field, _)| top(field));
                let also = cmd
                    .params
                    .iter()
                    .filter_map(|p| p.also.map(|(field, _)| top(field)));
                for field in fixed.chain(also) {
                    if !body.contains(&field) {
                        wrong.push(format!("{name}: {path} takes no field {field}"));
                    }
                }
                let mut needed = BTreeSet::new();
                if let Some(schema) =
                    operation.pointer("/requestBody/content/application~1json/schema")
                {
                    required(&document, schema, &mut needed);
                }
                let sets: BTreeSet<String> = cmd
                    .fixed
                    .iter()
                    .map(|(field, _)| top(field))
                    .chain(cmd.params.iter().filter_map(|p| match p.to {
                        To::Body(field) => Some(top(field)),
                        _ => None,
                    }))
                    .collect();
                for field in needed.difference(&sets) {
                    if !cmd.body {
                        wrong.push(format!("{name}: {path} needs {field}, which nothing sets"));
                    }
                }
                let chosen = cmd
                    .alt
                    .iter()
                    .find(|(_, p)| *p == path)
                    .map(|(flag, _)| *flag);
                let fits = |when: Option<(&str, bool)>| {
                    when.is_none_or(|(flag, with)| (chosen == Some(flag)) == with)
                };
                for param in cmd.params.iter().filter(|p| fits(p.when)) {
                    match param.to {
                        To::Path => {}
                        To::Query(q) if query.contains(q) => {}
                        To::Query(q) => wrong.push(format!("{name}: {path} has no ?{q}")),
                        To::Body(field) if body.contains(&top(field)) => {}
                        To::Body(field) => {
                            wrong.push(format!("{name}: {path} takes no field {field}"));
                        }
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}
