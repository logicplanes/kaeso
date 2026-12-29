use reqwest::Method;
use serde_json::Value;

use super::access::{ACCOUNT_LOOKUP, KEY_LOOKUP, USER};
use super::words::{
    Noun, act, count, create, created, delete, filter, id, item, kind_head, list, list_value,
    model_head, name, named, new_name, on_off, projects_head, provider_head, rename, saved_done,
    show, t, text, update, used,
};
use crate::i18n::tr;
use crate::resources::engine::PROJECT;
use crate::resources::render;
use crate::resources::spec::{Cmd, Col, Group, Kind, Lookup, Param, View, col};

const PROVIDER: Noun = Noun {
    a: ["a provider", "einen Anbieter", "服务商"],
    many: [
        "the providers Kaeso knows",
        "die Anbieter, die Kaeso kennt",
        "Kaeso 支持的服务商",
    ],
};
const PROVIDER_KEY: Noun = Noun {
    a: ["a provider key", "einen Anbieter-Schlüssel", "服务商密钥"],
    many: ["provider keys", "Anbieter-Schlüssel", "服务商密钥"],
};
const CUSTOM: Noun = Noun {
    a: [
        "a custom provider",
        "einen eigenen Anbieter",
        "自定义服务商",
    ],
    many: ["custom providers", "eigene Anbieter", "自定义服务商"],
};
const MODEL: Noun = Noun {
    a: [
        "a model of the catalogue",
        "ein Modell des Katalogs",
        "目录中的模型",
    ],
    many: [
        "a project's models",
        "die Modelle eines Projekts",
        "项目的模型",
    ],
};
const ALIAS: Noun = Noun {
    a: ["an alias", "einen Alias", "别名"],
    many: ["aliases", "Aliasse", "别名"],
};
const LIMIT: Noun = Noun {
    a: ["a limit", "ein Limit", "限额"],
    many: ["limits and budgets", "Limits und Budgets", "限额与预算"],
};

const GROUP_LOOKUP: Lookup = Lookup {
    list: "orgs/{org}/groups",
    paged: false,
    by: &["/name", "/external_id"],
    id: "/id",
    prefix: "grp_",
    command: "group list",
};
const CREDENTIAL: Lookup = Lookup {
    list: "orgs/{org}/credentials",
    paged: false,
    by: &["/name"],
    id: "/id",
    prefix: "cred_",
    command: "provider-key list",
};
const CUSTOM_LOOKUP: Lookup = Lookup {
    list: "orgs/{org}/custom-providers",
    paged: false,
    by: &["/name"],
    id: "/id",
    prefix: "",
    command: "provider custom list",
};
pub const MODEL_LOOKUP: Lookup = Lookup {
    list: "orgs/{org}/projects/{project}/models",
    paged: false,
    by: &["/model_id"],
    id: "/id",
    prefix: "model_",
    command: "model list",
};
const ALIAS_LOOKUP: Lookup = Lookup {
    list: "orgs/{org}/projects/{project}/aliases",
    paged: false,
    by: &["/name"],
    id: "/id",
    prefix: "alias_",
    command: "alias list",
};

fn provider_option(help: String) -> Param {
    text(
        "provider",
        "provider",
        t("PROVIDER", "ANBIETER", "服务商"),
        help,
    )
}

fn custom_fields() -> Vec<Col> {
    vec![
        name(),
        id(),
        col(t("ADDRESS", "ADRESSE", "地址"), "/base_url"),
        col(t("FORMAT", "FORMAT", "格式"), "/generation"),
        created(),
    ]
}

fn custom() -> Group {
    let one = || named("provider", CUSTOM_LOOKUP);
    let body_help = || {
        t(
            ", given as JSON with --body",
            ", als JSON mit --body angegeben",
            "，通过 --body 以 JSON 提供",
        )
    };
    Group::new(
        "custom",
        t(
            "Work with an organization's own providers",
            "Mit den eigenen Anbietern einer Organisation arbeiten",
            "管理组织的自定义服务商",
        ),
    )
    .cmd(list(
        CUSTOM,
        "orgs/{org}/custom-providers",
        "providers",
        custom_fields(),
    ))
    .cmd(
        show(
            CUSTOM,
            "orgs/{org}/custom-providers/{provider}",
            custom_fields(),
        )
        .param(one()),
    )
    .cmd({
        let mut cmd = create(CUSTOM, "orgs/{org}/custom-providers", custom_fields()).body();
        cmd.about = format!("{}{}", cmd.about, body_help());
        cmd
    })
    .cmd({
        let mut cmd = update(
            CUSTOM,
            "orgs/{org}/custom-providers/{provider}",
            custom_fields(),
        )
        .param(one())
        .param(rename())
        .param(text(
            "base-url",
            "base_url",
            "URL".to_owned(),
            t(
                "The address its API is at",
                "Die Adresse seiner API",
                "其 API 的地址",
            ),
        ))
        .body();
        cmd.about = format!("{}{}", cmd.about, body_help());
        cmd
    })
    .cmd(delete(CUSTOM, "orgs/{org}/custom-providers/{provider}").param(one()))
}

pub fn provider() -> Group {
    Group::new(
        "provider",
        t(
            "See the providers and work with your own",
            "Die Anbieter ansehen und mit eigenen arbeiten",
            "查看服务商并管理自定义服务商",
        ),
    )
    .alias("providers")
    .cmd(list(
        PROVIDER,
        "orgs/{org}/providers",
        "providers",
        vec![
            name(),
            id(),
            col(t("FORMATS", "FORMATE", "格式"), "/dialects"),
            col(t("OWN", "EIGENER", "自定义"), "/custom"),
        ],
    ))
    .group(custom())
}

fn where_used(item: &Value) -> String {
    let names: Vec<String> = item
        .get("projects")
        .and_then(Value::as_array)
        .map(|projects| projects.iter().map(render::plain).collect())
        .unwrap_or_default();
    names.join(", ")
}

fn credential_columns() -> Vec<Col> {
    vec![
        name(),
        col(provider_head(), "/provider"),
        col(t("ENDS IN", "ENDET AUF", "末四位"), "/last4"),
        col(t("DEFAULT", "STANDARD", "默认"), "/is_default"),
        col(projects_head(), "").with(where_used),
        used(),
        id(),
    ]
}

fn credential_fields() -> Vec<Col> {
    let mut fields = credential_columns();
    fields.push(col(t("SIGN-IN", "ANMELDUNG", "认证方式"), "/auth_method"));
    fields.push(col(t("ENDPOINT", "ENDPUNKT", "端点"), "/endpoint"));
    fields.push(col(t("LOCATION", "STANDORT", "区域"), "/location"));
    fields.push(created());
    fields
}

fn secret_file(required: bool) -> Param {
    let param = text(
        "secret-file",
        "secret",
        t("FILE", "DATEI", "文件"),
        t(
            "The file that holds the provider's key, or - for standard input; never an argument, so it stays out of the shell history",
            "Die Datei mit dem Schlüssel des Anbieters, oder - für die Standardeingabe; nie ein Argument, damit er nicht im Shell-Verlauf landet",
            "存有服务商密钥的文件，或 -（标准输入）；密钥不作为参数传入，以免留在 shell 历史中",
        ),
    )
    .secret_file();
    if required { param.required() } else { param }
}

fn placement() -> [Param; 4] {
    [
        text(
            "endpoint",
            "endpoint",
            "URL".to_owned(),
            t(
                "The endpoint, for providers with one per resource such as Azure",
                "Der Endpunkt, für Anbieter mit einem je Ressource wie Azure",
                "端点，适用于每个资源各有端点的服务商（如 Azure）",
            ),
        ),
        text(
            "location",
            "location",
            t("REGION", "REGION", "区域"),
            t(
                "The region, for providers that serve by region",
                "Die Region, für Anbieter, die nach Region ausliefern",
                "区域，适用于按区域提供服务的服务商",
            ),
        ),
        text(
            "account-id",
            "account_id",
            "ID".to_owned(),
            t(
                "The account at the provider, where it asks for one",
                "Das Konto beim Anbieter, wo er eines verlangt",
                "服务商处的账户（如其要求）",
            ),
        ),
        text(
            "gateway-id",
            "gateway_id",
            "ID".to_owned(),
            t(
                "The provider's own gateway, where it has one",
                "Das eigene Gateway des Anbieters, wo er eines hat",
                "服务商自身的网关（如有）",
            ),
        ),
    ]
}

pub fn provider_key() -> Group {
    const ONE: &str = "orgs/{org}/credentials/{credential}";
    let one = || named("credential", CREDENTIAL);
    Group::new(
        "provider-key",
        t(
            "Work with the keys Kaeso calls providers with",
            "Mit den Schlüsseln arbeiten, mit denen Kaeso Anbieter aufruft",
            "管理 Kaeso 调用服务商所用的密钥",
        ),
    )
    .alias("provider-keys")
    .cmd(list(
        PROVIDER_KEY,
        "orgs/{org}/credentials",
        "provider_keys",
        credential_columns(),
    ))
    .cmd(show(PROVIDER_KEY, ONE, credential_fields()).param(one()))
    .cmd(
        Cmd::new(
            "create",
            Method::POST,
            "orgs/{org}/credentials",
            t(
                "Store a provider's key",
                "Den Schlüssel eines Anbieters hinterlegen",
                "保存服务商的密钥",
            ),
            super::words::item(credential_fields()),
        )
        .param(new_name())
        .param(
            provider_option(t(
                "The provider it is a key of, by id such as openai",
                "Der Anbieter, zu dem der Schlüssel gehört, nach ID wie openai",
                "密钥所属的服务商 ID，如 openai",
            ))
            .required(),
        )
        .param(secret_file(true))
        .param(
            text(
                "auth-method",
                "auth_method",
                t("METHOD", "VERFAHREN", "方式"),
                t(
                    "What the secret is; by default api_key",
                    "Was das Geheimnis ist; ohne Angabe api_key",
                    "密钥的类型；默认 api_key",
                ),
            )
            .choices(&[
                "api_key",
                "google_service_account",
                "aws_access_key",
                "azure_service_principal",
            ])
            .in_console(
                "aws_role",
                "orgs/{org}/providers",
                t("Providers", "Anbieter", "服务商"),
            ),
        )
        .param(
            text(
                "default",
                "make_default",
                String::new(),
                t(
                    "Make it the provider's default key",
                    "Zum Standardschlüssel des Anbieters machen",
                    "设为该服务商的默认密钥",
                ),
            )
            .switch(),
        )
        .params(placement().into())
        .done(t(
            "Stored; Kaeso keeps the key encrypted and never shows it again.",
            "Hinterlegt; Kaeso bewahrt den Schlüssel verschlüsselt auf und zeigt ihn nie wieder.",
            "已保存；Kaeso 加密保存该密钥，且不会再次显示。",
        )),
    )
    .cmd(
        update(PROVIDER_KEY, ONE, credential_fields())
            .param(one())
            .param(rename().kept())
            .params(placement().into()),
    )
    .cmd(
        act(
            "replace",
            Method::POST,
            "orgs/{org}/credentials/{credential}/replace",
            t(
                "Put a new secret in a provider key",
                "Ein neues Geheimnis in einen Anbieter-Schlüssel legen",
                "更换服务商密钥中的密钥值",
            ),
            credential_fields(),
            t("Replaced.", "Ersetzt.", "已更换。"),
        )
        .param(one())
        .param(secret_file(true))
        .params(placement().into()),
    )
    .cmd(
        Cmd::new(
            "check",
            Method::POST,
            "orgs/{org}/credentials/{credential}/check",
            t(
                "Ask the provider whether a key works",
                "Den Anbieter fragen, ob ein Schlüssel funktioniert",
                "向服务商验证密钥是否有效",
            ),
            item(vec![
                col(t("RESULT", "ERGEBNIS", "结果"), "/result"),
                col(t("MODELS", "MODELLE", "模型数"), "/models"),
                col(t("DETAIL", "DETAIL", "详情"), "/detail"),
            ]),
        )
        .param(one()),
    )
    .cmd(
        act(
            "default",
            Method::POST,
            "orgs/{org}/credentials/{credential}/default",
            t(
                "Make a key its provider's default",
                "Einen Schlüssel zum Standard seines Anbieters machen",
                "将密钥设为其服务商的默认密钥",
            ),
            credential_fields(),
            saved_done(),
        )
        .param(one()),
    )
    .cmd(
        act(
            "assign",
            Method::PUT,
            "orgs/{org}/credentials/{credential}/projects",
            t(
                "Say which projects use a provider key",
                "Festlegen, welche Projekte einen Anbieter-Schlüssel benutzen",
                "指定哪些项目使用某个服务商密钥",
            ),
            credential_fields(),
            saved_done(),
        )
        .param(one())
        .param(
            Param::body_arg(
                "projects",
                t("PROJECT,PROJECT", "PROJEKT,PROJEKT", "项目,项目"),
                t(
                    "The projects, by name or id; \"\" for none",
                    "Die Projekte, nach Name oder ID; \"\" für keines",
                    "项目的名称或 ID；\"\" 表示不分配",
                ),
            )
            .many()
            .lookup(PROJECT),
        ),
    )
    .cmd(delete(PROVIDER_KEY, ONE).param(one()))
}

fn model_columns() -> Vec<Col> {
    vec![
        col(model_head(), "/model_id"),
        col(provider_head(), "/provider"),
        col(t("AVAILABLE", "VERFÜGBAR", "可用性"), "/availability"),
        col(t("ALIASES", "ALIASSE", "别名"), "/aliases"),
        id(),
    ]
}

fn model_fields() -> Vec<Col> {
    let mut fields = model_columns();
    fields.push(col(t("OWN", "EIGENES", "自定义"), "/custom"));
    fields.push(col(t("DEPRECATED", "ABGEKÜNDIGT", "已弃用"), "/deprecated"));
    fields.push(col(t("FORMAT", "FORMAT", "格式"), "/egress_dialect"));
    fields.push(created());
    fields
}

pub fn model() -> Group {
    const ALL: &str = "orgs/{org}/projects/{project}/models";
    const ONE: &str = "orgs/{org}/projects/{project}/models/{model}";
    let one = || {
        Param::arg(
            "model",
            t("MODEL", "MODELL", "模型"),
            t(
                "The provider's model id such as gpt-5, or the catalogue id",
                "Die Modell-ID des Anbieters wie gpt-5 oder die Katalog-ID",
                "服务商的模型 ID（如 gpt-5）或目录 ID",
            ),
        )
        .lookup(MODEL_LOOKUP)
    };
    Group::new(
        "model",
        t(
            "Work with the models a project offers",
            "Mit den Modellen arbeiten, die ein Projekt anbietet",
            "管理项目提供的模型",
        ),
    )
    .alias("models")
    .cmd(list(MODEL, ALL, "models", model_columns()))
    .cmd(show(MODEL, ONE, model_fields()).param(one()))
    .cmd(
        Cmd::new(
            "add",
            Method::POST,
            ALL,
            t(
                "Add a provider's model to a project's catalogue",
                "Ein Modell eines Anbieters in den Katalog eines Projekts aufnehmen",
                "将服务商的模型加入项目目录",
            ),
            super::words::item(model_fields()),
        )
        .param(Param::body_arg(
            "model_id",
            t("MODEL", "MODELL", "模型"),
            t(
                "The provider's model id, such as gpt-5",
                "Die Modell-ID des Anbieters, etwa gpt-5",
                "服务商的模型 ID，如 gpt-5",
            ),
        ))
        .param(
            provider_option(t(
                "The provider that serves it, by id such as openai",
                "Der Anbieter, der es ausliefert, nach ID wie openai",
                "提供该模型的服务商 ID，如 openai",
            ))
            .required(),
        )
        .param(
            text(
                "custom",
                "custom",
                String::new(),
                t(
                    "Add it although Kaeso's model data doesn't know it",
                    "Aufnehmen, obwohl Kaesos Modelldaten es nicht kennen",
                    "即使 Kaeso 的模型数据中没有也加入",
                ),
            )
            .switch(),
        )
        .param(
            text(
                "overrides",
                "overrides",
                "JSON".to_owned(),
                t(
                    "Fields that differ from the model data, as JSON, @FILE or -",
                    "Felder, die von den Modelldaten abweichen, als JSON, @DATEI oder -",
                    "与模型数据不同的字段：JSON、@文件 或 -",
                ),
            )
            .json(),
        )
        .done(t("Added.", "Aufgenommen.", "已加入。")),
    )
    .cmd(
        update(MODEL, ONE, model_fields()).param(one()).param(
            text(
                "overrides",
                "overrides",
                "JSON".to_owned(),
                t(
                    "Fields that differ from the model data, as JSON, @FILE or -",
                    "Felder, die von den Modelldaten abweichen, als JSON, @DATEI oder -",
                    "与模型数据不同的字段：JSON、@文件 或 -",
                ),
            )
            .json()
            .required(),
        ),
    )
    .cmd(
        Cmd::new(
            "search",
            Method::GET,
            "orgs/{org}/projects/{project}/models/search",
            t(
                "Search the models a project could add",
                "Die Modelle durchsuchen, die ein Projekt aufnehmen könnte",
                "搜索项目可加入的模型",
            ),
            View::List {
                key: "models",
                columns: vec![
                    col(model_head(), "/model_id"),
                    col(provider_head(), "/provider"),
                    name(),
                    col(t("CONTEXT", "KONTEXT", "上下文"), "/context_limit").count(),
                ],
                empty: t(
                    "No model matches.",
                    "Kein Modell passt.",
                    "没有匹配的模型。",
                ),
                paged: false,
                page: None,
            },
        )
        .param(
            Param::arg(
                "q",
                t("TEXT", "TEXT", "文本"),
                t(
                    "Text in the model's id or name; every model without it",
                    "Text in der ID oder im Namen des Modells; ohne Angabe jedes Modell",
                    "模型 ID 或名称中的文本；省略则列出全部",
                ),
            )
            .to_query("q")
            .optional(),
        )
        .param(filter(
            "provider",
            "provider",
            t("PROVIDER", "ANBIETER", "服务商"),
            t("Only this provider", "Nur dieser Anbieter", "仅此服务商"),
        ))
        .param(
            filter(
                "deprecated",
                "include_deprecated",
                String::new(),
                t(
                    "Include deprecated models",
                    "Abgekündigte Modelle einschließen",
                    "包含已弃用的模型",
                ),
            )
            .switch(),
        )
        .param(
            filter(
                "max",
                "limit",
                count(),
                t(
                    "Stop after this many",
                    "Nach so vielen aufhören",
                    "最多返回的数量",
                ),
            )
            .int(),
        ),
    )
    .cmd(act(
        "check",
        Method::POST,
        "orgs/{org}/projects/{project}/models/check",
        t(
            "Ask the providers which of a project's models they still serve",
            "Die Anbieter fragen, welche Modelle eines Projekts sie noch ausliefern",
            "向服务商确认项目中的哪些模型仍可用",
        ),
        vec![
            col(t("AVAILABLE", "VERFÜGBAR", "可用"), "").with(|r| found(r, "available")),
            col(t("UNAVAILABLE", "NICHT VERFÜGBAR", "不可用"), "")
                .with(|r| found(r, "unavailable")),
            col(t("UNDECIDED", "UNGEKLÄRT", "未确定"), "").with(undecided),
            col(t("NOT CHECKED", "NICHT GEPRÜFT", "未检查"), "").with(|r| found(r, "unchecked")),
        ],
        t("Checked.", "Geprüft.", "已检查。"),
    ))
    .cmd(delete(MODEL, ONE).param(one()))
}

fn listed<'a>(reply: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    reply
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

fn model_ids<'a>(models: impl Iterator<Item = &'a Value>) -> String {
    models
        .filter_map(|m| m.get("model_id").and_then(Value::as_str))
        .collect::<Vec<_>>()
        .join(", ")
}

// A model the check couldn't decide keeps its earlier availability, which is no finding.
fn found(reply: &Value, availability: &str) -> String {
    let undecided: Vec<&Value> = listed(reply, "failed")
        .filter_map(|f| f.get("catalogue_model_id"))
        .collect();
    model_ids(listed(reply, "models").filter(|m| {
        m.get("availability").and_then(Value::as_str) == Some(availability)
            && !m.get("id").is_some_and(|id| undecided.contains(&id))
    }))
}

// Why, too: the providers' own answers say whether to wait, or to replace a key.
fn undecided(reply: &Value) -> String {
    listed(reply, "failed")
        .map(|f| {
            let field = |key: &str| f.get(key).and_then(Value::as_str).unwrap_or_default();
            format!(
                "{} ({})",
                field("model_id"),
                field("message").trim_end_matches('.')
            )
        })
        .collect::<Vec<_>>()
        .join("; ")
}

fn route(item: &Value) -> String {
    let models: Vec<String> = item
        .get("models")
        .and_then(Value::as_array)
        .map(|models| {
            models
                .iter()
                .map(|m| match m.get("target").and_then(Value::as_str) {
                    Some(target) => target.to_owned(),
                    None => render::plain(m),
                })
                .collect()
        })
        .unwrap_or_default();
    models.join(", ")
}

fn alias_fields() -> Vec<Col> {
    vec![
        name(),
        col(t("ROUTE", "ROUTE", "路由"), "/route/type"),
        col(t("MODELS", "MODELLE", "模型"), "").with(route),
        col(t("CHANGED", "GEÄNDERT", "修改时间"), "/updated_at").date(),
        id(),
    ]
}

fn route_option(required: bool) -> Param {
    let param = text(
        "route",
        "route",
        "JSON".to_owned(),
        t(
            "The route as JSON, @FILE or -, such as '{\"type\":\"model\",\"model\":\"model_…\"}'",
            "Die Route als JSON, @DATEI oder -, etwa '{\"type\":\"model\",\"model\":\"model_…\"}'",
            "路由：JSON、@文件 或 -，如 '{\"type\":\"model\",\"model\":\"model_…\"}'",
        ),
    )
    .json();
    if required { param.required() } else { param }
}

pub fn alias() -> Group {
    const ALL: &str = "orgs/{org}/projects/{project}/aliases";
    const ONE: &str = "orgs/{org}/projects/{project}/aliases/{alias}";
    let one = || named("alias", ALIAS_LOOKUP);
    let model = || {
        Param::arg(
            "model",
            t("MODEL", "MODELL", "模型"),
            t(
                "Send every request to this one model of the catalogue, instead of --route",
                "Jede Anfrage an dieses eine Modell des Katalogs senden, statt --route",
                "将所有请求发往目录中的这一个模型，替代 --route",
            ),
        )
        .flagged()
        .to_body("route/model")
        .also("route/type", "model")
        .lookup(MODEL_LOOKUP)
    };
    Group::new(
        "alias",
        t(
            "Work with aliases and their routes",
            "Mit Aliassen und ihren Routen arbeiten",
            "管理别名及其路由",
        ),
    )
    .alias("aliases")
    .cmd(list(ALIAS, ALL, "aliases", alias_fields()))
    .cmd(show(ALIAS, ONE, alias_fields()).param(one()))
    .cmd(
        create(ALIAS, ALL, alias_fields())
            .param(new_name())
            .param(route_option(false))
            .param(model()),
    )
    .cmd(
        update(ALIAS, ONE, alias_fields())
            .param(one())
            .param(rename())
            .param(route_option(false))
            .param(model()),
    )
    .cmd(delete(ALIAS, ONE).param(one()))
}

fn in_a_row(item: &Value, at: &str) -> String {
    let action = item
        .pointer(&format!("{at}/action"))
        .and_then(Value::as_str);
    match (
        action,
        item.pointer(&format!("{at}/after")).and_then(Value::as_u64),
    ) {
        (Some("off") | None, _) => "off".to_owned(),
        (Some(action), Some(after)) => format!("{action} @ {after}"),
        (Some(action), None) => action.to_owned(),
    }
}

fn bursts(item: &Value) -> String {
    let n = |at: &str| item.pointer(at).and_then(Value::as_u64).unwrap_or_default();
    match item.pointer("/bursts/action").and_then(Value::as_str) {
        Some("off") | None => "off".to_owned(),
        Some(action) => format!(
            "{action} @ {}/min, {}x",
            n("/bursts/per_minute"),
            n("/bursts/factor")
        ),
    }
}

fn agent_protection_fields() -> Vec<Col> {
    vec![
        col(t("REPEATS", "WIEDERHOLUNGEN", "重复"), "").with(|i| in_a_row(i, "/repeats")),
        col(t("ERRORS", "FEHLER", "错误"), "").with(|i| in_a_row(i, "/errors")),
        col(t("STALLS", "STILLSTAND", "停滞"), "").with(|i| in_a_row(i, "/stalls")),
        col(t("BURSTS", "SPITZEN", "突发"), "").with(bursts),
        col(
            t("SLOWED BY (S)", "VERZÖGERUNG (S)", "减速（秒）"),
            "/slow_seconds",
        ),
        col(t("ON", "AN", "开启"), "/on"),
    ]
}

pub fn agent_protection() -> Group {
    const ONE: &str = "orgs/{org}/projects/{project}/agent-protection";
    let action = |id: &'static str, field: &'static str, en: &str, de: &str, zh: &str| {
        text(id, field, t("ACTION", "AKTION", "操作"), t(en, de, zh))
            .choices(&["off", "alert", "slow", "stop"])
    };
    let after = |id: &'static str, field: &'static str, en: &str, de: &str, zh: &str| {
        text(id, field, count(), t(en, de, zh)).int()
    };
    Group::new(
        "agent-protection",
        t(
            "See and change how a project protects its agent sessions against loops, repeated errors, stalls and bursts",
            "Ansehen und ändern, wie ein Projekt seine Agent-Sitzungen vor Schleifen, wiederholten Fehlern, Stillstand und Spitzen schützt",
            "查看和更改项目如何保护其智能体会话免受循环、重复错误、停滞和突发请求的影响",
        ),
    )
    .cmd(Cmd::new(
        "show",
        Method::GET,
        ONE,
        t(
            "Show the project's agent protection",
            "Den Agent-Schutz des Projekts anzeigen",
            "查看项目的智能体保护",
        ),
        super::words::item(agent_protection_fields()),
    )
    .alias("get"))
    .cmd(
        act(
            "update",
            Method::PATCH,
            ONE,
            t(
                "Change the project's agent protection",
                "Den Agent-Schutz des Projekts ändern",
                "更改项目的智能体保护",
            ),
            agent_protection_fields(),
            saved_done(),
        )
        .param(
            text(
                "recommended",
                "recommended",
                String::new(),
                t(
                    "Start from Kaeso's recommended settings; the other options change those",
                    "Von Kaesos empfohlenen Einstellungen ausgehen; die anderen Optionen ändern diese",
                    "以 Kaeso 推荐的设置为起点；其他选项在此基础上修改",
                ),
            )
            .switch(),
        )
        .param(action(
            "repeats",
            "repeats/action",
            "What to do when a session repeats the same step with the same results",
            "Was geschieht, wenn eine Sitzung denselben Schritt mit denselben Ergebnissen wiederholt",
            "会话以相同结果重复同一步骤时的操作",
        ))
        .param(after(
            "repeats-after",
            "repeats/after",
            "The repeats in a row that trip it, 3 to 1000",
            "Wiederholungen in Folge, ab denen es greift, 3 bis 1000",
            "连续重复多少次后触发，3 到 1000",
        ))
        .param(action(
            "errors",
            "errors/action",
            "What to do when a session gets the same error request after request",
            "Was geschieht, wenn eine Sitzung Anfrage für Anfrage denselben Fehler bekommt",
            "会话连续收到相同错误时的操作",
        ))
        .param(after(
            "errors-after",
            "errors/after",
            "The same errors in a row that trip it, 3 to 1000",
            "Gleiche Fehler in Folge, ab denen es greift, 3 bis 1000",
            "连续相同错误多少次后触发，3 到 1000",
        ))
        .param(action(
            "stalls",
            "stalls/action",
            "What to do when a session's replies add nothing",
            "Was geschieht, wenn die Antworten einer Sitzung nichts Neues bringen",
            "会话的回复没有新内容时的操作",
        ))
        .param(after(
            "stalls-after",
            "stalls/after",
            "The replies in a row that add nothing and trip it, 3 to 1000",
            "Antworten ohne Neues in Folge, ab denen es greift, 3 bis 1000",
            "连续多少条无新内容的回复后触发，3 到 1000",
        ))
        .param(action(
            "bursts",
            "bursts/action",
            "What to do when a session sends far more requests in a minute than in its recent minutes",
            "Was geschieht, wenn eine Sitzung in einer Minute weit mehr Anfragen sendet als in ihren letzten Minuten",
            "会话一分钟内的请求远多于其近期水平时的操作",
        ))
        .param(after(
            "bursts-per-minute",
            "bursts/per_minute",
            "The requests in a minute that make a burst, 10 to 100000",
            "Anfragen pro Minute, ab denen es eine Spitze ist, 10 bis 100000",
            "一分钟内多少个请求算作突发，10 到 100000",
        ))
        .param(after(
            "bursts-factor",
            "bursts/factor",
            "How many times the session's usual minute a burst is, 2 to 100",
            "Wie viel Mal die übliche Minute der Sitzung eine Spitze ist, 2 bis 100",
            "突发是该会话平常每分钟请求数的多少倍，2 到 100",
        ))
        .param(
            text(
                "slow-seconds",
                "slow_seconds",
                t("SECONDS", "SEKUNDEN", "秒"),
                t(
                    "How many seconds a slowed session's requests wait, 1 to 60",
                    "Wie viele Sekunden die Anfragen einer verlangsamten Sitzung warten, 1 bis 60",
                    "被减速会话的请求等待多少秒，1 到 60",
                ),
            )
            .int(),
        ),
    )
}

fn held_by(item: &Value) -> String {
    let text = |at: &str| item.pointer(at).and_then(Value::as_str);
    match (text("/by"), text("/stopped_by"), text("/rule")) {
        (Some("person"), Some(name), _) => name.to_owned(),
        (Some("rule"), _, Some(rule)) => {
            let count = item
                .pointer("/count")
                .and_then(Value::as_u64)
                .unwrap_or_default();
            format!("{rule} ({count})")
        }
        _ => String::new(),
    }
}

fn held_fields() -> Vec<Col> {
    vec![
        col(t("SESSION", "SITZUNG", "会话"), "/session_id"),
        col(t("ACTION", "AKTION", "操作"), "/action"),
        col(t("BY", "DURCH", "来源"), "").with(held_by),
        col(t("SINCE", "SEIT", "开始于"), "/at"),
        col(t("UNTIL", "BIS", "直到"), "/until"),
    ]
}

pub fn session() -> Group {
    const HELD: &str = "orgs/{org}/projects/{project}/sessions/held";
    const STOP: &str = "orgs/{org}/projects/{project}/sessions/{session}/stop";
    const RESUME: &str = "orgs/{org}/projects/{project}/sessions/{session}/resume";
    let id = || {
        Param::arg(
            "session",
            t("SESSION", "SITZUNG", "会话"),
            t(
                "The session's id, as its client names it and the request log shows it",
                "Die Kennung der Sitzung, wie ihr Client sie nennt und das Anfrageprotokoll sie zeigt",
                "会话的 id，即其客户端给出、请求日志中显示的 id",
            ),
        )
    };
    Group::new(
        "session",
        t(
            "Stop the agent sessions of a project and let them go on",
            "Agent-Sitzungen eines Projekts stoppen und weiterlaufen lassen",
            "停止项目的智能体会话并让其继续",
        ),
    )
    .alias("sessions")
    .cmd(Cmd::new(
        "list",
        Method::GET,
        HELD,
        t(
            "List the sessions that are stopped or slowed down now",
            "Die Sitzungen auflisten, die gerade gestoppt oder gebremst sind",
            "列出当前被停止或减速的会话",
        ),
        View::List {
            key: "sessions",
            columns: held_fields(),
            empty: t(
                "No session is stopped or slowed down.",
                "Keine Sitzung ist gestoppt oder gebremst.",
                "没有被停止或减速的会话。",
            ),
            paged: false,
            page: None,
        },
    )
    .alias("ls"))
    .cmd(
        act(
            "stop",
            Method::POST,
            STOP,
            t(
                "Stop a session: its running requests through Kaeso end, and later ones are refused until it is resumed; a session a source only reports can't be stopped",
                "Eine Sitzung stoppen: Ihre laufenden Anfragen über Kaeso enden, spätere werden abgelehnt, bis sie fortgesetzt wird; eine Sitzung, die eine Quelle nur meldet, lässt sich nicht stoppen",
                "停止会话：其经过 Kaeso 的正在运行的请求会结束，之后的请求在恢复前都会被拒绝；仅由来源上报的会话无法停止",
            ),
            held_fields(),
            t("Stopped.", "Gestoppt.", "已停止。"),
        )
        .param(id())
        .param(
            text(
                "minutes",
                "minutes",
                t("MINUTES", "MINUTEN", "分钟"),
                t(
                    "Let it go on by itself after this many minutes, 1 to 10080; without it, it waits until resumed",
                    "Nach so vielen Minuten von selbst weiterlaufen lassen, 1 bis 10080; ohne Angabe wartet sie, bis sie fortgesetzt wird",
                    "在这么多分钟后自动继续，1 到 10080；不指定则等到被恢复",
                ),
            )
            .int(),
        ),
    )
    .cmd(
        act(
            "resume",
            Method::POST,
            RESUME,
            t(
                "Let a stopped or slowed session go on",
                "Eine gestoppte oder gebremste Sitzung weiterlaufen lassen",
                "让被停止或减速的会话继续",
            ),
            vec![col(t("SESSION", "SITZUNG", "会话"), "/session_id")],
            t("Resumed.", "Fortgesetzt.", "已恢复。"),
        )
        .param(id()),
    )
}

fn subject(item: &Value) -> String {
    let field = |key: &str| {
        item.pointer(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
    };
    match (field("/subject/type"), field("/subject/id")) {
        ("", _) => {}
        ("project", _) => return "project".to_owned(),
        (kind, id) => {
            return match field("/subject/id_name") {
                "" => format!("{kind} {id}"),
                name => format!("{kind} {name}"),
            };
        }
    }
    let group = match field("/group_name") {
        "" => field("/group"),
        name => name,
    };
    let each = item.get("each_member").and_then(Value::as_bool) == Some(true);
    let whom = match group {
        "" => None,
        group if each => Some(tr!(
            "each member of {group}",
            "jedes Mitglied von {group}",
            "{group} 的每个成员"
        )),
        group => Some(tr!("group {group}", "Gruppe {group}", "组 {group}")),
    };
    let projects = item.get("projects").map(render::plain).filter(|p| p != "-");
    match (whom, projects) {
        (Some(whom), Some(projects)) => {
            tr!(
                "{whom} in {projects}",
                "{whom} in {projects}",
                "{whom}（{projects}）"
            )
        }
        (whom, projects) => whom.or(projects).unwrap_or_default(),
    }
}

fn amount(key: &'static str) -> fn(&Value) -> String {
    match key {
        "used" => |item| quantity(item, "used"),
        _ => |item| quantity(item, "amount"),
    }
}

fn quantity(item: &Value, key: &str) -> String {
    let value = item.get(key).unwrap_or(&Value::Null);
    match item.get("currency").and_then(Value::as_str) {
        Some(currency) if !currency.is_empty() && !value.is_null() => {
            format!("{} {currency}", render::money(value))
        }
        _ => render::counted(value),
    }
}

fn limit_columns() -> Vec<Col> {
    vec![
        col(kind_head(), "/kind"),
        col(t("AMOUNT", "MENGE", "额度"), "").with(amount("amount")),
        col(t("USED", "VERBRAUCHT", "已用"), "").with(amount("used")),
        col(t("PERIOD", "ZEITRAUM", "周期"), "/period"),
        col(t("HARD", "HART", "硬性"), "/hard"),
        col(t("APPLIES TO", "GILT FÜR", "适用对象"), "").with(subject),
        id(),
    ]
}

fn limit_fields() -> Vec<Col> {
    let mut fields = limit_columns();
    fields.push(col(t("MODELS", "MODELLE", "模型"), "/models"));
    fields.push(col(t("PROVIDERS", "ANBIETER", "服务商"), "/providers"));
    fields.push(col(
        t("ALERTS AT %", "WARNUNGEN BEI %", "告警阈值 %"),
        "/alert_thresholds",
    ));
    fields.push(col(t("RESETS", "ZURÜCKGESETZT", "重置时间"), "/resets_at").time());
    fields
}

fn limit_scope() -> Vec<Param> {
    vec![
        text(
            "models",
            "models",
            list_value(),
            t(
                "Only count these models: catalogue ids in a project, provider/model for the organization",
                "Nur diese Modelle zählen: Katalog-IDs in einem Projekt, anbieter/modell für die Organisation",
                "仅统计这些模型：项目内用目录 ID，组织级用 provider/model",
            ),
        )
        .many(),
        text(
            "providers",
            "providers",
            list_value(),
            t(
                "Only count these providers, by id",
                "Nur diese Anbieter zählen, nach ID",
                "仅统计这些服务商（ID）",
            ),
        )
        .many(),
        text(
            "hard",
            "hard",
            on_off(),
            t(
                "Refuse requests over it (true, the default) or only warn (false)",
                "Anfragen darüber ablehnen (true, der Standard) oder nur warnen (false)",
                "超出后拒绝请求（true，默认）或仅告警（false）",
            ),
        )
        .bool(),
        text(
            "alert-at",
            "alert_thresholds",
            "50,80,100".to_owned(),
            t(
                "Percentages of a budget at which to send an alert",
                "Prozentwerte eines Budgets, bei denen eine Warnung gesendet wird",
                "发送告警的预算百分比",
            ),
        )
        .kind(crate::resources::spec::Kind::Numbers),
    ]
}

pub fn limit() -> Group {
    const ORG_ALL: &str = "orgs/{org}/limits";
    const ORG_ONE: &str = "orgs/{org}/limits/{limit}";
    const ALL: &str = "orgs/{org}/projects/{project}/limits";
    const ONE: &str = "orgs/{org}/projects/{project}/limits/{limit}";
    let one = || super::words::ident("limit");
    let amount = |required: bool| {
        let param = text(
            "amount",
            "amount",
            t("AMOUNT", "MENGE", "额度"),
            t(
                "How much: requests, tokens, or money in the organization's currency",
                "Wie viel: Anfragen, Token oder Geld in der Währung der Organisation",
                "额度：请求数、token 数，或以组织货币计的金额",
            ),
        );
        if required { param.required() } else { param }
    };
    Group::new(
        "limit",
        t(
            "Work with rate limits and budgets, for the organization or with --project for a project",
            "Mit Ratenlimits und Budgets arbeiten, für die Organisation oder mit --project für ein Projekt",
            "管理速率限制与预算：默认针对组织，加 --project 针对项目",
        ),
    )
    .alias("limits")
    .cmd(
        list(LIMIT, ORG_ALL, "limits", limit_columns())
            .alt("project", ALL)
            .names("", "group", GROUP_LOOKUP)
            .names("/subject", "id", USER)
            .param(filter(
                "provider",
                "provider",
                t("PROVIDER", "ANBIETER", "服务商"),
                t(
                    "Only limits that name this provider",
                    "Nur Limits, die diesen Anbieter nennen",
                    "仅列出涉及此服务商的限额",
                ),
            ))
            .param(filter(
                "model",
                "model",
                t("MODEL", "MODELL", "模型"),
                t(
                    "Only limits that name this model",
                    "Nur Limits, die dieses Modell nennen",
                    "仅列出涉及此模型的限额",
                ),
            ))
            .param(
                filter(
                    "level",
                    "level",
                    t("LEVEL", "EBENE", "层级"),
                    t(
                        "With --project, only limits of this level",
                        "Mit --project nur Limits dieser Ebene",
                        "配合 --project：仅列出此层级的限额",
                    ),
                )
                .choices(&["project", "member", "key"])
                .on("project"),
            ),
    )
    .cmd(
        show(LIMIT, ORG_ONE, limit_fields())
            .alt("project", ONE)
            .names("", "group", GROUP_LOOKUP)
            .names("/subject", "id", USER)
            .param(one()),
    )
    .cmd(
        create(LIMIT, ORG_ALL, limit_fields())
            .alt("project", ALL)
            .names("", "group", GROUP_LOOKUP)
            .names("/subject", "id", USER)
            .param(
                text(
                    "kind",
                    "kind",
                    t("KIND", "ART", "类型"),
                    t(
                        "What it counts",
                        "Was es zählt",
                        "统计的对象",
                    ),
                )
                .choices(&[
                    "spend_budget",
                    "token_budget",
                    "request_budget",
                    "request_rate",
                    "token_rate",
                    "tool_call_rate",
                    "tool_call_budget",
                    "duration",
                ])
                .required(),
            )
            .param(amount(true))
            .param(
                text(
                    "period",
                    "period",
                    t("PERIOD", "ZEITRAUM", "周期"),
                    t(
                        "The window: minute for rates; hour, day, week, month, total or session (each agent session on its own) for budgets",
                        "Das Fenster: minute für Raten; hour, day, week, month, total oder session (jede Agent-Sitzung für sich) für Budgets",
                        "时间窗口：速率用 minute；预算用 hour、day、week、month、total 或 session（每个智能体会话单独计算）",
                    ),
                )
                .choices(&["minute", "hour", "day", "week", "month", "total", "session"])
                .required(),
            )
            .param(
                text(
                    "level",
                    "level",
                    t("LEVEL", "EBENE", "层级"),
                    t(
                        "With --project, whom it applies to: the project (the default), one member or one key",
                        "Mit --project, für wen es gilt: das Projekt (ohne Angabe), ein Mitglied oder einen Schlüssel",
                        "配合 --project：适用对象为项目（默认）、某个成员或某个密钥",
                    ),
                )
                .choices(&["project", "member", "key"])
                .default("project")
                .on("project"),
            )
            .param(
                text(
                    "user",
                    "user",
                    t("MEMBER", "MITGLIED", "成员"),
                    t(
                        "The member, for --level member",
                        "Das Mitglied, für --level member",
                        "成员，用于 --level member",
                    ),
                )
                .lookup(USER)
                .on("project"),
            )
            .param(
                text(
                    "service-account",
                    "service_account",
                    t("ACCOUNT", "KONTO", "账户"),
                    t(
                        "The service account, for --level member",
                        "Das Dienstkonto, für --level member",
                        "服务账号，用于 --level member",
                    ),
                )
                .lookup(ACCOUNT_LOOKUP)
                .on("project"),
            )
            .param(
                text(
                    "key",
                    "key",
                    t("KEY", "SCHLÜSSEL", "密钥"),
                    t(
                        "The API key, for --level key",
                        "Der API-Schlüssel, für --level key",
                        "API 密钥，用于 --level key",
                    ),
                )
                .lookup(KEY_LOOKUP)
                .on("project"),
            )
            .param(
                text(
                    "projects",
                    "projects",
                    list_value(),
                    t(
                        "Without --project, only count these projects of the organization",
                        "Ohne --project nur diese Projekte der Organisation zählen",
                        "不带 --project 时：仅统计组织中的这些项目",
                    ),
                )
                .many()
                .off("project")
                .lookup(PROJECT),
            )
            .param(
                text(
                    "group",
                    "group",
                    t("GROUP", "GRUPPE", "组"),
                    t(
                        "Without --project, count one group's members instead of the organization",
                        "Ohne --project die Mitglieder einer Gruppe statt der Organisation zählen",
                        "不带 --project 时：统计某个组的成员，而不是整个组织",
                    ),
                )
                .lookup(GROUP_LOOKUP)
                .off("project"),
            )
            .param(
                text(
                    "each-member",
                    "each_member",
                    super::words::on_off(),
                    t(
                        "With --group, each member counts on their own against the amount",
                        "Mit --group zählt jedes Mitglied für sich gegen den Betrag",
                        "配合 --group：每个成员单独按该额度计算",
                    ),
                )
                .bool()
                .off("project"),
            )
            .param(text(
                "measure",
                "measure",
                t("TOKENS", "TOKEN", "TOKEN"),
                t(
                    "For token limits, which tokens count; by default all",
                    "Für Token-Limits, welche Token zählen; ohne Angabe all",
                    "对 token 限额：统计哪些 token；默认 all",
                ),
            )
            .choices(&["all", "input", "output", "cached"]))
            .params(limit_scope()),
    )
    .cmd(
        update(LIMIT, ORG_ONE, limit_fields())
            .alt("project", ONE)
            .names("", "group", GROUP_LOOKUP)
            .names("/subject", "id", USER)
            .param(one())
            .param(amount(false))
            .params(limit_scope()),
    )
    .cmd(
        delete(LIMIT, ORG_ONE)
            .alt("project", ONE)
            .param(one()),
    )
}

const PRICE: Noun = Noun {
    a: [
        "a project's price",
        "einen Preis des Projekts",
        "项目的价格",
    ],
    many: [
        "the prices a project pays",
        "die Preise, die ein Projekt zahlt",
        "项目支付的价格",
    ],
};

// The prices `kaeso price set` takes, each per million tokens in --currency.
const PRICE_FLAGS: &[(&str, &str, [&str; 3])] = &[
    (
        "input",
        "prices/input_price",
        ["Input price", "Eingabepreis", "输入价格"],
    ),
    (
        "output",
        "prices/output_price",
        ["Output price", "Ausgabepreis", "输出价格"],
    ),
    (
        "cache-read",
        "prices/cache_read_price",
        ["Cache read price", "Cache-Lesepreis", "缓存读取价格"],
    ),
    (
        "cache-write",
        "prices/cache_write_price",
        ["Cache write price", "Cache-Schreibpreis", "缓存写入价格"],
    ),
    (
        "cache-write-1h",
        "prices/cache_write_1h_price",
        [
            "1-hour cache write price",
            "Cache-Schreibpreis für 1 Stunde",
            "1 小时缓存写入价格",
        ],
    ),
    (
        "reasoning",
        "prices/reasoning_price",
        ["Reasoning price", "Reasoning-Preis", "推理价格"],
    ),
    (
        "image-input",
        "prices/input_image_price",
        ["Image input price", "Bild-Eingabepreis", "图像输入价格"],
    ),
    (
        "image-output",
        "prices/output_image_price",
        ["Image output price", "Bild-Ausgabepreis", "图像输出价格"],
    ),
    (
        "audio-input",
        "prices/input_audio_price",
        ["Audio input price", "Audio-Eingabepreis", "音频输入价格"],
    ),
    (
        "audio-output",
        "prices/output_audio_price",
        ["Audio output price", "Audio-Ausgabepreis", "音频输出价格"],
    ),
];

fn price_columns() -> Vec<Col> {
    vec![
        col(provider_head(), "/provider"),
        col(model_head(), "/model_id"),
        col(t("INPUT", "EINGABE", "输入"), "/effective/input_price"),
        col(t("OUTPUT", "AUSGABE", "输出"), "/effective/output_price"),
        col(t("PERCENT", "PROZENT", "百分比"), "/current/percent"),
        col(t("SINCE", "SEIT", "起始"), "/current/starts_at").date(),
        col(t("NOTE", "NOTIZ", "备注"), "/current/note"),
    ]
}

fn version_columns() -> Vec<Col> {
    vec![
        col(provider_head(), "/provider"),
        col(model_head(), "/model_id"),
        col(t("STARTS", "BEGINNT", "开始"), "/starts_at").time(),
        col(t("INPUT", "EINGABE", "输入"), "/prices/input_price"),
        col(t("OUTPUT", "AUSGABE", "输出"), "/prices/output_price"),
        col(t("PERCENT", "PROZENT", "百分比"), "/percent"),
        col(t("ENDS", "ENDET", "结束"), "/removed"),
        col(t("NOTE", "NOTIZ", "备注"), "/note"),
        id(),
    ]
}

pub fn price() -> Group {
    const ALL: &str = "orgs/{org}/projects/{project}/prices";
    const HISTORY: &str = "orgs/{org}/projects/{project}/prices/history";
    const ONE: &str = "orgs/{org}/projects/{project}/prices/{price}";
    let provider = || {
        Param::body_arg(
            "provider",
            t("PROVIDER", "ANBIETER", "服务商"),
            t(
                "The provider, such as anthropic",
                "Der Anbieter, etwa anthropic",
                "服务商，例如 anthropic",
            ),
        )
    };
    let model = || {
        text(
            "model",
            "model_id",
            t("MODEL", "MODELL", "模型"),
            t(
                "A model of the project's catalogue; without it, the price is a --percent for every model of the provider",
                "Ein Modell aus dem Katalog des Projekts; ohne es ist der Preis ein --percent für jedes Modell des Anbieters",
                "项目目录中的模型；不指定时，价格为该服务商所有模型的 --percent",
            ),
        )
    };
    let starts = || {
        text(
            "starts",
            "starts_at",
            t("TIME", "ZEIT", "时间"),
            t(
                "When it takes effect, such as 2027-01-01T00:00:00Z; now without it",
                "Wann es gilt, etwa 2027-01-01T00:00:00Z; ohne Angabe ab jetzt",
                "生效时间，例如 2027-01-01T00:00:00Z；不指定则立即生效",
            ),
        )
    };
    let mut set = Cmd::new(
        "set",
        Method::POST,
        ALL,
        t(
            "Set the price a project pays for a model, or a percentage for every model of a provider; it replaces the whole price in force, so name every price that is to stay; --body can add long-prompt and other unit prices as JSON",
            "Den Preis festlegen, den ein Projekt für ein Modell zahlt, oder einen Prozentsatz für jedes Modell eines Anbieters; er ersetzt den geltenden ganz, nennen Sie also jeden Preis, der bleiben soll; --body kann Preise für lange Prompts und andere Einheiten als JSON ergänzen",
            "设置项目为某个模型支付的价格，或为某服务商的所有模型设置百分比；它会整体取代当前生效的价格，因此请列出所有要保留的价格；--body 可用 JSON 补充长提示词价格和其他按单位价格",
        ),
        super::words::item(version_columns()),
    )
    .param(provider())
    .param(model())
    .param(text(
        "percent",
        "percent",
        t("PERCENT", "PROZENT", "百分比"),
        t(
            "The share of KPMR's price paid for the prices left out, such as 80 for 20 % off",
            "Der Anteil am Preis von KPMR für die nicht angegebenen Preise, etwa 80 für 20 % Rabatt",
            "未指定的价格按 KPMR 价格的此百分比计，例如 80 表示八折",
        ),
    ))
    .param(text(
        "currency",
        "prices/currency",
        t("CODE", "CODE", "代码"),
        t(
            "The currency of the prices, such as EUR; USD without it",
            "Die Währung der Preise, etwa EUR; ohne Angabe USD",
            "价格的货币，例如 EUR；不指定则为 USD",
        ),
    ));
    for (flag, field, [en, de, zh]) in PRICE_FLAGS {
        set = set.param(text(
            flag,
            field,
            t("PRICE", "PREIS", "价格"),
            t(
                &format!("{en}, per million tokens"),
                &format!("{de}, pro Million Token"),
                &format!("{zh}，每百万 Token"),
            ),
        ));
    }
    let set = set
        .param(
            text(
                "search",
                "prices/unit_prices",
                t("PRICE", "PREIS", "价格"),
                t(
                    "Price per web search",
                    "Preis pro Websuche",
                    "每次网页搜索的价格",
                ),
            )
            .kind(Kind::PerSearch),
        )
        .param(starts())
        .param(text(
            "note",
            "note",
            t("TEXT", "TEXT", "文本"),
            t(
                "A note, such as the contract it comes from",
                "Eine Notiz, etwa der Vertrag, aus dem er stammt",
                "备注，例如价格所依据的合同",
            ),
        ))
        .done(super::words::saved_done())
        .body();
    Group::new(
        "price",
        t(
            "Work with the prices a project pays for its models",
            "Mit den Preisen arbeiten, die ein Projekt für seine Modelle zahlt",
            "管理项目为其模型支付的价格",
        ),
    )
    .alias("prices")
    .cmd(list(PRICE, ALL, "prices", price_columns()))
    .cmd(
        Cmd::new(
            "history",
            Method::GET,
            HISTORY,
            t(
                "List every version of a project's prices, newest start first",
                "Jede Version der Preise eines Projekts auflisten, neuester Beginn zuerst",
                "列出项目价格的所有版本，最近开始的在前",
            ),
            View::List {
                key: "versions",
                columns: version_columns(),
                empty: super::words::nothing(),
                paged: true,
                page: None,
            },
        )
        .param(filter(
            "provider",
            "provider",
            t("PROVIDER", "ANBIETER", "服务商"),
            t(
                "Only this provider's versions",
                "Nur die Versionen dieses Anbieters",
                "仅此服务商的版本",
            ),
        ))
        .param(filter(
            "model",
            "model_id",
            t("MODEL", "MODELL", "模型"),
            t(
                "Only this model's versions",
                "Nur die Versionen dieses Modells",
                "仅此模型的版本",
            ),
        )),
    )
    .cmd(set)
    .cmd(
        Cmd::new(
            "unset",
            Method::POST,
            ALL,
            t(
                "End a project's price: from then on, KPMR's price holds",
                "Einen Preis des Projekts beenden: ab dann gilt der Preis von KPMR",
                "结束项目的价格：此后按 KPMR 的价格计费",
            ),
            super::words::item(version_columns()),
        )
        .param(provider())
        .param(model())
        .param(starts())
        .fixed("removed", Value::Bool(true))
        .done(t("Removed.", "Entfernt.", "已移除。")),
    )
    .cmd(
        Cmd::new(
            "cancel",
            Method::DELETE,
            ONE,
            t(
                "Cancel a scheduled price before it starts",
                "Einen geplanten Preis zurückziehen, bevor er beginnt",
                "在计划的价格生效前将其取消",
            ),
            View::Gone { flag: "cancelled" },
        )
        .done(t("Cancelled.", "Zurückgezogen.", "已取消。"))
        .param(super::words::ident("price")),
    )
}
