use std::collections::{BTreeSet, HashMap};
use std::io::Read;

use clap::builder::PossibleValue;
use clap::{Arg, ArgAction, ArgMatches, Command};
use jiff::tz::TimeZone;
use reqwest::Method;
use serde_json::{Map, Value, json};

use super::render;
use super::spec::{Cmd, Group, Kind, Lookup, Page, Param, To, View};
use super::stream;
use crate::api::{Api, NEVER_GRANTED, TOKEN_VAR};
use crate::cli;
use crate::commands::{self, Ctx};
use crate::error::{Code, Failure, Outcome};
use crate::i18n::tr;
use crate::output::Reply;

const PAGE: usize = 100;

pub const PROJECT: Lookup = Lookup {
    list: "orgs/{org}/projects",
    paged: true,
    by: &["/name"],
    id: "/id",
    prefix: "proj_",
    command: "project list",
};

fn holds(cmd: &Cmd, placeholder: &str) -> bool {
    cmd.paths().any(|path| path.contains(placeholder))
        || cmd
            .params
            .iter()
            .filter_map(|p| p.lookup)
            .any(|lookup| lookup.list.contains(placeholder))
}

fn value_flag(id: &'static str, value: String, help: String) -> Arg {
    Arg::new(id)
        .long(id)
        .value_name(value)
        .help(help)
        .help_heading(cli::options())
}

fn param_arg(param: &Param) -> Arg {
    let arg = if param.positional {
        cli::positional(param.id, param.value.clone(), param.help.clone())
    } else if param.kind == Kind::Switch {
        cli::flag(param.id, param.help.clone())
    } else {
        value_flag(param.id, param.value.clone(), param.help.clone())
    };
    let arg = match param.kind {
        Kind::Int => arg.value_parser(clap::value_parser!(i64)),
        Kind::Bool => arg.value_parser(["true", "false"]),
        Kind::Expiry => arg.conflicts_with_all(["expires-in-days", "expires-on"]),
        Kind::Many => arg.action(ArgAction::Append).value_delimiter(','),
        Kind::Numbers => arg
            .action(ArgAction::Append)
            .value_delimiter(',')
            .value_parser(clap::value_parser!(i64)),
        _ if !param.choices.is_empty() => {
            let offered = param.choices.iter().map(|c| PossibleValue::new(*c));
            let hidden = param
                .console
                .iter()
                .map(|(c, _)| PossibleValue::new(*c).hide(true));
            arg.value_parser(offered.chain(hidden).collect::<Vec<_>>())
        }
        _ => arg,
    };
    if param.kind == Kind::Switch {
        arg
    } else {
        arg.required(param.required)
    }
}

pub fn command(cmd: &Cmd) -> Command {
    let about = match &cmd.console {
        Some(_) => {
            let about = &cmd.about;
            tr!(
                "{about} (needs a platform key)",
                "{about} (braucht einen Plattform-Schlüssel)",
                "{about}（需要平台密钥）"
            )
        }
        None => cmd.about.clone(),
    };
    let mut command = cli::command(cmd.name, about);
    if let Some(page) = &cmd.console {
        let name = &page.name;
        command = command.after_help(tr!(
            "A sign-in with `kaeso login` can't do this; do it in the console under {name}. With a platform key in {TOKEN_VAR}, give the organization's id with --org.",
            "Eine Anmeldung mit `kaeso login` kann das nicht; erledigen Sie es in der Konsole unter {name}. Mit einem Plattform-Schlüssel in {TOKEN_VAR} geben Sie mit --org die ID der Organisation an.",
            "用 `kaeso login` 登录无法执行此操作；请在控制台的“{name}”中完成。若 {TOKEN_VAR} 中是平台密钥，请用 --org 提供组织的 ID。"
        ));
    }
    for alias in &cmd.aliases {
        command = command.visible_alias(*alias);
    }
    for (at, param) in cmd.params.iter().filter(|p| p.positional).enumerate() {
        command = command.arg(param_arg(param).index(at + 1).display_order(at));
    }
    if holds(cmd, "{org}") && !owns(cmd, "org") {
        command = command.arg(value_flag(
            "org",
            tr!("ORG", "ORG", "组织"),
            tr!(
                "The organization's name or id; not needed when you belong to one",
                "Name oder ID der Organisation; entfällt, wenn Sie nur einer angehören",
                "组织的名称或 ID；只属于一个组织时可省略"
            ),
        ));
    }
    if holds(cmd, "{project}") && !owns(cmd, "project") {
        let help = if cmd.path.contains("{project}") {
            tr!(
                "The project's name or id; not needed when the organization has one",
                "Name oder ID des Projekts; entfällt, wenn die Organisation nur eines hat",
                "项目的名称或 ID；组织只有一个项目时可省略"
            )
        } else {
            tr!(
                "Work in this project instead of the whole organization: its name or id",
                "In diesem Projekt statt in der ganzen Organisation arbeiten: sein Name oder seine ID",
                "在此项目而非整个组织中操作：项目的名称或 ID"
            )
        };
        command = command.arg(value_flag(
            "project",
            tr!("PROJECT", "PROJEKT", "项目"),
            help,
        ));
    }
    for param in cmd.params.iter().filter(|p| !p.positional) {
        command = command.arg(param_arg(param));
    }
    if cmd.body {
        command = command.arg(value_flag(
            "body",
            "JSON".to_owned(),
            tr!(
                "The request body as JSON, @FILE or - for standard input; other options set fields on top of it",
                "Der Anfragekörper als JSON, @DATEI oder - für die Standardeingabe; andere Optionen setzen Felder darüber",
                "请求体：JSON、@文件 或 -（标准输入）；其他选项会覆盖其中的字段"
            ),
        ));
    }
    match &cmd.view {
        View::List {
            paged: true, page, ..
        } => {
            let help = match page {
                Some(count) => tr!(
                    "Stop after this many; by default {count}",
                    "Nach so vielen aufhören; ohne Angabe {count}",
                    "最多列出的数量；默认 {count}"
                ),
                None => tr!(
                    "Stop after this many; by default all",
                    "Nach so vielen aufhören; ohne Angabe alle",
                    "最多列出的数量；默认全部"
                ),
            };
            command = command
                .arg(
                    value_flag("limit", tr!("COUNT", "ANZAHL", "数量"), help)
                        .value_parser(clap::value_parser!(usize)),
                )
                .arg(value_flag(
                    "after",
                    tr!("CURSOR", "CURSOR", "游标"),
                    tr!(
                        "Go on after this cursor, the `next_cursor` of the list before",
                        "Nach diesem Cursor fortfahren, dem `next_cursor` der Liste davor",
                        "从此游标之后继续，即上一次列表的 `next_cursor`"
                    ),
                ));
        }
        View::Download => {
            command = command.arg(
                value_flag(
                    "output",
                    tr!("FILE", "DATEI", "文件"),
                    tr!(
                        "Write to this file instead of standard output",
                        "In diese Datei statt in die Standardausgabe schreiben",
                        "写入此文件而非标准输出"
                    ),
                )
                .short('o'),
            );
        }
        _ => {}
    }
    if cmd.confirm.is_some() {
        command = command.arg(
            cli::flag(
                "yes",
                tr!(
                    "Don't ask before doing it",
                    "Vorher nicht nachfragen",
                    "执行前不询问"
                ),
            )
            .short('y'),
        );
    }
    command
}

pub fn subcommands(group: &Group) -> Vec<Command> {
    group
        .commands
        .iter()
        .map(command)
        .chain(group.groups.iter().map(tree))
        .collect()
}

pub fn tree(group: &Group) -> Command {
    let mut command = cli::group(group.name, group.about.clone(), subcommands(group));
    for alias in &group.aliases {
        command = command.visible_alias(*alias);
    }
    command
}

fn owns(cmd: &Cmd, id: &str) -> bool {
    cmd.params.iter().any(|p| p.id == id)
}

fn given(matches: &ArgMatches, id: &str) -> Option<String> {
    matches
        .try_get_one::<String>(id)
        .ok()
        .flatten()
        .filter(|value| !value.trim().is_empty())
        .cloned()
}

fn encoded(segment: &str) -> String {
    let mut out = String::new();
    for byte in segment.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn text_at<'a>(value: &'a Value, pointer: &str) -> &'a str {
    value
        .pointer(pointer)
        .and_then(Value::as_str)
        .unwrap_or_default()
}

fn rows(reply: Value) -> Vec<Value> {
    match reply {
        Value::Array(items) => items,
        Value::Object(mut map) => match (map.remove("data"), map.remove("groups")) {
            (Some(Value::Array(items)), _) => items,
            // Usage that is split has everything beyond its largest groups apart.
            (None, Some(Value::Array(mut groups))) => {
                groups.extend(map.remove("other").filter(|o| !o.is_null()));
                if let Some(currency) = map.remove("currency") {
                    for group in groups.iter_mut().filter_map(Value::as_object_mut) {
                        group.insert("currency".to_owned(), currency.clone());
                    }
                }
                groups
            }
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

// What a name is looked up in: the rows, and those the gateway lists apart because a newer Kaeso
// saved them, such as an alias, which can still be deleted by name.
fn with_unreadable(mut reply: Value) -> Vec<Value> {
    let apart = reply.get_mut("unreadable").map(Value::take);
    let mut items = rows(reply);
    if let Some(Value::Array(apart)) = apart {
        items.extend(apart);
    }
    items
}

pub async fn pages(
    api: &Api,
    path: &str,
    query: &[(&str, String)],
    limit: Option<usize>,
    after: Option<String>,
) -> Outcome<(Vec<Value>, Option<String>)> {
    let mut items: Vec<Value> = Vec::new();
    let mut after = after;
    loop {
        let size = limit.map_or(PAGE, |limit| limit.saturating_sub(items.len()).min(PAGE));
        let mut pairs = query.to_vec();
        pairs.push(("limit", size.max(1).to_string()));
        if let Some(cursor) = after.take() {
            pairs.push(("after", cursor));
        }
        let mut page: Value = api.send(Method::GET, path, &pairs, None).await?;
        let more = page.get("has_more").and_then(Value::as_bool) == Some(true);
        let cursor = page
            .get("next_cursor")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .filter(|_| more);
        items.extend(rows(page.take()));
        let full = limit.is_some_and(|limit| items.len() >= limit);
        match cursor {
            Some(cursor) if !full => after = Some(cursor),
            cursor => {
                if let Some(limit) = limit {
                    items.truncate(limit);
                }
                return Ok((items, cursor));
            }
        }
    }
}

pub struct Scope<'a> {
    api: &'a Api,
    matches: &'a ArgMatches,
    org: Option<String>,
    project: Option<String>,
}

impl<'a> Scope<'a> {
    pub fn new(api: &'a Api, matches: &'a ArgMatches) -> Scope<'a> {
        Scope {
            api,
            matches,
            org: None,
            project: None,
        }
    }

    async fn org(&mut self) -> Outcome<String> {
        if let Some(org) = &self.org {
            return Ok(org.clone());
        }
        let wanted = given(self.matches, "org");
        let org = commands::org_id(self.api, wanted.as_deref()).await?;
        self.org = Some(org.clone());
        Ok(org)
    }

    async fn project(&mut self) -> Outcome<String> {
        if let Some(project) = &self.project {
            return Ok(project.clone());
        }
        let org = self.org().await?;
        let project = match given(self.matches, "project") {
            Some(wanted) => {
                find(self.api, &PROJECT, &format!("orgs/{org}/projects"), &wanted).await?
            }
            None => {
                let (projects, _) = pages(
                    self.api,
                    &format!("orgs/{org}/projects"),
                    &[],
                    Some(2),
                    None,
                )
                .await?;
                let hint = tr!(
                    "`kaeso project list` shows the projects and their ids.",
                    "`kaeso project list` zeigt die Projekte und ihre IDs.",
                    "`kaeso project list` 可查看项目及其 ID。"
                );
                match projects.as_slice() {
                    [one] => text_at(one, "/id").to_owned(),
                    [] => {
                        return Err(Failure::new(
                            Code::NotFound,
                            tr!(
                                "This organization has no projects you can see.",
                                "Diese Organisation hat keine Projekte, die Sie sehen können.",
                                "此组织中没有您可见的项目。"
                            ),
                        )
                        .hint(tr!(
                            "Create one with `kaeso project create <name>`.",
                            "Legen Sie eines mit `kaeso project create <Name>` an.",
                            "用 `kaeso project create <名称>` 创建一个。"
                        )));
                    }
                    _ => {
                        return Err(Failure::usage(tr!(
                            "This organization has more than one project; say which with --project.",
                            "Diese Organisation hat mehrere Projekte; nennen Sie mit --project das gewünschte.",
                            "此组织有多个项目；请用 --project 指定。"
                        ))
                        .hint(hint));
                    }
                }
            }
        };
        self.project = Some(project.clone());
        Ok(project)
    }

    // Fills `{org}` and `{project}`; every other placeholder is one of the command's own
    // arguments.
    pub async fn path(&mut self, cmd: &Cmd, template: &str) -> Outcome<String> {
        let mut parts = Vec::new();
        for part in template.split('/') {
            let name = part.strip_prefix('{').and_then(|p| p.strip_suffix('}'));
            let filled = match name {
                None => part.to_owned(),
                Some("org") if !owns(cmd, "org") => self.org().await?,
                Some("project") if !owns(cmd, "project") => self.project().await?,
                Some(name) => {
                    let raw = given(self.matches, name).unwrap_or_default();
                    let mut lookup = cmd
                        .params
                        .iter()
                        .find(|p| p.id == name)
                        .and_then(|p| p.lookup);
                    // `--mine`: a person's own key, in whichever project it is.
                    if let Some(own) = lookup.as_mut().filter(|_| parts == ["me", "keys"]) {
                        own.list = "me/keys";
                        own.command = "key list --mine";
                    }
                    match lookup {
                        Some(lookup) => encoded(&self.resolve(&lookup, &raw).await?),
                        None => encoded(&raw),
                    }
                }
            };
            parts.push(filled);
        }
        Ok(parts.join("/"))
    }

    async fn resolve(&mut self, lookup: &Lookup, wanted: &str) -> Outcome<String> {
        if is_id(lookup, wanted) {
            return Ok(wanted.to_owned());
        }
        let mut list = lookup.list.to_owned();
        if list.contains("{org}") {
            list = list.replace("{org}", &self.org().await?);
        }
        if list.contains("{project}") {
            list = list.replace("{project}", &self.project().await?);
        }
        find(self.api, lookup, &list, wanted).await
    }

    pub fn ids(&self) -> (Option<&str>, Option<&str>) {
        (self.org.as_deref(), self.project.as_deref())
    }
}

// After a change the person waits only for names, and Ctrl+C would read as if nothing was done.
const NAMES_WITHIN: std::time::Duration = std::time::Duration::from_secs(3);

// The things as people read them, with the names `Cmd::names` asks for. Best effort: the command
// itself has already done its work, and a sign-in may not be allowed to list the names.
async fn named(scope: &mut Scope<'_>, cmd: &Cmd, json: bool, items: &[Value]) -> Vec<Value> {
    let mut items = items.to_vec();
    let ends = tokio::time::Instant::now() + NAMES_WITHIN;
    for names in cmd.names.iter().filter(|_| !json) {
        let id = |item: &Value| {
            let id = item.pointer(names.within)?.get(names.field)?.as_str()?;
            is_id(&names.lookup, id).then(|| id.to_owned())
        };
        let mut wanted: BTreeSet<String> = items.iter().filter_map(id).collect();
        if wanted.is_empty() {
            continue;
        }
        let mut list = names.lookup.list.to_owned();
        if list.contains("{org}") {
            let Ok(org) = scope.org().await else {
                continue;
            };
            list = list.replace("{org}", &org);
        }
        let mut found = HashMap::new();
        let looking = look_up(scope.api, &names.lookup, &list, &mut wanted, &mut found);
        // The names found in time are shown even when others are missing.
        let _ = tokio::time::timeout_at(ends, looking).await;
        for item in &mut items {
            if let Some(name) = id(item).and_then(|id| found.get(&id))
                && let Some(thing) = item
                    .pointer_mut(names.within)
                    .and_then(Value::as_object_mut)
            {
                thing.insert(format!("{}_name", names.field), Value::from(name.as_str()));
            }
        }
    }
    items
}

// Reads a list until every id wanted has its name.
async fn look_up(
    api: &Api,
    lookup: &Lookup,
    list: &str,
    wanted: &mut BTreeSet<String>,
    found: &mut HashMap<String, String>,
) -> Outcome<()> {
    let mut after = None;
    loop {
        let (things, next) = if lookup.paged {
            pages(api, list, &[], Some(PAGE), after).await?
        } else {
            (
                with_unreadable(api.send(Method::GET, list, &[], None).await?),
                None,
            )
        };
        for thing in &things {
            let name = lookup.by.first().map_or("", |by| text_at(thing, by));
            if !name.is_empty() && wanted.remove(text_at(thing, lookup.id)) {
                found.insert(text_at(thing, lookup.id).to_owned(), name.to_owned());
            }
        }
        if wanted.is_empty() || next.is_none() {
            return Ok(());
        }
        after = next;
    }
}

fn is_id(lookup: &Lookup, wanted: &str) -> bool {
    // An email address may start like an id.
    !wanted.contains('@')
        && lookup
            .prefix
            .split('|')
            .any(|prefix| !prefix.is_empty() && wanted.starts_with(prefix))
}

async fn find(api: &Api, lookup: &Lookup, list: &str, wanted: &str) -> Outcome<String> {
    if is_id(lookup, wanted) {
        return Ok(wanted.to_owned());
    }
    let listed = if lookup.paged {
        pages(api, list, &[], None, None)
            .await
            .map(|(items, _)| items)
    } else {
        api.send(Method::GET, list, &[], None)
            .await
            .map(with_unreadable)
    };
    let items = match listed {
        Ok(items) => items,
        // A narrow sign-in may use a thing it can't list; the instance then judges the name.
        Err(e) if e.code == Code::PermissionDenied => return Ok(wanted.to_owned()),
        Err(e) => return Err(e),
    };
    let lower = wanted.to_lowercase();
    if items.iter().any(|item| text_at(item, lookup.id) == wanted) {
        return Ok(wanted.to_owned());
    }
    let found: Vec<&Value> = items
        .iter()
        .filter(|item| {
            lookup
                .by
                .iter()
                .any(|field| text_at(item, field).to_lowercase() == lower)
        })
        .collect();
    let command = lookup.command;
    let hint = tr!(
        "`kaeso {command}` shows the names and ids.",
        "`kaeso {command}` zeigt die Namen und IDs.",
        "`kaeso {command}` 可查看名称和 ID。"
    );
    match found.as_slice() {
        [one] => Ok(text_at(one, lookup.id).to_owned()),
        [] => Err(Failure::new(
            Code::NotFound,
            tr!(
                "Found nothing called \"{wanted}\".",
                "Nichts gefunden, das „{wanted}“ heißt.",
                "未找到名为“{wanted}”的对象。"
            ),
        )
        .hint(hint)),
        _ => Err(Failure::usage(tr!(
            "More than one is called \"{wanted}\".",
            "Mehr als eines heißt „{wanted}“.",
            "有多个对象名为“{wanted}”。"
        ))
        .hint(tr!(
            "Pass the id instead. {hint}",
            "Übergeben Sie stattdessen die ID. {hint}",
            "请改为传入 ID。{hint}"
        ))),
    }
}

pub fn source(value: &str) -> Outcome<String> {
    let read = |path: &str| {
        if path == "-" {
            let mut text = String::new();
            std::io::stdin()
                .read_to_string(&mut text)
                .map(|_| text)
                .map_err(|e| Failure::failed(e.to_string()))
        } else {
            let path = std::path::Path::new(path);
            std::fs::read_to_string(path).map_err(|e| Failure::unreadable(path, &e))
        }
    };
    match value.strip_prefix('@') {
        Some(path) => read(path),
        None if value == "-" => read("-"),
        None => Ok(value.to_owned()),
    }
}

pub fn parsed(option: &str, value: &str) -> Outcome<Value> {
    serde_json::from_str(&source(value)?).map_err(|e| {
        Failure::usage(tr!(
            "--{option} isn't valid JSON: {e}.",
            "--{option} ist kein gültiges JSON: {e}.",
            "--{option} 不是有效的 JSON：{e}。"
        ))
        .hint(tr!(
            "Pass JSON text, @FILE for a file or - for standard input.",
            "Übergeben Sie JSON-Text, @DATEI für eine Datei oder - für die Standardeingabe.",
            "请传入 JSON 文本、@文件 或 -（标准输入）。"
        ))
    })
}

fn set(body: &mut Map<String, Value>, field: &str, value: Value) {
    match field.split_once('/') {
        None => {
            body.insert(field.to_owned(), value);
        }
        Some((head, rest)) => {
            let inner = body
                .entry(head.to_owned())
                .or_insert_with(|| Value::Object(Map::new()));
            if !inner.is_object() {
                *inner = Value::Object(Map::new());
            }
            if let Value::Object(inner) = inner {
                set(inner, rest, value);
            }
        }
    }
}

async fn value(scope: &mut Scope<'_>, param: &Param) -> Outcome<Option<Value>> {
    let matches = scope.matches;
    Ok(match param.kind {
        Kind::Switch => matches
            .try_get_one::<bool>(param.id)
            .ok()
            .flatten()
            .filter(|on| **on)
            .map(|_| Value::Bool(true)),
        Kind::Int => matches
            .try_get_one::<i64>(param.id)
            .ok()
            .flatten()
            .map(|n| json!(n)),
        Kind::Bool => given(matches, param.id).map(|v| Value::Bool(v == "true")),
        Kind::Many => {
            let Some(values) = matches.try_get_many::<String>(param.id).ok().flatten() else {
                return Ok(None);
            };
            let mut items = Vec::new();
            for item in values.filter(|v| !v.trim().is_empty()) {
                let item = match &param.lookup {
                    Some(lookup) => scope.resolve(lookup, item).await?,
                    None => item.clone(),
                };
                items.push(Value::String(item));
            }
            Some(Value::Array(items))
        }
        Kind::Numbers => matches
            .try_get_many::<i64>(param.id)
            .ok()
            .flatten()
            .map(|numbers| Value::Array(numbers.map(|n| json!(n)).collect())),
        Kind::Json => match given(matches, param.id) {
            Some(text) => Some(parsed(param.id, &text)?),
            None => None,
        },
        Kind::SecretFile => match given(matches, param.id) {
            Some(path) => {
                let from = if path == "-" {
                    path
                } else {
                    format!("@{path}")
                };
                let secret = source(&from)?.trim().to_owned();
                if secret.is_empty() {
                    let option = param.id;
                    return Err(Failure::usage(tr!(
                        "--{option} names an empty secret.",
                        "--{option} nennt ein leeres Geheimnis.",
                        "--{option} 指向的密钥为空。"
                    )));
                }
                Some(Value::String(secret))
            }
            None => None,
        },
        Kind::Day | Kind::Time => match given(matches, param.id) {
            Some(text) => {
                let mut at = when(param, &text, &TimeZone::UTC)?;
                // Only a day, or a word for one, needs the zone it is one of.
                if at != text.trim() {
                    at = when(param, &text, &scope.api.zone().await?)?;
                }
                Some(Value::String(at))
            }
            None => None,
        },
        Kind::Expiry => match given(matches, param.id) {
            Some(text) => Some(crate::setup::lifetime(&text)?),
            None => None,
        },
        Kind::PerSearch => given(matches, param.id)
            .map(|usd| json!({ "per": "search", "of": "input", "usd": usd })),
        Kind::Text => match given(matches, param.id) {
            Some(text) => Some(Value::String(match &param.lookup {
                Some(lookup) => scope.resolve(lookup, &text).await?,
                None => text,
            })),
            None => None,
        },
    })
}

// A day or a time as the API takes it, checked here so a typo is a usage error with the forms
// that work rather than the instance's refusal.
fn when(param: &Param, given: &str, zone: &TimeZone) -> Outcome<String> {
    let today = crate::zone::local(time::OffsetDateTime::now_utc(), zone).date();
    let format = time::macros::format_description!("[year]-[month]-[day]");
    let day = match given.trim() {
        "today" => Some(today),
        "yesterday" => today.previous_day(),
        other => time::Date::parse(other, &format).ok(),
    };
    let option = param.id;
    match (param.kind, day) {
        (_, Some(day)) if param.kind == Kind::Day => Ok(day.format(&format).unwrap_or_default()),
        // A day given as the end of a time range ends with that day.
        (_, Some(day)) => {
            let day = if param.id == "to" {
                day.next_day().unwrap_or(day)
            } else {
                day
            };
            Ok(crate::zone::start(day, zone)
                .format(&time::format_description::well_known::Rfc3339)
                .unwrap_or_default())
        }
        (Kind::Time, None)
            if time::OffsetDateTime::parse(
                given.trim(),
                &time::format_description::well_known::Rfc3339,
            )
            .is_ok() =>
        {
            Ok(given.trim().to_owned())
        }
        (Kind::Time, None) => Err(Failure::usage(tr!(
            "--{option} takes a time such as 2026-01-31T09:00:00Z, a day such as 2026-01-31, today or yesterday, not \"{given}\".",
            "--{option} nimmt eine Zeit wie 2026-01-31T09:00:00Z, einen Tag wie 2026-01-31, today oder yesterday, nicht „{given}“.",
            "--{option} 可取时间（如 2026-01-31T09:00:00Z）、日期（如 2026-01-31）、today 或 yesterday，不能是“{given}”。"
        ))),
        _ => Err(Failure::usage(tr!(
            "--{option} takes a day such as 2026-01-31, today or yesterday, not \"{given}\".",
            "--{option} nimmt einen Tag wie 2026-01-31, today oder yesterday, nicht „{given}“.",
            "--{option} 可取日期（如 2026-01-31）、today 或 yesterday，不能是“{given}”。"
        ))),
    }
}

fn as_query(value: &Value) -> Vec<String> {
    match value {
        Value::String(text) => vec![text.clone()],
        Value::Array(items) => items.iter().flat_map(as_query).collect(),
        other => vec![other.to_string()],
    }
}

fn agreed(ctx: &Ctx, cmd: &Cmd, matches: &ArgMatches, target: &str) -> Outcome<()> {
    let Some(question) = cmd.confirm else {
        return Ok(());
    };
    if matches.try_get_one::<bool>("yes").ok().flatten() == Some(&true) {
        return Ok(());
    }
    if !ctx.out.interactive {
        return Err(Failure::usage(tr!(
            "This command asks before it acts, and nobody is here to answer.",
            "Dieser Befehl fragt vor dem Ausführen nach, und niemand kann antworten.",
            "此命令执行前需要确认，但当前无人可应答。"
        ))
        .hint(tr!(
            "Pass --yes to go ahead without the question.",
            "Übergeben Sie --yes, um ohne Nachfrage fortzufahren.",
            "传入 --yes 可跳过询问直接执行。"
        )));
    }
    if commands::confirmed(&question(target))? {
        return Ok(());
    }
    Err(Failure::new(
        Code::Cancelled,
        tr!(
            "Nothing was changed.",
            "Nichts wurde geändert.",
            "未做任何更改。"
        ),
    )
    .hint(tr!(
        "Answer y to go ahead, or pass --yes to skip the question.",
        "Antworten Sie mit j, um fortzufahren, oder übergeben Sie --yes, um die Frage zu überspringen.",
        "输入 y 即可继续，或传入 --yes 跳过询问。"
    )))
}

fn scoped(scope: &Scope<'_>, mut data: Map<String, Value>) -> Value {
    let (org, project) = scope.ids();
    if let Some(project) = project {
        data.insert("project".to_owned(), json!(project));
    }
    if let Some(org) = org {
        data.insert("organization".to_owned(), json!(org));
    }
    Value::Object(data)
}

// The way on where the instance's words are for its API: a field that here is an option, and
// refusals that come from what no sign-in of a command can hold, whatever its person holds.
fn in_options(api: &Api, cmd: &Cmd, refused: Failure) -> Failure {
    let takes = |option: &str| cmd.params.iter().any(|p| p.id == option);
    let message = refused.message.as_str();
    if takes("custom") && message.contains("`custom: true`") {
        return refused.hint(tr!(
            "Here that is --custom.",
            "Hier ist das --custom.",
            "在此处即 --custom。"
        ));
    }
    if message.contains("signs in as the gateway's AWS identity") {
        return refused.hint(tr!(
            "Only a session in the console counts for this, not a sign-in of kaeso.",
            "Dafür zählt nur eine Sitzung in der Konsole, keine Anmeldung von kaeso.",
            "此操作只认控制台会话，不认 kaeso 的登录。"
        ));
    }
    if api.uses_api_key() {
        return refused;
    }
    let never = NEVER_GRANTED
        .iter()
        .find(|right| message.contains(&format!("can't grant `{right}`")));
    if let Some(right) = never {
        let alone = message.contains(&format!("can't grant `{right}`:"));
        return refused.hint(if alone && takes("remove-right") {
            tr!(
                "No sign-in of kaeso can grant `{right}`. Leave it out with --remove-right {right}, or do this in the console.",
                "Keine Anmeldung von kaeso kann `{right}` vergeben. Lassen Sie es mit --remove-right {right} weg, oder erledigen Sie das in der Konsole.",
                "kaeso 的登录无法授予 `{right}`。请用 --remove-right {right} 将其去掉，或在控制台中操作。"
            )
        } else {
            tr!(
                "No sign-in of kaeso can grant `{right}`; do this in the console.",
                "Keine Anmeldung von kaeso kann `{right}` vergeben; erledigen Sie das in der Konsole.",
                "kaeso 的登录无法授予 `{right}`；请在控制台中操作。"
            )
        });
    }
    // Who changes a member, an account or a role has to hold every right it has.
    if message.contains("rights you don't hold") {
        return refused.hint(tr!(
            "No sign-in of kaeso holds `tools.use`, which every built-in project role has, or `webhooks.manage`, which organization admins have. If that is why, do this in the console.",
            "Keine Anmeldung von kaeso hat `tools.use`, das jede eingebaute Projektrolle hat, oder `webhooks.manage`, das Organisations-Admins haben. Liegt es daran, erledigen Sie das in der Konsole.",
            "kaeso 的登录没有 `tools.use`（所有内置项目角色都有）和 `webhooks.manage`（组织管理员有）。如果原因在此，请在控制台中操作。"
        ));
    }
    refused
}

// Said before any request: the instance could only refuse, and its words would send the person
// to sign in again for a right they can't allow.
fn only_in_console(api: &Api, page: &Page, matches: &ArgMatches) -> Failure {
    let (origin, name) = (api.instance().origin(), &page.name);
    let at = match given(matches, "org").filter(|org| org.starts_with("org_")) {
        Some(org) => {
            let path = page.path.replace("{org}", &encoded(&org));
            format!("{origin}/{path} ({name})")
        }
        None => format!("{origin} ({name})"),
    };
    let refused = Failure::new(
        Code::PermissionDenied,
        tr!(
            "A sign-in with `kaeso login` can't do this; it's done in the console.",
            "Eine Anmeldung mit `kaeso login` kann das nicht; es wird in der Konsole erledigt.",
            "用 `kaeso login` 登录无法执行此操作；请在控制台中完成。"
        ),
    );
    refused.hint(if page.platform_key {
        tr!(
            "Open {at}, or set {TOKEN_VAR} to a platform key and give the organization's id with --org.",
            "Öffnen Sie {at}, oder setzen Sie {TOKEN_VAR} auf einen Plattform-Schlüssel und geben Sie mit --org die ID der Organisation an.",
            "请打开 {at}，或将 {TOKEN_VAR} 设为平台密钥，并用 --org 提供组织的 ID。"
        )
    } else {
        tr!(
            "Open {at}.",
            "Öffnen Sie {at}.",
            "请打开 {at}。"
        )
    })
}

pub async fn run(ctx: &Ctx, cmd: &Cmd, matches: &ArgMatches) -> Outcome<Reply> {
    let api = ctx.api()?;
    if let Some(page) = cmd.console.as_ref().filter(|_| !api.uses_api_key()) {
        return Err(only_in_console(&api, page, matches));
    }
    let chosen_in_console = cmd.params.iter().find_map(|param| {
        let (choice, page) = param.console.as_ref()?;
        (given(matches, param.id).as_deref() == Some(*choice)).then_some(page)
    });
    if let Some(page) = chosen_in_console {
        return Err(only_in_console(&api, page, matches));
    }
    let mut scope = Scope::new(&api, matches);
    let explained = |refused| in_options(&api, cmd, refused);
    let chosen = cmd.alt.iter().find(|(flag, _)| {
        given(matches, flag).is_some()
            || matches.try_get_one::<bool>(flag).ok().flatten() == Some(&true)
    });
    let template = chosen.map_or(cmd.path, |(_, path)| *path);
    let fits = |param: &Param| {
        param
            .when
            .is_none_or(|(flag, with)| chosen.is_some_and(|(c, _)| *c == flag) == with)
    };
    for param in cmd.params.iter().filter(|p| !fits(p)) {
        let told = matches.try_contains_id(param.id).unwrap_or(false)
            && matches.value_source(param.id) == Some(clap::parser::ValueSource::CommandLine);
        if !told {
            continue;
        }
        let (option, (flag, with)) = (param.id, param.when.unwrap_or_default());
        return Err(Failure::usage(if with {
            tr!(
                "--{option} only goes with --{flag}.",
                "--{option} passt nur zu --{flag}.",
                "--{option} 只能与 --{flag} 一起使用。"
            )
        } else {
            tr!(
                "--{option} doesn't go with --{flag}.",
                "--{option} passt nicht zu --{flag}.",
                "--{option} 不能与 --{flag} 一起使用。"
            )
        }));
    }
    let path = scope.path(cmd, template).await?;

    let mut query: Vec<(&str, String)> = Vec::new();
    if cmd.params.iter().any(|p| p.kind == Kind::Day) {
        query.push(("time_zone", "instance".to_owned()));
    }
    let mut body = match given(matches, "body").filter(|_| cmd.body) {
        Some(text) => match parsed("body", &text)? {
            Value::Object(map) => map,
            _ => {
                return Err(Failure::usage(tr!(
                    "--body takes a JSON object.",
                    "--body erwartet ein JSON-Objekt.",
                    "--body 需要一个 JSON 对象。"
                )));
            }
        },
        None => Map::new(),
    };
    for (field, fixed) in &cmd.fixed {
        set(&mut body, field, fixed.clone());
    }
    for param in cmd.params.iter().filter(|p| fits(p)) {
        match param.to {
            To::Path => {}
            To::Query(name) => {
                if let Some(v) = value(&mut scope, param).await? {
                    query.extend(as_query(&v).into_iter().map(|v| (name, v)));
                }
            }
            To::Body(field) => {
                let given = value(&mut scope, param).await?;
                if let (Kind::Expiry, Some(Value::Object(ends))) = (param.kind, &given) {
                    body.extend(ends.clone());
                    api.dated(&mut body).await?;
                } else if let (Kind::PerSearch, Some(price)) = (param.kind, &given) {
                    let listed = Value::Object(body.clone());
                    let mut units = listed
                        .pointer(&format!("/{field}"))
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_default();
                    units.retain(|u| u.get("per") != price.get("per"));
                    units.push(price.clone());
                    set(&mut body, field, Value::Array(units));
                } else if let Some(v) = given.or_else(|| param.default.map(|d| json!(d))) {
                    set(&mut body, field, v);
                    if field == "expires_on" {
                        api.dated(&mut body).await?;
                    }
                    if let Some((field, fixed)) = param.also {
                        set(&mut body, field, json!(fixed));
                    }
                }
            }
        }
    }
    let takes_body = cmd.body || cmd.params.iter().any(|p| matches!(p.to, To::Body(_)));
    let changes = !body.is_empty();
    for param in cmd.params.iter().filter(|p| p.kept && changes) {
        if let To::Body(field) = param.to
            && !body.contains_key(field)
        {
            let now: Value = api.send(Method::GET, &path, &[], None).await?;
            if let Some(value) = now.get(field) {
                body.insert(field.to_owned(), value.clone());
            }
        }
    }
    // A command whose fields come only from --body has nothing to send without it.
    let only_body = cmd.body && !cmd.params.iter().any(|p| matches!(p.to, To::Body(_)));
    if only_body && cmd.method == Method::POST && body.is_empty() {
        return Err(Failure::usage(tr!(
            "This command takes its fields as JSON with --body.",
            "Dieser Befehl nimmt seine Felder als JSON mit --body.",
            "此命令通过 --body 以 JSON 接收字段。"
        ))
        .hint(tr!(
            "Pass them as --body '{{\"name\": …}}', --body @FILE or --body - for standard input; the Platform API reference at docs.kaeso.app names the fields.",
            "Übergeben Sie sie als --body '{{\"name\": …}}', --body @DATEI oder --body - für die Standardeingabe; die Referenz der Platform API auf docs.kaeso.app nennt die Felder.",
            "请以 --body '{{\"name\": …}}'、--body @文件 或 --body -（标准输入）传入；docs.kaeso.app 上的 Platform API 参考列出了这些字段。"
        )));
    }
    if takes_body && cmd.method == Method::PATCH && body.is_empty() {
        return Err(Failure::usage(tr!(
            "Say what to change.",
            "Sagen Sie, was sich ändern soll.",
            "请说明要更改的内容。"
        ))
        .hint(tr!(
            "Add --help to the command to see what it can change.",
            "Hängen Sie --help an den Befehl an, um zu sehen, was er ändern kann.",
            "在命令后加 --help 可查看可更改的内容。"
        )));
    }
    let body = (takes_body || !cmd.fixed.is_empty()).then_some(Value::Object(body));

    let target = cmd
        .params
        .iter()
        .rev()
        .find(|p| p.positional)
        .and_then(|p| given(matches, p.id))
        .unwrap_or_default();
    agreed(ctx, cmd, matches, &target)?;

    let out = &ctx.out;
    let done = |text: String| match &cmd.done {
        Some(done) if text.is_empty() => out.done(done),
        Some(done) => format!("{}\n{text}", out.done(done)),
        None => text,
    };
    match &cmd.view {
        View::List {
            key,
            columns,
            empty,
            paged,
            page,
        } => {
            let (items, next) = if *paged {
                let limit = matches
                    .try_get_one::<usize>("limit")
                    .ok()
                    .flatten()
                    .copied()
                    .or(*page);
                pages(&api, &path, &query, limit, given(matches, "after")).await?
            } else {
                let reply: Value = api
                    .send(cmd.method.clone(), &path, &query, body.as_ref())
                    .await?;
                (rows(reply), None)
            };
            let mut text = if items.is_empty() {
                empty.clone()
            } else {
                let shown = named(&mut scope, cmd, out.json, &items).await;
                render::table(out, columns, &shown)
            };
            if let Some(cursor) = &next {
                text.push('\n');
                text.push_str(&out.dim(&tr!(
                    "There is more: pass --after {cursor} to go on, or raise --limit.",
                    "Es gibt mehr: Mit --after {cursor} geht es weiter, oder erhöhen Sie --limit.",
                    "还有更多：传入 --after {cursor} 继续，或调大 --limit。"
                )));
            }
            let mut data = Map::new();
            data.insert((*key).to_owned(), Value::Array(items));
            if *paged {
                data.insert("next_cursor".to_owned(), json!(next));
            }
            Ok(Reply {
                data: scoped(&scope, data),
                text: done(text),
            })
        }
        View::Item { at, fields } => {
            let reply: Value = api
                .send(cmd.method.clone(), &path, &query, body.as_ref())
                .await
                .map_err(explained)?;
            let item = reply.pointer(at).cloned().unwrap_or_default();
            let shown = named(&mut scope, cmd, out.json, &[item]).await;
            let details = render::details(out, fields, shown.first().unwrap_or(&Value::Null));
            let text = match &cmd.not_done {
                Some((field, instead)) if reply.pointer(field) == Some(&Value::Bool(false)) => {
                    format!("{instead}\n{details}")
                }
                _ => done(details),
            };
            Ok(Reply { data: reply, text })
        }
        View::Secret { secret, at, fields } => {
            let reply: Value = api
                .send_dated(out, cmd.method.clone(), &path, &query, body.as_ref())
                .await
                .map_err(explained)?;
            let item = reply.pointer(at).unwrap_or(&Value::Null);
            let mut lines = Vec::new();
            if let Some(done) = &cmd.done {
                lines.push(out.done(done));
            }
            let shown = text_at(&reply, secret);
            if !shown.is_empty() {
                lines.push(String::new());
                lines.push(format!("  {}", out.bold(shown)));
                lines.push(String::new());
                lines.push(tr!(
                    "Keep it now; it is shown this once and can't be read again.",
                    "Bewahren Sie diesen Wert jetzt auf; er wird nur dieses eine Mal gezeigt und lässt sich nicht erneut lesen.",
                    "请立即保存；它只显示这一次，之后无法再次查看。"
                ));
            }
            let details = render::details(out, fields, item);
            if !details.is_empty() {
                lines.push(String::new());
                lines.push(details);
            }
            Ok(Reply {
                data: reply,
                text: lines.join("\n"),
            })
        }
        View::Gone { flag } => {
            let _: Value = api
                .send(cmd.method.clone(), &path, &query, body.as_ref())
                .await
                .map_err(explained)?;
            let mut data = Map::new();
            let id = path.rsplit('/').next().unwrap_or_default();
            if !target.is_empty() {
                data.insert("id".to_owned(), json!(id));
            }
            data.insert((*flag).to_owned(), Value::Bool(true));
            Ok(Reply {
                data: Value::Object(data),
                text: done(String::new()),
            })
        }
        View::Follow => {
            stream::follow(out, &api, &path, &query).await?;
            Ok(Reply {
                data: Value::Null,
                text: String::new(),
            })
        }
        View::Download => {
            let to = given(matches, "output");
            let bytes = stream::download(&api, &path, &query, to.as_deref()).await?;
            Ok(match to {
                Some(file) => Reply {
                    data: json!({ "output": file, "bytes": bytes }),
                    text: out.done(&tr!(
                        "Wrote {bytes} bytes to {file}.",
                        "{bytes} Bytes nach {file} geschrieben.",
                        "已将 {bytes} 字节写入 {file}。"
                    )),
                },
                None => Reply {
                    data: Value::Null,
                    text: String::new(),
                },
            })
        }
    }
}

pub async fn walk(ctx: &Ctx, group: &Group, matches: &ArgMatches) -> Option<Outcome<Reply>> {
    let mut group = group;
    let mut matches = matches;
    loop {
        let (name, sub) = matches.subcommand()?;
        if let Some(cmd) = group.commands.iter().find(|c| c.name == name) {
            return Some(run(ctx, cmd, sub).await);
        }
        group = group.groups.iter().find(|g| g.name == name)?;
        matches = sub;
    }
}
