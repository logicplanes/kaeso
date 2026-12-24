use maud::{DOCTYPE, Html, html};

use std::borrow::Cow;

use crate::assets;
use crate::glow::Glow;
use crate::locale::Locale;
use crate::style::{self, class};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Instance {
    pub name: String,
    pub url: String,
}

impl Instance {
    pub fn new(public_url: &str) -> Instance {
        let name = public_url
            .split_once("://")
            .map_or(public_url, |(_, rest)| rest)
            .trim_end_matches('/')
            .to_owned();
        Instance {
            name,
            url: public_url.to_owned(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reason {
    Request,
    Security,
    Org,
    Alert,
    Notice,
}

impl Reason {
    fn band(self) -> assets::Image {
        match self {
            Reason::Request => assets::BAND_REQUEST,
            Reason::Security => assets::BAND_SECURITY,
            Reason::Org => assets::BAND_ORG,
            Reason::Alert => assets::BAND_ALERT,
            Reason::Notice => assets::BAND_NOTICE,
        }
    }

    fn kind(self, lang: Locale) -> Option<&'static str> {
        Some(match (lang, self) {
            (_, Reason::Request | Reason::Notice) => return None,
            (Locale::En, Reason::Security) => "Security",
            (Locale::En, Reason::Org) => "Organization",
            (Locale::En, Reason::Alert) => "Alert",
            (Locale::De, Reason::Security) => "Sicherheit",
            (Locale::De, Reason::Org) => "Organisation",
            (Locale::De, Reason::Alert) => "Warnung",
            (Locale::ZhCn, Reason::Security) => "安全",
            (Locale::ZhCn, Reason::Org) => "组织",
            (Locale::ZhCn, Reason::Alert) => "提醒",
        })
    }

    fn tail(self, lang: Locale) -> &'static str {
        match (lang, self) {
            (_, Reason::Request | Reason::Notice) => match lang {
                Locale::ZhCn => "。",
                Locale::En | Locale::De => ".",
            },
            (Locale::En, Reason::Security) => "; security notices are always sent.",
            (Locale::En, Reason::Org) => "; organization notices are always sent.",
            (Locale::En, Reason::Alert) => {
                "; turn alerts off in your account's notification settings."
            }
            (Locale::De, Reason::Security) => "; Sicherheitshinweise werden immer gesendet.",
            (Locale::De, Reason::Org) => "; Hinweise zu Organisationen werden immer gesendet.",
            (Locale::De, Reason::Alert) => {
                "; Warnungen schalten Sie in den Benachrichtigungseinstellungen Ihres Kontos ab."
            }
            (Locale::ZhCn, Reason::Security) => "；安全通知始终会发送。",
            (Locale::ZhCn, Reason::Org) => "；组织通知始终会发送。",
            (Locale::ZhCn, Reason::Alert) => "；可在账户的通知设置中关闭提醒。",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Label {
    Organization,
    Project,
    AppliesTo,
    Budget,
    Used,
    Resets,
    Provider,
    Key,
    Account,
    UsedBy,
    Answer,
    FirstRefused,
    LastRefused,
    LastUsed,
    SignedOut,
    Model,
    InputPrice,
    OutputPrice,
    CacheReadPrice,
    CacheWritePrice,
    CacheWriteHourPrice,
    Version,
    Running,
    Installs,
    Expires,
    TopModels,
    ShutsDown,
    Replacement,
    RequestsThisWeek,
    Line,
    Before,
    After,
    Session,
    LastHour,
    Usually,
}

impl Label {
    pub(crate) fn text(self, lang: Locale) -> &'static str {
        match (lang, self) {
            (Locale::En, Label::Organization) => "Organization",
            (Locale::En, Label::Project) => "Project",
            (Locale::En, Label::AppliesTo) => "Applies to",
            (Locale::En, Label::Budget) => "Budget",
            (Locale::En, Label::Used) => "Used",
            (Locale::En, Label::Resets) => "Resets",
            (Locale::En, Label::Provider) => "Provider",
            (Locale::En, Label::Key) => "Key",
            (Locale::En, Label::Account) => "Account",
            (Locale::En, Label::UsedBy) => "Used by",
            (Locale::En, Label::Answer) => "Provider's answer",
            (Locale::En, Label::FirstRefused) => "First refused",
            (Locale::En, Label::LastRefused) => "Last refused",
            (Locale::En, Label::LastUsed) => "Last used",
            (Locale::En, Label::SignedOut) => "Signed out",
            (Locale::En, Label::Model) => "Model",
            (Locale::En, Label::InputPrice) => "Input price",
            (Locale::En, Label::OutputPrice) => "Output price",
            (Locale::En, Label::CacheReadPrice) => "Cache read price",
            (Locale::En, Label::CacheWritePrice) => "Cache write price",
            (Locale::En, Label::CacheWriteHourPrice) => "Cache write price (1 hour)",
            (Locale::En, Label::Version) => "Version",
            (Locale::En, Label::Running) => "Running now",
            (Locale::En, Label::Installs) => "Installs",
            (Locale::En, Label::Expires) => "Expires",
            (Locale::En, Label::TopModels) => "Top models",
            (Locale::En, Label::ShutsDown) => "Shuts down",
            (Locale::En, Label::Replacement) => "Replacement",
            (Locale::En, Label::RequestsThisWeek) => "Requests in the last 7 days",
            (Locale::En, Label::Line) => "Line",
            (Locale::En, Label::Before) => "Before",
            (Locale::En, Label::After) => "Now",
            (Locale::En, Label::Session) => "Session",
            (Locale::En, Label::LastHour) => "Last hour",
            (Locale::En, Label::Usually) => "Usually in this hour",
            (Locale::De, Label::Organization) => "Organisation",
            (Locale::De, Label::Project) => "Projekt",
            (Locale::De, Label::AppliesTo) => "Gilt für",
            (Locale::De, Label::Budget) => "Budget",
            (Locale::De, Label::Used) => "Verbraucht",
            (Locale::De, Label::Resets) => "Zurückgesetzt",
            (Locale::De, Label::Provider) => "Anbieter",
            (Locale::De, Label::Key) => "Schlüssel",
            (Locale::De, Label::Account) => "Konto",
            (Locale::De, Label::UsedBy) => "Verwendet von",
            (Locale::De, Label::Answer) => "Antwort des Anbieters",
            (Locale::De, Label::FirstRefused) => "Erste Ablehnung",
            (Locale::De, Label::LastRefused) => "Letzte Ablehnung",
            (Locale::De, Label::LastUsed) => "Zuletzt verwendet",
            (Locale::De, Label::SignedOut) => "Abgemeldet",
            (Locale::De, Label::Model) => "Modell",
            (Locale::De, Label::InputPrice) => "Eingabepreis",
            (Locale::De, Label::OutputPrice) => "Ausgabepreis",
            (Locale::De, Label::CacheReadPrice) => "Preis für Cache-Lesen",
            (Locale::De, Label::CacheWritePrice) => "Preis für Cache-Schreiben",
            (Locale::De, Label::CacheWriteHourPrice) => "Preis für Cache-Schreiben (1 Stunde)",
            (Locale::De, Label::Version) => "Version",
            (Locale::De, Label::Running) => "Läuft jetzt",
            (Locale::De, Label::Installs) => "Installation",
            (Locale::De, Label::Expires) => "Läuft ab",
            (Locale::De, Label::TopModels) => "Meistgenutzte Modelle",
            (Locale::De, Label::ShutsDown) => "Abschaltung",
            (Locale::De, Label::Replacement) => "Nachfolger",
            (Locale::De, Label::RequestsThisWeek) => "Anfragen der letzten 7 Tage",
            (Locale::De, Label::Line) => "Linie",
            (Locale::De, Label::Before) => "Vorher",
            (Locale::De, Label::After) => "Jetzt",
            (Locale::De, Label::Session) => "Sitzung",
            (Locale::De, Label::LastHour) => "Letzte Stunde",
            (Locale::De, Label::Usually) => "Sonst in dieser Stunde",
            (Locale::ZhCn, Label::Organization) => "组织",
            (Locale::ZhCn, Label::Project) => "项目",
            (Locale::ZhCn, Label::AppliesTo) => "适用于",
            (Locale::ZhCn, Label::Budget) => "预算",
            (Locale::ZhCn, Label::Used) => "已用",
            (Locale::ZhCn, Label::Resets) => "重置时间",
            (Locale::ZhCn, Label::Provider) => "服务商",
            (Locale::ZhCn, Label::Key) => "密钥",
            (Locale::ZhCn, Label::Account) => "账户",
            (Locale::ZhCn, Label::UsedBy) => "使用方",
            (Locale::ZhCn, Label::Answer) => "服务商的回复",
            (Locale::ZhCn, Label::FirstRefused) => "首次拒绝",
            (Locale::ZhCn, Label::LastRefused) => "最近拒绝",
            (Locale::ZhCn, Label::LastUsed) => "最近使用",
            (Locale::ZhCn, Label::SignedOut) => "退出登录时间",
            (Locale::ZhCn, Label::Model) => "模型",
            (Locale::ZhCn, Label::InputPrice) => "输入价格",
            (Locale::ZhCn, Label::OutputPrice) => "输出价格",
            (Locale::ZhCn, Label::CacheReadPrice) => "缓存读取价格",
            (Locale::ZhCn, Label::CacheWritePrice) => "缓存写入价格",
            (Locale::ZhCn, Label::CacheWriteHourPrice) => "缓存写入价格（1 小时）",
            (Locale::ZhCn, Label::Version) => "版本",
            (Locale::ZhCn, Label::Running) => "当前版本",
            (Locale::ZhCn, Label::Installs) => "安装方式",
            (Locale::ZhCn, Label::Expires) => "过期时间",
            (Locale::ZhCn, Label::TopModels) => "常用模型",
            (Locale::ZhCn, Label::ShutsDown) => "停用日期",
            (Locale::ZhCn, Label::Replacement) => "替代模型",
            (Locale::ZhCn, Label::RequestsThisWeek) => "最近 7 天的请求",
            (Locale::ZhCn, Label::Line) => "系列",
            (Locale::ZhCn, Label::Before) => "之前",
            (Locale::ZhCn, Label::After) => "现在",
            (Locale::ZhCn, Label::Session) => "会话",
            (Locale::ZhCn, Label::LastHour) => "过去一小时",
            (Locale::ZhCn, Label::Usually) => "这个时段通常",
        }
    }

    pub(crate) fn of(self, lang: Locale, value: impl Into<String>) -> Detail {
        Detail {
            label: self.text(lang),
            value: value.into(),
            chips: Vec::new(),
        }
    }
}

pub(crate) fn never(lang: Locale) -> &'static str {
    match lang {
        Locale::En => "never",
        Locale::De => "nie",
        Locale::ZhCn => "从不",
    }
}

fn footer(lang: Locale) -> (&'static str, &'static str) {
    match lang {
        Locale::En => ("Sent by Kaeso at ", ""),
        Locale::De => ("Gesendet von Kaeso unter ", ""),
        Locale::ZhCn => ("此邮件由 ", " 上的 Kaeso 发送"),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cover {
    Release,
    Glow(Glow),
    Welcome,
    Summary,
    Costs,
    Apps,
}

impl Cover {
    pub(crate) fn image(self) -> assets::Image {
        match self {
            Cover::Release => assets::COVER_RELEASE,
            Cover::Glow(glow) => {
                crate::glow::cover_jpeg(glow).map_or(assets::COVER_RELEASE, |jpeg| assets::Image {
                    jpeg: Cow::Owned(jpeg),
                    ..assets::COVER_RELEASE
                })
            }
            Cover::Welcome => assets::COVER_WELCOME,
            Cover::Summary => assets::COVER_SUMMARY,
            Cover::Costs => assets::COVER_COSTS,
            Cover::Apps => assets::COVER_APPS,
        }
    }

    pub(crate) fn alt(self, lang: Locale) -> Cow<'static, str> {
        Cow::Borrowed(match (lang, self) {
            (Locale::En, Cover::Release) => "The Kaeso wordmark on black, lit by a blue glow",
            (Locale::En, Cover::Welcome) => "The Kaeso wordmark on black, lit by a green glow",
            (Locale::En, Cover::Summary) => "The Kaeso wordmark on black, lit by a violet glow",
            (Locale::En, Cover::Costs) => "The Kaeso wordmark on black, lit by an orange glow",
            (Locale::En, Cover::Apps) => "The Kaeso wordmark on black, lit by a cyan glow",
            (Locale::De, Cover::Release) => {
                "Der Kaeso-Schriftzug auf Schwarz, von einem blauen Leuchten erhellt"
            }
            (Locale::De, Cover::Welcome) => {
                "Der Kaeso-Schriftzug auf Schwarz, von einem grünen Leuchten erhellt"
            }
            (Locale::De, Cover::Summary) => {
                "Der Kaeso-Schriftzug auf Schwarz, von einem violetten Leuchten erhellt"
            }
            (Locale::De, Cover::Costs) => {
                "Der Kaeso-Schriftzug auf Schwarz, von einem orangen Leuchten erhellt"
            }
            (Locale::De, Cover::Apps) => {
                "Der Kaeso-Schriftzug auf Schwarz, von einem türkisen Leuchten erhellt"
            }
            (Locale::ZhCn, Cover::Release) => "黑色背景上的 Kaeso 字标，被蓝色光晕照亮",
            (Locale::ZhCn, Cover::Welcome) => "黑色背景上的 Kaeso 字标，被绿色光晕照亮",
            (Locale::ZhCn, Cover::Summary) => "黑色背景上的 Kaeso 字标，被紫色光晕照亮",
            (Locale::ZhCn, Cover::Costs) => "黑色背景上的 Kaeso 字标，被橙色光晕照亮",
            (Locale::ZhCn, Cover::Apps) => "黑色背景上的 Kaeso 字标，被青色光晕照亮",
            (_, Cover::Glow(glow)) => return Cow::Owned(glow_alt(lang, glow)),
        })
    }
}

const GLOW_COLOURS: [[&str; 12]; 3] = [
    [
        "a green",
        "a blue",
        "an orange",
        "a violet",
        "a cyan",
        "a coral",
        "a teal",
        "an amber",
        "a magenta",
        "an indigo",
        "a red-orange",
        "a pink",
    ],
    [
        "grünen",
        "blauen",
        "orangen",
        "violetten",
        "türkisen",
        "korallenroten",
        "blaugrünen",
        "bernsteinfarbenen",
        "magentafarbenen",
        "indigoblauen",
        "rotorangen",
        "rosafarbenen",
    ],
    [
        "绿色",
        "蓝色",
        "橙色",
        "紫色",
        "青色",
        "珊瑚色",
        "蓝绿色",
        "琥珀色",
        "品红色",
        "靛蓝色",
        "橙红色",
        "粉色",
    ],
];

fn glow_alt(lang: Locale, glow: Glow) -> String {
    let light = usize::from(glow.palette) % 12;
    let colour = |l: usize| {
        GLOW_COLOURS
            .get(l)
            .and_then(|c| c.get(light))
            .copied()
            .unwrap_or_default()
    };
    match lang {
        Locale::En => format!("The Kaeso wordmark on black, lit by {} glow", colour(0)),
        Locale::De => format!(
            "Der Kaeso-Schriftzug auf Schwarz, von einem {} Leuchten erhellt",
            colour(1)
        ),
        Locale::ZhCn => format!("黑色背景上的 Kaeso 字标，被{}光晕照亮", colour(2)),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Action {
    pub label: &'static str,
    pub url: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Link {
    pub label: &'static str,
    pub url: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Detail {
    pub label: &'static str,
    pub value: String,
    pub chips: Vec<String>,
}

impl Detail {
    pub(crate) fn chips(mut self, chips: Vec<String>) -> Detail {
        self.chips = chips;
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Stat {
    pub label: &'static str,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Meter {
    pub label: &'static str,
    pub value: String,
    pub percent: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Row {
    pub cells: Vec<String>,
    pub text: String,
    pub heading: bool,
    pub share: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Table {
    pub head: Vec<&'static str>,
    pub rows: Vec<Row>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct List {
    pub label: Option<&'static str>,
    pub items: Vec<String>,
    pub groups: Vec<Group>,
    pub more: Option<String>,
    pub lang: Option<Locale>,
}

impl List {
    fn is_empty(&self) -> bool {
        self.items.is_empty() && self.groups.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Group {
    pub title: String,
    pub items: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Footnote {
    pub because: String,
    pub links: Vec<Link>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Content {
    pub heading: String,
    pub eyebrow: Option<String>,
    pub sentence: Option<String>,
    pub preheader: Option<String>,
    pub cover: Option<Cover>,
    pub stats: Vec<Stat>,
    pub meter: Option<Meter>,
    pub details: Vec<Detail>,
    pub table: Option<Table>,
    pub list: List,
    pub action: Option<Action>,
    pub link: Option<Link>,
    pub note: Option<String>,
    pub footnote: Option<Footnote>,
    pub reason: Reason,
    pub lang: Locale,
}

impl Content {
    pub(crate) fn new(lang: Locale, heading: impl Into<String>, reason: Reason) -> Content {
        Content {
            heading: heading.into(),
            eyebrow: None,
            sentence: None,
            preheader: None,
            cover: None,
            stats: Vec::new(),
            meter: None,
            details: Vec::new(),
            table: None,
            list: List::default(),
            action: None,
            link: None,
            note: None,
            footnote: None,
            reason,
            lang,
        }
    }

    pub(crate) fn cover(mut self, cover: Cover) -> Content {
        self.cover = Some(cover);
        self
    }

    pub(crate) fn stats(mut self, stats: Vec<Stat>) -> Content {
        self.stats = stats;
        self
    }

    pub(crate) fn meter(mut self, meter: Meter) -> Content {
        self.meter = Some(meter);
        self
    }

    pub(crate) fn details(mut self, details: Vec<Detail>) -> Content {
        self.details = details;
        self
    }

    pub(crate) fn table(mut self, table: Option<Table>) -> Content {
        self.table = table;
        self
    }

    pub(crate) fn list(mut self, list: List) -> Content {
        self.list = list;
        self
    }

    pub(crate) fn footnote(mut self, footnote: Footnote) -> Content {
        self.footnote = Some(footnote);
        self
    }

    pub(crate) fn sentence(mut self, s: impl Into<String>) -> Content {
        self.sentence = Some(s.into());
        self
    }

    pub(crate) fn action(mut self, label: &'static str, url: &str) -> Content {
        self.action = Some(Action {
            label,
            url: url.to_owned(),
        });
        self
    }

    pub(crate) fn link(mut self, link: Option<Link>) -> Content {
        self.link = link;
        self
    }

    pub(crate) fn eyebrow(mut self, eyebrow: Option<String>) -> Content {
        self.eyebrow = eyebrow;
        self
    }

    pub(crate) fn preheader(mut self, s: impl Into<String>) -> Content {
        self.preheader = Some(s.into());
        self
    }

    pub(crate) fn note(mut self, s: impl Into<String>) -> Content {
        self.note = Some(s.into());
        self
    }

    pub(crate) fn images(&self) -> Vec<assets::Image> {
        match self.cover {
            Some(cover) => vec![cover.image()],
            None => vec![self.reason.band()],
        }
    }

    fn preview(&self) -> &str {
        self.preheader
            .as_deref()
            .or(self.sentence.as_deref())
            .or(self.note.as_deref())
            .unwrap_or(&self.heading)
    }
}

pub(crate) fn text(content: &Content, instance: &Instance) -> String {
    let mut out = format!("{}\n\n", content.heading);
    if let Some(e) = &content.eyebrow {
        out.push_str(e);
        out.push_str("\n\n");
    }
    if let Some(s) = &content.sentence {
        out.push_str(s);
        out.push_str("\n\n");
    }
    let colon = match content.lang {
        Locale::ZhCn => "：",
        Locale::En | Locale::De => ":",
    };
    let mut block = |lines: Vec<String>| {
        if !lines.is_empty() {
            out.push_str(&lines.join("\n"));
            out.push_str("\n\n");
        }
    };
    block(
        content
            .stats
            .iter()
            .map(|s| format!("{}{colon} {}", s.label, s.value))
            .collect(),
    );
    block(
        content
            .details
            .iter()
            .map(|d| format!("{}{colon} {}", d.label, d.value))
            .collect(),
    );
    if let Some(t) = &content.table {
        block(
            t.rows
                .iter()
                .map(|r| {
                    if r.heading {
                        r.text.clone()
                    } else {
                        format!("- {}", r.text)
                    }
                })
                .collect(),
        );
    }
    let list = &content.list;
    if !list.is_empty() {
        block(
            list.label
                .map(str::to_owned)
                .into_iter()
                .chain(list.items.iter().map(|i| format!("- {i}")))
                .chain(list.groups.iter().flat_map(|g| {
                    std::iter::once(g.title.clone()).chain(g.items.iter().map(|i| format!("- {i}")))
                }))
                .chain(list.more.clone())
                .collect(),
        );
    }
    if let Some(a) = &content.action {
        block(vec![format!("{}{colon}", a.label), a.url.clone()]);
    }
    if let Some(l) = &content.link {
        block(vec![format!("{}{colon}", l.label), l.url.clone()]);
    }
    if let Some(n) = &content.note {
        block(vec![n.clone()]);
    }
    let (before, after) = footer(content.lang);
    out.push_str(&format!(
        "-- \n{before}{}{after}{}\n",
        instance.name,
        content.reason.tail(content.lang)
    ));
    if let Some(f) = &content.footnote {
        out.push_str(&f.because);
        out.push('\n');
        for link in &f.links {
            out.push_str(&format!("{}{colon} {}\n", link.label, link.url));
        }
    }
    out
}

pub(crate) fn html(subject: &str, content: &Content, instance: &Instance) -> String {
    let page: Html = html! {
        (DOCTYPE)
        (as_is(format!(r#"<html lang="{}" xmlns="http://www.w3.org/1999/xhtml" xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office">"#, content.lang.tag())))
        head {
            meta charset="utf-8";
            meta name="viewport" content="width=device-width, initial-scale=1";
            meta name="x-apple-disable-message-reformatting";
            meta name="format-detection" content="telephone=no, date=no, address=no, email=no, url=no";
            meta name="color-scheme" content="light dark";
            meta name="supported-color-schemes" content="light dark";
            title { (subject) }
            (as_is(style::OUTLOOK_HEAD))
            style { (as_is(style::STYLESHEET)) }
        }
        body.(class::BG) style=(style::CANVAS_STYLE) {
            div style=(style::PREHEADER) aria-hidden="true" {
                (content.preview())
                (as_is(PREVIEW_FILL))
            }
            div.(class::BG) role="article" aria-roledescription="email" aria-label=(subject) lang=(content.lang.tag()) style=(style::CANVAS_STYLE) {
                table.(class::BG) role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0" bgcolor=(style::CANVAS) style=(style::CANVAS_STYLE) {
                    tr { td.k-gutter align="center" style="padding:16px 16px 32px 16px;" {
                        (as_is(OUTLOOK_COLUMN_OPEN))
                        div style=(style::COLUMN) {
                            @match content.cover {
                                Some(c) => (cover(c, content.lang)),
                                None => (band(content.reason)),
                            }
                            table.(class::RULE) role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0" {
                                tr { td align="left" style="padding:32px 0 32px 0;" {
                                    table role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0" {
                                        (body(content))
                                    }
                                } }
                                @if let Some(n) = &content.note {
                                    tr { td align="left" style="padding:0 0 32px 0;" {
                                        table role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0" style="border-collapse:separate;" {
                                            tr { td.(class::PANEL) bgcolor=(style::PANEL) style=(style::NOTE_STRIP) {
                                                p.(class::TERTIARY) style=(style::NOTE) { (n) }
                                            } }
                                        }
                                    } }
                                }
                            }
                            table.(class::RULE) role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0" {
                                tr { td align="left" style=(style::FOOTER_CELL) {
                                    (sender(content, instance))
                                } }
                            }
                        }
                        (as_is(OUTLOOK_COLUMN_CLOSE))
                    } }
                }
            }
        }
        (as_is("</html>"))
    };
    page.into_string()
}

// Markup of our own, not to be escaped again: whatever it holds from elsewhere must be escaped already.
fn as_is(markup: impl Into<String>) -> Html {
    Html::from_already_escaped(markup.into())
}

fn body(content: &Content) -> Html {
    let list = &content.list;
    html! {
        @let kind = content.reason.kind(content.lang).filter(|_| content.cover.is_none());
        @if kind.is_some() || content.eyebrow.is_some() {
            tr { td style="padding:0 0 16px 0;" {
                p style="margin:0;" {
                    @if let Some(k) = kind {
                        span.(class::CHIP) style=(style::KIND) { (k) }
                        @if content.eyebrow.is_some() { (as_is("&nbsp;&nbsp;")) }
                    }
                    @if let Some(e) = &content.eyebrow {
                        span.(class::PANEL).(class::TERTIARY) style=(style::EYEBROW) { (e) }
                    }
                }
            } }
        }
        tr { td {
            h1.(class::TEXT).k-h1 style=(style::HEADING) { (unbroken_compounds(&content.heading, Size::Heading)) }
        } }
        @if let Some(s) = &content.sentence {
            tr { td style="padding:12px 0 0 0;" {
                p.(class::SECONDARY) style=(style::LEAD) { (unbroken_compounds(s, Size::Lead)) }
            } }
        }
        @if !content.stats.is_empty() {
            tr { td style="padding:32px 0 0 0;" { (stats(&content.stats)) } }
        }
        @if let Some(m) = &content.meter {
            tr { td style="padding:32px 0 0 0;" { (meter(m)) } }
        }
        @if !content.details.is_empty() {
            tr { td style={ "padding:" (if content.stats.is_empty() && content.meter.is_none() { "24px" } else { "8px" }) " 0 0 0;" } { (details(&content.details)) } }
        }
        @if let Some(t) = &content.table {
            tr { td style="padding:32px 0 0 0;" { (table(t)) } }
        }
        @if !list.is_empty() {
            tr { td style="padding:32px 0 0 0;" { (items(list)) } }
        }
        @if content.action.is_some() || content.link.is_some() {
            tr { td style="padding:32px 0 0 0;" {
                @if let Some(a) = &content.action { (button(a)) }
                @if let Some(l) = &content.link {
                    @if content.action.is_some() { (as_is(BUTTON_GAP)) }
                    (as_is(vml(&l.url, l.label, false)))
                    (as_is("<!--[if !mso]><!-->"))
                    a.(class::TEXT).(class::RULE).(class::PANEL).k-second.k-next[content.action.is_some()] href=(l.url) target="_blank" style={ (style::SECOND) (if content.action.is_some() { "margin:8px 0 0 0;" } else { "" }) } { (l.label) }
                    (as_is("<!--<![endif]-->"))
                }
            } }
        }
    }
}

// Browsers may break a line after any hyphen, which splits names such as ci-deploy or two-factor.
// A compound that fits a 320px screen at the text's size stays on one line; longer ones may break.
fn unbroken_compounds(text: &str, size: Size) -> Html {
    html! {
        @for (i, word) in text.split(' ').enumerate() {
            @if i > 0 { " " }
            @if is_compound(word) && size.fits(word) {
                span style=(style::UNBROKEN) { (word) }
            } @else {
                (word)
            }
        }
    }
}

#[derive(Clone, Copy)]
enum Size {
    Heading,
    Lead,
}

impl Size {
    fn fits(self, word: &str) -> bool {
        let ems: f32 = word
            .chars()
            .map(|c| match c {
                '-' | '.' | ',' | ':' | ';' => 0.4,
                c if c.is_uppercase() || is_wide(c) => 1.0,
                c if c.is_ascii_digit() => 0.65,
                _ => 0.6,
            })
            .sum();
        let px = match self {
            Size::Heading => 24.0,
            Size::Lead => 16.0,
        };
        ems * px <= 256.0
    }
}

fn is_compound(word: &str) -> bool {
    let chars: Vec<char> = word.chars().collect();
    chars
        .windows(3)
        .any(|w| matches!(w, [a, '-', b] if a.is_alphanumeric() && b.is_alphanumeric()))
}

fn band(reason: Reason) -> Html {
    let image = reason.band();
    html! {
        img src={ "cid:" (image.cid) } width=(image.width) height=(image.height) alt="Kaeso" class="k-cover" style=(style::COVER);
    }
}

fn sender(content: &Content, instance: &Instance) -> Html {
    html! {
        p.(class::TERTIARY) style=(style::FOOTER) {
            (footer(content.lang).0)
            a href=(instance.url) style=(style::FOOTER_LINK) { (instance.name) }
            (footer(content.lang).1)
            (content.reason.tail(content.lang))
        }
        @if let Some(f) = &content.footnote {
            p.(class::TERTIARY) style=(style::FOOTNOTE) {
                (f.because)
                @for (i, link) in f.links.iter().enumerate() {
                    @if i == 0 { br; } @else { " · " }
                    a href=(link.url) style=(style::FOOTNOTE_LINK) { (link.label) }
                }
            }
        }
    }
}

fn cover(cover: Cover, lang: Locale) -> Html {
    let image = cover.image();
    html! {
        img src={ "cid:" (image.cid) } width=(image.width) height=(image.height) alt=(cover.alt(lang)) class="k-cover" style=(style::COVER);
    }
}

fn stats(stats: &[Stat]) -> Html {
    html! {
        table role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0" style="table-layout:fixed;border-collapse:separate;" {
            tr {
                @for (i, s) in stats.iter().enumerate() {
                    @if i > 0 { td.k-gap width="8" height="8" style="display:block;height:8px;font-size:0;line-height:0;" { (as_is("&nbsp;")) } }
                    td.(class::RULE).k-tile valign="top" style=(style::TILE) {
                        p.(class::TERTIARY) style=(style::STAT_LABEL) { (s.label) }
                        p.(class::TEXT).k-stat-value style=(style::STAT_VALUE) { (s.value) }
                    }
                }
            }
        }
    }
}

fn meter(m: &Meter) -> Html {
    let used = m.percent.min(100);
    html! {
        table role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0" style="border-collapse:separate;" {
            tr { td.(class::RULE) style=(style::PANEL_STYLE) {
                table role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0" {
                    tr {
                        td align="left" valign="bottom" { p.(class::TEXT).k-stat-value style=(style::STAT_VALUE) { (m.value) } }
                        td align="right" valign="bottom" style="padding:0 0 4px 16px;" { p.(class::TERTIARY) style=(style::STAT_LABEL) { (m.label) } }
                    }
                }
                table role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0" {
                    tr { td style="padding:12px 0 0 0;" { (bar_of(used, "8")) } }
                }
            } }
        }
    }
}

fn bar_of(percent: u32, height: &str) -> Html {
    let used = percent.min(100);
    let size = format!("height:{height}px;line-height:{height}px;");
    html! {
        table.(class::TRACK) role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0" bgcolor=(style::TRACK) style=(style::METER_TRACK) {
            tr {
                @if used > 0 {
                    td.(class::FILL) width={ (used) "%" } bgcolor=(style::INK) style={ (style::METER_FILL) (size) } { (as_is("&nbsp;")) }
                }
                @if used < 100 {
                    td width={ (100 - used) "%" } style={ (style::METER_REST) (size) } { (as_is("&nbsp;")) }
                }
            }
        }
    }
}

fn details(details: &[Detail]) -> Html {
    html! {
        table role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0" style="border-collapse:separate;" {
            tr { td.(class::RULE) style=(style::DETAILS) {
                table.(class::RULE) role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0" {
                    @for (i, d) in details.iter().enumerate() {
                        tr {
                            td.(class::TERTIARY).k-dt width="104" style={ (style::DETAIL_LABEL) (if i == 0 { "" } else { style::RULE_TOP }) } { (d.label) }
                            @if d.chips.is_empty() {
                                td.(class::TEXT) style={ (style::DETAIL_VALUE) (if i == 0 { "" } else { style::RULE_TOP }) } { (d.value) }
                            } @else {
                                td.(class::TEXT) style={ (style::DETAIL_VALUE) "padding-top:8px;padding-bottom:0;" (if i == 0 { "" } else { style::RULE_TOP }) } {
                                    @for c in &d.chips {
                                        span.(class::TEXT).(class::PANEL) style=(style::CHIP) { (c) }
                                        " "
                                    }
                                }
                            }
                        }
                    }
                }
            } }
        }
    }
}

fn table(t: &Table) -> Html {
    let bars = t.rows.iter().any(|r| r.share.is_some());
    let columns = t.head.len() + usize::from(bars);
    let last = t.head.len();
    html! {
        (frame(html! {
            table.(class::RULE) role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0" {
                tr {
                    @for (i, h) in t.head.iter().enumerate() {
                        @if i == 0 {
                            td.(class::PANEL).(class::TERTIARY) align="left" bgcolor=(style::PANEL) style={ (style::TABLE_HEAD) "padding-left:20px;border-radius:" (if last == 1 { "11px 11px 0 0;padding-right:20px;" } else { "11px 0 0 0;" }) } { (h) }
                            @if bars { td.(class::PANEL).k-bar width="120" bgcolor=(style::PANEL) style={ "display:none;" (style::TABLE_HEAD) } { (as_is("&nbsp;")) } }
                        } @else {
                            td.(class::PANEL).(class::TERTIARY) align="right" bgcolor=(style::PANEL) style={ (style::TABLE_HEAD) "text-align:right;padding-right:" (if i + 1 == last { "20px;border-radius:0 11px 0 0;" } else { "0;" }) } { (h) }
                        }
                    }
                }
                @for (n, row) in t.rows.iter().enumerate() {
                    @if row.heading {
                        tr { td.(class::TERTIARY) colspan=(columns) style={ (style::TABLE_GROUP) (style::RULE_TOP) } { (row.cells.concat()) } }
                    } @else {
                        @let after_group = n > 0 && t.rows.get(n - 1).is_some_and(|r| r.heading);
                        tr {
                        @for (i, cell) in row.cells.iter().enumerate() {
                            @if i == 0 {
                                td.(class::TEXT) style={ (style::TABLE_CELL) (if after_group { "" } else { style::RULE_TOP }) } { (cell) }
                                @if bars {
                                    td.(class::RULE).k-bar width="120" valign="middle" style={ "display:none;" (style::TABLE_BAR) (if after_group { "" } else { style::RULE_TOP }) } {
                                        @if let Some(share) = row.share { (bar_of(share, "6")) }
                                    }
                                }
                            } @else {
                                td.(class::TEXT) align="right" style={ (style::TABLE_NUMBER) "padding-right:" (if i + 1 == last { "20px;" } else { "0;" }) (if after_group { "" } else { style::RULE_TOP }) } { (cell) }
                            }
                        }
                        }
                    }
                }
            }
        }))
    }
}

fn frame(inner: Html) -> Html {
    html! {
        table role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0" style="border-collapse:separate;" {
            tr { td.(class::RULE) style=(style::FRAME) { (inner) } }
        }
    }
}

fn items(list: &List) -> Html {
    let mut first = list.label.is_none();
    let mut top = || {
        let rule = if first { "" } else { style::RULE_TOP };
        first = false;
        rule
    };
    html! {
        (frame(html! {
            table.(class::RULE) role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0" {
                @if let Some(label) = list.label {
                    tr { td.(class::PANEL).(class::TERTIARY) bgcolor=(style::PANEL) style={ (style::TABLE_HEAD) "padding-left:20px;padding-right:20px;border-radius:11px 11px 0 0;" } {
                        h2.(class::TERTIARY) style=(style::LIST_HEAD) { (label) }
                    } }
                }
                @for item in &list.items {
                    tr { td.(class::SECONDARY) lang=[list.lang.map(Locale::tag)] style={ (style::LIST_ITEM) (top()) } { (item) } }
                }
                @for group in &list.groups {
                    tr { td.(class::TERTIARY) style={ (style::LIST_GROUP) (top()) } { (group.title) } }
                    @for item in &group.items {
                        tr { td.(class::SECONDARY) style={ (style::LIST_ITEM) "padding-top:0;" } { (item) } }
                    }
                }
                @if let Some(more) = &list.more {
                    tr { td.(class::TERTIARY) style={ (style::LIST_MORE) (top()) } { (more) } }
                }
            }
        }))
    }
}

fn button(action: &Action) -> Html {
    html! {
        (as_is(vml(&action.url, action.label, true)))
        (as_is("<!--[if !mso]><!-->"))
        a.(class::BUTTON) href=(action.url) target="_blank" style=(style::BUTTON) { (action.label) }
        (as_is("<!--<![endif]-->"))
    }
}

fn vml(url: &str, label: &str, filled: bool) -> String {
    let width = vml_width(label);
    let href = escape(url);
    let label = escape(label);
    let (paint, color) = if filled {
        (
            format!(r#"stroke="f" fillcolor="{}""#, style::INK),
            style::ON_INK,
        )
    } else {
        (
            format!(
                r#"strokecolor="{}" strokeweight="1px" fillcolor="{}""#,
                style::RULE,
                style::CANVAS
            ),
            style::INK,
        )
    };
    format!(
        r#"<!--[if mso]><v:roundrect xmlns:v="urn:schemas-microsoft-com:vml" xmlns:w="urn:schemas-microsoft-com:office:word" href="{href}" style="height:48px;v-text-anchor:middle;width:{width}px;" arcsize="50%" {paint}><w:anchorlock/><center style="color:{color};font-family:'Segoe UI',Arial,sans-serif;font-size:15px;font-weight:600;">{label}</center></v:roundrect><![endif]-->"#
    )
}

fn vml_width(label: &str) -> usize {
    label
        .chars()
        .map(|c| if is_wide(c) { 16 } else { 9 })
        .sum::<usize>()
        + 48
}

fn is_wide(c: char) -> bool {
    matches!(c, '\u{2e80}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ff60}' | '\u{20000}'..='\u{3134f}')
}

fn escape(s: &str) -> String {
    html! { (s) }.into_string()
}

const BUTTON_GAP: &str = "<!--[if mso]>&nbsp;&nbsp;&nbsp;<![endif]-->";

const OUTLOOK_COLUMN_OPEN: &str = r#"<!--[if mso]><table role="presentation" width="560" cellpadding="0" cellspacing="0" border="0" align="center"><tr><td><![endif]-->"#;
const OUTLOOK_COLUMN_CLOSE: &str = "<!--[if mso]></td></tr></table><![endif]-->";

const PREVIEW_FILL: &str = "&#8199;&#65279;&#847;&#8199;&#65279;&#847;&#8199;&#65279;&#847;&#8199;&#65279;&#847;&#8199;&#65279;&#847;&#8199;&#65279;&#847;&#8199;&#65279;&#847;&#8199;&#65279;&#847;&#8199;&#65279;&#847;&#8199;&#65279;&#847;&#8199;&#65279;&#847;&#8199;&#65279;&#847;&#8199;&#65279;&#847;&#8199;&#65279;&#847;&#8199;&#65279;&#847;&#8199;&#65279;&#847;&#8199;&#65279;&#847;&#8199;&#65279;&#847;&#8199;&#65279;&#847;&#8199;&#65279;&#847;&#8199;&#65279;&#847;&#8199;&#65279;&#847;&#8199;&#65279;&#847;&#8199;&#65279;&#847;&#8199;&#65279;&#847;&#8199;&#65279;&#847;&#8199;&#65279;&#847;&#8199;&#65279;&#847;&#8199;&#65279;&#847;&#8199;&#65279;&#847;";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_instance_is_named_by_its_host() {
        let i = Instance::new("https://kaeso.example.com/");
        assert_eq!(i.name, "kaeso.example.com");
        assert_eq!(
            Instance::new("http://localhost:3000/").name,
            "localhost:3000"
        );
    }

    #[test]
    fn the_vml_button_escapes_what_it_embeds() {
        let b = button(&Action {
            label: "Sign in",
            url: "https://kaeso.example.com/a?x=1&y=\"2\"".to_owned(),
        })
        .into_string();
        assert!(b.contains("href=\"https://kaeso.example.com/a?x=1&amp;y=&quot;2&quot;\""));
        assert!(!b.contains("y=\"2\""));
    }

    fn page(content: &Content) -> String {
        html(
            "Subject",
            content,
            &Instance::new("https://kaeso.example.com/"),
        )
    }

    #[test]
    fn a_cover_replaces_the_wordmark_and_says_what_it_shows() {
        for lang in Locale::ALL {
            for cover in [
                Cover::Release,
                Cover::Glow(Glow {
                    seed: 2_516_674_756,
                    palette: 11,
                }),
                Cover::Welcome,
                Cover::Summary,
                Cover::Costs,
                Cover::Apps,
            ] {
                let content = Content::new(lang, "Heading", Reason::Notice).cover(cover);
                let html = page(&content);
                let image = cover.image();
                assert!(html.contains(&format!(
                    r#"<img src="cid:{}" width="560" height="240" alt="{}""#,
                    image.cid,
                    cover.alt(lang)
                )));
                assert!(!html.contains("cid:band-"));
                assert!(cover.alt(lang).contains("Kaeso"));
                assert_eq!(content.images(), vec![image.clone()]);
                assert!(html.find(image.cid) < html.find("<h1"));
            }
        }
    }

    #[test]
    fn a_releases_own_cover_is_its_glow_in_the_release_covers_place_named_by_its_light() {
        let glow = |seed, palette| Cover::Glow(Glow { seed, palette });
        let own = glow(2_516_674_756, 11).image();
        assert_eq!(own.cid, assets::COVER_RELEASE.cid);
        assert_eq!(
            (own.width, own.height),
            (assets::COVER_RELEASE.width, assets::COVER_RELEASE.height)
        );
        assert_ne!(own.jpeg, assets::COVER_RELEASE.jpeg);
        for lang in Locale::ALL {
            for (fixed, light) in [
                (Cover::Welcome, 0),
                (Cover::Release, 1),
                (Cover::Costs, 2),
                (Cover::Summary, 3),
                (Cover::Apps, 4),
            ] {
                assert_eq!(
                    glow(1, light).alt(lang),
                    fixed.alt(lang),
                    "{lang:?} {light}"
                );
            }
            let all: std::collections::HashSet<_> = (0..12).map(|l| glow(1, l).alt(lang)).collect();
            assert_eq!(all.len(), 12, "{lang:?}: every light has its own words");
        }
        assert_eq!(
            glow(1, 11).alt(Locale::En),
            "The Kaeso wordmark on black, lit by a pink glow"
        );
        assert_eq!(
            glow(1, 9).alt(Locale::De),
            "Der Kaeso-Schriftzug auf Schwarz, von einem indigoblauen Leuchten erhellt"
        );
        assert_eq!(
            glow(1, 7).alt(Locale::ZhCn),
            "黑色背景上的 Kaeso 字标，被琥珀色光晕照亮"
        );
    }

    #[test]
    fn without_a_cover_a_band_with_the_wordmark_heads_the_email() {
        let content = Content::new(Locale::En, "Heading", Reason::Security);
        let html = page(&content);
        assert!(
            html.contains(
                r#"<img src="cid:band-security@kaeso" width="560" height="96" alt="Kaeso""#
            )
        );
        assert!(!html.contains("cid:cover-"));
        assert_eq!(content.images(), vec![assets::BAND_SECURITY]);
    }

    #[test]
    fn short_compounds_stay_on_one_line() {
        let content = Content::new(
            Locale::En,
            "Your key ci-deploy and Zwei-Faktor-Authentifizierung",
            Reason::Notice,
        )
        .sentence("claude-opus-latest moved to claude-opus-5-5.");
        let html = page(&content);
        for kept in ["ci-deploy", "claude-opus-latest", "claude-opus-5-5."] {
            assert!(
                html.contains(&format!(
                    r#"<span style="white-space:nowrap;">{kept}</span>"#
                )),
                "{kept}"
            );
        }
        assert!(html.contains(" Zwei-Faktor-Authentifizierung</h1>"));
        assert!(!html.contains(r#"nowrap;">Your"#));
        assert!(Size::Heading.fits("claude-opus-latest"));
        assert!(!Size::Heading.fits("PRODUCTION-EU-WEST-1"));
        assert!(Size::Lead.fits("production-eu-west-1"));
        assert_eq!(
            text(&content, &Instance::new("https://kaeso.example.com/"))
                .lines()
                .next(),
            Some("Your key ci-deploy and Zwei-Faktor-Authentifizierung")
        );
    }

    #[test]
    fn stats_tables_and_lists_render_in_html_and_text() {
        let content = Content::new(Locale::En, "Heading", Reason::Notice)
            .stats(vec![Stat {
                label: "Requests",
                value: "12,480".to_owned(),
            }])
            .table(Some(Table {
                head: vec!["Project", "Cost"],
                rows: vec![
                    Row {
                        cells: vec!["Acme".to_owned()],
                        text: "Acme".to_owned(),
                        heading: true,
                        share: None,
                    },
                    Row {
                        cells: vec!["Checkout".to_owned(), "$30.10".to_owned()],
                        text: "Checkout: $30.10".to_owned(),
                        heading: false,
                        share: Some(100),
                    },
                ],
            }))
            .list(List {
                label: Some("What changed"),
                items: vec!["Faster streams".to_owned()],
                groups: vec![Group {
                    title: "Acme / Checkout".to_owned(),
                    items: vec!["Content logging is off".to_owned()],
                }],
                more: Some("And 3 more changes.".to_owned()),
                lang: Some(Locale::En),
            })
            .link(Some(Link {
                label: "Read the release notes",
                url: "https://example.com/notes".to_owned(),
            }));
        let html = page(&content);
        for needle in [
            ">12,480</p>",
            ">Requests</p>",
            ">Project</td>",
            r#"align="right" style="#,
            ">$30.10</td>",
            r#"colspan="3" style="#,
            ">Acme</td>",
            ">Acme / Checkout</td>",
            ">Content logging is off</td>",
            ">What changed</h2>",
            r#"lang="en""#,
            ">Faster streams</td>",
            ">And 3 more changes.</td>",
            r#"href="https://example.com/notes""#,
        ] {
            assert!(html.contains(needle), "{needle}");
        }
        let text = text(&content, &Instance::new("https://kaeso.example.com/"));
        assert!(text.contains("Requests: 12,480\n\nAcme\n- Checkout: $30.10\n\nWhat changed\n- Faster streams\nAcme / Checkout\n- Content logging is off\nAnd 3 more changes.\n\nRead the release notes:\nhttps://example.com/notes\n"), "{text}");
    }
}
