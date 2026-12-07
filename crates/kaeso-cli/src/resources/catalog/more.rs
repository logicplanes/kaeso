use reqwest::Method;

use super::access::{ACCOUNT_LOOKUP, USER};
use super::words::{
    Noun, act, archive_question, archived, create, created, days, delete, id, ident, kind_head,
    list, list_value, name, named, new_name, on_off, paged, rename, saved_done, show, state,
    state_head, t, text, update, used,
};
use crate::resources::engine::PROJECT;
use crate::resources::spec::{Cmd, Col, Group, Lookup, Param, View, col};

const WEBHOOK: Noun = Noun {
    a: ["a webhook", "einen Webhook", "Webhook"],
    many: ["webhooks", "Webhooks", "Webhook"],
};
const GUARDRAIL: Noun = Noun {
    a: ["a guardrail", "ein Guardrail", "护栏"],
    many: ["guardrails", "Guardrails", "护栏"],
};
const SERVER: Noun = Noun {
    a: ["an MCP server", "einen MCP-Server", "MCP 服务器"],
    many: ["MCP servers", "MCP-Server", "MCP 服务器"],
};
const PROMPT: Noun = Noun {
    a: ["a prompt", "einen Prompt", "提示词"],
    many: ["prompts", "Prompts", "提示词"],
};
const DATASET: Noun = Noun {
    a: ["a dataset", "einen Datensatz", "数据集"],
    many: ["datasets", "Datensätze", "数据集"],
};
const EVAL: Noun = Noun {
    a: ["an eval", "einen Eval", "评测"],
    many: ["evals", "Evals", "评测"],
};
const SOURCE: Noun = Noun {
    a: ["a source", "eine Quelle", "来源"],
    many: ["sources", "Quellen", "来源"],
};
const LINK: Noun = Noun {
    a: ["a shared link", "einen geteilten Link", "分享链接"],
    many: ["shared links", "geteilte Links", "分享链接"],
};

const fn lookup(list: &'static str, paged: bool, prefix: &'static str, command: &'static str) -> Lookup {
    Lookup {
        list,
        paged,
        by: &["/name"],
        id: "/id",
        prefix,
        command,
    }
}

const WEBHOOK_LOOKUP: Lookup = lookup("orgs/{org}/webhooks", false, "whk_", "webhook list");
const GUARDRAIL_LOOKUP: Lookup = lookup("orgs/{org}/guardrails", false, "grd_", "guardrail list");
const SERVER_LOOKUP: Lookup = lookup("orgs/{org}/mcp-servers", false, "mcp_", "mcp-server list");
const PROMPT_LOOKUP: Lookup = lookup(
    "orgs/{org}/projects/{project}/prompts",
    true,
    "prompt_",
    "prompt list",
);
const DATASET_LOOKUP: Lookup = lookup(
    "orgs/{org}/projects/{project}/datasets",
    true,
    "dset_",
    "dataset list",
);
const SOURCE_LOOKUP: Lookup = lookup(
    "orgs/{org}/projects/{project}/sources",
    true,
    "src_",
    "source list",
);

fn with_body(mut cmd: Cmd, en: &str, de: &str, zh: &str) -> Cmd {
    cmd.about = format!("{}{}", cmd.about, t(en, de, zh));
    cmd.body()
}

fn from_body(cmd: Cmd) -> Cmd {
    with_body(
        cmd,
        ", given as JSON with --body",
        ", als JSON mit --body angegeben",
        "，通过 --body 以 JSON 提供",
    )
}

fn secret_view(secret: &'static str, at: &'static str, fields: Vec<Col>) -> View {
    View::Secret { secret, at, fields }
}

fn description() -> Param {
    text(
        "description",
        "description",
        t("TEXT", "TEXT", "文本"),
        t("What it is for", "Wofür es da ist", "用途说明"),
    )
}

fn webhook_fields() -> Vec<Col> {
    vec![
        name(),
        col("URL".to_owned(), "/url"),
        col(t("EVENTS", "EREIGNISSE", "事件"), "/kinds"),
        col(t("ON", "AN", "启用"), "/enabled"),
        col(t("LAST STATUS", "LETZTER STATUS", "最近状态"), "/last_status"),
        id(),
    ]
}

pub fn webhook() -> Group {
    const ONE: &str = "orgs/{org}/webhooks/{webhook}";
    let one = || named("webhook", WEBHOOK_LOOKUP);
    let url = || {
        text(
            "url",
            "url",
            "URL".to_owned(),
            t(
                "The address events are sent to",
                "Die Adresse, an die Ereignisse gesendet werden",
                "事件发送到的地址",
            ),
        )
    };
    let events = || {
        text(
            "events",
            "kinds",
            list_value(),
            t(
                "The events to send, such as limit.reached; `kaeso api get orgs/ORG/webhooks/kinds` lists them",
                "Die Ereignisse, die gesendet werden, etwa limit.reached; `kaeso api get orgs/ORG/webhooks/kinds` listet sie",
                "要发送的事件，如 limit.reached；`kaeso api get orgs/ORG/webhooks/kinds` 可列出全部",
            ),
        )
        .many()
    };
    let format = || {
        text(
            "format",
            "format",
            t("FORMAT", "FORMAT", "格式"),
            t(
                "What is sent: Kaeso's event as json, or a text for slack",
                "Was gesendet wird: Kaesos Ereignis als json oder ein Text für slack",
                "发送的内容：json 为 Kaeso 事件，slack 为文本消息",
            ),
        )
        .choices(&["json", "slack"])
    };
    let project = || {
        text(
            "only-project",
            "project",
            t("PROJECT", "PROJEKT", "项目"),
            t(
                "Only send this project's events",
                "Nur die Ereignisse dieses Projekts senden",
                "仅发送此项目的事件",
            ),
        )
        .lookup(PROJECT)
    };
    Group::new(
        "webhook",
        t(
            "Work with webhooks",
            "Mit Webhooks arbeiten",
            "管理 Webhook",
        ),
    )
    .alias("webhooks")
    .cmd(list(WEBHOOK, "orgs/{org}/webhooks", "webhooks", webhook_fields()))
    .cmd(show(WEBHOOK, ONE, webhook_fields()).param(one()))
    .cmd(
        Cmd::new(
            "create",
            Method::POST,
            "orgs/{org}/webhooks",
            t("Create a webhook", "Einen Webhook anlegen", "创建 Webhook"),
            secret_view("/secret", "", webhook_fields()),
        )
        .param(new_name())
        .param(url().required())
        .param(events().required())
        .param(format())
        .param(project())
        .done(t(
            "Created; its signing secret:",
            "Angelegt; sein Signaturgeheimnis:",
            "已创建；签名密钥：",
        )),
    )
    .cmd(
        update(WEBHOOK, ONE, webhook_fields())
            .param(one())
            .param(rename())
            .param(url())
            .param(events())
            .param(format())
            .param(project())
            .param(
                text(
                    "enabled",
                    "enabled",
                    on_off(),
                    t(
                        "Turn it on (true) or off (false)",
                        "Ein- (true) oder ausschalten (false)",
                        "启用（true）或停用（false）",
                    ),
                )
                .bool(),
            ),
    )
    .cmd(
        act(
            "test",
            Method::POST,
            "orgs/{org}/webhooks/{webhook}/test",
            t(
                "Send a test event to a webhook",
                "Ein Testereignis an einen Webhook senden",
                "向 Webhook 发送测试事件",
            ),
            delivery_fields(),
            t("Sent.", "Gesendet.", "已发送。"),
        )
        .param(one()),
    )
    .cmd(
        Cmd::new(
            "secret",
            Method::POST,
            "orgs/{org}/webhooks/{webhook}/secret",
            t(
                "Give a webhook a new signing secret",
                "Einem Webhook ein neues Signaturgeheimnis geben",
                "为 Webhook 生成新的签名密钥",
            ),
            secret_view("/secret", "", vec![]),
        )
        .param(one())
        .confirm(|target| match crate::i18n::lang() {
            crate::i18n::Lang::En => {
                format!("Replace the signing secret of {target}? The old one stops working.")
            }
            crate::i18n::Lang::De => format!(
                "Das Signaturgeheimnis von {target} ersetzen? Das alte funktioniert dann nicht mehr."
            ),
            crate::i18n::Lang::Zh => format!("替换 {target} 的签名密钥？旧密钥将失效。"),
        })
        .done(t(
            "The new signing secret:",
            "Das neue Signaturgeheimnis:",
            "新的签名密钥：",
        )),
    )
    .cmd(
        Cmd::new(
            "deliveries",
            Method::GET,
            "orgs/{org}/webhooks/{webhook}/deliveries",
            t(
                "List what a webhook was sent lately",
                "Auflisten, was einem Webhook zuletzt gesendet wurde",
                "列出 Webhook 最近的投递记录",
            ),
            View::List {
                key: "deliveries",
                columns: delivery_fields(),
                empty: t(
                    "Nothing was sent yet.",
                    "Noch wurde nichts gesendet.",
                    "尚未发送任何内容。",
                ),
                paged: false,
                page: None,
            },
        )
        .param(one()),
    )
    .cmd(delete(WEBHOOK, ONE).param(one()))
}

fn delivery_fields() -> Vec<Col> {
    vec![
        col(t("SENT", "GESENDET", "发送时间"), "/created_at").time(),
        col(t("EVENT", "EREIGNIS", "事件"), "/type"),
        col(state_head(), "/status"),
        col(t("ANSWER", "ANTWORT", "响应"), "/last_status"),
        col(t("TRIES", "VERSUCHE", "尝试次数"), "/attempts"),
        col(t("ERROR", "FEHLER", "错误"), "/last_error"),
    ]
}

fn guardrail_fields() -> Vec<Col> {
    vec![
        name(),
        col(kind_head(), "/kind"),
        col(t("CHECKS", "PRÜFT", "检查阶段"), "/phases"),
        col(t("ON ERROR", "BEI FEHLER", "出错时"), "/on_error"),
        col(super::words::projects_head(), "/projects"),
        id(),
    ]
}

pub fn guardrail() -> Group {
    const ONE: &str = "orgs/{org}/guardrails/{guardrail}";
    let one = || named("guardrail", GUARDRAIL_LOOKUP);
    Group::new(
        "guardrail",
        t(
            "Work with guardrails",
            "Mit Guardrails arbeiten",
            "管理护栏",
        ),
    )
    .alias("guardrails")
    .cmd(list(
        GUARDRAIL,
        "orgs/{org}/guardrails",
        "guardrails",
        guardrail_fields(),
    ))
    .cmd(show(GUARDRAIL, ONE, guardrail_fields()).param(one()))
    .cmd(from_body(
        Cmd::new(
            "create",
            Method::POST,
            "orgs/{org}/guardrails",
            t("Create a guardrail", "Ein Guardrail anlegen", "创建护栏"),
            secret_view("/secret", "/guardrail", guardrail_fields()),
        )
        .done(t("Created.", "Angelegt.", "已创建。")),
    ))
    .cmd(from_body(
        update(GUARDRAIL, ONE, guardrail_fields())
            .param(one())
            .param(rename()),
    ))
    .cmd(
        Cmd::new(
            "secret",
            Method::POST,
            "orgs/{org}/guardrails/{guardrail}/secret",
            t(
                "Give a guardrail a new signing secret",
                "Einem Guardrail ein neues Signaturgeheimnis geben",
                "为护栏生成新的签名密钥",
            ),
            secret_view("/secret", "/guardrail", guardrail_fields()),
        )
        .param(one())
        .confirm(|target| match crate::i18n::lang() {
            crate::i18n::Lang::En => {
                format!("Replace the signing secret of {target}? The old one stops working.")
            }
            crate::i18n::Lang::De => format!(
                "Das Signaturgeheimnis von {target} ersetzen? Das alte funktioniert dann nicht mehr."
            ),
            crate::i18n::Lang::Zh => format!("替换 {target} 的签名密钥？旧密钥将失效。"),
        })
        .done(t(
            "The new signing secret:",
            "Das neue Signaturgeheimnis:",
            "新的签名密钥：",
        )),
    )
    .cmd(delete(GUARDRAIL, ONE).param(one()))
}

fn server_fields() -> Vec<Col> {
    vec![
        name(),
        col(t("HANDLE", "KENNUNG", "标识"), "/handle"),
        col("URL".to_owned(), "/url"),
        col(state_head(), "/status"),
        col(super::words::projects_head(), "/projects"),
        id(),
    ]
}

pub fn mcp_server() -> Group {
    const ONE: &str = "orgs/{org}/mcp-servers/{server}";
    let one = || named("server", SERVER_LOOKUP);
    Group::new(
        "mcp-server",
        t(
            "Work with the MCP servers behind Kaeso's MCP portal",
            "Mit den MCP-Servern hinter Kaesos MCP-Portal arbeiten",
            "管理 Kaeso MCP 门户背后的 MCP 服务器",
        ),
    )
    .alias("mcp-servers")
    .cmd(list(
        SERVER,
        "orgs/{org}/mcp-servers",
        "mcp_servers",
        server_fields(),
    ))
    .cmd(show(SERVER, ONE, server_fields()).param(one()))
    .cmd(from_body(create(
        SERVER,
        "orgs/{org}/mcp-servers",
        server_fields(),
    )))
    .cmd(from_body(
        update(SERVER, ONE, server_fields())
            .param(one())
            .param(rename()),
    ))
    .cmd(
        act(
            "refresh",
            Method::POST,
            "orgs/{org}/mcp-servers/{server}/refresh",
            t(
                "Read an MCP server's tools again",
                "Die Werkzeuge eines MCP-Servers neu einlesen",
                "重新读取 MCP 服务器的工具",
            ),
            vec![],
            t("Read again.", "Neu eingelesen.", "已重新读取。"),
        )
        .param(one()),
    )
    .cmd(
        Cmd::new(
            "tools",
            Method::GET,
            "orgs/{org}/mcp-servers/{server}/tools",
            t(
                "List an MCP server's tools",
                "Die Werkzeuge eines MCP-Servers auflisten",
                "列出 MCP 服务器的工具",
            ),
            View::List {
                key: "tools",
                columns: vec![
                    name(),
                    col(t("OFFERED AS", "ANGEBOTEN ALS", "对外名称"), "/exposed_name"),
                    state(),
                    id(),
                ],
                empty: t(
                    "This server offers no tools.",
                    "Dieser Server bietet keine Werkzeuge an.",
                    "此服务器不提供任何工具。",
                ),
                paged: false,
                page: None,
            },
        )
        .param(one()),
    )
    .cmd(delete(SERVER, ONE).param(one()))
}

fn prompt_fields() -> Vec<Col> {
    vec![
        name(),
        col(t("VERSION", "VERSION", "版本"), "/latest_version"),
        col(t("DESCRIPTION", "BESCHREIBUNG", "描述"), "/description"),
        col(t("CHANGED", "GEÄNDERT", "修改时间"), "/updated_at").date(),
        id(),
    ]
}

fn version_fields() -> Vec<Col> {
    vec![
        col(t("VERSION", "VERSION", "版本"), "/version"),
        col(t("LABELS", "LABELS", "标签"), "/labels"),
        col(t("NOTE", "NOTIZ", "备注"), "/note"),
        created(),
        id(),
    ]
}

pub fn prompt() -> Group {
    const ALL: &str = "orgs/{org}/projects/{project}/prompts";
    const ONE: &str = "orgs/{org}/projects/{project}/prompts/{prompt}";
    const VERSIONS: &str = "orgs/{org}/projects/{project}/prompts/{prompt}/versions";
    let one = || named("prompt", PROMPT_LOOKUP);
    Group::new(
        "prompt",
        t(
            "Work with a project's prompt library",
            "Mit der Prompt-Bibliothek eines Projekts arbeiten",
            "管理项目的提示词库",
        ),
    )
    .alias("prompts")
    .cmd(paged(PROMPT, ALL, "prompts", prompt_fields()).param(archived()))
    .cmd(show(PROMPT, ONE, prompt_fields()).param(one()))
    .cmd(
        with_body(
            create(PROMPT, ALL, prompt_fields()),
            "; --body can hold its first version",
            "; --body kann seine erste Version enthalten",
            "；--body 可包含其第一个版本",
        )
        .param(new_name())
        .param(description()),
    )
    .cmd(
        update(PROMPT, ONE, prompt_fields())
            .param(one())
            .param(description().required()),
    )
    .cmd(
        act(
            "archive",
            Method::DELETE,
            ONE,
            t("Archive a prompt", "Einen Prompt archivieren", "归档提示词"),
            prompt_fields(),
            t("Archived.", "Archiviert.", "已归档。"),
        )
        .param(one())
        .confirm(archive_question),
    )
    .cmd(
        Cmd::new(
            "versions",
            Method::GET,
            VERSIONS,
            t(
                "List a prompt's versions",
                "Die Versionen eines Prompts auflisten",
                "列出提示词的版本",
            ),
            View::List {
                key: "versions",
                columns: version_fields(),
                empty: super::words::nothing(),
                paged: true,
                page: None,
            },
        )
        .param(one()),
    )
    .cmd(from_body(
        Cmd::new(
            "publish",
            Method::POST,
            VERSIONS,
            t(
                "Add a new version to a prompt",
                "Einem Prompt eine neue Version hinzufügen",
                "为提示词添加新版本",
            ),
            super::words::item(version_fields()),
        )
        .param(one())
        .done(t("Published.", "Veröffentlicht.", "已发布。")),
    ))
}

fn dataset_fields() -> Vec<Col> {
    vec![
        name(),
        col(t("ITEMS", "EINTRÄGE", "条目数"), "/item_count").count(),
        col(t("DESCRIPTION", "BESCHREIBUNG", "描述"), "/description"),
        col(t("CHANGED", "GEÄNDERT", "修改时间"), "/updated_at").date(),
        id(),
    ]
}

pub fn dataset() -> Group {
    const ALL: &str = "orgs/{org}/projects/{project}/datasets";
    const ONE: &str = "orgs/{org}/projects/{project}/datasets/{dataset}";
    let one = || named("dataset", DATASET_LOOKUP);
    Group::new(
        "dataset",
        t(
            "Work with a project's datasets",
            "Mit den Datensätzen eines Projekts arbeiten",
            "管理项目的数据集",
        ),
    )
    .alias("datasets")
    .cmd(paged(DATASET, ALL, "datasets", dataset_fields()).param(archived()))
    .cmd(show(DATASET, ONE, dataset_fields()).param(one()))
    .cmd(
        create(DATASET, ALL, dataset_fields())
            .param(new_name())
            .param(description()),
    )
    .cmd(
        update(DATASET, ONE, dataset_fields())
            .param(one())
            .param(rename())
            .param(description()),
    )
    .cmd(
        act(
            "archive",
            Method::DELETE,
            ONE,
            t(
                "Archive a dataset",
                "Einen Datensatz archivieren",
                "归档数据集",
            ),
            dataset_fields(),
            t("Archived.", "Archiviert.", "已归档。"),
        )
        .param(one())
        .confirm(archive_question),
    )
    .cmd(
        Cmd::new(
            "items",
            Method::GET,
            "orgs/{org}/projects/{project}/datasets/{dataset}/items",
            t(
                "List a dataset's items",
                "Die Einträge eines Datensatzes auflisten",
                "列出数据集的条目",
            ),
            View::List {
                key: "items",
                columns: vec![
                    id(),
                    col(t("BYTES", "BYTES", "字节"), "/bytes").count(),
                    created(),
                ],
                empty: t(
                    "This dataset is empty.",
                    "Dieser Datensatz ist leer.",
                    "此数据集为空。",
                ),
                paged: true,
                page: Some(20),
            },
        )
        .param(one()),
    )
    .cmd(
        Cmd::new(
            "export",
            Method::GET,
            "orgs/{org}/projects/{project}/datasets/{dataset}/export",
            t(
                "Download a dataset as JSON Lines, one item per line",
                "Einen Datensatz als JSON Lines herunterladen, ein Eintrag pro Zeile",
                "将数据集下载为 JSON Lines，每行一个条目",
            ),
            View::Download,
        )
        .param(one()),
    )
}

fn eval_fields() -> Vec<Col> {
    vec![
        name(),
        state(),
        col(t("ITEMS", "EINTRÄGE", "条目数"), "/item_count").count(),
        col(t("STARTED", "GESTARTET", "开始时间"), "/started_at").time(),
        col(t("FINISHED", "BEENDET", "结束时间"), "/finished_at").time(),
        id(),
    ]
}

pub fn eval() -> Group {
    const ALL: &str = "orgs/{org}/projects/{project}/evals";
    const ONE: &str = "orgs/{org}/projects/{project}/evals/{eval}";
    Group::new(
        "eval",
        t(
            "Work with a project's evals",
            "Mit den Evals eines Projekts arbeiten",
            "管理项目的评测",
        ),
    )
    .alias("evals")
    .cmd(paged(EVAL, ALL, "evals", eval_fields()))
    .cmd(show(EVAL, ONE, eval_fields()).param(ident("eval")))
    .cmd(from_body({
        let mut cmd = create(EVAL, ALL, eval_fields());
        cmd.name = "start";
        cmd.about = t("Start an eval", "Einen Eval starten", "启动评测");
        cmd.done(t("Started.", "Gestartet.", "已启动。"))
    }))
    .cmd(
        act(
            "cancel",
            Method::POST,
            "orgs/{org}/projects/{project}/evals/{eval}/cancel",
            t("Stop a running eval", "Einen laufenden Eval anhalten", "停止运行中的评测"),
            eval_fields(),
            t("Stopping.", "Wird angehalten.", "正在停止。"),
        )
        .param(ident("eval")),
    )
    .cmd(
        Cmd::new(
            "export",
            Method::GET,
            "orgs/{org}/projects/{project}/evals/{eval}/export",
            t(
                "Download an eval's results as CSV",
                "Die Ergebnisse eines Evals als CSV herunterladen",
                "将评测结果下载为 CSV",
            ),
            View::Download,
        )
        .param(ident("eval")),
    )
}

fn source_fields() -> Vec<Col> {
    vec![
        name(),
        col(kind_head(), "/kind"),
        col(state_head(), "/status"),
        col(t("LAST EVENT", "LETZTES EREIGNIS", "最近事件"), "/last_event_at").ago(),
        id(),
    ]
}

fn source_details() -> Vec<Col> {
    let mut fields = source_fields();
    fields.push(col(
        t("SENDS TO", "SENDET AN", "上报地址"),
        "/ingest_url",
    ));
    fields.push(col(t("KEY", "SCHLÜSSEL", "密钥"), "/key"));
    fields.push(col(
        t("KEEPS CONTENT", "BEWAHRT INHALTE AUF", "保存内容"),
        "/content",
    ));
    fields.push(created());
    fields
}

fn source_options() -> Vec<Param> {
    vec![
        text(
            "content",
            "content",
            on_off(),
            t(
                "Whether to keep the content it sends",
                "Ob die gesendeten Inhalte aufbewahrt werden",
                "是否保存其发送的内容",
            ),
        )
        .bool(),
        text(
            "match-members",
            "match_members",
            on_off(),
            t(
                "Whether an event's email address counts the request for that member",
                "Ob die E-Mail-Adresse eines Ereignisses die Anfrage diesem Mitglied zurechnet",
                "是否按事件中的邮箱将请求计入对应成员",
            ),
        )
        .bool(),
        text(
            "user",
            "user_id",
            t("MEMBER", "MITGLIED", "成员"),
            t(
                "The member its requests count for",
                "Das Mitglied, dem seine Anfragen zugerechnet werden",
                "其请求计入的成员",
            ),
        )
        .lookup(USER),
        text(
            "service-account",
            "service_account_id",
            t("ACCOUNT", "KONTO", "账号"),
            t(
                "The service account its requests count for",
                "Das Dienstkonto, dem seine Anfragen zugerechnet werden",
                "其请求计入的服务账号",
            ),
        )
        .lookup(ACCOUNT_LOOKUP),
    ]
}

pub fn source() -> Group {
    const ALL: &str = "orgs/{org}/projects/{project}/sources";
    const ONE: &str = "orgs/{org}/projects/{project}/sources/{source}";
    let one = || named("source", SOURCE_LOOKUP);
    let shown = t(
        "Its key:",
        "Ihr Schlüssel:",
        "其密钥：",
    );
    Group::new(
        "source",
        t(
            "Work with the sources that report requests from outside the gateway",
            "Mit den Quellen arbeiten, die Anfragen von außerhalb des Gateways melden",
            "管理从网关之外上报请求的来源",
        ),
    )
    .alias("sources")
    .cmd(paged(SOURCE, ALL, "sources", source_fields()).param(archived()))
    .cmd(show(SOURCE, ONE, source_details()).param(one()))
    .cmd(
        Cmd::new(
            "create",
            Method::POST,
            ALL,
            t("Create a source", "Eine Quelle anlegen", "创建来源"),
            secret_view("/key", "/source", source_fields()),
        )
        .param(new_name())
        .param(
            text(
                "kind",
                "kind",
                t("KIND", "ART", "类型"),
                t(
                    "The client it reports from",
                    "Der Client, von dem sie meldet",
                    "上报所用的客户端",
                ),
            )
            .choices(&[
                "claude_code",
                "codex",
                "gemini_cli",
                "antigravity",
                "grok",
                "opentelemetry",
                "http",
                "litellm",
                "openrouter",
            ])
            .required(),
        )
        .params(source_options())
        .done(format!("{} {shown}", super::words::created_done())),
    )
    .cmd(
        update(SOURCE, ONE, source_details())
            .param(one())
            .param(rename())
            .params(source_options())
            .param(
                text(
                    "disabled",
                    "disabled",
                    on_off(),
                    t(
                        "Refuse everything it sends (true) or take it again (false)",
                        "Alles ablehnen, was sie sendet (true), oder wieder annehmen (false)",
                        "拒绝其发送的一切（true）或恢复接收（false）",
                    ),
                )
                .bool(),
            ),
    )
    .cmd(
        Cmd::new(
            "rotate",
            Method::POST,
            "orgs/{org}/projects/{project}/sources/{source}/rotate",
            t(
                "Give a source a new key",
                "Einer Quelle einen neuen Schlüssel geben",
                "为来源生成新密钥",
            ),
            secret_view("/key", "/source", source_fields()),
        )
        .param(one())
        .confirm(|target| match crate::i18n::lang() {
            crate::i18n::Lang::En => {
                format!("Replace the key of {target}? The old one stops working.")
            }
            crate::i18n::Lang::De => format!(
                "Den Schlüssel von {target} ersetzen? Der alte funktioniert dann nicht mehr."
            ),
            crate::i18n::Lang::Zh => format!("替换 {target} 的密钥？旧密钥将失效。"),
        })
        .done(t("The new key:", "Der neue Schlüssel:", "新密钥：")),
    )
    .cmd(
        act(
            "archive",
            Method::POST,
            "orgs/{org}/projects/{project}/sources/{source}/archive",
            t("Archive a source", "Eine Quelle archivieren", "归档来源"),
            source_fields(),
            t("Archived.", "Archiviert.", "已归档。"),
        )
        .param(one())
        .confirm(archive_question),
    )
}

fn link_fields() -> Vec<Col> {
    vec![
        col(t("TITLE", "TITEL", "标题"), "/title"),
        col(kind_head(), "/kind"),
        col(t("VIEWS", "AUFRUFE", "浏览次数"), "/views").count(),
        col(super::words::expires_head(), "/expires_at").date(),
        id(),
    ]
}

pub fn shared_link() -> Group {
    Group::new(
        "shared-link",
        t(
            "Work with the links that share usage with people outside",
            "Mit den Links arbeiten, die Nutzung mit Außenstehenden teilen",
            "管理向外部分享用量的链接",
        ),
    )
    .alias("shared-links")
    .cmd(list(
        LINK,
        "orgs/{org}/shared-links",
        "shared_links",
        link_fields(),
    ))
    .cmd(
        with_body(
            Cmd::new(
                "create",
                Method::POST,
                "orgs/{org}/shared-links",
                t(
                    "Create a shared link",
                    "Einen geteilten Link anlegen",
                    "创建分享链接",
                ),
                secret_view("/url", "/link", link_fields()),
            ),
            "; --body can hold every other field",
            "; --body kann jedes weitere Feld enthalten",
            "；--body 可包含其他所有字段",
        )
        .param(
            text(
                "kind",
                "kind",
                t("KIND", "ART", "类型"),
                t(
                    "What it shows: the organization's or a project's usage (analytics), one member's usage, a project's budget, or a project's summary",
                    "Was er zeigt: die Nutzung der Organisation oder eines Projekts (analytics), die Nutzung eines Mitglieds (member), das Budget eines Projekts (budget) oder die Übersicht eines Projekts (project_card)",
                    "展示的内容：组织或项目的用量（analytics）、某成员的用量（member）、项目预算（budget）或项目概览（project_card）",
                ),
            )
            .choices(&["analytics", "member", "budget", "project_card"])
            .required(),
        )
        .param(text(
            "title",
            "title",
            t("TEXT", "TEXT", "文本"),
            t("Its title", "Sein Titel", "标题"),
        ))
        .param(
            text(
                "expires-in-days",
                "expires_in_days",
                days(),
                t(
                    "Stop working after 1, 7, 30 or 90 days; by default never",
                    "Nach 1, 7, 30 oder 90 Tagen nicht mehr funktionieren; ohne Angabe nie",
                    "在 1、7、30 或 90 天后失效；默认永不失效",
                ),
            )
            .int(),
        )
        .param(
            text(
                "only-project",
                "project",
                t("PROJECT", "PROJEKT", "项目"),
                t(
                    "Only show this project",
                    "Nur dieses Projekt zeigen",
                    "仅展示此项目",
                ),
            )
            .lookup(PROJECT),
        )
        .done(t(
            "Created; the link:",
            "Angelegt; der Link:",
            "已创建；链接：",
        )),
    )
    .cmd(delete(LINK, "orgs/{org}/shared-links/{link}").param(ident("link")))
}

fn security_fields() -> Vec<Col> {
    vec![
        col(
            t("TWO-FACTOR REQUIRED", "ZWEI FAKTOREN PFLICHT", "强制两步验证"),
            "/require_2fa",
        ),
        col(t("SSO REQUIRED", "SSO PFLICHT", "强制 SSO"), "/require_sso"),
        col(
            t("ALLOWED NETWORKS", "ERLAUBTE NETZE", "允许的网络"),
            "/allowed_networks",
        ),
        col(
            t("LONGEST KEY LIFETIME (DAYS)", "LÄNGSTE SCHLÜSSELLAUFZEIT (TAGE)", "密钥最长有效期（天）"),
            "/max_key_lifetime_days",
        ),
        col("SSO".to_owned(), "/sso"),
    ]
}

pub fn security() -> Group {
    let switch = |name: &'static str, path: &'static str, about: String| {
        act(name, Method::PUT, path, about, security_fields(), saved_done()).param(
            Param::body_arg(
                "enabled",
                on_off(),
                t(
                    "Require it (true) or not (false)",
                    "Verlangen (true) oder nicht (false)",
                    "要求（true）或不要求（false）",
                ),
            )
            .bool(),
        )
    };
    Group::new(
        "security",
        t(
            "See and change an organization's security settings",
            "Die Sicherheitseinstellungen einer Organisation ansehen und ändern",
            "查看和更改组织的安全设置",
        ),
    )
    .cmd(
        Cmd::new(
            "show",
            Method::GET,
            "orgs/{org}/security",
            t(
                "Show an organization's security settings",
                "Die Sicherheitseinstellungen einer Organisation anzeigen",
                "查看组织的安全设置",
            ),
            super::words::item(security_fields()),
        )
        .alias("get"),
    )
    .cmd(switch(
        "require-2fa",
        "orgs/{org}/security/require-2fa",
        t(
            "Say whether every member needs two-factor sign-in",
            "Festlegen, ob jedes Mitglied die Zwei-Faktor-Anmeldung braucht",
            "设置是否要求所有成员使用两步验证",
        ),
    ))
    .cmd(switch(
        "require-sso",
        "orgs/{org}/security/require-sso",
        t(
            "Say whether every member has to sign in through SSO",
            "Festlegen, ob sich jedes Mitglied über SSO anmelden muss",
            "设置是否要求所有成员通过 SSO 登录",
        ),
    ))
    .cmd(
        act(
            "networks",
            Method::PUT,
            "orgs/{org}/security/allowed-networks",
            t(
                "Set the networks the organization's keys take requests from",
                "Die Netze festlegen, aus denen die Schlüssel der Organisation Anfragen annehmen",
                "设置组织密钥接受请求的网络",
            ),
            security_fields(),
            saved_done(),
        )
        .param(
            Param::body_arg(
                "allowed_networks",
                "CIDR,CIDR".to_owned(),
                t(
                    "The networks, such as 203.0.113.0/24; \"\" for every network",
                    "Die Netze, etwa 203.0.113.0/24; \"\" für jedes Netz",
                    "网络，如 203.0.113.0/24；\"\" 表示任意网络",
                ),
            )
            .many(),
        ),
    )
    .cmd(
        act(
            "key-lifetime",
            Method::PUT,
            "orgs/{org}/security/key-policy",
            t(
                "Set how long a new API key may live at most",
                "Festlegen, wie lange ein neuer API-Schlüssel höchstens gelten darf",
                "设置新 API 密钥的最长有效期",
            ),
            security_fields(),
            saved_done(),
        )
        .param(
            Param::body_arg(
                "max_key_lifetime_days",
                days(),
                t(
                    "The most days; leave out for no limit",
                    "Die Höchstzahl an Tagen; weglassen für keine Grenze",
                    "最多天数；省略表示不限",
                ),
            )
            .int()
            .optional(),
        )
        .fixed("max_key_lifetime_days", serde_json::Value::Null),
    )
}

fn scim_fields() -> Vec<Col> {
    vec![
        col(t("ON", "AN", "启用"), "/enabled"),
        col(t("ADDRESS", "ADRESSE", "地址"), "/base_url"),
        col(t("TOKEN ENDS IN", "TOKEN ENDET AUF", "令牌末四位"), "/last4"),
        col(t("PROVISIONED", "BEREITGESTELLT", "已同步人数"), "/provisioned").count(),
        used(),
        col(t("LAST ERROR", "LETZTER FEHLER", "最近错误"), "/last_error"),
    ]
}

pub fn scim() -> Group {
    Group::new(
        "scim",
        t(
            "See and set up SCIM provisioning",
            "Die SCIM-Bereitstellung ansehen und einrichten",
            "查看和设置 SCIM 同步",
        ),
    )
    .cmd(
        Cmd::new(
            "show",
            Method::GET,
            "orgs/{org}/scim",
            t(
                "Show where SCIM provisioning stands",
                "Anzeigen, wie es um die SCIM-Bereitstellung steht",
                "查看 SCIM 同步的状态",
            ),
            super::words::item(scim_fields()),
        )
        .alias("get"),
    )
    .cmd(
        Cmd::new(
            "token",
            Method::POST,
            "orgs/{org}/scim/token",
            t(
                "Create the SCIM token, or replace it",
                "Das SCIM-Token anlegen oder ersetzen",
                "创建或替换 SCIM 令牌",
            ),
            secret_view("/token", "/scim", scim_fields()),
        )
        .confirm(|_| {
            t(
                "Create a new SCIM token? One in use keeps working for a day.",
                "Ein neues SCIM-Token anlegen? Ein benutztes funktioniert noch einen Tag.",
                "创建新的 SCIM 令牌？正在使用的令牌还可继续使用一天。",
            )
        })
        .done(t("The SCIM token:", "Das SCIM-Token:", "SCIM 令牌：")),
    )
    .cmd(
        Cmd::new(
            "disable",
            Method::DELETE,
            "orgs/{org}/scim/token",
            t(
                "Turn SCIM provisioning off",
                "Die SCIM-Bereitstellung ausschalten",
                "关闭 SCIM 同步",
            ),
            View::Gone { flag: "disabled" },
        )
        .confirm(|_| {
            t(
                "Turn SCIM provisioning off? The token stops working at once.",
                "Die SCIM-Bereitstellung ausschalten? Das Token funktioniert sofort nicht mehr.",
                "关闭 SCIM 同步？令牌将立即失效。",
            )
        })
        .done(t("Turned off.", "Ausgeschaltet.", "已关闭。")),
    )
}
