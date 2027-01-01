use reqwest::Method;
use serde_json::Value;

use super::access::USER;
use super::values::{ERROR_KIND, ORG_ACTION, REQUEST_SOURCES};
use super::words::{
    Noun, capped, cost_col, filter, from, id, ident, model_head, on_off, provider_head, show, t, to,
};
use crate::resources::engine::PROJECT;
use crate::resources::render;
use crate::resources::spec::{Cmd, Col, Group, Lookup, Param, View, col};

const REQUEST: Noun = Noun {
    a: [
        "a logged request with everything Kaeso kept of it",
        "eine protokollierte Anfrage mit allem, was Kaeso davon aufbewahrt hat",
        "已记录的请求及 Kaeso 保存的全部内容",
    ],
    many: [
        "a project's logged requests, newest first",
        "die protokollierten Anfragen eines Projekts, neueste zuerst",
        "项目的请求日志，最新的在前",
    ],
};
const EVENT: Noun = Noun {
    a: ["an audit event", "ein Audit-Ereignis", "审计事件"],
    many: [
        "audit events, newest first: the organization's, or with --project a project's",
        "Audit-Ereignisse, neueste zuerst: die der Organisation oder mit --project die eines Projekts",
        "审计事件，最新的在前：默认为组织的，加 --project 为项目的",
    ],
};

fn tokens(key: &'static str) -> Col {
    let head = match key {
        "/input_tokens" => t("INPUT", "EINGABE", "输入"),
        _ => t("OUTPUT", "AUSGABE", "输出"),
    };
    col(head, key).count()
}

fn usage_filters() -> Vec<Param> {
    let only = |id: &'static str, value: String, en: &str, de: &str, zh: &str| {
        filter(id, id, value, t(en, de, zh))
    };
    vec![
        only(
            "model",
            t("MODEL", "MODELL", "模型"),
            "Only this model, as provider/model such as openai/gpt-5",
            "Nur dieses Modell, als anbieter/modell wie openai/gpt-5",
            "仅此模型，格式为 provider/model，如 openai/gpt-5",
        ),
        only(
            "provider",
            t("PROVIDER", "ANBIETER", "服务商"),
            "Only this provider, such as openai",
            "Nur dieser Anbieter, etwa openai",
            "仅此服务商，如 openai",
        ),
        only(
            "key",
            t("KEY", "SCHLÜSSEL", "密钥"),
            "Only this API key, by id",
            "Nur dieser API-Schlüssel, nach ID",
            "仅此 API 密钥（ID）",
        ),
        only(
            "member",
            t("MEMBER", "MITGLIED", "成员"),
            "Only this member, as user:ID or service_account:ID",
            "Nur dieses Mitglied, als user:ID oder service_account:ID",
            "仅此成员，格式为 user:ID 或 service_account:ID",
        ),
    ]
}

fn period(first: String) -> Vec<Param> {
    vec![
        filter("from", "from", t("DAY", "TAG", "日期"), first).day(),
        filter(
            "to",
            "to",
            t("DAY", "TAG", "日期"),
            t(
                "The last day, in the same forms; by default today",
                "Der letzte Tag, in denselben Formen; ohne Angabe heute",
                "结束日期，格式同上；默认今天",
            ),
        )
        .day(),
    ]
}

// `used` beside what is usual by now, such as `1,825 (usually 1,654)`.
fn beside_usual(used: String, usual: String) -> String {
    if used.is_empty() || usual.is_empty() {
        return used;
    }
    let word = t("usually", "üblich", "通常");
    format!("{used} ({word} {usual})")
}

fn today_count(item: &Value, key: &str) -> String {
    let at = |of: &str| {
        item.pointer(&format!("/today/{of}/{key}"))
            .and_then(Value::as_u64)
            .map(render::grouped)
            .unwrap_or_default()
    };
    beside_usual(at("so_far"), at("usual/by_now"))
}

fn overview_money(item: &Value, at: &str) -> String {
    let amount = render::money(item.pointer(at).unwrap_or(&Value::Null));
    let currency = item.get("currency").and_then(Value::as_str);
    match currency {
        Some(currency) if !amount.is_empty() => format!("{amount} {currency}"),
        _ => String::new(),
    }
}

fn today_fields() -> Vec<Col> {
    vec![
        col(t("DAY", "TAG", "日期"), "/today/day"),
        col(t("REQUESTS", "ANFRAGEN", "请求数"), "").with(|o| today_count(o, "requests")),
        col(t("ERRORS", "FEHLER", "错误数"), "").with(|o| today_count(o, "errors")),
        col(t("COST", "KOSTEN", "费用"), "").with(|o| {
            beside_usual(
                overview_money(o, "/today/so_far/cost"),
                overview_money(o, "/today/usual/by_now/cost"),
            )
        }),
        col(t("THIS MONTH", "DIESER MONAT", "本月"), "").with(|o| overview_money(o, "/month/cost")),
        col(t("MONTH'S END", "MONATSENDE", "月底"), "")
            .with(|o| overview_money(o, "/month/projected_cost")),
        col(t("BUDGET", "BUDGET", "预算"), "").with(|o| {
            o.pointer("/month/budget")
                .map_or_else(String::new, |budget| overview_money(budget, "/amount"))
        }),
        col(t("TO SEE TO", "ZU ERLEDIGEN", "待处理"), "/needs/total").count(),
    ]
}

fn split_group(item: &Value) -> String {
    match item.get("key").and_then(Value::as_str) {
        None => t("all others", "alle anderen", "其他"),
        Some(_) => group(item),
    }
}

fn split_columns() -> Vec<Col> {
    vec![
        col(t("GROUP", "GRUPPE", "分组"), "").with(split_group),
        col(t("REQUESTS", "ANFRAGEN", "请求数"), "/sum/requests").count(),
        col(t("CHANGE", "ÄNDERUNG", "变化"), "/change/requests").count(),
        col(t("ERRORS", "FEHLER", "错误数"), "/sum/errors").count(),
        tokens("/sum/input_tokens"),
        tokens("/sum/output_tokens"),
        col(t("COST", "KOSTEN", "费用"), "").with(|g| overview_money(g, "/sum/cost")),
        col(t("CHANGE", "ÄNDERUNG", "变化"), "").with(|g| overview_money(g, "/change/cost")),
    ]
}

pub fn usage() -> Group {
    let rows = || {
        vec![
            col(t("GROUP", "GRUPPE", "分组"), "").with(group),
            col(t("REQUESTS", "ANFRAGEN", "请求数"), "/requests").count(),
            col(t("ERRORS", "FEHLER", "错误数"), "/errors").count(),
            tokens("/input_tokens"),
            tokens("/output_tokens"),
            cost_col(),
        ]
    };
    Group::new(
        "usage",
        t(
            "See usage and cost",
            "Nutzung und Kosten ansehen",
            "查看用量与费用",
        ),
    )
    .cmd(
        Cmd::new(
            "show",
            Method::GET,
            "orgs/{org}/usage",
            t(
                "Show usage and cost, for the organization or with --project for a project",
                "Nutzung und Kosten anzeigen, für die Organisation oder mit --project für ein Projekt",
                "查看用量与费用：默认针对组织，加 --project 针对项目",
            ),
            View::List {
                key: "usage",
                columns: rows(),
                empty: t(
                    "There is no usage in this period.",
                    "In diesem Zeitraum gibt es keine Nutzung.",
                    "此期间没有用量。",
                ),
                paged: false,
                page: None,
            },
        )
        .alt("project", "orgs/{org}/projects/{project}/usage")
        .params(period(t(
                "The first day, as 2026-01-31, today or yesterday in the instance's time zone; by default 30 days ago",
                "Der erste Tag, als 2026-01-31, today oder yesterday in der Zeitzone der Instanz; ohne Angabe vor 30 Tagen",
                "起始日期（按实例时区），如 2026-01-31、today 或 yesterday；默认 30 天前",
            )))
        .param(
            filter(
                "by",
                "group_by",
                t("GROUP", "GRUPPE", "分组"),
                t(
                    "What a row is; by default day",
                    "Was eine Zeile ist; ohne Angabe day",
                    "每行代表什么；默认 day",
                ),
            )
            .choices(&[
                "day", "week", "month", "model", "provider", "key", "member", "route",
                "billed_to", "source", "project",
            ]),
        )
        .params(usage_filters()),
    )
    .cmd(
        Cmd::new(
            "today",
            Method::GET,
            "orgs/{org}/overview",
            t(
                "Show today beside a usual day, and the month's cost",
                "Heute neben einem üblichen Tag anzeigen, und die Kosten des Monats",
                "查看今天与平常一天的对比，以及本月费用",
            ),
            View::Item {
                at: "",
                fields: today_fields(),
            },
        )
        .alt("project", "orgs/{org}/projects/{project}/overview"),
    )
    .cmd(
        Cmd::new(
            "split",
            Method::GET,
            "orgs/{org}/usage/split",
            t(
                "Show the largest groups of a period, and how they changed since the one before",
                "Die größten Gruppen eines Zeitraums anzeigen, und ihre Änderung zum Zeitraum davor",
                "查看一段时间内最大的分组，以及相对上一时段的变化",
            ),
            View::List {
                key: "usage",
                columns: split_columns(),
                empty: t(
                    "There is no usage in this period.",
                    "In diesem Zeitraum gibt es keine Nutzung.",
                    "此期间没有用量。",
                ),
                paged: false,
                page: None,
            },
        )
        .alt("project", "orgs/{org}/projects/{project}/usage/split")
        .params(period(t(
            "The first day, as 2026-01-31, today or yesterday in the instance's time zone; by default 29 days before the last",
            "Der erste Tag, als 2026-01-31, today oder yesterday in der Zeitzone der Instanz; ohne Angabe 29 Tage vor dem letzten",
            "起始日期（按实例时区），如 2026-01-31、today 或 yesterday；默认为结束日期前 29 天",
        )))
        .param(
            filter(
                "by",
                "by",
                t("GROUP", "GRUPPE", "分组"),
                t(
                    "What usage is split by",
                    "Wonach die Nutzung geteilt wird",
                    "按什么拆分用量",
                ),
            )
            .choices(&[
                "model", "provider", "key", "member", "route", "billed_to", "source", "project", "client", "repository", "branch", "alias", "error_kind",
            ])
            .required(),
        )
        .param(
            filter(
                "step",
                "step",
                t("STEP", "SCHRITT", "步长"),
                t(
                    "How long a step in the JSON output is, and how far back the period before lies; by default day",
                    "Wie lang ein Schritt in der JSON-Ausgabe ist, und wie weit der Zeitraum davor zurückliegt; ohne Angabe day",
                    "JSON 输出中每一步的时长，以及上一时段往前推多久；默认 day",
                ),
            )
            .choices(&["hour", "day", "week", "month"]),
        )
        .param(
            filter(
                "top",
                "top",
                t("NUMBER", "ANZAHL", "数量"),
                t(
                    "How many groups are listed, 1 to 500; by default 7",
                    "Wie viele Gruppen aufgeführt werden, 1 bis 500; ohne Angabe 7",
                    "列出的分组数，1 到 500；默认 7",
                ),
            )
            .int(),
        )
        .param(
            filter(
                "top-by",
                "top_by",
                t("MEASURE", "MASS", "指标"),
                t(
                    "What makes a group large; by default requests",
                    "Was eine Gruppe groß macht; ohne Angabe requests",
                    "按什么判断分组大小；默认 requests",
                ),
            )
            .choices(&["requests", "tokens", "errors", "cost"]),
        )
        .params(usage_filters()),
    )
    .cmd(
        Cmd::new(
            "timeline",
            Method::GET,
            "orgs/{org}/usage/timeline",
            t(
                "Show usage per minute or hour, with how long requests took",
                "Nutzung pro Minute oder Stunde anzeigen, mit der Dauer der Anfragen",
                "按分钟或小时查看用量及请求耗时",
            ),
            View::List {
                key: "timeline",
                columns: vec![
                    col(t("START", "BEGINN", "开始"), "/start").time(),
                    col(t("GROUP", "GRUPPE", "分组"), "/key"),
                    col(t("REQUESTS", "ANFRAGEN", "请求数"), "/requests").count(),
                    col(t("ERRORS", "FEHLER", "错误数"), "/errors").count(),
                    col("P50".to_owned(), "/duration_p50_ms").fmt(crate::resources::spec::Fmt::Ms),
                    col("P95".to_owned(), "/duration_p95_ms").fmt(crate::resources::spec::Fmt::Ms),
                    cost_col(),
                ],
                empty: t(
                    "There is no usage in this period.",
                    "In diesem Zeitraum gibt es keine Nutzung.",
                    "此期间没有用量。",
                ),
                paged: false,
                page: None,
            },
        )
        .alt("project", "orgs/{org}/projects/{project}/usage/timeline")
        .param(filter(
            "from",
            "from",
            t("TIME", "ZEIT", "时间"),
            t(
                "The start, as RFC 3339 or a day such as 2026-01-31; by default 24 hours before --to",
                "Der Beginn, als RFC 3339 oder Tag wie 2026-01-31; ohne Angabe 24 Stunden vor --to",
                "开始时间，RFC 3339 格式或日期（如 2026-01-31）；默认为 --to 之前 24 小时",
            ),
        ).time())
        .param(filter(
            "to",
            "to",
            t("TIME", "ZEIT", "时间"),
            t(
                "The end, as RFC 3339 or a day; by default now",
                "Das Ende, als RFC 3339 oder Tag; ohne Angabe jetzt",
                "结束时间，RFC 3339 格式或日期；默认现在",
            ),
        ).time())
        .param(
            filter(
                "step",
                "step",
                t("STEP", "SCHRITT", "步长"),
                t(
                    "How long a row covers",
                    "Wie viel Zeit eine Zeile abdeckt",
                    "每行覆盖的时长",
                ),
            )
            .choices(&["minute", "hour"]),
        )
        .param(
            filter(
                "by",
                "group_by",
                t("GROUP", "GRUPPE", "分组"),
                t(
                    "Split every step by this",
                    "Jeden Schritt danach aufteilen",
                    "按此维度拆分每个步长",
                ),
            )
            .choices(&["model", "provider", "key", "member", "route", "error_kind"]),
        )
        .param(
            filter(
                "failed",
                "failed",
                on_off(),
                t(
                    "Only failed (true) or successful (false) requests",
                    "Nur fehlgeschlagene (true) oder erfolgreiche (false) Anfragen",
                    "仅失败（true）或成功（false）的请求",
                ),
            )
            .bool(),
        )
        .params(usage_filters()),
    )
}

fn when(item: &Value) -> String {
    let at = if item.get("started_at").is_some() {
        "/started_at"
    } else {
        "/at"
    };
    render::cell(&col(String::new(), at).time(), item)
}

fn sender(item: &Value) -> String {
    let field = |key: &str| item.get(key).and_then(Value::as_str);
    field("principal_id_name")
        .or_else(|| field("principal_id"))
        .unwrap_or_default()
        .to_owned()
}

fn request_tokens(item: &Value) -> String {
    let count = |key: &str| {
        item.pointer(key)
            .and_then(Value::as_u64)
            .map(render::grouped)
    };
    match (count("/usage/input_tokens"), count("/usage/output_tokens")) {
        (Some(input), Some(output)) => format!("{input} → {output}"),
        _ => String::new(),
    }
}

fn request_cost(item: &Value) -> String {
    if item.get("cost_known").and_then(Value::as_bool) == Some(false) {
        return String::new();
    }
    super::words::cost(item)
}

fn request_columns() -> Vec<Col> {
    vec![
        col(t("TIME", "ZEIT", "时间"), "").with(when),
        col(t("STATUS", "STATUS", "状态"), "/status"),
        col(model_head(), "/model"),
        col(provider_head(), "/provider"),
        col(t("TOOK", "DAUER", "耗时"), "/duration_ms").fmt(crate::resources::spec::Fmt::Ms),
        col(t("TOKENS", "TOKEN", "TOKEN"), "").with(request_tokens),
        col(t("COST", "KOSTEN", "费用"), "").with(request_cost),
        id(),
    ]
}

fn request_fields() -> Vec<Col> {
    let mut fields = request_columns();
    fields.extend([
        col(
            t("ASKED FOR", "ANGEFRAGT", "请求的模型"),
            "/requested_model",
        ),
        col(t("ALIAS", "ALIAS", "别名"), "/alias"),
        col(t("ENDPOINT", "ENDPUNKT", "端点"), "/endpoint"),
        col(t("STREAMED", "GESTREAMT", "流式"), "/stream"),
        col(t("FIRST OUTPUT", "ERSTE AUSGABE", "首次输出"), "/ttfb_ms")
            .fmt(crate::resources::spec::Fmt::Ms),
        col(t("KEY", "SCHLÜSSEL", "密钥"), "/key_id"),
        col(t("SENT BY", "GESENDET VON", "发送者"), "").with(sender),
        col(t("CLIENT", "CLIENT", "客户端"), "/client"),
        col(t("TAGS", "TAGS", "标签"), "/tags"),
        col(t("ERROR", "FEHLER", "错误"), "/error_kind"),
        col(
            t("ERROR MESSAGE", "FEHLERMELDUNG", "错误信息"),
            "/error_message",
        ),
    ]);
    fields
}

fn request_filters() -> Vec<Param> {
    let only =
        |id: &'static str, field: &'static str, value: String, en: &str, de: &str, zh: &str| {
            filter(id, field, value, t(en, de, zh))
        };
    let word = || t("TEXT", "TEXT", "文本");
    vec![
        from(),
        to(),
        only(
            "status",
            "status",
            "CODE".to_owned(),
            "Only this HTTP status, such as 429",
            "Nur dieser HTTP-Status, etwa 429",
            "仅此 HTTP 状态码，如 429",
        )
        .int(),
        only(
            "failed",
            "failed",
            on_off(),
            "Only failed (true) or successful (false) requests",
            "Nur fehlgeschlagene (true) oder erfolgreiche (false) Anfragen",
            "仅失败（true）或成功（false）的请求",
        )
        .bool(),
        only(
            "model",
            "model",
            t("MODEL", "MODELL", "模型"),
            "Only this provider model id, such as gpt-5",
            "Nur diese Modell-ID des Anbieters, etwa gpt-5",
            "仅此服务商模型 ID，如 gpt-5",
        ),
        only(
            "provider",
            "provider",
            t("PROVIDER", "ANBIETER", "服务商"),
            "Only this provider, such as openai",
            "Nur dieser Anbieter, etwa openai",
            "仅此服务商，如 openai",
        ),
        only(
            "requested-model",
            "requested_model",
            t("MODEL", "MODELL", "模型"),
            "Only requests that named this model or alias, as the app sent it",
            "Nur Anfragen, die dieses Modell oder diesen Alias nannten, wie die App es sandte",
            "仅列出请求中指定了此模型或别名的请求（按应用发送的原样）",
        ),
        only(
            "alias",
            "alias",
            t("ALIAS", "ALIAS", "别名"),
            "Only requests to this alias",
            "Nur Anfragen an diesen Alias",
            "仅发往此别名的请求",
        ),
        only(
            "key",
            "key",
            t("KEY", "SCHLÜSSEL", "密钥"),
            "Only this API key's requests, by name or id",
            "Nur die Anfragen dieses API-Schlüssels, nach Name oder ID",
            "仅此 API 密钥的请求（名称或 ID）",
        )
        .lookup(super::access::KEY_LOOKUP),
        only(
            "user",
            "user",
            t("MEMBER", "MITGLIED", "成员"),
            "Only this member's requests",
            "Nur die Anfragen dieses Mitglieds",
            "仅此成员的请求",
        )
        .lookup(super::access::USER),
        only(
            "service-account",
            "service_account",
            t("ACCOUNT", "KONTO", "账户"),
            "Only this service account's requests",
            "Nur die Anfragen dieses Dienstkontos",
            "仅此服务账号的请求",
        )
        .lookup(super::access::ACCOUNT_LOOKUP),
        only(
            "error-kind",
            "error_kind",
            t("KIND", "ART", "类型"),
            &format!("Only this kind of error, such as {ERROR_KIND}"),
            &format!("Nur diese Fehlerart, etwa {ERROR_KIND}"),
            &format!("仅此错误类型，如 {ERROR_KIND}"),
        ),
        only(
            "error-message",
            "error_message",
            word(),
            "Only requests whose error message contains this text",
            "Nur Anfragen, deren Fehlermeldung diesen Text enthält",
            "仅错误信息包含此文本的请求",
        ),
        only(
            "endpoint",
            "endpoint",
            t("ENDPOINT", "ENDPUNKT", "端点"),
            "Only requests to this endpoint, as the log names it",
            "Nur Anfragen an diesen Endpunkt, wie das Protokoll ihn nennt",
            "仅发往此端点的请求（按日志中的名称）",
        ),
        only(
            "stream",
            "stream",
            on_off(),
            "Only streamed (true) or complete (false) requests",
            "Nur gestreamte (true) oder vollständige (false) Anfragen",
            "仅流式（true）或非流式（false）请求",
        )
        .bool(),
        only(
            "source",
            "source",
            t("SOURCE", "QUELLE", "来源"),
            &format!(
                "Only requests from this source, such as {} or {}",
                REQUEST_SOURCES[0], REQUEST_SOURCES[1]
            ),
            &format!(
                "Nur Anfragen aus dieser Quelle, etwa {} oder {}",
                REQUEST_SOURCES[0], REQUEST_SOURCES[1]
            ),
            &format!(
                "仅来自此来源的请求，如 {} 或 {}",
                REQUEST_SOURCES[0], REQUEST_SOURCES[1]
            ),
        ),
        only(
            "tag",
            "tag",
            "TAG".to_owned(),
            "Only requests the app tagged with this tag",
            "Nur Anfragen, die die App mit diesem Tag versehen hat",
            "仅应用标记了此标签的请求",
        ),
        only(
            "client",
            "client",
            t("APP", "APP", "应用"),
            "Only requests from this client app",
            "Nur Anfragen von dieser Client-App",
            "仅来自此客户端应用的请求",
        ),
        only(
            "client-session",
            "client_session",
            "ID".to_owned(),
            "Only the requests of this session of a client app",
            "Nur die Anfragen dieser Sitzung einer Client-App",
            "仅客户端应用此会话的请求",
        ),
        only(
            "min-duration-ms",
            "min_duration_ms",
            "MS".to_owned(),
            "Only requests that took at least this many milliseconds",
            "Nur Anfragen, die mindestens so viele Millisekunden dauerten",
            "仅耗时不少于此毫秒数的请求",
        )
        .int(),
        only(
            "min-cost",
            "min_cost",
            t("AMOUNT", "BETRAG", "金额"),
            "Only requests that cost at least this much",
            "Nur Anfragen, die mindestens so viel kosteten",
            "仅费用不低于此金额的请求",
        ),
        only(
            "fell-back",
            "fell_back",
            on_off(),
            "Only requests where an alias route fell back (true) or didn't (false)",
            "Nur Anfragen, bei denen eine Alias-Route auswich (true) oder nicht (false)",
            "仅别名路由发生回退（true）或未回退（false）的请求",
        )
        .bool(),
        only(
            "response-cache",
            "response_cache",
            t("RESULT", "ERGEBNIS", "结果"),
            "Only requests the response cache answered, sent on or passed by",
            "Nur Anfragen, die der Antwort-Cache beantwortete, weitergab oder ausließ",
            "仅响应缓存命中、未命中或绕过的请求",
        )
        .choices(&["hit", "miss", "bypass"]),
        only(
            "guardrail-action",
            "guardrail_action",
            t("ACTION", "AKTION", "动作"),
            "Only requests a guardrail allowed, blocked or rewrote",
            "Nur Anfragen, die ein Guardrail erlaubte, blockierte oder umschrieb",
            "仅防护规则放行、拦截或改写的请求",
        ),
        only(
            "prompt",
            "prompt",
            "PROMPT".to_owned(),
            "Only requests filled in from this prompt of the library",
            "Nur Anfragen, die aus diesem Prompt der Bibliothek gefüllt wurden",
            "仅使用提示词库中此提示词的请求",
        ),
        only(
            "eval",
            "eval",
            "ID".to_owned(),
            "Only the requests of this eval run",
            "Nur die Anfragen dieses Eval-Laufs",
            "仅此评测运行的请求",
        ),
    ]
}

pub fn request() -> Group {
    const ALL: &str = "orgs/{org}/projects/{project}/logs";
    Group::new(
        "request",
        t(
            "See the requests a project's apps sent, as the request log has them",
            "Die Anfragen ansehen, die die Apps eines Projekts sandten, wie das Anfrageprotokoll sie hat",
            "查看项目应用发送的请求（请求日志）",
        ),
    )
    .alias("requests")
    .cmd(capped(REQUEST, ALL, "requests", request_columns(), Some(20)).params(request_filters()))
    .cmd(
        show(
            REQUEST,
            "orgs/{org}/projects/{project}/logs/{log}",
            request_fields(),
        )
        .param(ident("log"))
        .names("", "principal_id", USER),
    )
    .cmd(
        Cmd::new(
            "follow",
            Method::GET,
            "orgs/{org}/projects/{project}/logs/running",
            t(
                "Watch a project's requests as they start and end, until you press Ctrl+C",
                "Die Anfragen eines Projekts beim Starten und Enden beobachten, bis Sie Strg+C drücken",
                "实时观察项目请求的开始与结束，按 Ctrl+C 停止",
            ),
            View::Follow,
        )
        .alias("tail")
        .params(
            request_filters()
                .into_iter()
                .filter(|p| !matches!(p.id, "from" | "to"))
                .collect(),
        ),
    )
    .cmd(
        Cmd::new(
            "export",
            Method::GET,
            "orgs/{org}/projects/{project}/logs/export",
            t(
                "Download a project's logged requests as NDJSON, one request per line",
                "Die protokollierten Anfragen eines Projekts als NDJSON herunterladen, eine Anfrage pro Zeile",
                "将项目的请求日志下载为 NDJSON，每行一个请求",
            ),
            View::Download,
        )
        .params(request_filters()),
    )
    .cmd(
        Cmd::new(
            "errors",
            Method::GET,
            "orgs/{org}/projects/{project}/logs/errors",
            t(
                "Group a project's failed requests by what went wrong",
                "Die fehlgeschlagenen Anfragen eines Projekts nach Ursache gruppieren",
                "按错误原因汇总项目的失败请求",
            ),
            View::List {
                key: "errors",
                columns: vec![
                    col(t("COUNT", "ANZAHL", "次数"), "/count").count(),
                    col(t("ERROR", "FEHLER", "错误"), "/error_kind"),
                    col(t("STATUS", "STATUS", "状态"), "/status"),
                    col(provider_head(), "/provider"),
                    col(t("LAST", "ZULETZT", "最近"), "/last_at").ago(),
                    col(t("EXAMPLE", "BEISPIEL", "示例"), "/request_id"),
                ],
                empty: t(
                    "No request failed in this period.",
                    "In diesem Zeitraum ist keine Anfrage fehlgeschlagen.",
                    "此期间没有失败的请求。",
                ),
                paged: false,
                page: None,
            },
        )
        .params(vec![from(), to()]),
    )
}

fn group(item: &Value) -> String {
    ["/name", "/key"]
        .iter()
        .filter_map(|key| item.pointer(key).and_then(Value::as_str))
        // `/` is provider/model of requests that never reached a model.
        .find(|text| !text.is_empty() && *text != "/")
        .unwrap_or_default()
        .to_owned()
}

fn actor(item: &Value) -> String {
    let field = |key: &str| {
        item.pointer(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
    };
    for key in [
        "/actor/agent/name",
        "/actor/id_name",
        "/actor/id",
        "/actor/kind",
    ] {
        if !field(key).is_empty() {
            return field(key).to_owned();
        }
    }
    String::new()
}

fn target(item: &Value) -> String {
    let field = |key: &str| item.get(key).and_then(Value::as_str).unwrap_or_default();
    format!("{} {}", field("target_kind"), field("target_id"))
        .trim()
        .to_owned()
}

pub fn event_columns() -> Vec<Col> {
    vec![
        col(t("TIME", "ZEIT", "时间"), "").with(when),
        col(t("ACTION", "AKTION", "操作"), "/action"),
        col(t("BY", "VON", "操作者"), "").with(actor),
        col(t("ON", "AN", "对象"), "").with(target),
        id(),
    ]
}

fn event_fields() -> Vec<Col> {
    let mut fields = event_columns();
    fields.extend([
        col(t("ADDRESS", "ADRESSE", "地址"), "/ip"),
        col(t("REQUEST", "ANFRAGE", "请求"), "/request_id"),
        col(t("BEFORE", "VORHER", "变更前"), "/before"),
        col(t("AFTER", "NACHHER", "变更后"), "/after"),
    ]);
    fields
}

// Who an audit event may name as its actor: a user, an API key or a Platform API key.
pub const ACTOR_IDS: &str = "usr_|key_|opk_";

fn event_filters() -> Vec<Param> {
    let only =
        |id: &'static str, field: &'static str, value: String, en: &str, de: &str, zh: &str| {
            filter(id, field, value, t(en, de, zh))
        };
    vec![
        only(
            "actor",
            "actor",
            t("ACTOR", "AKTEUR", "操作者"),
            "Only what this member did, by email, name or id, or this key, by id",
            "Nur was dieses Mitglied tat, nach E-Mail, Name oder ID, oder dieser Schlüssel, nach ID",
            "仅此成员（邮箱、姓名或 ID）或此密钥（ID）的操作",
        )
        .lookup(Lookup {
            prefix: ACTOR_IDS,
            ..USER
        }),
        only(
            "action",
            "action",
            t("ACTION", "AKTION", "操作"),
            &format!("Only this action, such as {ORG_ACTION}"),
            &format!("Nur diese Aktion, etwa {ORG_ACTION}"),
            &format!("仅此操作，如 {ORG_ACTION}"),
        ),
        only(
            "target",
            "target",
            "ID".to_owned(),
            "Only what happened to this thing, by id",
            "Nur was mit dieser Sache geschah, nach ID",
            "仅针对此对象的事件（ID）",
        ),
        only(
            "by-agents",
            "by_agents",
            on_off(),
            "With true, only what agents did",
            "Mit true nur, was Agenten taten",
            "设为 true 时仅列出智能体的操作",
        )
        .bool(),
        from(),
        to(),
    ]
}

pub fn audit() -> Group {
    Group::new(
        "audit",
        t(
            "See who changed what",
            "Ansehen, wer was geändert hat",
            "查看谁更改了什么",
        ),
    )
    .cmd(
        capped(EVENT, "orgs/{org}/audit-log", "events", event_columns(), Some(20))
            .alt("project", "orgs/{org}/projects/{project}/audit-log")
            .params(event_filters())
            .names("/actor", "id", USER),
    )
    .cmd(
        show(EVENT, "orgs/{org}/audit-log/{event}", event_fields())
            .param(ident("event"))
            .names("/actor", "id", USER),
    )
    .cmd(
        Cmd::new(
            "export",
            Method::GET,
            "orgs/{org}/audit-log/export",
            t(
                "Download an organization's audit events as NDJSON, one event per line",
                "Die Audit-Ereignisse einer Organisation als NDJSON herunterladen, ein Ereignis pro Zeile",
                "将组织的审计事件下载为 NDJSON，每行一个事件",
            ),
            View::Download,
        )
        .params(event_filters())
        .param(
            filter(
                "in-project",
                "project",
                t("PROJECT", "PROJEKT", "项目"),
                t(
                    "Only events in this project",
                    "Nur Ereignisse in diesem Projekt",
                    "仅此项目中的事件",
                ),
            )
            .lookup(PROJECT),
        ),
    )
}
