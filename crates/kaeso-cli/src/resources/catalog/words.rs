use reqwest::Method;
use serde_json::Value;

use crate::i18n::{Lang, lang};
use crate::resources::render;
use crate::resources::spec::{Cmd, Col, Lookup, Param, View, col};

pub fn t(en: &str, de: &str, zh: &str) -> String {
    match lang() {
        Lang::En => en,
        Lang::De => de,
        Lang::Zh => zh,
    }
    .to_owned()
}

// A thing as sentences name it: with its article as an object ("a project", "ein Projekt"),
// and many of them ("projects", "Projekte").
#[derive(Clone, Copy)]
pub struct Noun {
    pub a: [&'static str; 3],
    pub many: [&'static str; 3],
}

impl Noun {
    pub fn one(&self) -> &'static str {
        let [en, de, zh] = self.a;
        match lang() {
            Lang::En => en,
            Lang::De => de,
            Lang::Zh => zh,
        }
    }

    fn all(&self) -> &'static str {
        let [en, de, zh] = self.many;
        match lang() {
            Lang::En => en,
            Lang::De => de,
            Lang::Zh => zh,
        }
    }
}

fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

pub fn sentence(en: &str, de: &str, zh: &str, noun: &str) -> String {
    match lang() {
        Lang::En => format!("{en} {noun}"),
        Lang::De => capital(&format!("{noun} {de}")),
        Lang::Zh => format!("{zh}{noun}"),
    }
}

pub fn name_head() -> String {
    t("NAME", "NAME", "名称")
}

pub fn id_head() -> String {
    "ID".to_owned()
}

pub fn state_head() -> String {
    t("STATE", "STATUS", "状态")
}

pub fn role_head() -> String {
    t("ROLE", "ROLLE", "角色")
}

pub fn created_head() -> String {
    t("CREATED", "ERSTELLT", "创建时间")
}

pub fn used_head() -> String {
    t("LAST USED", "ZULETZT BENUTZT", "上次使用")
}

pub fn expires_head() -> String {
    t("EXPIRES", "LÄUFT AB", "到期时间")
}

pub fn email_head() -> String {
    t("EMAIL", "E-MAIL", "邮箱")
}

pub fn provider_head() -> String {
    t("PROVIDER", "ANBIETER", "服务商")
}

pub fn model_head() -> String {
    t("MODEL", "MODELL", "模型")
}

pub fn kind_head() -> String {
    t("KIND", "ART", "类型")
}

pub fn projects_head() -> String {
    t("PROJECTS", "PROJEKTE", "项目")
}

pub fn name() -> Col {
    col(name_head(), "/name")
}

pub fn id() -> Col {
    col(id_head(), "/id")
}

pub fn state() -> Col {
    col(state_head(), "/state")
}

pub fn created() -> Col {
    col(created_head(), "/created_at").date()
}

pub fn used() -> Col {
    col(used_head(), "/last_used_at").ago()
}

pub fn cost(item: &Value) -> String {
    let converted = item.get("converted_cost").filter(|v| !v.is_null());
    let currency = item.get("currency").and_then(Value::as_str);
    let (amount, currency) = match (converted, currency) {
        (Some(converted), Some(currency)) => (render::money(converted), currency),
        _ => (
            render::money(item.get("cost").unwrap_or(&Value::Null)),
            "USD",
        ),
    };
    if amount.is_empty() {
        return amount;
    }
    format!("{amount} {currency}")
}

pub fn cost_col() -> Col {
    col(t("COST", "KOSTEN", "费用"), "").with(cost)
}

pub fn named(id: &'static str, lookup: Lookup) -> Param {
    Param::arg(
        id,
        t("NAME", "NAME", "名称"),
        t("Its name or id", "Name oder ID", "名称或 ID"),
    )
    .lookup(lookup)
}

pub fn ident(id: &'static str) -> Param {
    Param::arg(id, "ID".to_owned(), t("Its id", "Die ID", "ID"))
}

pub fn new_name() -> Param {
    Param::body_arg(
        "name",
        t("NAME", "NAME", "名称"),
        t("The name to give it", "Der Name dafür", "要使用的名称"),
    )
}

pub fn rename() -> Param {
    Param::body(
        "name",
        "name",
        t("NAME", "NAME", "名称"),
        t("A new name", "Ein neuer Name", "新名称"),
    )
}

pub fn archived() -> Param {
    Param::query(
        "archived",
        "include_archived",
        String::new(),
        t(
            "Include archived ones",
            "Archivierte einschließen",
            "包含已归档的",
        ),
    )
    .switch()
}

pub fn from() -> Param {
    Param::query(
        "from",
        "from",
        t("TIME", "ZEIT", "时间"),
        t(
            "Not before this time, as RFC 3339 such as 2026-01-31T00:00:00Z, or a day such as 2026-01-31, today or yesterday",
            "Nicht vor dieser Zeit, als RFC 3339 wie 2026-01-31T00:00:00Z oder als Tag wie 2026-01-31, today oder yesterday",
            "不早于此时间，RFC 3339 格式（如 2026-01-31T00:00:00Z），或日期（如 2026-01-31）、today 或 yesterday",
        ),
    )
    .time()
}

pub fn to() -> Param {
    Param::query(
        "to",
        "to",
        t("TIME", "ZEIT", "时间"),
        t(
            "Before this time, in the same forms",
            "Vor dieser Zeit, in denselben Formen",
            "早于此时间，格式同上",
        ),
    )
    .time()
}

pub fn nothing() -> String {
    t(
        "There is nothing to list.",
        "Es gibt nichts aufzulisten.",
        "没有可列出的内容。",
    )
}

pub fn created_done() -> String {
    t("Created.", "Angelegt.", "已创建。")
}

pub fn saved_done() -> String {
    t("Saved.", "Gespeichert.", "已保存。")
}

pub fn deleted_done() -> String {
    t("Deleted.", "Gelöscht.", "已删除。")
}

pub fn delete_question(target: &str) -> String {
    match lang() {
        Lang::En => format!("Delete {target}? This can't be undone."),
        Lang::De => format!("{target} löschen? Das lässt sich nicht rückgängig machen."),
        Lang::Zh => format!("删除 {target}？此操作无法撤销。"),
    }
}

pub fn archive_question(target: &str) -> String {
    match lang() {
        Lang::En => format!("Archive {target}? It stops working and can't be brought back."),
        Lang::De => format!(
            "{target} archivieren? Es funktioniert dann nicht mehr und lässt sich nicht zurückholen."
        ),
        Lang::Zh => format!("归档 {target}？归档后将停止工作且无法恢复。"),
    }
}

pub fn remove_question(target: &str) -> String {
    match lang() {
        Lang::En => format!("Remove {target}? Their access ends at once."),
        Lang::De => format!("{target} entfernen? Der Zugriff endet sofort."),
        Lang::Zh => format!("移除 {target}？其访问权限将立即终止。"),
    }
}

pub fn list(noun: Noun, path: &'static str, key: &'static str, columns: Vec<Col>) -> Cmd {
    Cmd::new(
        "list",
        Method::GET,
        path,
        sentence("List", "auflisten", "列出", noun.all()),
        View::List {
            key,
            columns,
            empty: nothing(),
            paged: false,
            page: None,
        },
    )
    .alias("ls")
}

pub fn paged(noun: Noun, path: &'static str, key: &'static str, columns: Vec<Col>) -> Cmd {
    capped(noun, path, key, columns, None)
}

pub fn capped(
    noun: Noun,
    path: &'static str,
    key: &'static str,
    columns: Vec<Col>,
    page: Option<usize>,
) -> Cmd {
    let mut cmd = list(noun, path, key, columns);
    if let View::List { paged, page: p, .. } = &mut cmd.view {
        *paged = true;
        *p = page;
    }
    cmd
}

pub fn item(fields: Vec<Col>) -> View {
    View::Item { at: "", fields }
}

pub fn show(noun: Noun, path: &'static str, fields: Vec<Col>) -> Cmd {
    Cmd::new(
        "show",
        Method::GET,
        path,
        sentence("Show", "anzeigen", "查看", noun.one()),
        item(fields),
    )
    .alias("get")
}

pub fn create(noun: Noun, path: &'static str, fields: Vec<Col>) -> Cmd {
    Cmd::new(
        "create",
        Method::POST,
        path,
        sentence("Create", "anlegen", "创建", noun.one()),
        item(fields),
    )
    .done(created_done())
}

pub fn update(noun: Noun, path: &'static str, fields: Vec<Col>) -> Cmd {
    Cmd::new(
        "update",
        Method::PATCH,
        path,
        sentence("Change", "ändern", "修改", noun.one()),
        item(fields),
    )
    .done(saved_done())
}

pub fn delete(noun: Noun, path: &'static str) -> Cmd {
    Cmd::new(
        "delete",
        Method::DELETE,
        path,
        sentence("Delete", "löschen", "删除", noun.one()),
        View::Gone { flag: "deleted" },
    )
    .alias("rm")
    .confirm(delete_question)
    .done(deleted_done())
}

pub fn act(
    name: &'static str,
    method: Method,
    path: &'static str,
    about: String,
    fields: Vec<Col>,
    done: String,
) -> Cmd {
    Cmd::new(name, method, path, about, item(fields)).done(done)
}

pub fn text(id: &'static str, field: &'static str, value: String, help: String) -> Param {
    Param::body(id, field, value, help)
}

pub fn filter(id: &'static str, field: &'static str, value: String, help: String) -> Param {
    Param::query(id, field, value, help)
}

pub fn count() -> String {
    t("COUNT", "ANZAHL", "数量")
}

pub fn days() -> String {
    t("DAYS", "TAGE", "天数")
}

pub fn list_value() -> String {
    t("A,B", "A,B", "A,B")
}

pub fn on_off() -> String {
    "true|false".to_owned()
}
