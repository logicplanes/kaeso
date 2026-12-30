use time::{OffsetDateTime, PrimitiveDateTime};

use crate::layout::{Content, Cover, Instance, Label, Meter, Reason, never};
use crate::locale::{Locale, zh};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EmailKind {
    Invitation,
    InstanceInvitation,
    MagicLink,
    SetupLink,
    PasswordReset,
    EmailChangeConfirmation,
    Signup,
    PasswordChanged,
    TwoFactorEnabled,
    TwoFactorDisabled,
    TwoFactorReset,
    TwoFactorLocked,
    EmailChanged,
    EmailChangeRequested,
    SessionsEnded,
    AccountDeactivated,
    OrgScheduledForDeletion,
    OwnershipTransferred,
    KeyExpiryWarning,
    PlatformKeyExpiryWarning,
    BudgetAlert,
    NewApp,
    ExportReady,
    WeeklySummary,
    AccessChanged,
    SignInRequired,
    LimitReached,
    AgentSessions,
    Spikes,
    KeyChanged,
    ContentLogging,
    McpServers,
    Webhooks,
    ConnectionExpired,
    PortalClient,
    OrgSecurity,
    MemberChanges,
    InviteAccepted,
    ProviderKeys,
    ModelChanges,
    ModelDeprecated,
    ModelShutdownSoon,
    ModelLines,
    CostReport,
    InstanceUpdates,
    InstancePeople,
    InstanceSettings,
    Digest,
    Test,
}

impl EmailKind {
    pub fn as_str(self) -> &'static str {
        match self {
            EmailKind::Invitation => "invitation",
            EmailKind::InstanceInvitation => "instance_invitation",
            EmailKind::MagicLink => "magic_link",
            EmailKind::SetupLink => "setup_link",
            EmailKind::PasswordReset => "password_reset",
            EmailKind::EmailChangeConfirmation => "email_change_confirmation",
            EmailKind::Signup => "signup",
            EmailKind::PasswordChanged => "password_changed",
            EmailKind::TwoFactorEnabled => "two_factor_enabled",
            EmailKind::TwoFactorDisabled => "two_factor_disabled",
            EmailKind::TwoFactorReset => "two_factor_reset",
            EmailKind::TwoFactorLocked => "two_factor_locked",
            EmailKind::EmailChanged => "email_changed",
            EmailKind::EmailChangeRequested => "email_change_requested",
            EmailKind::SessionsEnded => "sessions_ended",
            EmailKind::AccountDeactivated => "account_deactivated",
            EmailKind::OrgScheduledForDeletion => "org_scheduled_for_deletion",
            EmailKind::OwnershipTransferred => "ownership_transferred",
            EmailKind::KeyExpiryWarning => "key_expiry_warning",
            EmailKind::PlatformKeyExpiryWarning => "platform_key_expiry_warning",
            EmailKind::BudgetAlert => "budget_alert",
            EmailKind::NewApp => "new_app",
            EmailKind::ExportReady => "export_ready",
            EmailKind::WeeklySummary => "weekly_summary",
            EmailKind::AccessChanged => "access_changed",
            EmailKind::SignInRequired => "sign_in_required",
            EmailKind::LimitReached => "limit_reached",
            EmailKind::AgentSessions => "agent_sessions",
            EmailKind::Spikes => "spikes",
            EmailKind::KeyChanged => "key_changed",
            EmailKind::ContentLogging => "content_logging",
            EmailKind::McpServers => "mcp_servers",
            EmailKind::Webhooks => "webhooks",
            EmailKind::ConnectionExpired => "connection_expired",
            EmailKind::PortalClient => "portal_client",
            EmailKind::OrgSecurity => "org_security",
            EmailKind::MemberChanges => "member_changes",
            EmailKind::InviteAccepted => "invite_accepted",
            EmailKind::ProviderKeys => "provider_keys",
            EmailKind::ModelChanges => "model_changes",
            EmailKind::ModelDeprecated => "model_deprecated",
            EmailKind::ModelShutdownSoon => "model_shutdown_soon",
            EmailKind::ModelLines => "model_lines",
            EmailKind::CostReport => "cost_report",
            EmailKind::InstanceUpdates => "instance_updates",
            EmailKind::InstancePeople => "instance_people",
            EmailKind::InstanceSettings => "instance_settings",
            EmailKind::Digest => "digest",
            EmailKind::Test => "test",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Email {
    pub to: String,
    pub kind: EmailKind,
    pub lang: Locale,
    pub subject: String,
    pub list_unsubscribe: Option<String>,
    content: Content,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rendered {
    pub to: String,
    pub kind: EmailKind,
    pub lang: Locale,
    pub subject: String,
    pub text: String,
    pub html: String,
    pub images: Vec<crate::assets::Image>,
    pub list_unsubscribe: Option<String>,
}

impl Email {
    pub(crate) fn new(to: &str, kind: EmailKind, subject: String, content: Content) -> Email {
        Email {
            to: to.to_owned(),
            kind,
            lang: content.lang,
            subject,
            list_unsubscribe: None,
            content,
        }
    }

    pub(crate) fn list_unsubscribe(mut self, url: Option<String>) -> Email {
        self.list_unsubscribe = url;
        self
    }

    pub fn render(&self, instance: &Instance) -> Rendered {
        Rendered {
            to: self.to.clone(),
            kind: self.kind,
            lang: self.lang,
            subject: self.subject.clone(),
            text: crate::layout::text(&self.content, instance),
            html: crate::layout::html(&self.subject, &self.content, instance),
            images: self.content.images(),
            list_unsubscribe: self.list_unsubscribe.clone(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Actor<'a> {
    Person(&'a str),
    Member,
    Owner,
    OrgAdmin(&'a str),
    Administrator,
    InstallAdministrator,
    Operator,
}

impl<'a> From<&'a str> for Actor<'a> {
    fn from(name: &'a str) -> Actor<'a> {
        Actor::Person(name)
    }
}

impl<'a> From<&'a String> for Actor<'a> {
    fn from(name: &'a String) -> Actor<'a> {
        Actor::Person(name)
    }
}

impl Actor<'_> {
    pub(crate) fn name(self, lang: Locale) -> String {
        match (lang, self) {
            (_, Actor::Person(name)) => name.to_owned(),
            (Locale::En, Actor::Member) => "A member".to_owned(),
            (Locale::En, Actor::Owner) => "An owner".to_owned(),
            (Locale::En, Actor::OrgAdmin(org)) => format!("An admin of {org}"),
            (Locale::En, Actor::Administrator) => "An administrator".to_owned(),
            (Locale::En, Actor::InstallAdministrator) => {
                "An administrator of this Kaeso install".to_owned()
            }
            (Locale::En, Actor::Operator) => "The operator of this Kaeso install".to_owned(),
            (Locale::De, Actor::Member) => "Ein Mitglied".to_owned(),
            (Locale::De, Actor::Owner) => "Ein Inhaber".to_owned(),
            (Locale::De, Actor::OrgAdmin(org)) => format!("Ein Admin von {org}"),
            (Locale::De, Actor::Administrator) => "Ein Admin".to_owned(),
            (Locale::De, Actor::InstallAdministrator) => {
                "Ein Admin dieser Kaeso-Instanz".to_owned()
            }
            (Locale::De, Actor::Operator) => "Der Betreiber dieser Kaeso-Instanz".to_owned(),
            (Locale::ZhCn, Actor::Member) => "一名成员".to_owned(),
            (Locale::ZhCn, Actor::Owner) => "一名所有者".to_owned(),
            (Locale::ZhCn, Actor::OrgAdmin(org)) => zh(&[org, "的管理员"]),
            (Locale::ZhCn, Actor::Administrator) => "一名管理员".to_owned(),
            (Locale::ZhCn, Actor::InstallAdministrator) => "此 Kaeso 实例的管理员".to_owned(),
            (Locale::ZhCn, Actor::Operator) => "此 Kaeso 实例的运营方".to_owned(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LimitKind {
    RequestRate,
    TokenRate,
    TokenBudget,
    SpendBudget,
    ToolCallRate,
    RequestBudget,
    ToolCallBudget,
    Duration,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LimitPeriod {
    Minute,
    Hour,
    Day,
    Week,
    Month,
    Total,
    /// Each agent session's own.
    Session,
}

/// Which tokens a token limit counts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LimitMeasure {
    #[default]
    All,
    Input,
    Output,
    Cached,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Budget {
    pub kind: LimitKind,
    pub period: LimitPeriod,
    pub amount: String,
    pub currency: String,
    /// The last this many hours, or days for a daily period, instead of the calendar window.
    pub rolling: Option<u16>,
    pub measure: LimitMeasure,
}

impl Budget {
    pub fn english(&self) -> String {
        format!(
            "{} of {}{}",
            self.label_en(),
            self.quantity_of(Locale::En, self.amount.clone()),
            self.over(Locale::En)
        )
    }

    pub(crate) fn english_grouped(&self) -> String {
        format!(
            "{} of {}{}",
            self.label_en(),
            self.quantity(Locale::En, &self.amount),
            self.over(Locale::En)
        )
    }

    pub(crate) fn label_en(&self) -> String {
        let label = match self.kind {
            LimitKind::RequestRate => "request rate",
            LimitKind::TokenRate => "token rate",
            LimitKind::TokenBudget => "token budget",
            LimitKind::SpendBudget => "spend budget",
            LimitKind::ToolCallRate => "tool call rate",
            LimitKind::RequestBudget => "request budget",
            LimitKind::ToolCallBudget => "tool call budget",
            LimitKind::Duration => "duration",
        };
        let measure = match self.measure {
            LimitMeasure::All => "",
            LimitMeasure::Input => "input ",
            LimitMeasure::Output => "output ",
            LimitMeasure::Cached => "cached ",
        };
        let period = match (self.kind, self.period) {
            _ if self.is_rate() || self.rolling.is_some() => "",
            (_, LimitPeriod::Minute) => "per-minute ",
            (_, LimitPeriod::Hour) => "hourly ",
            (_, LimitPeriod::Day) => "daily ",
            (_, LimitPeriod::Week) => "weekly ",
            (_, LimitPeriod::Month) => "monthly ",
            (_, LimitPeriod::Total) => "total ",
            (_, LimitPeriod::Session) => "",
        };
        format!("{period}{measure}{label}")
    }

    // A rolling window, such as " over 7 days", or a session's, after the amount.
    fn over(&self, lang: Locale) -> String {
        if self.period == LimitPeriod::Session {
            return match lang {
                Locale::En => " per session".to_owned(),
                Locale::De => " pro Sitzung".to_owned(),
                Locale::ZhCn => String::new(),
            };
        }
        let Some(n) = self.rolling else {
            return String::new();
        };
        let days = self.period == LimitPeriod::Day;
        match (lang, days, n) {
            (Locale::En, true, 1) => " over 1 day".to_owned(),
            (Locale::En, true, _) => format!(" over {n} days"),
            (Locale::En, false, 1) => " over 1 hour".to_owned(),
            (Locale::En, false, _) => format!(" over {n} hours"),
            (Locale::De, true, 1) => " über 1 Tag".to_owned(),
            (Locale::De, true, _) => format!(" über {n} Tage"),
            (Locale::De, false, 1) => " über 1 Stunde".to_owned(),
            (Locale::De, false, _) => format!(" über {n} Stunden"),
            (Locale::ZhCn, true, _) => format!("（最近 {n} 天）"),
            (Locale::ZhCn, false, _) => format!("（最近 {n} 小时）"),
        }
    }

    pub(crate) fn german_genitive(&self) -> String {
        format!("{} von {}", self.genitive_de(), self.von_de())
    }

    pub(crate) fn german_accusative(&self) -> String {
        format!("{} von {}", self.label_de(), self.von_de())
    }

    fn von_de(&self) -> String {
        let q = match self.kind {
            LimitKind::ToolCallRate => format!(
                "{} Tool-Aufrufen pro Minute",
                Locale::De.number(&self.amount)
            ),
            LimitKind::ToolCallBudget => {
                format!("{} Tool-Aufrufen", Locale::De.number(&self.amount))
            }
            _ => self.quantity(Locale::De, &self.amount),
        };
        format!("{q}{}", self.over(Locale::De))
    }

    pub(crate) fn genitive_de(&self) -> &'static str {
        if self.is_rate() {
            return "Ratenlimits";
        }
        if self.kind == LimitKind::Duration {
            return "Zeitlimits";
        }
        match self.period {
            _ if self.rolling.is_some() => "Budgets",
            LimitPeriod::Session => "Budgets",
            LimitPeriod::Hour => "Stundenbudgets",
            LimitPeriod::Day => "Tagesbudgets",
            LimitPeriod::Week => "Wochenbudgets",
            LimitPeriod::Month => "Monatsbudgets",
            LimitPeriod::Total => "Gesamtbudgets",
            LimitPeriod::Minute => "Budgets",
        }
    }

    pub(crate) fn label_de(&self) -> &'static str {
        if self.is_rate() {
            return "Ratenlimit";
        }
        if self.kind == LimitKind::Duration {
            return "Zeitlimit";
        }
        match self.period {
            _ if self.rolling.is_some() => "Budget",
            LimitPeriod::Session => "Budget",
            LimitPeriod::Hour => "Stundenbudget",
            LimitPeriod::Day => "Tagesbudget",
            LimitPeriod::Week => "Wochenbudget",
            LimitPeriod::Month => "Monatsbudget",
            LimitPeriod::Total => "Gesamtbudget",
            LimitPeriod::Minute => "Budget",
        }
    }

    pub(crate) fn chinese(&self) -> String {
        format!(
            "{}（{}）",
            self.label_zh(),
            self.quantity(Locale::ZhCn, &self.amount)
        )
    }

    pub(crate) fn label_zh(&self) -> String {
        if self.is_rate() {
            return "速率限制".to_owned();
        }
        let what = match self.kind {
            LimitKind::SpendBudget => "支出预算",
            LimitKind::RequestBudget => "请求预算",
            LimitKind::ToolCallBudget => "工具调用预算",
            LimitKind::Duration => "时长上限",
            _ => "Token 预算",
        };
        if self.rolling.is_some() {
            return format!("{what}{}", self.over(Locale::ZhCn));
        }
        if self.period == LimitPeriod::Session {
            let gap = if what.starts_with("Token") { " " } else { "" };
            return format!("每个会话的{gap}{what}");
        }
        // Latin words stand apart from Chinese ones: 每日 Token 预算, but 每日支出预算.
        let every = |p: &str| {
            if what.starts_with("Token") {
                format!("{p} {what}")
            } else {
                format!("{p}{what}")
            }
        };
        match (self.period, self.kind) {
            (LimitPeriod::Hour, _) => every("每小时"),
            (LimitPeriod::Day, _) => every("每日"),
            (LimitPeriod::Week, _) => every("每周"),
            (LimitPeriod::Month, _) => every("每月"),
            (_, LimitKind::SpendBudget) => "总支出预算".to_owned(),
            (_, LimitKind::RequestBudget) => "请求总预算".to_owned(),
            _ => "Token 总预算".to_owned(),
        }
    }

    fn is_rate(&self) -> bool {
        matches!(
            self.kind,
            LimitKind::RequestRate | LimitKind::TokenRate | LimitKind::ToolCallRate
        )
    }

    pub(crate) fn quantity(&self, lang: Locale, plain: &str) -> String {
        self.quantity_of(lang, lang.number(plain))
    }

    fn quantity_of(&self, lang: Locale, n: String) -> String {
        // English names the measure in the label ("output token budget"); German and Chinese
        // labels don't, so their amounts do.
        let tokens = match (lang, self.measure) {
            (Locale::En, _) => "tokens",
            (Locale::De, LimitMeasure::All) => "Token",
            (Locale::De, LimitMeasure::Input) => "Input-Token",
            (Locale::De, LimitMeasure::Output) => "Output-Token",
            (Locale::De, LimitMeasure::Cached) => "Cache-Token",
            (Locale::ZhCn, LimitMeasure::All) => "个 Token",
            (Locale::ZhCn, LimitMeasure::Input) => "个输入 Token",
            (Locale::ZhCn, LimitMeasure::Output) => "个输出 Token",
            (Locale::ZhCn, LimitMeasure::Cached) => "个缓存 Token",
        };
        match (lang, self.kind) {
            (Locale::En, LimitKind::RequestRate) => format!("{n} requests per minute"),
            (Locale::En, LimitKind::TokenRate) => format!("{n} {tokens} per minute"),
            (Locale::En, LimitKind::TokenBudget) => format!("{n} {tokens}"),
            (Locale::En, LimitKind::SpendBudget) => format!("{n} {}", self.currency),
            (Locale::En, LimitKind::ToolCallRate) => format!("{n} tool calls per minute"),
            (Locale::En, LimitKind::RequestBudget) => format!("{n} requests"),
            (Locale::En, LimitKind::ToolCallBudget) => format!("{n} tool calls"),
            (Locale::En, LimitKind::Duration) => format!("{n} minutes"),
            (Locale::De, LimitKind::RequestRate) => format!("{n} Anfragen pro Minute"),
            (Locale::De, LimitKind::TokenRate) => format!("{n} {tokens} pro Minute"),
            (Locale::De, LimitKind::TokenBudget) => format!("{n} {tokens}"),
            (Locale::De, LimitKind::SpendBudget) => format!("{n} {}", self.currency),
            (Locale::De, LimitKind::ToolCallRate) => format!("{n} Tool-Aufrufe pro Minute"),
            (Locale::De, LimitKind::RequestBudget) => format!("{n} Anfragen"),
            (Locale::De, LimitKind::ToolCallBudget) => format!("{n} Tool-Aufrufe"),
            (Locale::De, LimitKind::Duration) => format!("{n} Minuten"),
            (Locale::ZhCn, LimitKind::RequestRate) => format!("每分钟 {n} 次请求"),
            (Locale::ZhCn, LimitKind::TokenRate) => format!("每分钟 {n} {tokens}"),
            (Locale::ZhCn, LimitKind::TokenBudget) => format!("{n} {tokens}"),
            (Locale::ZhCn, LimitKind::SpendBudget) => format!("{n} {}", self.currency),
            (Locale::ZhCn, LimitKind::ToolCallRate) => format!("每分钟 {n} 次工具调用"),
            (Locale::ZhCn, LimitKind::RequestBudget) => format!("{n} 次请求"),
            (Locale::ZhCn, LimitKind::ToolCallBudget) => format!("{n} 次工具调用"),
            (Locale::ZhCn, LimitKind::Duration) => format!("{n} 分钟"),
        }
    }

    pub(crate) fn per_period(&self, lang: Locale) -> String {
        let q = self.quantity(lang, &self.amount);
        if self.is_rate() {
            return q;
        }
        if self.rolling.is_some() {
            return format!("{q}{}", self.over(lang));
        }
        match (lang, self.period) {
            (Locale::En, LimitPeriod::Minute) => format!("{q} per minute"),
            (Locale::En, LimitPeriod::Hour) => format!("{q} per hour"),
            (Locale::En, LimitPeriod::Day) => format!("{q} per day"),
            (Locale::En, LimitPeriod::Week) => format!("{q} per week"),
            (Locale::En, LimitPeriod::Month) => format!("{q} per month"),
            (Locale::En, LimitPeriod::Total) => format!("{q} in total"),
            (Locale::En, LimitPeriod::Session) => format!("{q} per session"),
            (Locale::De, LimitPeriod::Minute) => format!("{q} pro Minute"),
            (Locale::De, LimitPeriod::Hour) => format!("{q} pro Stunde"),
            (Locale::De, LimitPeriod::Day) => format!("{q} pro Tag"),
            (Locale::De, LimitPeriod::Week) => format!("{q} pro Woche"),
            (Locale::De, LimitPeriod::Month) => format!("{q} pro Monat"),
            (Locale::De, LimitPeriod::Total) => format!("{q} insgesamt"),
            (Locale::De, LimitPeriod::Session) => format!("{q} pro Sitzung"),
            (Locale::ZhCn, LimitPeriod::Minute) => format!("每分钟 {q}"),
            (Locale::ZhCn, LimitPeriod::Hour) => format!("每小时 {q}"),
            (Locale::ZhCn, LimitPeriod::Day) => format!("每日 {q}"),
            (Locale::ZhCn, LimitPeriod::Week) => format!("每周 {q}"),
            (Locale::ZhCn, LimitPeriod::Month) => format!("每月 {q}"),
            (Locale::ZhCn, LimitPeriod::Total) => format!("总计 {q}"),
            (Locale::ZhCn, LimitPeriod::Session) => format!("每个会话 {q}"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BudgetScope<'a> {
    /// An organization's limit; the message's `project` is then the organization's name.
    Organization,
    Project,
    Member(&'a str),
    Key(&'a str),
    /// A group's limit, which counts its members together, by the group's name.
    Group(&'a str),
}

impl BudgetScope<'_> {
    pub(crate) fn name(self, lang: Locale, project: &str) -> String {
        match (lang, self) {
            (_, BudgetScope::Organization | BudgetScope::Project) => project.to_owned(),
            (_, BudgetScope::Member(name)) => name.to_owned(),
            (Locale::En, BudgetScope::Key(key)) => format!("The API key {key}"),
            (Locale::De, BudgetScope::Key(key)) => format!("Der API-Schlüssel {key}"),
            (Locale::ZhCn, BudgetScope::Key(key)) => zh(&["API 密钥", key]),
            (Locale::En, BudgetScope::Group(name)) => format!("The group {name}"),
            (Locale::De, BudgetScope::Group(name)) => format!("Die Gruppe {name}"),
            (Locale::ZhCn, BudgetScope::Group(name)) => zh(&["组", name]),
        }
    }

    pub(crate) fn short(self, lang: Locale, project: &str) -> String {
        match (lang, self) {
            (Locale::En, BudgetScope::Key(key)) => format!("Key {key}"),
            (Locale::De, BudgetScope::Key(key)) => format!("Schlüssel {key}"),
            (Locale::ZhCn, BudgetScope::Key(key)) => zh(&["密钥", key]),
            (Locale::En, BudgetScope::Group(name)) => format!("Group {name}"),
            (Locale::De, BudgetScope::Group(name)) => format!("Gruppe {name}"),
            _ => self.name(lang, project),
        }
    }

    pub(crate) fn applies_to(self, lang: Locale) -> String {
        match (lang, self) {
            (Locale::En, BudgetScope::Project) => "The whole project".to_owned(),
            (Locale::De, BudgetScope::Project) => "Das ganze Projekt".to_owned(),
            (Locale::ZhCn, BudgetScope::Project) => "整个项目".to_owned(),
            (Locale::En, BudgetScope::Organization) => "The organization's projects".to_owned(),
            (Locale::De, BudgetScope::Organization) => "Die Projekte der Organisation".to_owned(),
            (Locale::ZhCn, BudgetScope::Organization) => "组织的项目".to_owned(),
            (_, BudgetScope::Member(name)) => name.to_owned(),
            (_, BudgetScope::Key(_)) => self.name(lang, ""),
            (Locale::En, BudgetScope::Group(name)) => format!("Members of {name}"),
            (Locale::De, BudgetScope::Group(name)) => format!("Mitglieder von {name}"),
            (Locale::ZhCn, BudgetScope::Group(name)) => zh(&[name, "的成员"]),
        }
    }

    fn its_en(self) -> &'static str {
        match self {
            BudgetScope::Organization
            | BudgetScope::Project
            | BudgetScope::Key(_)
            | BudgetScope::Group(_) => "its",
            BudgetScope::Member(_) => "the",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BudgetAlert<'a> {
    pub organization: &'a str,
    pub project: &'a str,
    pub scope: BudgetScope<'a>,
    pub budget: &'a Budget,
    pub percent: u32,
    pub used: &'a str,
    /// When, on the clocks of the zone its days are of.
    pub resets: Option<(OffsetDateTime, &'a str)>,
}

pub(crate) fn budget_details(
    lang: Locale,
    organization: &str,
    project: &str,
    scope: BudgetScope<'_>,
    budget: &Budget,
    used: Option<(&str, u32)>,
    resets: Option<(OffsetDateTime, &str)>,
) -> Vec<crate::layout::Detail> {
    let mut out = vec![
        Label::Organization.of(lang, organization),
        Label::Project.of(lang, project),
        Label::AppliesTo.of(lang, scope.applies_to(lang)),
        Label::Budget.of(lang, budget.per_period(lang)),
    ];
    if let Some((n, percent)) = used {
        let value = match lang {
            Locale::En | Locale::De => {
                format!("{} ({})", budget.quantity(lang, n), lang.percent(percent))
            }
            Locale::ZhCn => format!("{}（{}）", budget.quantity(lang, n), lang.percent(percent)),
        };
        out.push(Label::Used.of(lang, value));
    }
    out.push(Label::Resets.of(
        lang,
        resets.map_or_else(
            || never(lang).to_owned(),
            |(at, zone)| lang.instant(at, zone),
        ),
    ));
    out
}

const NOT_YOU: &str =
    "If this was not you, reset your password and tell your organization's admin.";

fn not_you(lang: Locale) -> &'static str {
    match lang {
        Locale::En => NOT_YOU,
        Locale::De => {
            "Waren Sie das nicht, setzen Sie Ihr Passwort zurück und informieren Sie den Admin Ihrer Organisation."
        }
        Locale::ZhCn => "如果这不是您本人的操作，请重置密码并告知您组织的管理员。",
    }
}

fn invitation_note(lang: Locale) -> &'static str {
    match lang {
        Locale::En => {
            "The invitation expires in 21 days; if you did not expect it, ignore this email."
        }
        Locale::De => {
            "Die Einladung gilt 21 Tage; wenn Sie sie nicht erwartet haben, ignorieren Sie diese E-Mail."
        }
        Locale::ZhCn => "邀请 21 天后过期；如果您对此邀请不知情，请忽略此邮件。",
    }
}

pub fn invitation<'a>(
    lang: Locale,
    to: &str,
    inviter: impl Into<Actor<'a>>,
    org: &str,
    role: &str,
    url: &str,
) -> Email {
    let inviter = inviter.into().name(lang);
    let inviter = inviter.as_str();
    let (subject, heading, sentence, action) = match lang {
        Locale::En => (
            format!("{inviter} invited you to {org} on Kaeso"),
            format!("Join {org} on Kaeso"),
            format!("{inviter} invited you to join {}.", as_role(role)),
            "Accept invitation",
        ),
        Locale::De => (
            format!("{inviter} hat Sie zu {org} auf Kaeso eingeladen"),
            format!("{org} auf Kaeso beitreten"),
            format!("{inviter} hat Sie eingeladen, {}.", als_rolle(role)),
            "Einladung annehmen",
        ),
        Locale::ZhCn => (
            zh(&[inviter, "邀请您加入 Kaeso 上的", org]),
            zh(&["加入 Kaeso 上的", org]),
            zh(&[inviter, "邀请您", &zh_role(role), "。"]),
            "接受邀请",
        ),
    };
    Email::new(
        to,
        EmailKind::Invitation,
        subject,
        Content::new(lang, heading, Reason::Request)
            .cover(Cover::Welcome)
            .sentence(sentence)
            .action(action, url)
            .note(invitation_note(lang)),
    )
}

fn as_role(preset: &str) -> String {
    match preset {
        "owner" => "as an owner".to_owned(),
        "admin" => "as an admin".to_owned(),
        "developer" => "as a developer".to_owned(),
        "member" => "as a member".to_owned(),
        "auditor" => "as an auditor".to_owned(),
        "billing" => "with billing access".to_owned(),
        other => format!("as {other}"),
    }
}

fn als_rolle(preset: &str) -> String {
    match preset {
        "owner" => "als Inhaber beizutreten".to_owned(),
        "admin" => "als Admin beizutreten".to_owned(),
        "developer" => "als Entwickler beizutreten".to_owned(),
        "member" => "als Mitglied beizutreten".to_owned(),
        "auditor" => "als Prüfer beizutreten".to_owned(),
        "billing" => "mit Zugriff auf die Abrechnung beizutreten".to_owned(),
        other => format!("als {other} beizutreten"),
    }
}

fn zh_role(preset: &str) -> String {
    match preset {
        "owner" => "以所有者身份加入".to_owned(),
        "admin" => "以管理员身份加入".to_owned(),
        "developer" => "以开发者身份加入".to_owned(),
        "member" => "以成员身份加入".to_owned(),
        "auditor" => "以审计员身份加入".to_owned(),
        "billing" => "加入并管理账单".to_owned(),
        other => zh(&["以", other, "身份加入"]),
    }
}

pub fn instance_invitation<'a>(
    lang: Locale,
    to: &str,
    inviter: impl Into<Actor<'a>>,
    url: &str,
) -> Email {
    let inviter = inviter.into().name(lang);
    let inviter = inviter.as_str();
    let (subject, heading, sentence, action) = match lang {
        Locale::En => (
            format!("{inviter} invited you to Kaeso"),
            "Join Kaeso",
            format!("{inviter} invited you to create an account on this install."),
            "Create account",
        ),
        Locale::De => (
            format!("{inviter} hat Sie zu Kaeso eingeladen"),
            "Kaeso beitreten",
            format!("{inviter} hat Sie eingeladen, ein Konto auf dieser Instanz zu erstellen."),
            "Konto erstellen",
        ),
        Locale::ZhCn => (
            zh(&[inviter, "邀请您加入 Kaeso"]),
            "加入 Kaeso",
            zh(&[inviter, "邀请您在此实例上创建账户。"]),
            "创建账户",
        ),
    };
    Email::new(
        to,
        EmailKind::InstanceInvitation,
        subject,
        Content::new(lang, heading, Reason::Request)
            .cover(Cover::Welcome)
            .sentence(sentence)
            .action(action, url)
            .note(invitation_note(lang)),
    )
}

pub fn magic_link(lang: Locale, to: &str, url: &str) -> Email {
    let (subject, sentence, action, note) = match lang {
        Locale::En => (
            "Sign in to Kaeso",
            "The link works once and expires in 15 minutes.",
            "Sign in",
            "If you did not ask to sign in, you can ignore this email.",
        ),
        Locale::De => (
            "Bei Kaeso anmelden",
            "Der Link funktioniert einmal und läuft in 15 Minuten ab.",
            "Anmelden",
            "Wenn Sie keine Anmeldung angefordert haben, können Sie diese E-Mail ignorieren.",
        ),
        Locale::ZhCn => (
            "登录 Kaeso",
            "此链接仅可使用一次，15 分钟后过期。",
            "登录",
            "如果您没有请求登录，可以忽略此邮件。",
        ),
    };
    Email::new(
        to,
        EmailKind::MagicLink,
        subject.to_owned(),
        Content::new(lang, subject, Reason::Request)
            .sentence(sentence)
            .action(action, url)
            .note(note),
    )
}

pub fn setup_link(lang: Locale, to: &str, url: &str) -> Email {
    let (subject, sentence, action, note) = match lang {
        Locale::En => (
            "Set up Kaeso",
            "The link creates the first user, an instance admin; it works once and expires in 24 hours.",
            "Set up Kaeso",
            "Every start of the gateway sends a fresh link until the first user exists.",
        ),
        Locale::De => (
            "Kaeso einrichten",
            "Der Link legt den ersten Benutzer an, einen Instanz-Admin; er funktioniert einmal und läuft in 24 Stunden ab.",
            "Kaeso einrichten",
            "Bis der erste Benutzer existiert, sendet jeder Start des Gateways einen neuen Link.",
        ),
        Locale::ZhCn => (
            "设置 Kaeso",
            "此链接用于创建第一个用户（实例管理员）；仅可使用一次，24 小时后过期。",
            "设置 Kaeso",
            "在第一个用户创建之前，网关每次启动都会发送新的链接。",
        ),
    };
    Email::new(
        to,
        EmailKind::SetupLink,
        subject.to_owned(),
        Content::new(lang, subject, Reason::Request)
            .cover(Cover::Welcome)
            .sentence(sentence)
            .action(action, url)
            .note(note),
    )
}

pub fn password_reset(lang: Locale, to: &str, url: &str) -> Email {
    let (subject, heading, sentence, action, note) = match lang {
        Locale::En => (
            "Reset your Kaeso password",
            "Reset your password",
            "The link works once and expires in 15 minutes; a new password signs you out everywhere.",
            "Choose new password",
            "If you did not ask for a reset, you can ignore this email.",
        ),
        Locale::De => (
            "Kaeso-Passwort zurücksetzen",
            "Passwort zurücksetzen",
            "Der Link funktioniert einmal und läuft in 15 Minuten ab; ein neues Passwort meldet Sie überall ab.",
            "Neues Passwort wählen",
            "Wenn Sie das nicht angefordert haben, können Sie diese E-Mail ignorieren.",
        ),
        Locale::ZhCn => (
            "重置您的 Kaeso 密码",
            "重置密码",
            "此链接仅可使用一次，15 分钟后过期；设置新密码后，所有设备都会退出登录。",
            "设置新密码",
            "如果您没有请求重置，可以忽略此邮件。",
        ),
    };
    Email::new(
        to,
        EmailKind::PasswordReset,
        subject.to_owned(),
        Content::new(lang, heading, Reason::Request)
            .sentence(sentence)
            .action(action, url)
            .note(note),
    )
}

pub fn email_change_confirmation(lang: Locale, to: &str, url: &str) -> Email {
    let (subject, heading, sentence, action, note) = match lang {
        Locale::En => (
            "Confirm your new Kaeso email address",
            "Confirm your new address",
            format!("Once you confirm, your Kaeso account uses {to}."),
            "Confirm address",
            "The link expires in 24 hours; if you did not ask for this, ignore this email.",
        ),
        Locale::De => (
            "Neue E-Mail-Adresse für Kaeso bestätigen",
            "Neue Adresse bestätigen",
            format!("Nach der Bestätigung verwendet Ihr Kaeso-Konto {to}."),
            "Adresse bestätigen",
            "Der Link läuft in 24 Stunden ab; wenn Sie das nicht angefordert haben, ignorieren Sie diese E-Mail.",
        ),
        Locale::ZhCn => (
            "确认您的新 Kaeso 邮箱地址",
            "确认新地址",
            zh(&["确认后，您的 Kaeso 账户将使用", to, "。"]),
            "确认地址",
            "此链接 24 小时后过期；如果这不是您的请求，请忽略此邮件。",
        ),
    };
    Email::new(
        to,
        EmailKind::EmailChangeConfirmation,
        subject.to_owned(),
        Content::new(lang, heading, Reason::Request)
            .sentence(sentence)
            .action(action, url)
            .note(note),
    )
}

pub fn signup(lang: Locale, to: &str, url: &str) -> Email {
    let (subject, heading, sentence, action, note) = match lang {
        Locale::En => (
            "Finish creating your Kaeso account",
            "Create your Kaeso account",
            "The link works once and expires in 24 hours.",
            "Create account",
            "If you did not sign up, you can ignore this email.",
        ),
        Locale::De => (
            "Kaeso-Konto fertigstellen",
            "Kaeso-Konto erstellen",
            "Der Link funktioniert einmal und läuft in 24 Stunden ab.",
            "Konto erstellen",
            "Wenn Sie sich nicht registriert haben, können Sie diese E-Mail ignorieren.",
        ),
        Locale::ZhCn => (
            "完成创建您的 Kaeso 账户",
            "创建 Kaeso 账户",
            "此链接仅可使用一次，24 小时后过期。",
            "创建账户",
            "如果您没有注册，可以忽略此邮件。",
        ),
    };
    Email::new(
        to,
        EmailKind::Signup,
        subject.to_owned(),
        Content::new(lang, heading, Reason::Request)
            .cover(Cover::Welcome)
            .sentence(sentence)
            .action(action, url)
            .note(note),
    )
}

pub fn password_changed(lang: Locale, to: &str) -> Email {
    let (subject, heading, sentence) = match lang {
        Locale::En => (
            "Your Kaeso password was changed",
            "Your password was changed",
            "Every session of your account was signed out.",
        ),
        Locale::De => (
            "Ihr Kaeso-Passwort wurde geändert",
            "Ihr Passwort wurde geändert",
            "Alle Sitzungen Ihres Kontos wurden abgemeldet.",
        ),
        Locale::ZhCn => (
            "您的 Kaeso 密码已更改",
            "密码已更改",
            "您账户的所有会话均已退出登录。",
        ),
    };
    Email::new(
        to,
        EmailKind::PasswordChanged,
        subject.to_owned(),
        Content::new(lang, heading, Reason::Security)
            .sentence(sentence)
            .note(not_you(lang)),
    )
}

pub fn two_factor_enabled(lang: Locale, to: &str) -> Email {
    let (subject, sentence) = match lang {
        Locale::En => (
            "Two-factor authentication is on",
            "Keep your recovery codes safe; they sign you in if you lose your authenticator.",
        ),
        Locale::De => (
            "Zwei-Faktor-Authentifizierung ist eingeschaltet",
            "Bewahren Sie Ihre Wiederherstellungscodes sicher auf; damit melden Sie sich ohne Authenticator an.",
        ),
        Locale::ZhCn => (
            "双重验证已开启",
            "请妥善保管恢复码；丢失验证器时，可以用它们登录。",
        ),
    };
    Email::new(
        to,
        EmailKind::TwoFactorEnabled,
        subject.to_owned(),
        Content::new(lang, subject, Reason::Security)
            .sentence(sentence)
            .note(not_you(lang)),
    )
}

pub fn two_factor_disabled(lang: Locale, to: &str) -> Email {
    let (subject, sentence) = match lang {
        Locale::En => (
            "Two-factor authentication is off",
            "Signing in to your account no longer asks for a code.",
        ),
        Locale::De => (
            "Zwei-Faktor-Authentifizierung ist ausgeschaltet",
            "Bei der Anmeldung an Ihrem Konto wird kein Code mehr abgefragt.",
        ),
        Locale::ZhCn => ("双重验证已关闭", "登录您的账户时不再需要验证码。"),
    };
    Email::new(
        to,
        EmailKind::TwoFactorDisabled,
        subject.to_owned(),
        Content::new(lang, subject, Reason::Security)
            .sentence(sentence)
            .note(not_you(lang)),
    )
}

pub fn two_factor_reset<'a>(lang: Locale, to: &str, by: impl Into<Actor<'a>>) -> Email {
    let by = by.into().name(lang);
    let (subject, heading, sentence, note) = match lang {
        Locale::En => (
            "Your two-factor authentication was reset",
            "Two-factor authentication was reset",
            format!("{by} reset it and signed you out; set it up again when you next sign in."),
            "If you did not ask for this, contact your organization's admin.",
        ),
        Locale::De => (
            "Ihre Zwei-Faktor-Authentifizierung wurde zurückgesetzt",
            "Zwei-Faktor-Authentifizierung zurückgesetzt",
            format!(
                "{by} hat sie zurückgesetzt und Sie abgemeldet; richten Sie sie bei der nächsten Anmeldung neu ein."
            ),
            "Wenn Sie das nicht angefordert haben, wenden Sie sich an den Admin Ihrer Organisation.",
        ),
        Locale::ZhCn => (
            "您的双重验证已被重置",
            "双重验证已重置",
            zh(&[
                &by,
                "重置了您的双重验证并让您退出登录；请在下次登录时重新设置。",
            ]),
            "如果这不是您的请求，请联系您组织的管理员。",
        ),
    };
    Email::new(
        to,
        EmailKind::TwoFactorReset,
        subject.to_owned(),
        Content::new(lang, heading, Reason::Security)
            .sentence(sentence)
            .note(note),
    )
}

pub fn two_factor_locked(lang: Locale, to: &str, wrong_codes: u32, url: &str) -> Email {
    let n = lang.number(&wrong_codes.to_string());
    let (subject, heading, sentence, action, note) = match lang {
        Locale::En => (
            "Two-factor codes are locked on your Kaeso account",
            "Authenticator codes are locked",
            format!("Someone entered your password and then {n} wrong codes in a row."),
            "Reset password",
            "A recovery code still signs you in and unlocks them; if this wasn't you, reset your password.",
        ),
        Locale::De => (
            "Zwei-Faktor-Codes Ihres Kaeso-Kontos sind gesperrt",
            "Authenticator-Codes sind gesperrt",
            format!("Jemand hat Ihr Passwort und danach {n} falsche Codes in Folge eingegeben."),
            "Passwort zurücksetzen",
            "Ein Wiederherstellungscode meldet Sie an und entsperrt sie; waren Sie das nicht, setzen Sie Ihr Passwort zurück.",
        ),
        Locale::ZhCn => (
            "您的 Kaeso 账户的双重验证码已锁定",
            "验证器验证码已锁定",
            zh(&["有人输入了您的密码，随后连续输错了", &n, "次验证码。"]),
            "重置密码",
            "恢复码仍可登录并解除锁定；如果这不是您本人的操作，请重置密码。",
        ),
    };
    Email::new(
        to,
        EmailKind::TwoFactorLocked,
        subject.to_owned(),
        Content::new(lang, heading, Reason::Security)
            .sentence(sentence)
            .action(action, url)
            .note(note),
    )
}

pub fn email_changed(lang: Locale, to: &str, new_address: &str) -> Email {
    let (subject, heading, sentence) = match lang {
        Locale::En => (
            "Your Kaeso email address was changed",
            "Your email address was changed",
            format!("Your account now uses {new_address}; Kaeso no longer sends email here."),
        ),
        Locale::De => (
            "Ihre E-Mail-Adresse für Kaeso wurde geändert",
            "Ihre E-Mail-Adresse wurde geändert",
            format!(
                "Ihr Konto verwendet jetzt {new_address}; Kaeso sendet keine E-Mails mehr an diese Adresse."
            ),
        ),
        Locale::ZhCn => (
            "您的 Kaeso 邮箱地址已更改",
            "邮箱地址已更改",
            zh(&[
                "您的账户现在使用",
                new_address,
                "；Kaeso 不会再向此地址发送邮件。",
            ]),
        ),
    };
    Email::new(
        to,
        EmailKind::EmailChanged,
        subject.to_owned(),
        Content::new(lang, heading, Reason::Security)
            .sentence(sentence)
            .note(not_you(lang)),
    )
}

pub fn email_change_requested(lang: Locale, to: &str, new_address: &str, url: &str) -> Email {
    let (subject, heading, sentence, action, note) = match lang {
        Locale::En => (
            "Someone asked to change your Kaeso email address",
            "Your email address is about to change",
            format!(
                "Your account asked to use {new_address} instead; the change waits until that address confirms it."
            ),
            "Cancel the change",
            "If this wasn't you, cancel the change, reset your password and tell your organization's admin.",
        ),
        Locale::De => (
            "Jemand möchte Ihre E-Mail-Adresse für Kaeso ändern",
            "Ihre E-Mail-Adresse soll sich ändern",
            format!(
                "Ihr Konto soll künftig {new_address} verwenden; die Änderung wartet auf die Bestätigung von dort."
            ),
            "Änderung abbrechen",
            "Waren Sie das nicht, brechen Sie ab, setzen Sie Ihr Passwort zurück und informieren Sie Ihren Admin.",
        ),
        Locale::ZhCn => (
            "有人请求更改您的 Kaeso 邮箱地址",
            "您的邮箱地址即将更改",
            zh(&[
                "您的账户请求改用",
                new_address,
                "代替此地址；该更改需要从新地址确认。",
            ]),
            "取消更改",
            "如果这不是您本人的操作，请取消更改、重置密码并告知您组织的管理员。",
        ),
    };
    Email::new(
        to,
        EmailKind::EmailChangeRequested,
        subject.to_owned(),
        Content::new(lang, heading, Reason::Security)
            .sentence(sentence)
            .action(action, url)
            .note(note),
    )
}

pub fn sessions_ended<'a>(lang: Locale, to: &str, by: impl Into<Actor<'a>>) -> Email {
    let by = by.into().name(lang);
    let (subject, heading, sentence) = match lang {
        Locale::En => (
            "You were signed out of Kaeso",
            "You were signed out",
            format!("{by} ended every session of your account; sign in again to continue."),
        ),
        Locale::De => (
            "Sie wurden von Kaeso abgemeldet",
            "Sie wurden abgemeldet",
            format!("{by} hat alle Sitzungen Ihres Kontos beendet; melden Sie sich erneut an."),
        ),
        Locale::ZhCn => (
            "您已从 Kaeso 退出登录",
            "您已退出登录",
            zh(&[&by, "结束了您账户的所有会话；请重新登录以继续。"]),
        ),
    };
    Email::new(
        to,
        EmailKind::SessionsEnded,
        subject.to_owned(),
        Content::new(lang, heading, Reason::Security).sentence(sentence),
    )
}

pub fn account_deactivated(lang: Locale, to: &str) -> Email {
    let (subject, heading, sentence, note) = match lang {
        Locale::En => (
            "Your Kaeso account was deactivated",
            "Your account was deactivated",
            "An administrator signed you out, and your API keys stopped working.",
            "If you think this is a mistake, contact the administrator.",
        ),
        Locale::De => (
            "Ihr Kaeso-Konto wurde deaktiviert",
            "Ihr Konto wurde deaktiviert",
            "Ein Admin hat Sie abgemeldet, und Ihre API-Schlüssel funktionieren nicht mehr.",
            "Wenn Sie das für einen Fehler halten, wenden Sie sich an den Admin.",
        ),
        Locale::ZhCn => (
            "您的 Kaeso 账户已停用",
            "账户已停用",
            "管理员已让您退出登录，您的 API 密钥也已失效。",
            "如果您认为这是误操作，请联系管理员。",
        ),
    };
    Email::new(
        to,
        EmailKind::AccountDeactivated,
        subject.to_owned(),
        Content::new(lang, heading, Reason::Security)
            .sentence(sentence)
            .note(note),
    )
}

pub fn org_scheduled_for_deletion<'a>(
    lang: Locale,
    to: &str,
    org: &str,
    by: impl Into<Actor<'a>>,
    due: PrimitiveDateTime,
    zone: &str,
    url: &str,
) -> Email {
    let by = by.into().name(lang);
    // Deletion is due at the time of day it was scheduled, not at the end of that day.
    let at = format!("{:02}:{:02} {zone}", due.hour(), due.minute());
    let (hour, minute) = (due.hour().to_string(), format!("{:02}", due.minute()));
    let due = lang.date(due.date());
    let (subject, heading, sentence, action, note) = match lang {
        Locale::En => (
            format!("{org} is scheduled for deletion"),
            format!("{org} will be deleted on {due}"),
            format!("{by} scheduled it for deletion; its API keys stopped working."),
            "Open organization",
            format!("Until {at} that day, an owner or an instance admin can restore it."),
        ),
        Locale::De => (
            format!("{org} ist zur Löschung vorgemerkt"),
            format!("{org} wird am {due} gelöscht"),
            format!(
                "{by} hat sie zur Löschung vorgemerkt; ihre API-Schlüssel funktionieren nicht mehr."
            ),
            "Organisation öffnen",
            format!(
                "Bis {at} an diesem Tag kann ein Inhaber oder ein Instanz-Admin sie wiederherstellen."
            ),
        ),
        Locale::ZhCn => (
            zh(&[org, "已计划删除"]),
            zh(&[org, "将于", &due, "删除"]),
            zh(&[&by, "已计划删除该组织；其 API 密钥已失效。"]),
            "打开组织",
            zh(&[
                "在当天",
                zone,
                "时间",
                &hour,
                "时",
                &minute,
                "分之前，所有者或实例管理员可以恢复它。",
            ]),
        ),
    };
    Email::new(
        to,
        EmailKind::OrgScheduledForDeletion,
        subject,
        Content::new(lang, heading, Reason::Org)
            .sentence(sentence)
            .action(action, url)
            .note(note),
    )
}

pub fn ownership_transferred<'a>(
    lang: Locale,
    to: &str,
    org: &str,
    by: impl Into<Actor<'a>>,
    url: &str,
) -> Email {
    let by = by.into().name(lang);
    let (subject, sentence, action) = match lang {
        Locale::En => (
            format!("You are now an owner of {org}"),
            format!("{by} made you an owner of the organization."),
            "Open organization",
        ),
        Locale::De => (
            format!("Sie sind jetzt Inhaber von {org}"),
            format!("{by} hat Sie zum Inhaber der Organisation gemacht."),
            "Organisation öffnen",
        ),
        Locale::ZhCn => (
            zh(&["您现在是", org, "的所有者"]),
            zh(&[&by, "已将您设为该组织的所有者。"]),
            "打开组织",
        ),
    };
    Email::new(
        to,
        EmailKind::OwnershipTransferred,
        subject.clone(),
        Content::new(lang, subject, Reason::Org)
            .sentence(sentence)
            .action(action, url),
    )
}

pub fn platform_key_expiry_warning(
    lang: Locale,
    to: &str,
    key: &str,
    organization: &str,
    expires: PrimitiveDateTime,
    zone: &str,
    url: &str,
) -> Email {
    // As for an API key: the moment on the install's clock, as the console shows it.
    let at = format!("{:02}:{:02} {zone}", expires.hour(), expires.minute());
    let (hour, minute) = (
        expires.hour().to_string(),
        format!("{:02}", expires.minute()),
    );
    let details = vec![
        Label::Organization.of(lang, organization),
        Label::Key.of(lang, key),
        Label::Expires.of(lang, lang.moment(expires, zone)),
    ];
    let expires = lang.date(expires.date());
    let (subject, heading, sentence, action, note) = match lang {
        Locale::En => (
            format!("The platform key {key} expires on {expires}"),
            format!("Platform key {key} expires on {expires}"),
            format!(
                "Scripts and tools that manage {organization} with this key stop working from {at} that day."
            ),
            "Open platform keys",
            "To rotate it, create a new key, deploy it, then disable the old one.",
        ),
        Locale::De => (
            format!("Der Plattform-Schlüssel {key} läuft am {expires} ab"),
            format!("Plattform-Schlüssel {key} läuft am {expires} ab"),
            format!(
                "Skripte, die {organization} mit diesem Schlüssel verwalten, funktionieren an diesem Tag ab {at} nicht mehr."
            ),
            "Plattform-Schlüssel öffnen",
            "Zum Rotieren erstellen Sie einen neuen Schlüssel, setzen ihn ein und deaktivieren den alten.",
        ),
        Locale::ZhCn => {
            let heading = zh(&["平台密钥", key, "将于", &expires, "过期"]);
            (
                heading.clone(),
                heading,
                zh(&[
                    "使用此密钥管理",
                    organization,
                    "的脚本和工具，将从当天",
                    zone,
                    "时间",
                    &hour,
                    "时",
                    &minute,
                    "分起停止工作。",
                ]),
                "打开平台密钥",
                "如需轮换，请创建并部署新密钥，再停用旧密钥。",
            )
        }
    };
    Email::new(
        to,
        EmailKind::PlatformKeyExpiryWarning,
        subject,
        Content::new(lang, heading, Reason::Alert)
            .sentence(sentence)
            .details(details)
            .action(action, url)
            .note(note),
    )
}

pub fn key_expiry_warning(
    lang: Locale,
    to: &str,
    key: &str,
    place: crate::notices::Place<'_>,
    expires: PrimitiveDateTime,
    zone: &str,
    url: &str,
) -> Email {
    // A key stops at a moment, not at the end of a day: one made for 7 days stops at the time it
    // was made, and one made to expire on a date stops as that date begins. So the email says
    // when, on the install's clock, as the console shows it.
    let at = format!("{:02}:{:02} {zone}", expires.hour(), expires.minute());
    let (hour, minute) = (
        expires.hour().to_string(),
        format!("{:02}", expires.minute()),
    );
    let project = place.project.unwrap_or_default();
    let details = vec![
        Label::Organization.of(lang, place.organization),
        Label::Project.of(lang, project),
        Label::Key.of(lang, key),
        Label::Expires.of(lang, lang.moment(expires, zone)),
    ];
    let expires = lang.date(expires.date());
    let (subject, heading, sentence, action, note) = match lang {
        Locale::En => (
            format!("The API key {key} expires on {expires}"),
            format!("API key {key} expires on {expires}"),
            format!("Requests with this key in {project} fail from {at} that day."),
            "Open API keys",
            "To rotate it, create a new key, deploy it, then disable the old one.",
        ),
        Locale::De => (
            format!("Der API-Schlüssel {key} läuft am {expires} ab"),
            format!("API-Schlüssel {key} läuft am {expires} ab"),
            format!(
                "Anfragen mit diesem Schlüssel in {project} schlagen an diesem Tag ab {at} fehl."
            ),
            "API-Schlüssel öffnen",
            "Zum Rotieren erstellen Sie einen neuen Schlüssel, setzen ihn ein und deaktivieren den alten.",
        ),
        Locale::ZhCn => {
            let heading = zh(&["API 密钥", key, "将于", &expires, "过期"]);
            (
                heading.clone(),
                heading,
                zh(&[
                    "在",
                    project,
                    "中使用此密钥的请求，将从当天",
                    zone,
                    "时间",
                    &hour,
                    "时",
                    &minute,
                    "分起失败。",
                ]),
                "打开 API 密钥",
                "如需轮换，请创建并部署新密钥，再停用旧密钥。",
            )
        }
    };
    Email::new(
        to,
        EmailKind::KeyExpiryWarning,
        subject,
        Content::new(lang, heading, Reason::Alert)
            .sentence(sentence)
            .details(details)
            .action(action, url)
            .note(note),
    )
}

pub fn budget_alert(lang: Locale, to: &str, alert: &BudgetAlert<'_>, url: &str) -> Email {
    let BudgetAlert {
        organization,
        project,
        scope,
        budget,
        percent,
        used,
        resets,
    } = alert;
    let (scope, p) = (*scope, lang.percent(*percent));
    let who = scope.name(lang, project);
    let (heading, sentence, action) = match lang {
        Locale::En => (
            format!(
                "{} used {p} of {} {}",
                scope.short(lang, project),
                scope.its_en(),
                budget.label_en()
            ),
            format!(
                "{who} has used {p} of {} {}.",
                scope.its_en(),
                budget.english_grouped()
            ),
            "Open limits",
        ),
        Locale::De => (
            format!(
                "{} hat {p} des {} verbraucht",
                scope.short(lang, project),
                budget.genitive_de()
            ),
            format!("{who} hat {p} des {} verbraucht.", budget.german_genitive()),
            "Limits öffnen",
        ),
        Locale::ZhCn => (
            zh(&[
                &scope.short(lang, project),
                "的",
                &budget.label_zh(),
                "已用",
                &p,
            ]),
            zh(&[&who, "的", &budget.chinese(), "已用", &p, "。"]),
            "打开限额",
        ),
    };
    Email::new(
        to,
        EmailKind::BudgetAlert,
        heading.clone(),
        Content::new(lang, heading, Reason::Alert)
            .sentence(sentence)
            .meter(Meter {
                label: Label::Used.text(lang),
                value: p,
                percent: *percent,
            })
            .details(budget_details(
                lang,
                organization,
                project,
                scope,
                budget,
                Some((used, *percent)),
                *resets,
            ))
            .action(action, url),
    )
}

pub fn test(lang: Locale, to: &str) -> Email {
    test_from(lang, to, TestFrom::Settings)
}

/// Where a test email was asked for, which its sentence names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TestFrom {
    /// The instance settings or one's own notification settings in the console.
    Settings,
    /// `kaeso-instance mail test` on the gateway's server.
    Command,
}

pub fn test_from(lang: Locale, to: &str, from: TestFrom) -> Email {
    let (subject, heading) = match lang {
        Locale::En => ("Kaeso test email", "Email works"),
        Locale::De => ("Kaeso-Test-E-Mail", "E-Mail funktioniert"),
        Locale::ZhCn => ("Kaeso 测试邮件", "邮件发送正常"),
    };
    let sentence = match (lang, from) {
        (Locale::En, TestFrom::Settings) => {
            "This test from the instance settings arrived, so Kaeso can send email."
        }
        (Locale::En, TestFrom::Command) => {
            "This test from the kaeso-instance mail test command arrived, so Kaeso can send email."
        }
        (Locale::De, TestFrom::Settings) => {
            "Dieser Test aus den Instanzeinstellungen ist angekommen, also kann Kaeso E-Mails senden."
        }
        (Locale::De, TestFrom::Command) => {
            "Dieser Test vom Befehl kaeso-instance mail test ist angekommen, also kann Kaeso E-Mails senden."
        }
        (Locale::ZhCn, TestFrom::Settings) => {
            "这封来自实例设置的测试邮件已送达，说明 Kaeso 可以发送邮件。"
        }
        (Locale::ZhCn, TestFrom::Command) => {
            "这封来自 kaeso-instance mail test 命令的测试邮件已送达，说明 Kaeso 可以发送邮件。"
        }
    };
    Email::new(
        to,
        EmailKind::Test,
        subject.to_owned(),
        Content::new(lang, heading, Reason::Request)
            .cover(Cover::Welcome)
            .sentence(sentence),
    )
}

#[cfg(test)]
mod tests {

    use super::*;
    use crate::locale::Amount;
    use time::macros::{date, datetime};

    const TO: &str = "owner@example.com";
    const URL: &str =
        "https://kaeso.example.com/auth/magic-link#token=kGq3VbX9yZ2mN7pR4sT8uW1aC5dE6fH0jK";
    const RESET_URL: &str = "https://kaeso.example.com/auth/password-reset";
    const RELEASE_NOTES: &str = "This release adds Cerebras and speeds up streams.\n\n### Added\n\n- Cerebras is a built-in provider: add its key and call its models from any app format [#642](https://github.com/logicplanes/kaeso/pull/642)\n\n### Changed\n\n- **Gateway:** The gateway serves more requests per second under heavy load and spends less CPU on each [#600](https://github.com/logicplanes/kaeso/pull/600)\n- **KPP:** Kaeso translates streamed replies with less work per chunk, 1.3 to 1.6 times faster for the common pairs [#641](https://github.com/logicplanes/kaeso/pull/641)\n\n### Fixed\n\n- Streamed tool calls keep the tool name the app defined [#598](https://github.com/logicplanes/kaeso/pull/598)\n- The `postgres.pool_size` setting now says it sizes each instance's pool ([#633](https://github.com/logicplanes/kaeso/pull/633))\n- Date pickers name the day you picked [#613](https://github.com/logicplanes/kaeso/pull/613)\n";

    fn instance() -> Instance {
        Instance::new("https://kaeso.example.com/")
    }

    fn monthly_spend(amount: &str) -> Budget {
        Budget {
            kind: LimitKind::SpendBudget,
            period: LimitPeriod::Month,
            amount: amount.to_owned(),
            currency: "USD".to_owned(),
            rolling: None,
            measure: LimitMeasure::All,
        }
    }

    const RESETS: OffsetDateTime = datetime!(2026 - 12 - 01 0:00 UTC);

    fn alert<'a>(budget: &'a Budget, scope: BudgetScope<'a>, percent: u32) -> BudgetAlert<'a> {
        BudgetAlert {
            organization: "Acme",
            project: "Checkout",
            scope,
            budget,
            percent,
            used: "40",
            resets: Some((RESETS, "UTC")),
        }
    }

    fn all() -> Vec<Email> {
        all_in(Locale::En)
    }

    fn all_in(lang: Locale) -> Vec<Email> {
        let l = lang;
        vec![
            invitation(l, TO, "Ada Lovelace", "Acme", "developer", URL),
            instance_invitation(l, TO, "Ada Lovelace", URL),
            magic_link(l, TO, URL),
            setup_link(l, TO, URL),
            password_reset(l, TO, URL),
            email_change_confirmation(l, TO, URL),
            signup(l, TO, URL),
            password_changed(l, TO),
            two_factor_enabled(l, TO),
            two_factor_disabled(l, TO),
            two_factor_reset(l, TO, Actor::Administrator),
            two_factor_locked(l, TO, 10, RESET_URL),
            email_changed(l, TO, "new@example.com"),
            email_change_requested(l, TO, "new@example.com", URL),
            sessions_ended(l, TO, Actor::Administrator),
            account_deactivated(l, TO),
            org_scheduled_for_deletion(
                l,
                TO,
                "Acme",
                "Ada Lovelace",
                datetime!(2026 - 11 - 10 14:05),
                "UTC",
                URL,
            ),
            ownership_transferred(l, TO, "Acme", "Ada Lovelace", URL),
            key_expiry_warning(
                l,
                TO,
                "ci-deploy",
                crate::notices::Place {
                    organization: "Acme",
                    project: Some("Default project"),
                },
                datetime!(2026 - 10 - 18 0:00),
                "UTC",
                URL,
            ),
            platform_key_expiry_warning(
                l,
                TO,
                "terraform",
                "Acme",
                datetime!(2026 - 10 - 18 0:00),
                "UTC",
                URL,
            ),
            budget_alert(
                l,
                TO,
                &alert(&monthly_spend("50"), BudgetScope::Project, 80),
                URL,
            ),
            test(l, TO),
        ]
        .into_iter()
        .chain(notices(l))
        .collect()
    }

    fn notices(l: Locale) -> Vec<Email> {
        use crate::notices::*;
        let links = Links {
            settings: "https://kaeso.example.com/settings/account/notifications".to_owned(),
            unsubscribe: Some(Unsubscribe {
                page: "https://kaeso.example.com/unsubscribe#token=usr_1.org_members.tag".to_owned(),
                one_click: "https://kaeso.example.com/platform/v1/notifications/unsubscribe?token=usr_1.org_members.tag".to_owned(),
            }),
        };
        let open = "https://kaeso.example.com/orgs/org_1";
        let ada = Actor::Person("Ada Lovelace");
        let budget = monthly_spend("50");
        let projects = ["Checkout".to_owned(), "Support".to_owned()];
        let key = Credential {
            organization: "Acme",
            provider: "OpenAI",
            name: "Production",
            last4: Some("WXYZ"),
            account: None,
            default: true,
            projects: &projects,
            last_used: Some(datetime!(2026 - 11 - 06 18:40)),
            zone: "UTC",
        };
        let one = |place: Option<&str>, fact: Fact<'_>, why: Because<'_>| {
            notice(l, TO, place.map(at), &fact, why, open, &links)
        };
        vec![
            one(None, Fact::NewApp { app: "Claude" }, Because::AboutYou),
            one(
                Some("Checkout"),
                Fact::ExportReady(Export::Logs),
                Because::Right("logs.export"),
            ),
            one(
                None,
                Fact::WeeklySummary {
                    from: date!(2026 - 11 - 02),
                    to: date!(2026 - 11 - 08),
                    requests: "12480".to_owned(),
                    tool_calls: "312".to_owned(),
                    cost: vec![Amount::new("41.20", "USD")],
                    cost_partial: false,
                    projects: vec![
                        ProjectUse {
                            organization: "Acme".to_owned(),
                            name: "Checkout".to_owned(),
                            requests: Some("9120".to_owned()),
                            cost: Some(Amount::new("30.10", "USD")),
                        },
                        ProjectUse {
                            organization: "Globex".to_owned(),
                            name: "Research".to_owned(),
                            requests: Some("2400".to_owned()),
                            cost: Some(Amount::new("8.60", "USD")),
                        },
                        ProjectUse {
                            organization: "Acme".to_owned(),
                            name: "Support".to_owned(),
                            requests: Some("960".to_owned()),
                            cost: Some(Amount::new("2.50", "USD")),
                        },
                    ],
                    top_models: vec!["claude-haiku-4-5".to_owned(), "gpt-4o".to_owned()],
                },
                Because::Right("usage.view"),
            ),
            one(
                None,
                Fact::WeeklySummary {
                    from: date!(2026 - 11 - 02),
                    to: date!(2026 - 11 - 08),
                    requests: "10080".to_owned(),
                    tool_calls: "0".to_owned(),
                    cost: vec![Amount::new("2.50", "USD")],
                    cost_partial: true,
                    projects: vec![
                        ProjectUse {
                            organization: "Acme".to_owned(),
                            name: "Checkout".to_owned(),
                            requests: Some("9120".to_owned()),
                            cost: None,
                        },
                        ProjectUse {
                            organization: "Acme".to_owned(),
                            name: "Support".to_owned(),
                            requests: Some("960".to_owned()),
                            cost: Some(Amount::new("2.50", "USD")),
                        },
                    ],
                    top_models: vec!["claude-haiku-4-5".to_owned()],
                },
                Because::Right("usage.view"),
            ),
            one(
                None,
                Fact::WeeklySummary {
                    from: date!(2026 - 11 - 02),
                    to: date!(2026 - 11 - 08),
                    requests: "9120".to_owned(),
                    tool_calls: "0".to_owned(),
                    cost: Vec::new(),
                    cost_partial: true,
                    projects: vec![ProjectUse {
                        organization: "Acme".to_owned(),
                        name: "Checkout".to_owned(),
                        requests: Some("9120".to_owned()),
                        cost: None,
                    }],
                    top_models: vec!["claude-haiku-4-5".to_owned()],
                },
                Because::Right("usage.view"),
            ),
            one(
                Some("Checkout"),
                Fact::AccessChanged {
                    change: Access::Added("Developer"),
                    by: ada,
                },
                Because::AboutYou,
            ),
            one(
                Some("Acme"),
                Fact::SignInRequired {
                    rule: Requirement::TwoFactor,
                    by: ada,
                },
                Because::AboutYou,
            ),
            one(
                Some("Checkout"),
                Fact::LimitReached {
                    organization: "Acme",
                    project: "Checkout",
                    budget: &budget,
                    scope: BudgetScope::Project,
                    resets: Some((RESETS, "UTC")),
                },
                Because::Right("limits.manage"),
            ),
            one(
                Some("Checkout"),
                Fact::AgentSession {
                    session: "1f0c6a44-8c1e-4f43-b3f4-2a8f6bd0a0e1",
                    rule: crate::notices::AgentRule::Repeats,
                    count: 8,
                    action: crate::notices::AgentAction::Stop,
                },
                Because::Right("limits.manage"),
            ),
            one(
                Some("Checkout"),
                Fact::Spike {
                    place: "Checkout",
                    scope: BudgetScope::Key("ci-deploy"),
                    metric: crate::notices::SpikeMetric::Spend,
                    now: "42.1",
                    usual: "7",
                    times: 6,
                },
                Because::Right("limits.manage"),
            ),
            one(
                Some("Checkout"),
                Fact::KeyChanged {
                    key: "ci-deploy",
                    change: KeyChange::Rotated,
                    by: ada,
                },
                Because::Right("keys.own.create"),
            ),
            one(
                Some("Checkout"),
                Fact::ContentLogging { on: true, by: ada },
                Because::Right("project.view"),
            ),
            one(
                Some("Acme"),
                Fact::ToolHeld {
                    server: "X",
                    tool: "create_post",
                },
                Because::Right("mcp_servers.manage"),
            ),
            one(
                Some("Acme"),
                Fact::WebhookDisabled { webhook: "On-call" },
                Because::Right("webhooks.manage"),
            ),
            one(
                Some("Acme"),
                Fact::ConnectionExpired { server: "GitHub" },
                Because::Right("tools.use"),
            ),
            one(
                Some("Checkout"),
                Fact::PortalClient {
                    client: "ChatGPT",
                    by: ada,
                },
                Because::Right("tools.manage"),
            ),
            one(
                Some("Acme"),
                Fact::OrgSecurity {
                    change: Security::PlatformKeyCreated("deploy"),
                    by: ada,
                },
                Because::Right("platform_keys.view"),
            ),
            one(
                Some("Acme"),
                Fact::Member {
                    person: "Grace Hopper",
                    change: Membership::Joined,
                },
                Because::Right("members.invite"),
            ),
            one(
                Some("Acme"),
                Fact::InviteAccepted {
                    person: "Grace Hopper",
                },
                Because::Right("members.invite"),
            ),
            one(
                Some("Acme"),
                Fact::ProviderKey {
                    key: &key,
                    change: ProviderKey::Refused {
                        answer: Answer {
                            status: 401,
                            message: "Incorrect API key provided: sk-pr***XYZ.",
                            billing: false,
                        },
                        first: datetime!(2026 - 11 - 07 09:10 UTC),
                        last: datetime!(2026 - 11 - 07 09:12 UTC),
                    },
                },
                Because::Right("provider_credentials.replace"),
            ),
            one(
                Some("Checkout"),
                Fact::Model {
                    provider: "OpenAI",
                    project: "Checkout",
                    model: "gpt-4o",
                    change: ModelChange::Delisted,
                },
                Because::Right("models.manage"),
            ),
            one(
                Some("Checkout"),
                Fact::Model {
                    provider: "OpenAI",
                    project: "Checkout",
                    model: "gpt-4o",
                    change: ModelChange::Deprecated {
                        shutdown_on: Some(date!(2026 - 11 - 30)),
                        replacement: Some("gpt-5.5".to_owned()),
                    },
                },
                Because::Right("models.view"),
            ),
            one(
                Some("Checkout"),
                Fact::Model {
                    provider: "OpenAI",
                    project: "Checkout",
                    model: "gpt-4o",
                    change: ModelChange::ShutdownSoon {
                        shutdown_on: date!(2026 - 11 - 30),
                        days: 7,
                        replacement: Some("gpt-5.5".to_owned()),
                        requests: 1234,
                    },
                },
                Because::Right("models.view"),
            ),
            one(
                Some("Checkout"),
                Fact::Model {
                    provider: "OpenAI",
                    project: "Checkout",
                    model: "gpt-4o",
                    change: ModelChange::Moved {
                        replacement: "gpt-5.5".to_owned(),
                        aliases: 3,
                    },
                },
                Because::Right("models.view"),
            ),
            one(
                Some("Checkout"),
                Fact::Line {
                    provider: "Anthropic",
                    project: "Checkout",
                    line: "claude-opus-latest",
                    change: LineChange::Moved {
                        from: "claude-opus-5".to_owned(),
                        to: "claude-opus-5-5".to_owned(),
                        prices: vec![LinePrice {
                            price: "input",
                            from: Some("15".to_owned()),
                            to: Some("5".to_owned()),
                        }],
                        how: "follow",
                    },
                },
                Because::Right("models.manage"),
            ),
            one(
                Some("Checkout"),
                Fact::Line {
                    provider: "Anthropic",
                    project: "Checkout",
                    line: "claude-opus-latest",
                    change: LineChange::Available {
                        from: "claude-opus-5".to_owned(),
                        to: "claude-opus-5-5".to_owned(),
                        prices: Vec::new(),
                    },
                },
                Because::Right("models.manage"),
            ),
            one(
                Some("Acme"),
                Fact::CostReport {
                    month: date!(2026 - 10 - 01),
                    total: &Amount::new("412.50", "USD"),
                    projects: vec![
                        ProjectUse {
                            organization: "Acme".to_owned(),
                            name: "Checkout".to_owned(),
                            requests: None,
                            cost: Some(Amount::new("300.00", "USD")),
                        },
                        ProjectUse {
                            organization: "Acme".to_owned(),
                            name: "Support".to_owned(),
                            requests: None,
                            cost: Some(Amount::new("112.50", "USD")),
                        },
                    ],
                },
                Because::Right("costs.org.view"),
            ),
            one(
                None,
                Fact::InstanceUpdate {
                    version: "1.4.0",
                    change: Update::Available {
                        running: "0.5.6",
                        install: Install::Window {
                            at: datetime!(2026 - 11 - 09 03:00),
                            zone: "UTC",
                        },
                    },
                    notes: Some(Notes {
                        markdown: RELEASE_NOTES,
                        url: "https://github.com/logicplanes/kaeso/releases/tag/v1.4.0",
                    }),
                    glow: None,
                },
                Because::Right("instance.updates.manage"),
            ),
            one(
                None,
                Fact::SignedUp {
                    person: "Grace Hopper",
                },
                Because::Right("instance.users.view"),
            ),
            one(
                None,
                Fact::InstanceChanged {
                    change: Instance::Settings,
                    by: ada,
                },
                Because::Right("instance.settings.manage"),
            ),
            digest(
                l,
                TO,
                &[
                    DigestItem {
                        line: line(
                            l,
                            &Fact::Member {
                                person: "Grace Hopper",
                                change: Membership::Left,
                            },
                        ),
                        organization: Some("Acme".to_owned()),
                        project: None,
                    },
                    DigestItem {
                        line: line(l, &Fact::ContentLogging { on: false, by: ada }),
                        organization: Some("Acme".to_owned()),
                        project: Some("Checkout".to_owned()),
                    },
                    DigestItem {
                        line: line(l, &Fact::ContentLogging { on: true, by: ada }),
                        organization: Some("Acme".to_owned()),
                        project: Some("Checkout".to_owned()),
                    },
                    DigestItem {
                        line: line(
                            l,
                            &Fact::SignedUp {
                                person: "Grace Hopper",
                            },
                        ),
                        organization: None,
                        project: None,
                    },
                ],
                open,
                &Links {
                    settings: links.settings.clone(),
                    unsubscribe: None,
                },
            ),
        ]
    }

    fn at(place: &str) -> crate::notices::Place<'_> {
        crate::notices::Place {
            organization: "Acme",
            project: (place != "Acme").then_some(place),
        }
    }

    fn visible_text(html: &str) -> String {
        let mut rest = html;
        let mut out = String::new();
        while let Some(i) = rest.find("<style") {
            out.push_str(&rest[..i]);
            rest = &rest[rest.find("</style>").unwrap() + 8..];
        }
        out.push_str(rest);
        let mut text = String::new();
        let (mut in_tag, mut in_ref) = (false, false);
        for c in out.chars() {
            match c {
                '<' => in_tag = true,
                '>' if in_tag => {
                    in_tag = false;
                    text.push(' ');
                }
                '&' if !in_tag => in_ref = true,
                ';' if in_ref => {
                    in_ref = false;
                    text.push(' ');
                }
                c if !in_tag && !in_ref => text.push(c),
                _ => {}
            }
        }
        text
    }

    fn snapshot_names(emails: &[Email]) -> Vec<String> {
        let mut seen = std::collections::HashMap::<&str, usize>::new();
        emails
            .iter()
            .map(|email| {
                let kind = email.kind.as_str();
                let n = seen.entry(kind).or_default();
                *n += 1;
                if *n == 1 {
                    kind.to_owned()
                } else {
                    format!("{kind}_{n}")
                }
            })
            .collect()
    }

    #[test]
    fn a_test_email_from_the_command_names_it() {
        for lang in [Locale::En, Locale::De, Locale::ZhCn] {
            let r = test_from(lang, TO, TestFrom::Command).render(&instance());
            let name = match lang {
                Locale::En => "test_command_text",
                Locale::De => "test_command_de_text",
                Locale::ZhCn => "test_command_zh-CN_text",
            };
            insta::assert_snapshot!(name, format!("Subject: {}\n\n{}", r.subject, r.text));
        }
    }

    #[test]
    fn every_email_renders() {
        let emails = all();
        for (email, name) in emails.iter().zip(snapshot_names(&emails)) {
            let r = email.render(&instance());
            insta::assert_snapshot!(
                format!("{name}_text"),
                format!("Subject: {}\n\n{}", r.subject, r.text)
            );
            insta::assert_snapshot!(format!("{name}_html"), r.html);
        }
    }

    #[test]
    fn every_kind_has_an_email() {
        let kinds: Vec<_> = all().iter().map(|e| e.kind.as_str()).collect();
        for kind in [
            EmailKind::Invitation,
            EmailKind::InstanceInvitation,
            EmailKind::MagicLink,
            EmailKind::SetupLink,
            EmailKind::PasswordReset,
            EmailKind::EmailChangeConfirmation,
            EmailKind::Signup,
            EmailKind::PasswordChanged,
            EmailKind::TwoFactorEnabled,
            EmailKind::TwoFactorDisabled,
            EmailKind::TwoFactorReset,
            EmailKind::TwoFactorLocked,
            EmailKind::EmailChanged,
            EmailKind::EmailChangeRequested,
            EmailKind::SessionsEnded,
            EmailKind::AccountDeactivated,
            EmailKind::OrgScheduledForDeletion,
            EmailKind::OwnershipTransferred,
            EmailKind::KeyExpiryWarning,
            EmailKind::PlatformKeyExpiryWarning,
            EmailKind::BudgetAlert,
            EmailKind::NewApp,
            EmailKind::ExportReady,
            EmailKind::WeeklySummary,
            EmailKind::AccessChanged,
            EmailKind::SignInRequired,
            EmailKind::LimitReached,
            EmailKind::AgentSessions,
            EmailKind::Spikes,
            EmailKind::KeyChanged,
            EmailKind::ContentLogging,
            EmailKind::McpServers,
            EmailKind::Webhooks,
            EmailKind::ConnectionExpired,
            EmailKind::PortalClient,
            EmailKind::OrgSecurity,
            EmailKind::MemberChanges,
            EmailKind::InviteAccepted,
            EmailKind::ProviderKeys,
            EmailKind::ModelChanges,
            EmailKind::ModelDeprecated,
            EmailKind::ModelShutdownSoon,
            EmailKind::ModelLines,
            EmailKind::CostReport,
            EmailKind::InstanceUpdates,
            EmailKind::InstancePeople,
            EmailKind::InstanceSettings,
            EmailKind::Digest,
            EmailKind::Test,
        ] {
            assert!(kinds.contains(&kind.as_str()), "{}", kind.as_str());
        }
    }

    #[test]
    fn every_email_has_both_parts_and_a_controlled_dark_mode() {
        for email in all() {
            let r = email.render(&instance());
            let kind = email.kind.as_str();
            assert!(r.text.starts_with(&email.content.heading), "{kind}");
            assert!(r.html.starts_with("<!DOCTYPE html>"), "{kind}");
            for needle in [
                r#"<meta name="color-scheme" content="light dark">"#,
                r#"<meta name="supported-color-schemes" content="light dark">"#,
                ":root{color-scheme:light dark;supported-color-schemes:light dark}",
                "@media (prefers-color-scheme:dark){",
                "[data-ogsc] .k-text,",
                "[data-ogsb] .k-bg{",
                "Sent by Kaeso at",
            ] {
                assert!(r.html.contains(needle), "{kind}: {needle}");
            }
            let heads = match email.content.cover {
                Some(cover) => vec![format!(r#"src="cid:{}""#, cover.image().cid)],
                None => vec![r#"src="cid:band-"#.to_owned(), r#"alt="Kaeso""#.to_owned()],
            };
            for needle in heads {
                assert!(r.html.contains(&needle), "{kind}: {needle}");
            }
            for cid in r
                .html
                .match_indices("src=\"cid:")
                .map(|(at, _)| r.html[at + 9..].split('"').next().unwrap_or_default())
            {
                assert!(r.images.iter().any(|i| i.cid == cid), "{kind}: {cid}");
            }
            for banned in ["<link", "<script", "@import", "@font-face", "src=\"http"] {
                assert!(!r.html.contains(banned), "{kind}: {banned}");
            }
            assert!(r.html.len() < 30 * 1024, "{kind}: {}", r.html.len());
        }
    }

    #[test]
    fn announcements_get_a_cover_and_alerts_stay_compact() {
        let covered = [
            EmailKind::Invitation,
            EmailKind::InstanceInvitation,
            EmailKind::SetupLink,
            EmailKind::Signup,
            EmailKind::Test,
            EmailKind::NewApp,
            EmailKind::WeeklySummary,
            EmailKind::InviteAccepted,
            EmailKind::CostReport,
            EmailKind::InstanceUpdates,
            EmailKind::Digest,
        ];
        for lang in Locale::ALL {
            for email in all_in(lang) {
                let kind = email.kind;
                assert_eq!(
                    email.content.cover.is_some(),
                    covered.contains(&kind),
                    "{}",
                    kind.as_str()
                );
                let r = email.render(&instance());
                assert_eq!(
                    r.images
                        .iter()
                        .filter(|i| i.cid.starts_with("cover-"))
                        .count(),
                    usize::from(covered.contains(&kind)),
                    "{}",
                    kind.as_str()
                );
                if matches!(
                    email.content.reason,
                    Reason::Security | Reason::Alert | Reason::Org
                ) {
                    assert!(!r.html.contains("cid:cover-"), "{}", kind.as_str());
                }
            }
        }
    }

    #[test]
    fn a_release_email_opens_with_the_releases_own_glow_and_without_one_with_the_release_cover() {
        use crate::glow::Glow;
        use crate::layout::Cover;
        use crate::notices::*;
        let links = Links {
            settings: "https://kaeso.example.com/settings".to_owned(),
            unsubscribe: None,
        };
        let own = Glow {
            seed: 2_516_674_756,
            palette: 11,
        };
        let update = |change, glow| {
            notice(
                Locale::En,
                TO,
                None,
                &Fact::InstanceUpdate {
                    version: "1.4.0",
                    change,
                    notes: None,
                    glow,
                },
                Because::Right("instance.updates.manage"),
                "https://kaeso.example.com/settings/instance/updates",
                &links,
            )
            .render(&instance())
        };
        let available = || Update::Available {
            running: "0.5.6",
            install: Install::FromConsole,
        };
        for change in [available(), Update::Finished] {
            let drawn = update(change, Some(own));
            assert_eq!(drawn.images.len(), 1);
            let image = drawn.images.first().unwrap();
            assert_eq!(image.cid, crate::assets::COVER_RELEASE.cid);
            assert_eq!(
                image.jpeg.as_ref(),
                crate::glow::cover_jpeg(own).unwrap().as_slice()
            );
            assert!(drawn.html.contains(&format!(
                r#"src="cid:cover-release@kaeso" width="560" height="240" alt="{}""#,
                Cover::Glow(own).alt(Locale::En)
            )));
            assert!(drawn.html.contains("lit by a pink glow"));
        }
        let fixed = update(available(), None);
        assert_eq!(fixed.images, vec![crate::assets::COVER_RELEASE]);
        assert!(fixed.html.contains("lit by a blue glow"));
    }

    #[test]
    fn a_failed_update_has_no_cover_and_no_release_notes() {
        use crate::notices::*;
        let links = Links {
            settings: "https://kaeso.example.com/settings".to_owned(),
            unsubscribe: None,
        };
        for change in [Update::RolledBack, Update::Failed] {
            let email = notice(
                Locale::En,
                TO,
                None,
                &Fact::InstanceUpdate {
                    version: "1.4.0",
                    change,
                    notes: Some(Notes {
                        markdown: RELEASE_NOTES,
                        url: "https://github.com/logicplanes/kaeso/releases/tag/v1.4.0",
                    }),
                    glow: None,
                },
                Because::Right("instance.updates.manage"),
                "https://kaeso.example.com/settings/instance/updates",
                &links,
            );
            assert_eq!(email.content.cover, None);
            assert!(email.content.list.items.is_empty());
            assert_eq!(email.content.link, None);
        }
    }

    #[test]
    fn the_update_email_says_how_it_installs_and_what_changed() {
        use crate::notices::*;
        let links = Links {
            settings: "https://kaeso.example.com/settings".to_owned(),
            unsubscribe: None,
        };
        let notes = Notes {
            markdown: RELEASE_NOTES,
            url: "https://github.com/logicplanes/kaeso/releases/tag/v1.4.0",
        };
        let at = datetime!(2026 - 11 - 09 03:00);
        let cases = [
            (
                Locale::En,
                Install::Window { at, zone: "UTC" },
                "It installs by itself in the next update window.",
                "By itself, 9 Nov 2026, 03:00 UTC",
            ),
            (
                Locale::En,
                Install::FromConsole,
                "Install it from the updates page when it suits you.",
                "From the updates page",
            ),
            (
                Locale::En,
                Install::ByHand,
                "It needs steps by hand; the upgrade guide lists them.",
                "By hand, with the upgrade guide",
            ),
            (
                Locale::De,
                Install::Window {
                    at,
                    zone: "Europe/Berlin",
                },
                "Es wird im nächsten Update-Fenster automatisch installiert.",
                "Automatisch, 9. Nov. 2026, 03:00 Europe/Berlin",
            ),
            (
                Locale::De,
                Install::FromConsole,
                "Installieren Sie es über die Update-Seite, wann es Ihnen passt.",
                "Über die Update-Seite",
            ),
            (
                Locale::ZhCn,
                Install::FromConsole,
                "您可以随时在更新页面安装。",
                "在更新页面安装",
            ),
            (
                Locale::ZhCn,
                Install::ByHand,
                "此版本需要手动操作；升级指南列出了具体步骤。",
                "按照升级指南手动更新",
            ),
        ];
        for (lang, install, sentence, installs) in cases {
            let email = notice(
                lang,
                TO,
                None,
                &Fact::InstanceUpdate {
                    version: "1.4.0",
                    change: Update::Available {
                        running: "0.5.6",
                        install,
                    },
                    notes: Some(notes),
                    glow: None,
                },
                Because::Right("instance.updates.manage"),
                "https://kaeso.example.com/settings/instance/updates",
                &links,
            );
            let c = &email.content;
            assert_eq!(c.sentence.as_deref(), Some(sentence));
            assert_eq!(c.details.last().map(|d| d.value.as_str()), Some(installs));
            assert_eq!(c.details.first().map(|d| d.value.as_str()), Some("1.4.0"));
            assert_eq!(c.list.items.len(), 4);
            assert_eq!(c.list.lang, (lang != Locale::En).then_some(Locale::En));
            assert_eq!(c.link.as_ref().map(|l| l.url.as_str()), Some(notes.url));
            let html = email.render(&instance()).html;
            assert!(html.contains(&format!(r#"href="{}""#, notes.url)));
        }
    }

    #[test]
    fn release_highlights_are_plain_short_sentences() {
        let (items, more) = crate::notices::highlights(RELEASE_NOTES);
        assert_eq!(
            items,
            [
                "Cerebras is a built-in provider: add its key and call its models from any app format.",
                "The gateway serves more requests per second under heavy load and spends less CPU on each.",
                "Kaeso translates streamed replies with less work per chunk, 1.3 to 1.6 times faster for the common pairs.",
                "Streamed tool calls keep the tool name the app defined.",
            ]
        );
        assert_eq!(more, 2);
        let (items, _) = crate::notices::highlights(
            "- The `postgres.pool_size` setting now says it sizes each pool ([#633](https://github.com/logicplanes/kaeso/pull/633))\n- An MCP client known by its metadata document signs in again after registration churn trimmed its registration. Its description stayed cached for ten minutes after the row was gone, so it failed. ([#743](https://example.com))\n",
        );
        assert_eq!(
            items,
            [
                "The postgres.pool_size setting now says it sizes each pool.",
                "An MCP client known by its metadata document signs in again after registration churn trimmed its registration.",
            ]
        );
        let (items, _) = crate::notices::highlights(
            "- Batch lines are recorded once ([#1672](https://github.com/logicplanes/kaeso/pull/1672), [#1673](https://github.com/logicplanes/kaeso/pull/1673))\n",
        );
        assert_eq!(items, ["Batch lines are recorded once."]);
        assert_eq!(crate::notices::highlights("No list here.\n"), (vec![], 0));
        let long = format!("- {}\n", "word ".repeat(60));
        let (items, _) = crate::notices::highlights(&long);
        assert!(
            items[0].ends_with('…') && items[0].chars().count() <= 161,
            "{}",
            items[0]
        );
    }

    #[test]
    fn release_highlights_read_a_real_releases_notes_without_titles_or_pull_request_lists() {
        let (items, more) =
            crate::notices::highlights(include_str!("../tests/fixtures/release-notes.md"));
        assert_eq!(
            items,
            [
                "Projects keep versioned prompts that requests name, datasets of test requests, and evals that score a dataset against prompt versions or models.",
                "Every TLS connection Kaeso opens prefers hybrid post-quantum key exchange, and KPMR and release signatures can carry ML-DSA-87.",
                "Usage held while a gateway stops is spooled and counted once, and OpenAI-format batch lines are recorded exactly once.",
                "In Live mode the request log shows the requests running now as rows of the log, with what each is doing (such as Starting, Streaming, Thinking or Falling…",
            ]
        );
        assert_eq!(more, 14);
    }

    #[test]
    fn usage_reports_format_numbers_and_dollars_per_language() {
        let all = |lang| {
            all_in(lang)
                .into_iter()
                .find(|e| e.kind == EmailKind::WeeklySummary)
                .unwrap()
        };
        let en = all(Locale::En).render(&instance());
        assert!(en.html.contains(">12,480</p>") && en.html.contains(">$41.20</p>"));
        assert!(en.html.contains(">9,120</td>") && en.html.contains(">$30.10</td>"));
        assert!(
            en.text
                .contains("Requests: 12,480\nTool calls: 312\nCost: $41.20\n"),
            "{}",
            en.text
        );
        assert!(
            en.text.contains("- Checkout: 9,120 requests, $30.10\n"),
            "{}",
            en.text
        );
        assert!(en.html.contains(
            "Last week your projects sent 12,480 requests and 312 tool calls for $41.20."
        ));
        let de = all(Locale::De).render(&instance());
        assert!(de.html.contains(">12.480</p>") && de.html.contains(">41,20\u{a0}$</p>"));
        let zh = all(Locale::ZhCn).render(&instance());
        assert!(zh.text.contains("请求： 12,480\n"), "{}", zh.text);
    }

    #[test]
    fn a_finished_export_names_what_was_exported() {
        use crate::notices::*;
        let links = Links {
            settings: "https://kaeso.example.com/settings".to_owned(),
            unsubscribe: None,
        };
        for (lang, what) in [
            (
                Locale::En,
                "The export of the tool calls you started finished.",
            ),
            (Locale::De, "der Tool-Aufrufe"),
            (Locale::ZhCn, "工具调用"),
        ] {
            let mail = notice(
                lang,
                TO,
                None,
                &Fact::ExportReady(Export::ToolCalls),
                Because::Right("logs.export"),
                URL,
                &links,
            )
            .render(&instance());
            assert!(mail.text.contains(what), "{}", mail.text);
        }
    }

    #[test]
    fn the_weekly_summary_names_each_organization_and_the_week() {
        use crate::notices::*;
        let links = Links {
            settings: "https://kaeso.example.com/settings".to_owned(),
            unsubscribe: None,
        };
        let project = |org: &str, name: &str| ProjectUse {
            organization: org.to_owned(),
            name: name.to_owned(),
            requests: Some("10".to_owned()),
            cost: Some(Amount::new("1.00", "USD")),
        };
        let week = |lang, projects| {
            notice(
                lang,
                TO,
                None,
                &Fact::WeeklySummary {
                    from: date!(2026 - 10 - 27),
                    to: date!(2026 - 11 - 02),
                    requests: "20".to_owned(),
                    tool_calls: "0".to_owned(),
                    cost: vec![Amount::new("2.00", "USD")],
                    cost_partial: false,
                    projects,
                    top_models: Vec::new(),
                },
                Because::Right("usage.view"),
                URL,
                &links,
            )
        };
        let one = vec![project("Acme", "Checkout"), project("Acme", "Support")];
        let two = vec![project("Acme", "Checkout"), project("Globex", "Research")];
        for (lang, single, several) in [
            (
                Locale::En,
                "Here is how your projects in Acme used Kaeso, 27 Oct – 2 Nov 2026.",
                "Here is how your projects used Kaeso, 27 Oct – 2 Nov 2026.",
            ),
            (
                Locale::De,
                "So haben Ihre Projekte in Acme Kaeso im Zeitraum 27. Okt. – 2. Nov. 2026 genutzt.",
                "So haben Ihre Projekte Kaeso im Zeitraum 27. Okt. – 2. Nov. 2026 genutzt.",
            ),
            (
                Locale::ZhCn,
                "以下是您在 Acme 中的项目在 2026年10月27日–11月2日期间使用 Kaeso 的情况。",
                "以下是您的项目在 2026年10月27日–11月2日期间使用 Kaeso 的情况。",
            ),
        ] {
            let alone = week(lang, one.clone());
            assert_eq!(alone.content.sentence.as_deref(), Some(single));
            let rows = &alone.content.table.as_ref().unwrap().rows;
            assert!(rows.iter().all(|r| !r.heading));
            let both = week(lang, two.clone());
            assert_eq!(both.content.sentence.as_deref(), Some(several));
            let headings: Vec<&str> = both
                .content
                .table
                .as_ref()
                .unwrap()
                .rows
                .iter()
                .filter(|r| r.heading)
                .map(|r| r.text.as_str())
                .collect();
            assert_eq!(headings, ["Acme", "Globex"]);
            let text = both.render(&instance()).text;
            assert!(text.contains("Acme\n- Checkout"), "{text}");
            assert!(text.contains("Globex\n- Research"), "{text}");
        }
    }

    #[test]
    fn the_digest_groups_its_lines_by_organization_and_project_without_brackets() {
        let digest = all_in(Locale::En)
            .into_iter()
            .find(|e| e.kind == EmailKind::Digest)
            .unwrap();
        let list = &digest.content.list;
        assert_eq!(list.items, ["Grace Hopper signed up"]);
        let groups: Vec<(&str, usize)> = list
            .groups
            .iter()
            .map(|g| (g.title.as_str(), g.items.len()))
            .collect();
        assert_eq!(groups, [("Acme", 1), ("Acme / Checkout", 2)]);
        let r = digest.render(&instance());
        assert!(!r.text.contains('[') && !visible_text(&r.html).contains('['));
        assert!(r.text.contains(
            "- Grace Hopper signed up\nAcme\n- Grace Hopper left\nAcme / Checkout\n- Content logging is off\n- Content logging is on\n"
        ), "{}", r.text);
    }

    #[test]
    fn a_notice_names_its_organization_and_project_in_the_body() {
        for email in all_in(Locale::En) {
            let r = email.render(&instance());
            let Some(place) = email
                .subject
                .strip_prefix('[')
                .and_then(|s| s.split_once(']'))
            else {
                continue;
            };
            let scope = if place.0 == "Acme" {
                "Acme".to_owned()
            } else {
                format!("Acme / {}", place.0)
            };
            assert_eq!(email.content.eyebrow.as_deref(), Some(scope.as_str()));
            assert!(
                r.html.contains(&format!(">{scope}</span>")),
                "{}",
                email.kind.as_str()
            );
            assert!(
                r.text.contains(&format!("\n\n{scope}\n\n")),
                "{}",
                email.kind.as_str()
            );
        }
    }

    #[test]
    fn buttons_link_without_showing_the_url() {
        for email in all() {
            let r = email.render(&instance());
            let kind = email.kind.as_str();
            let visible = visible_text(&r.html);
            assert!(!visible.contains("://"), "{kind}: {visible}");
            assert!(!visible.contains("#token"), "{kind}");
            for word in visible.split_whitespace() {
                assert!(word.chars().count() <= 32, "{kind}: {word}");
            }
            if let Some(action) = &email.content.action {
                let href = format!("href=\"{}\"", action.url);
                assert_eq!(r.html.matches(&href).count(), 2, "{kind}");
                assert!(r.text.contains(&format!("\n{}\n", action.url)), "{kind}");
            }
        }
    }

    #[test]
    fn copy_is_short() {
        for email in all() {
            let c = &email.content;
            let kind = email.kind.as_str();
            assert!(
                email.subject.chars().count() <= 60,
                "{kind}: {}",
                email.subject
            );
            assert!(!email.subject.ends_with('.'), "{kind}");
            assert!(c.heading.chars().count() <= 48, "{kind}: {}", c.heading);
            assert!(!c.heading.ends_with('.'), "{kind}");
            for line in [&c.sentence, &c.note].into_iter().flatten() {
                assert!(line.chars().count() <= 100, "{kind}: {line}");
                assert!(line.ends_with('.'), "{kind}: {line}");
                assert!(!line.trim_end_matches('.').contains(". "), "{kind}: {line}");
            }
        }
    }

    #[test]
    fn names_cannot_inject_markup() {
        let evil = r#"<img src=x onerror=alert(1)> & "quoted" 'single'"#;
        let day = date!(2026 - 11 - 10);
        for email in Locale::ALL.into_iter().flat_map(|l| {
            [
                invitation(l, TO, evil, evil, evil, URL),
                instance_invitation(l, TO, evil, URL),
                two_factor_reset(l, TO, evil),
                email_changed(l, TO, evil),
                sessions_ended(l, TO, evil),
                org_scheduled_for_deletion(l, TO, evil, evil, day.midnight(), "UTC", URL),
                ownership_transferred(l, TO, evil, evil, URL),
                key_expiry_warning(
                    l,
                    TO,
                    evil,
                    crate::notices::Place {
                        organization: evil,
                        project: Some(evil),
                    },
                    day.midnight(),
                    "UTC",
                    URL,
                ),
                platform_key_expiry_warning(l, TO, evil, evil, day.midnight(), "UTC", URL),
                budget_alert(
                    l,
                    TO,
                    &BudgetAlert {
                        organization: evil,
                        project: evil,
                        scope: BudgetScope::Key(evil),
                        budget: &monthly_spend(evil),
                        percent: 80,
                        used: evil,
                        resets: None,
                    },
                    URL,
                ),
            ]
        }) {
            let r = email.render(&instance());
            let kind = email.kind.as_str();
            assert!(!r.html.contains("<img src=x"), "{kind}");
            assert!(!r.html.contains(r#""quoted""#), "{kind}");
            assert!(
                r.html
                    .contains("&lt;img src=x onerror=alert(1)&gt; &amp; &quot;quoted&quot;"),
                "{kind}"
            );
            assert!(r.text.contains(evil), "{kind}");
        }
    }

    #[test]
    fn a_hostile_url_stays_inside_its_attribute() {
        let url = r#"https://kaeso.example.com/x"><script>alert(1)</script><a href=""#;
        let r = magic_link(Locale::En, TO, url).render(&instance());
        assert!(!r.html.contains("<script>"));
        assert!(!r.html.contains(r#"x"><"#));
    }

    #[test]
    fn the_footer_names_the_install_and_why() {
        let r = budget_alert(
            Locale::En,
            TO,
            &alert(&monthly_spend("50"), BudgetScope::Project, 80),
            URL,
        )
        .render(&Instance::new("http://localhost:3000/"));
        assert!(r.text.ends_with(
            "Sent by Kaeso at localhost:3000; turn alerts off in your account's notification settings.\n"
        ));
        assert!(r.html.contains(r#"<a href="http://localhost:3000/""#));
        let r = password_changed(Locale::En, TO).render(&instance());
        assert!(r.text.contains("security notices are always sent."));
    }

    #[test]
    fn invitations_name_the_preset_in_words() {
        let sentence = |preset| {
            invitation(Locale::En, TO, "Ada", "Acme", preset, URL)
                .content
                .sentence
                .unwrap_or_default()
        };
        assert_eq!(sentence("admin"), "Ada invited you to join as an admin.");
        assert_eq!(
            sentence("billing"),
            "Ada invited you to join with billing access."
        );
    }

    #[test]
    fn only_alerts_can_be_turned_off() {
        for email in all() {
            assert_eq!(
                matches!(
                    email.kind,
                    EmailKind::BudgetAlert
                        | EmailKind::KeyExpiryWarning
                        | EmailKind::PlatformKeyExpiryWarning
                ),
                email.content.reason == Reason::Alert,
                "{}",
                email.kind.as_str()
            );
        }
    }

    #[test]
    fn german_and_chinese_render() {
        for lang in [Locale::De, Locale::ZhCn] {
            let emails = all_in(lang);
            for (email, name) in emails.iter().zip(snapshot_names(&emails)) {
                let r = email.render(&instance());
                assert_eq!(r.lang, lang);
                insta::assert_snapshot!(
                    format!("{name}_{}_text", lang.tag()),
                    format!("Subject: {}\n\n{}", r.subject, r.text)
                );
            }
        }
    }

    #[test]
    fn every_email_speaks_each_language() {
        let expected: [(EmailKind, [&str; 2], [&str; 2]); 53] = [
            (
                EmailKind::Invitation,
                [
                    "Ada Lovelace hat Sie zu Acme auf Kaeso eingeladen",
                    "Acme auf Kaeso beitreten",
                ],
                [
                    "Ada Lovelace 邀请您加入 Kaeso 上的 Acme",
                    "加入 Kaeso 上的 Acme",
                ],
            ),
            (
                EmailKind::InstanceInvitation,
                [
                    "Ada Lovelace hat Sie zu Kaeso eingeladen",
                    "Kaeso beitreten",
                ],
                ["Ada Lovelace 邀请您加入 Kaeso", "加入 Kaeso"],
            ),
            (
                EmailKind::MagicLink,
                ["Bei Kaeso anmelden", "Bei Kaeso anmelden"],
                ["登录 Kaeso", "登录 Kaeso"],
            ),
            (
                EmailKind::SetupLink,
                ["Kaeso einrichten", "Kaeso einrichten"],
                ["设置 Kaeso", "设置 Kaeso"],
            ),
            (
                EmailKind::PasswordReset,
                ["Kaeso-Passwort zurücksetzen", "Passwort zurücksetzen"],
                ["重置您的 Kaeso 密码", "重置密码"],
            ),
            (
                EmailKind::EmailChangeConfirmation,
                [
                    "Neue E-Mail-Adresse für Kaeso bestätigen",
                    "Neue Adresse bestätigen",
                ],
                ["确认您的新 Kaeso 邮箱地址", "确认新地址"],
            ),
            (
                EmailKind::Signup,
                ["Kaeso-Konto fertigstellen", "Kaeso-Konto erstellen"],
                ["完成创建您的 Kaeso 账户", "创建 Kaeso 账户"],
            ),
            (
                EmailKind::PasswordChanged,
                [
                    "Ihr Kaeso-Passwort wurde geändert",
                    "Ihr Passwort wurde geändert",
                ],
                ["您的 Kaeso 密码已更改", "密码已更改"],
            ),
            (
                EmailKind::TwoFactorEnabled,
                [
                    "Zwei-Faktor-Authentifizierung ist eingeschaltet",
                    "Zwei-Faktor-Authentifizierung ist eingeschaltet",
                ],
                ["双重验证已开启", "双重验证已开启"],
            ),
            (
                EmailKind::TwoFactorDisabled,
                [
                    "Zwei-Faktor-Authentifizierung ist ausgeschaltet",
                    "Zwei-Faktor-Authentifizierung ist ausgeschaltet",
                ],
                ["双重验证已关闭", "双重验证已关闭"],
            ),
            (
                EmailKind::TwoFactorReset,
                [
                    "Ihre Zwei-Faktor-Authentifizierung wurde zurückgesetzt",
                    "Zwei-Faktor-Authentifizierung zurückgesetzt",
                ],
                ["您的双重验证已被重置", "双重验证已重置"],
            ),
            (
                EmailKind::TwoFactorLocked,
                [
                    "Zwei-Faktor-Codes Ihres Kaeso-Kontos sind gesperrt",
                    "Authenticator-Codes sind gesperrt",
                ],
                ["您的 Kaeso 账户的双重验证码已锁定", "验证器验证码已锁定"],
            ),
            (
                EmailKind::EmailChanged,
                [
                    "Ihre E-Mail-Adresse für Kaeso wurde geändert",
                    "Ihre E-Mail-Adresse wurde geändert",
                ],
                ["您的 Kaeso 邮箱地址已更改", "邮箱地址已更改"],
            ),
            (
                EmailKind::EmailChangeRequested,
                [
                    "Jemand möchte Ihre E-Mail-Adresse für Kaeso ändern",
                    "Ihre E-Mail-Adresse soll sich ändern",
                ],
                ["有人请求更改您的 Kaeso 邮箱地址", "您的邮箱地址即将更改"],
            ),
            (
                EmailKind::SessionsEnded,
                ["Sie wurden von Kaeso abgemeldet", "Sie wurden abgemeldet"],
                ["您已从 Kaeso 退出登录", "您已退出登录"],
            ),
            (
                EmailKind::AccountDeactivated,
                [
                    "Ihr Kaeso-Konto wurde deaktiviert",
                    "Ihr Konto wurde deaktiviert",
                ],
                ["您的 Kaeso 账户已停用", "账户已停用"],
            ),
            (
                EmailKind::OrgScheduledForDeletion,
                [
                    "Acme ist zur Löschung vorgemerkt",
                    "Acme wird am 10. Nov. 2026 gelöscht",
                ],
                ["Acme 已计划删除", "Acme 将于 2026年11月10日删除"],
            ),
            (
                EmailKind::OwnershipTransferred,
                [
                    "Sie sind jetzt Inhaber von Acme",
                    "Sie sind jetzt Inhaber von Acme",
                ],
                ["您现在是 Acme 的所有者", "您现在是 Acme 的所有者"],
            ),
            (
                EmailKind::KeyExpiryWarning,
                [
                    "Der API-Schlüssel ci-deploy läuft am 18. Okt. 2026 ab",
                    "API-Schlüssel ci-deploy läuft am 18. Okt. 2026 ab",
                ],
                [
                    "API 密钥 ci-deploy 将于 2026年10月18日过期",
                    "API 密钥 ci-deploy 将于 2026年10月18日过期",
                ],
            ),
            (
                EmailKind::PlatformKeyExpiryWarning,
                [
                    "Der Plattform-Schlüssel terraform läuft am 18. Okt. 2026 ab",
                    "Plattform-Schlüssel terraform läuft am 18. Okt. 2026 ab",
                ],
                [
                    "平台密钥 terraform 将于 2026年10月18日过期",
                    "平台密钥 terraform 将于 2026年10月18日过期",
                ],
            ),
            (
                EmailKind::BudgetAlert,
                [
                    "Checkout hat 80\u{a0}% des Monatsbudgets verbraucht",
                    "Checkout hat 80\u{a0}% des Monatsbudgets verbraucht",
                ],
                [
                    "Checkout 的每月支出预算已用 80%",
                    "Checkout 的每月支出预算已用 80%",
                ],
            ),
            (
                EmailKind::Test,
                ["Kaeso-Test-E-Mail", "E-Mail funktioniert"],
                ["Kaeso 测试邮件", "邮件发送正常"],
            ),
            (
                EmailKind::NewApp,
                ["Claude kann als Sie handeln", "Claude kann als Sie handeln"],
                ["Claude 可以代表您操作", "Claude 可以代表您操作"],
            ),
            (
                EmailKind::ExportReady,
                [
                    "[Checkout] Ihr Export ist abgeschlossen",
                    "Ihr Export ist abgeschlossen",
                ],
                ["[Checkout] 您的导出已完成", "您的导出已完成"],
            ),
            (
                EmailKind::WeeklySummary,
                ["Ihre Woche in Kaeso", "Ihre Woche in Kaeso"],
                ["您在 Kaeso 的一周", "您在 Kaeso 的一周"],
            ),
            (
                EmailKind::WeeklySummary,
                ["Ihre Woche in Kaeso", "Ihre Woche in Kaeso"],
                ["您在 Kaeso 的一周", "您在 Kaeso 的一周"],
            ),
            (
                EmailKind::WeeklySummary,
                ["Ihre Woche in Kaeso", "Ihre Woche in Kaeso"],
                ["您在 Kaeso 的一周", "您在 Kaeso 的一周"],
            ),
            (
                EmailKind::AccessChanged,
                [
                    "[Checkout] Sie wurden hinzugefügt",
                    "Sie wurden hinzugefügt",
                ],
                ["[Checkout] 您已被添加", "您已被添加"],
            ),
            (
                EmailKind::SignInRequired,
                [
                    "[Acme] Richten Sie Zwei-Faktor-Authentifizierung ein",
                    "Richten Sie Zwei-Faktor-Authentifizierung ein",
                ],
                ["[Acme] 请设置双重验证", "请设置双重验证"],
            ),
            (
                EmailKind::LimitReached,
                [
                    "[Checkout] Checkout hat das Monatsbudget erreicht",
                    "Checkout hat das Monatsbudget erreicht",
                ],
                [
                    "[Checkout] Checkout 已达到每月支出预算",
                    "Checkout 已达到每月支出预算",
                ],
            ),
            (
                EmailKind::AgentSessions,
                [
                    "[Checkout] Eine Agent-Sitzung wurde gestoppt",
                    "Eine Agent-Sitzung wurde gestoppt",
                ],
                [
                    "[Checkout] 一个智能体会话已被停止",
                    "一个智能体会话已被停止",
                ],
            ),
            (
                EmailKind::Spikes,
                [
                    "[Checkout] Schlüssel ci-deploy: das 6-Fache der Ausgaben",
                    "Schlüssel ci-deploy: das 6-Fache der Ausgaben",
                ],
                [
                    "[Checkout] 密钥 ci-deploy 的支出激增至平时的 6 倍",
                    "密钥 ci-deploy 的支出激增至平时的 6 倍",
                ],
            ),
            (
                EmailKind::KeyChanged,
                [
                    "[Checkout] Ihr Schlüssel ci-deploy wurde rotiert",
                    "Ihr Schlüssel ci-deploy wurde rotiert",
                ],
                [
                    "[Checkout] 您的密钥 ci-deploy 已轮换",
                    "您的密钥 ci-deploy 已轮换",
                ],
            ),
            (
                EmailKind::ContentLogging,
                [
                    "[Checkout] Inhalte werden protokolliert",
                    "Inhalte werden protokolliert",
                ],
                ["[Checkout] 内容记录已开启", "内容记录已开启"],
            ),
            (
                EmailKind::McpServers,
                [
                    "[Acme] create_post hat sich geändert",
                    "create_post hat sich geändert",
                ],
                ["[Acme] create_post 已变更", "create_post 已变更"],
            ),
            (
                EmailKind::Webhooks,
                [
                    "[Acme] Der Webhook On-call wurde ausgeschaltet",
                    "Der Webhook On-call wurde ausgeschaltet",
                ],
                ["[Acme] Webhook On-call 已关闭", "Webhook On-call 已关闭"],
            ),
            (
                EmailKind::ConnectionExpired,
                [
                    "[Acme] GitHub hat Sie abgemeldet",
                    "GitHub hat Sie abgemeldet",
                ],
                ["[Acme] GitHub 已让您退出登录", "GitHub 已让您退出登录"],
            ),
            (
                EmailKind::PortalClient,
                [
                    "[Checkout] ChatGPT wurde verbunden",
                    "ChatGPT wurde verbunden",
                ],
                ["[Checkout] ChatGPT 已连接", "ChatGPT 已连接"],
            ),
            (
                EmailKind::OrgSecurity,
                [
                    "[Acme] Plattformschlüssel erstellt",
                    "Plattformschlüssel erstellt",
                ],
                ["[Acme] 已创建平台密钥", "已创建平台密钥"],
            ),
            (
                EmailKind::MemberChanges,
                [
                    "[Acme] Grace Hopper ist beigetreten",
                    "Grace Hopper ist beigetreten",
                ],
                ["[Acme] Grace Hopper 已加入", "Grace Hopper 已加入"],
            ),
            (
                EmailKind::InviteAccepted,
                [
                    "[Acme] Grace Hopper hat angenommen",
                    "Grace Hopper hat angenommen",
                ],
                ["[Acme] Grace Hopper 已接受邀请", "Grace Hopper 已接受邀请"],
            ),
            (
                EmailKind::ProviderKeys,
                [
                    "[Acme] OpenAI-Schlüssel Production wird abgelehnt",
                    "OpenAI-Schlüssel Production wird abgelehnt",
                ],
                [
                    "[Acme] OpenAI 密钥 Production 一再被拒绝",
                    "OpenAI 密钥 Production 一再被拒绝",
                ],
            ),
            (
                EmailKind::ModelChanges,
                [
                    "[Checkout] gpt-4o wird eingestellt",
                    "gpt-4o wird eingestellt",
                ],
                ["[Checkout] gpt-4o 已下架", "gpt-4o 已下架"],
            ),
            (
                EmailKind::ModelDeprecated,
                [
                    "[Checkout] gpt-4o wird abgekündigt",
                    "gpt-4o wird abgekündigt",
                ],
                ["[Checkout] gpt-4o 已弃用", "gpt-4o 已弃用"],
            ),
            (
                EmailKind::ModelShutdownSoon,
                [
                    "[Checkout] gpt-4o wird in 7 Tagen abgeschaltet",
                    "gpt-4o wird in 7 Tagen abgeschaltet",
                ],
                [
                    "[Checkout] gpt-4o 将在 7 天后停用",
                    "gpt-4o 将在 7 天后停用",
                ],
            ),
            (
                EmailKind::ModelShutdownSoon,
                [
                    "[Checkout] gpt-4o wurde durch gpt-5.5 ersetzt",
                    "gpt-4o wurde durch gpt-5.5 ersetzt",
                ],
                [
                    "[Checkout] gpt-4o 已切换到 gpt-5.5",
                    "gpt-4o 已切换到 gpt-5.5",
                ],
            ),
            (
                EmailKind::ModelLines,
                [
                    "[Checkout] claude-opus-latest zeigt jetzt auf claude-opus-5-5",
                    "claude-opus-latest zeigt jetzt auf claude-opus-5-5",
                ],
                [
                    "[Checkout] claude-opus-latest 已切换到 claude-opus-5-5",
                    "claude-opus-latest 已切换到 claude-opus-5-5",
                ],
            ),
            (
                EmailKind::ModelLines,
                [
                    "[Checkout] claude-opus-latest kann auf claude-opus-5-5 wechseln",
                    "claude-opus-latest kann auf claude-opus-5-5 wechseln",
                ],
                [
                    "[Checkout] claude-opus-latest 可以切换到 claude-opus-5-5",
                    "claude-opus-latest 可以切换到 claude-opus-5-5",
                ],
            ),
            (
                EmailKind::CostReport,
                [
                    "[Acme] Oktober 2026 kostete 412,50\u{a0}$",
                    "Oktober 2026 kostete 412,50\u{a0}$",
                ],
                [
                    "[Acme] 2026年10月的成本为 $412.50",
                    "2026年10月的成本为 $412.50",
                ],
            ),
            (
                EmailKind::InstanceUpdates,
                ["Kaeso 1.4.0 ist erschienen", "Kaeso 1.4.0 ist erschienen"],
                ["Kaeso 1.4.0 已发布", "Kaeso 1.4.0 已发布"],
            ),
            (
                EmailKind::InstancePeople,
                [
                    "Grace Hopper hat sich registriert",
                    "Grace Hopper hat sich registriert",
                ],
                ["Grace Hopper 已注册", "Grace Hopper 已注册"],
            ),
            (
                EmailKind::InstanceSettings,
                [
                    "Instanzeinstellungen geändert",
                    "Instanzeinstellungen geändert",
                ],
                ["实例设置已变更", "实例设置已变更"],
            ),
            (
                EmailKind::Digest,
                ["4 Neuigkeiten von Kaeso", "4 Neuigkeiten von Kaeso"],
                ["Kaeso 的 4 条更新", "Kaeso 的 4 条更新"],
            ),
        ];
        for (lang, column) in [(Locale::De, 0), (Locale::ZhCn, 1)] {
            let emails = all_in(lang);
            assert_eq!(emails.len(), expected.len());
            for (email, (kind, de, zh)) in emails.iter().zip(&expected) {
                assert_eq!(email.kind, *kind);
                assert_eq!(email.lang, lang);
                let [subject, heading] = if column == 0 { de } else { zh };
                assert_eq!(&email.subject, subject, "{}", kind.as_str());
                assert_eq!(&email.content.heading, heading, "{}", kind.as_str());
            }
        }
    }

    fn skeleton(html: &str) -> Vec<String> {
        let unbroken = format!("span style=\"{}\">", crate::style::UNBROKEN);
        let mut inside = false;
        html.split('<')
            .skip(1)
            .filter(|t| {
                if t.starts_with(&unbroken) {
                    inside = true;
                    return false;
                }
                if inside && t.starts_with("/span>") {
                    inside = false;
                    return false;
                }
                true
            })
            .map(|t| {
                t.split(|c: char| c.is_whitespace() || c == '>')
                    .next()
                    .unwrap_or_default()
                    .to_owned()
            })
            .collect()
    }

    fn without_german_abbreviations(line: &str) -> String {
        let mut out = line.to_owned();
        for month in [
            "Jan.", "Feb.", "Apr.", "Aug.", "Sept.", "Okt.", "Nov.", "Dez.",
        ] {
            out = out.replace(&format!("{month} "), "month ");
        }
        for day in 1..=31 {
            out = out.replace(&format!("{day}. "), "day ");
        }
        out
    }

    fn unspaced_seam(s: &str) -> Option<String> {
        let han = |c: char| ('\u{4e00}'..='\u{9fff}').contains(&c);
        let latin = |c: char| c.is_ascii_alphanumeric();
        let date = |c: char| matches!(c, '年' | '月' | '日');
        let chars: Vec<char> = s.chars().collect();
        chars.windows(2).find_map(|w| {
            let (a, b) = (w[0], w[1]);
            let bad = (han(a) && latin(b) && !(a.is_ascii_digit() || date(a)))
                || (latin(a) && han(b) && !(a.is_ascii_digit() && date(b)));
            bad.then(|| format!("{a}{b}"))
        })
    }

    #[test]
    fn translations_keep_the_layout_and_the_copy_rules() {
        let english = all();
        for lang in [Locale::De, Locale::ZhCn] {
            for (en, email) in english.iter().zip(all_in(lang)) {
                let kind = email.kind.as_str();
                let (r, r_en) = (email.render(&instance()), en.render(&instance()));
                let c = &email.content;
                assert_eq!(email.kind, en.kind);
                assert_eq!(c.reason, en.content.reason, "{kind}");
                assert_eq!(
                    c.sentence.is_some(),
                    en.content.sentence.is_some(),
                    "{kind}"
                );
                assert_eq!(c.note.is_some(), en.content.note.is_some(), "{kind}");
                assert_eq!(
                    c.action.as_ref().map(|a| &a.url),
                    en.content.action.as_ref().map(|a| &a.url),
                    "{kind}"
                );
                assert_eq!(skeleton(&r.html), skeleton(&r_en.html), "{kind}");
                let tag = lang.tag();
                assert!(r.html.contains(&format!(r#"<html lang="{tag}""#)), "{kind}");
                assert!(
                    r.html.contains(&format!(r#"lang="{tag}" style="#)),
                    "{kind}"
                );
                assert!(r.text.starts_with(&c.heading), "{kind}");
                assert!(!visible_text(&r.html).contains("://"), "{kind}");
                assert!(!r.text.contains("Sent by"), "{kind}");
                assert!(
                    email.subject.chars().count() <= 69,
                    "{kind}: {}",
                    email.subject
                );
                assert!(c.heading.chars().count() <= 55, "{kind}: {}", c.heading);
                let stop = if lang == Locale::ZhCn { "。" } else { "." };
                for line in [&c.sentence, &c.note].into_iter().flatten() {
                    assert!(line.chars().count() <= 115, "{kind}: {line}");
                    assert!(line.ends_with(stop), "{kind}: {line}");
                    let body = without_german_abbreviations(line.trim_end_matches(stop));
                    assert!(
                        !body.contains(". ") && !body.contains('。'),
                        "{kind}: {line}"
                    );
                }
                for text in [&email.subject, &c.heading] {
                    assert!(
                        !text.ends_with('.') && !text.ends_with('。'),
                        "{kind}: {text}"
                    );
                }
                if lang == Locale::ZhCn {
                    let all = [
                        Some(&email.subject),
                        Some(&c.heading),
                        c.sentence.as_ref(),
                        c.note.as_ref(),
                    ];
                    for text in all.into_iter().flatten() {
                        assert!(!text.contains([',', ';', ':', '?', '!']), "{kind}: {text}");
                        assert_eq!(unspaced_seam(text), None, "{kind}: {text}");
                    }
                    if let Some(a) = &c.action {
                        assert_eq!(unspaced_seam(a.label), None, "{kind}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_footer_speaks_the_language() {
        let footer = |lang, email: fn(Locale, &'static str) -> Email| {
            email(lang, TO)
                .render(&instance())
                .text
                .lines()
                .last()
                .unwrap()
                .to_owned()
        };
        assert_eq!(
            footer(Locale::De, password_changed),
            "Gesendet von Kaeso unter kaeso.example.com; Sicherheitshinweise werden immer gesendet."
        );
        assert_eq!(
            footer(Locale::ZhCn, password_changed),
            "此邮件由 kaeso.example.com 上的 Kaeso 发送；安全通知始终会发送。"
        );
        assert_eq!(
            footer(Locale::ZhCn, test),
            "此邮件由 kaeso.example.com 上的 Kaeso 发送。"
        );
        let html = password_changed(Locale::ZhCn, TO).render(&instance()).html;
        assert!(html.contains(
            r#"此邮件由 <a href="https://kaeso.example.com/" style="color:#6b6b6b;text-decoration:none;">kaeso.example.com</a> 上的 Kaeso 发送；安全通知始终会发送。"#
        ));
    }

    #[test]
    fn invitations_name_the_preset_in_each_language() {
        let sentence = |lang, preset| {
            invitation(lang, TO, "Ada", "Acme", preset, URL)
                .content
                .sentence
                .unwrap_or_default()
        };
        assert_eq!(
            sentence(Locale::De, "admin"),
            "Ada hat Sie eingeladen, als Admin beizutreten."
        );
        assert_eq!(
            sentence(Locale::De, "billing"),
            "Ada hat Sie eingeladen, mit Zugriff auf die Abrechnung beizutreten."
        );
        assert_eq!(
            sentence(Locale::ZhCn, "developer"),
            "Ada 邀请您以开发者身份加入。"
        );
        assert_eq!(
            sentence(Locale::ZhCn, "Data team"),
            "Ada 邀请您以 Data team 身份加入。"
        );
        assert_eq!(
            sentence(Locale::ZhCn, "数据组"),
            "Ada 邀请您以数据组身份加入。"
        );
    }

    #[test]
    fn who_did_it_is_named_in_each_language() {
        let sentence = |lang, by| {
            sessions_ended(lang, TO, by)
                .content
                .sentence
                .unwrap_or_default()
        };
        assert_eq!(
            sentence(Locale::En, Actor::InstallAdministrator),
            "An administrator of this Kaeso install ended every session of your account; sign in again to continue."
        );
        assert_eq!(
            sentence(Locale::De, Actor::InstallAdministrator),
            "Ein Admin dieser Kaeso-Instanz hat alle Sitzungen Ihres Kontos beendet; melden Sie sich erneut an."
        );
        assert_eq!(
            sentence(Locale::ZhCn, Actor::Operator),
            "此 Kaeso 实例的运营方结束了您账户的所有会话；请重新登录以继续。"
        );
        assert_eq!(
            sentence(Locale::ZhCn, Actor::Person("Ada")),
            "Ada 结束了您账户的所有会话；请重新登录以继续。"
        );
        for (actor, en) in [
            (Actor::Member, "A member"),
            (Actor::Owner, "An owner"),
            (Actor::OrgAdmin("Acme"), "An admin of Acme"),
            (Actor::Administrator, "An administrator"),
            (Actor::Operator, "The operator of this Kaeso install"),
        ] {
            assert_eq!(actor.name(Locale::En), en);
        }
        assert_eq!(Actor::OrgAdmin("Acme").name(Locale::ZhCn), "Acme 的管理员");
    }

    #[test]
    fn budgets_are_described_in_each_language() {
        let b = |kind, period, amount: &str| Budget {
            kind,
            period,
            amount: amount.to_owned(),
            currency: "USD".to_owned(),
            rolling: None,
            measure: LimitMeasure::All,
        };
        let tokens = b(LimitKind::TokenBudget, LimitPeriod::Day, "1500000");
        assert_eq!(tokens.english(), "daily token budget of 1500000 tokens");
        assert_eq!(
            tokens.english_grouped(),
            "daily token budget of 1,500,000 tokens"
        );
        assert_eq!(tokens.german_genitive(), "Tagesbudgets von 1.500.000 Token");
        assert_eq!(tokens.chinese(), "每日 Token 预算（1,500,000 个 Token）");
        let rate = b(LimitKind::RequestRate, LimitPeriod::Minute, "600");
        assert_eq!(rate.english(), "request rate of 600 requests per minute");
        assert_eq!(
            rate.german_genitive(),
            "Ratenlimits von 600 Anfragen pro Minute"
        );
        assert_eq!(rate.chinese(), "速率限制（每分钟 600 次请求）");
        let spend = b(LimitKind::SpendBudget, LimitPeriod::Total, "12.5");
        assert_eq!(spend.english(), "total spend budget of 12.5 USD");
        assert_eq!(spend.per_period(Locale::En), "12.5 USD in total");
        let euros = Budget {
            currency: "EUR".to_owned(),
            ..b(LimitKind::SpendBudget, LimitPeriod::Month, "40")
        };
        assert_eq!(euros.english(), "monthly spend budget of 40 EUR");
        assert_eq!(euros.per_period(Locale::De), "40 EUR pro Monat");
        assert_eq!(tokens.per_period(Locale::De), "1.500.000 Token pro Tag");
        assert_eq!(rate.per_period(Locale::ZhCn), "每分钟 600 次请求");
        assert_eq!(tokens.per_period(Locale::ZhCn), "每日 1,500,000 个 Token");
        let requests = b(LimitKind::RequestBudget, LimitPeriod::Week, "5000");
        assert_eq!(requests.english(), "weekly request budget of 5000 requests");
        assert_eq!(
            requests.german_genitive(),
            "Wochenbudgets von 5.000 Anfragen"
        );
        assert_eq!(requests.chinese(), "每周请求预算（5,000 次请求）");
        assert_eq!(requests.per_period(Locale::En), "5,000 requests per week");
        let output = Budget {
            measure: LimitMeasure::Output,
            ..b(LimitKind::TokenBudget, LimitPeriod::Hour, "2000")
        };
        assert_eq!(
            output.english(),
            "hourly output token budget of 2000 tokens"
        );
        assert_eq!(
            output.german_accusative(),
            "Stundenbudget von 2.000 Output-Token"
        );
        assert_eq!(output.chinese(), "每小时 Token 预算（2,000 个输出 Token）");
        let rolling = Budget {
            rolling: Some(7),
            ..b(LimitKind::SpendBudget, LimitPeriod::Day, "100")
        };
        assert_eq!(rolling.english(), "spend budget of 100 USD over 7 days");
        assert_eq!(rolling.german_genitive(), "Budgets von 100 USD über 7 Tage");
        assert_eq!(rolling.chinese(), "支出预算（最近 7 天）（100 USD）");
        assert_eq!(rolling.per_period(Locale::En), "100 USD over 7 days");
        let hours = Budget {
            rolling: Some(1),
            ..b(LimitKind::TokenBudget, LimitPeriod::Hour, "10")
        };
        assert_eq!(hours.per_period(Locale::De), "10 Token über 1 Stunde");
        let session = b(LimitKind::SpendBudget, LimitPeriod::Session, "5");
        assert_eq!(session.english(), "spend budget of 5 USD per session");
        assert_eq!(session.german_genitive(), "Budgets von 5 USD pro Sitzung");
        assert_eq!(session.chinese(), "每个会话的支出预算（5 USD）");
        assert_eq!(session.per_period(Locale::ZhCn), "每个会话 5 USD");
        let tools = b(LimitKind::ToolCallBudget, LimitPeriod::Session, "300");
        assert_eq!(
            tools.english(),
            "tool call budget of 300 tool calls per session"
        );
        assert_eq!(
            tools.german_accusative(),
            "Budget von 300 Tool-Aufrufen pro Sitzung"
        );
        assert_eq!(tools.chinese(), "每个会话的工具调用预算（300 次工具调用）");
        let minutes = b(LimitKind::Duration, LimitPeriod::Session, "120");
        assert_eq!(minutes.english(), "duration of 120 minutes per session");
        assert_eq!(
            minutes.german_genitive(),
            "Zeitlimits von 120 Minuten pro Sitzung"
        );
        assert_eq!(minutes.chinese(), "每个会话的时长上限（120 分钟）");
        let session_tokens = b(LimitKind::TokenBudget, LimitPeriod::Session, "1000");
        assert_eq!(
            session_tokens.chinese(),
            "每个会话的 Token 预算（1,000 个 Token）"
        );
        let alert = |lang| {
            budget_alert(
                lang,
                TO,
                &BudgetAlert {
                    organization: "Acme",
                    project: "Checkout",
                    scope: BudgetScope::Key("ci-deploy"),
                    budget: &spend,
                    percent: 90,
                    used: "11.25",
                    resets: None,
                },
                URL,
            )
        };
        let sentence = |lang| alert(lang).content.sentence.unwrap_or_default();
        assert_eq!(
            sentence(Locale::En),
            "The API key ci-deploy has used 90% of its total spend budget of 12.5 USD."
        );
        assert_eq!(
            sentence(Locale::De),
            "Der API-Schlüssel ci-deploy hat 90\u{a0}% des Gesamtbudgets von 12,5 USD verbraucht."
        );
        assert_eq!(
            sentence(Locale::ZhCn),
            "API 密钥 ci-deploy 的总支出预算（12.5 USD）已用 90%。"
        );
        assert_eq!(
            alert(Locale::En).content.heading,
            "Key ci-deploy used 90% of its total spend budget"
        );
        let text = alert(Locale::En).render(&instance()).text;
        for line in [
            "Organization: Acme",
            "Project: Checkout",
            "Applies to: The API key ci-deploy",
            "Budget: 12.5 USD in total",
            "Used: 11.25 USD (90%)",
            "Resets: never",
        ] {
            assert!(text.contains(line), "{line}\n{text}");
        }
        let member = budget_alert(
            Locale::En,
            TO,
            &BudgetAlert {
                organization: "Acme",
                project: "Checkout",
                scope: BudgetScope::Member("Grace Hopper"),
                budget: &tokens,
                percent: 50,
                used: "750000",
                resets: Some((datetime!(2026 - 11 - 08 0:00 +1), "Europe/Berlin")),
            },
            URL,
        );
        assert_eq!(
            member.subject,
            "Grace Hopper used 50% of the daily token budget"
        );
        let text = member.render(&instance()).text;
        assert!(text.contains("Applies to: Grace Hopper\n"), "{text}");
        assert!(text.contains("Used: 750,000 tokens (50%)\n"), "{text}");
        assert!(
            text.contains("Resets: 8 Nov 2026, 00:00 Europe/Berlin\n"),
            "{text}"
        );
    }

    #[test]
    fn provider_key_notices_say_who_refused_what_and_why() {
        use crate::notices::*;
        let links = Links {
            settings: "https://kaeso.example.com/settings/account/notifications".to_owned(),
            unsubscribe: None,
        };
        let projects = ["Checkout".to_owned()];
        let key = Credential {
            organization: "Acme",
            provider: "Anthropic",
            name: "Logicplanes",
            last4: Some("8QAA"),
            account: None,
            default: false,
            projects: &projects,
            last_used: None,
            zone: "Europe/Berlin",
        };
        let account = Credential {
            provider: "OpenAI",
            name: "Team",
            last4: None,
            account: Some("ada@example.com"),
            projects: &[],
            ..key.clone()
        };
        let refused = |answer| ProviderKey::Refused {
            answer,
            first: datetime!(2026 - 11 - 07 09:10 UTC),
            last: datetime!(2026 - 11 - 07 09:12 UTC),
        };
        let billing = Answer {
            status: 402,
            message: "Your credit balance is too low.",
            billing: true,
        };
        let auth = Answer {
            status: 401,
            message: "invalid x-api-key",
            billing: false,
        };
        let mail = |lang, key: &Credential<'_>, change| {
            notice(
                lang,
                TO,
                Some(at("Acme")),
                &Fact::ProviderKey { key, change },
                Because::Right("provider_credentials.replace"),
                URL,
                &links,
            )
        };
        let en = mail(Locale::En, &key, refused(billing));
        assert_eq!(
            en.subject,
            "[Acme] Anthropic key Logicplanes keeps being refused"
        );
        assert_eq!(
            en.content.sentence.as_deref(),
            Some(
                "Anthropic refused Logicplanes (…8QAA) three times over billing; add credit or replace the key."
            )
        );
        let text = en.render(&instance()).text;
        for line in [
            "Key: Logicplanes (…8QAA)\n",
            "Used by: Checkout\n",
            "Provider's answer: HTTP 402: Your credit balance is too low.\n",
            "First refused: 7 Nov 2026, 09:10 Europe/Berlin\n",
            "Last refused: 7 Nov 2026, 09:12 Europe/Berlin\n",
            "Last used: never\n",
        ] {
            assert!(text.contains(line), "{line}\n{text}");
        }
        assert_eq!(
            mail(Locale::De, &key, refused(billing))
                .content
                .sentence
                .as_deref(),
            Some(
                "Anthropic hat Logicplanes (…8QAA) dreimal wegen Abrechnung abgelehnt; Konto aufladen oder Schlüssel ersetzen."
            )
        );
        assert_eq!(
            mail(Locale::ZhCn, &key, refused(billing))
                .content
                .sentence
                .as_deref(),
            Some(
                "Anthropic 因账单问题连续三次拒绝了 Logicplanes（…8QAA）；请为账户充值或替换密钥。"
            )
        );
        let account_mail = mail(Locale::En, &account, refused(auth));
        assert_eq!(
            account_mail.content.heading,
            "OpenAI account Team keeps being refused"
        );
        assert_eq!(
            account_mail.content.sentence.as_deref(),
            Some(
                "OpenAI refused the account Team (ada@example.com) three times in a row; sign in to it again."
            )
        );
        let text = account_mail.render(&instance()).text;
        assert!(text.contains("Account: Team (ada@example.com)\n"), "{text}");
        assert!(text.contains("Used by: No project\n"), "{text}");
        let signed_out = mail(
            Locale::En,
            &account,
            ProviderKey::SignedOut {
                at: datetime!(2026 - 11 - 07 09:12 UTC),
            },
        );
        assert_eq!(signed_out.subject, "[Acme] OpenAI account Team signed out");
        assert_eq!(
            signed_out.content.sentence.as_deref(),
            Some(
                "OpenAI ended the session of the account Team (ada@example.com); sign in to it again."
            )
        );
        let text = signed_out.render(&instance()).text;
        assert!(
            text.contains("Signed out: 7 Nov 2026, 09:12 Europe/Berlin\n"),
            "{text}"
        );
        assert!(!text.contains("refused"), "{text}");
        let de = mail(
            Locale::De,
            &account,
            ProviderKey::SignedOut {
                at: datetime!(2026 - 11 - 07 09:12 UTC),
            },
        );
        assert_eq!(de.content.heading, "OpenAI-Konto Team ist abgemeldet");
        let zh = mail(
            Locale::ZhCn,
            &account,
            ProviderKey::SignedOut {
                at: datetime!(2026 - 11 - 07 09:12 UTC),
            },
        );
        assert_eq!(zh.content.heading, "OpenAI 账户 Team 已退出登录");
        assert_eq!(
            zh.content.sentence.as_deref(),
            Some("OpenAI 结束了账户 Team（ada@example.com）的会话；请重新登录。")
        );
        for lang in Locale::ALL {
            for email in [
                mail(lang, &key, refused(billing)),
                mail(lang, &account, refused(billing)),
                mail(lang, &account, refused(auth)),
            ] {
                let c = &email.content;
                let limit = if lang == Locale::En { 100 } else { 115 };
                let sentence = c.sentence.as_deref().unwrap_or_default();
                assert!(sentence.chars().count() <= limit, "{sentence}");
                assert!(c.heading.chars().count() <= 55, "{}", c.heading);
                assert_eq!(c.details.len(), 8, "{}", lang.tag());
            }
        }
    }

    #[test]
    fn price_changes_list_each_price_that_moved() {
        use crate::notices::*;
        let links = Links {
            settings: "https://kaeso.example.com/settings/account/notifications".to_owned(),
            unsubscribe: None,
        };
        let fact = Fact::Model {
            provider: "OpenAI",
            project: "Checkout",
            model: "gpt-4o",
            change: ModelChange::Price(vec![
                PriceChange {
                    price: Price::Input,
                    from: Some("2.5".to_owned()),
                    to: Some("2".to_owned()),
                },
                PriceChange {
                    price: Price::CacheWrite,
                    from: None,
                    to: Some("3.75".to_owned()),
                },
            ]),
        };
        let mail = |lang| {
            notice(
                lang,
                TO,
                Some(at("Checkout")),
                &fact,
                Because::Right("models.manage"),
                URL,
                &links,
            )
            .render(&instance())
            .text
        };
        let en = mail(Locale::En);
        assert!(
            en.contains("OpenAI changed the price of gpt-4o; costs from now on use it."),
            "{en}"
        );
        assert!(
            en.contains("Input price: 2.5 → 2 USD per million tokens\n"),
            "{en}"
        );
        assert!(
            en.contains("Cache write price: — → 3.75 USD per million tokens\n"),
            "{en}"
        );
        assert!(!en.contains("Output price"), "{en}");
        let de = mail(Locale::De);
        assert!(
            de.contains("Eingabepreis: 2,5 → 2 USD pro Million Token\n"),
            "{de}"
        );
        let zh = mail(Locale::ZhCn);
        assert!(zh.contains("输入价格： 每百万 Token 2.5 → 2 USD\n"), "{zh}");
        let delisted = Fact::Model {
            provider: "OpenAI",
            project: "Checkout",
            model: "gpt-4o",
            change: ModelChange::Delisted,
        };
        let text = notice(
            Locale::En,
            TO,
            Some(at("Checkout")),
            &delisted,
            Because::Right("models.manage"),
            URL,
            &links,
        )
        .render(&instance())
        .text;
        assert!(
            text.contains("OpenAI delisted gpt-4o; requests to it from Checkout may fail."),
            "{text}"
        );
        assert!(text.contains("Provider: OpenAI\nModel: gpt-4o\n"), "{text}");
    }

    #[test]
    fn detail_labels_follow_each_language() {
        use crate::layout::Label;
        for label in [
            Label::Organization,
            Label::Project,
            Label::AppliesTo,
            Label::Budget,
            Label::Used,
            Label::Resets,
            Label::Provider,
            Label::Key,
            Label::Account,
            Label::UsedBy,
            Label::Answer,
            Label::FirstRefused,
            Label::LastRefused,
            Label::LastUsed,
            Label::SignedOut,
            Label::Model,
            Label::InputPrice,
            Label::OutputPrice,
            Label::CacheReadPrice,
            Label::CacheWritePrice,
            Label::CacheWriteHourPrice,
        ] {
            let (en, de, zh) = (
                label.text(Locale::En),
                label.text(Locale::De),
                label.text(Locale::ZhCn),
            );
            assert!(en != de || en == "Budget", "{en}");
            assert_ne!(en, zh, "{en}");
            for text in [en, de, zh] {
                assert!(!text.ends_with(':') && !text.ends_with('：'), "{text}");
                assert!(text.chars().count() <= 40, "{text}");
            }
            assert!(!zh.contains([',', ';', ':', '?', '!']), "{zh}");
            assert_eq!(unspaced_seam(zh), None, "{zh}");
        }
    }

    #[test]
    fn details_name_the_facts_in_text_and_html() {
        let email = budget_alert(
            Locale::De,
            TO,
            &alert(&monthly_spend("50"), BudgetScope::Project, 80),
            URL,
        );
        let r = email.render(&instance());
        assert!(
            r.text.contains(
                "Organisation: Acme\nProjekt: Checkout\nGilt für: Das ganze Projekt\nBudget: 50 USD pro Monat\nVerbraucht: 40 USD (80\u{a0}%)\nZurückgesetzt: 1. Dez. 2026, 00:00 UTC\n\nLimits öffnen:"
            ),
            "{}",
            r.text
        );
        assert!(r.html.contains(">Verbraucht</td>"));
        assert!(r.html.contains(">40 USD (80\u{a0}%)</td>"));
        let labels = r
            .html
            .matches("class=\"k-tertiary k-dt\" width=\"104\"")
            .count();
        assert_eq!(labels, 6);
        let zh = budget_alert(
            Locale::ZhCn,
            TO,
            &alert(&monthly_spend("50"), BudgetScope::Project, 80),
            URL,
        )
        .render(&instance())
        .text;
        assert!(zh.contains("已用： 40 USD（80%）\n"), "{zh}");
        assert!(zh.contains("重置时间： 2026年12月1日 00:00 UTC\n"), "{zh}");
    }

    #[test]
    fn no_sentence_stays_english_and_german_is_formal() {
        let informal = [
            "du", "dich", "dir", "dein", "deine", "deinen", "deinem", "deiner",
        ];
        let english = all();
        for lang in [Locale::De, Locale::ZhCn] {
            for (en, email) in english.iter().zip(all_in(lang)) {
                let kind = email.kind.as_str();
                let (c, c_en) = (&email.content, &en.content);
                assert_ne!(email.subject, en.subject, "{kind}");
                assert_ne!(c.heading, c_en.heading, "{kind}");
                let pairs = [
                    (c.sentence.as_deref(), c_en.sentence.as_deref()),
                    (c.note.as_deref(), c_en.note.as_deref()),
                    (
                        c.action.as_ref().map(|a| a.label),
                        c_en.action.as_ref().map(|a| a.label),
                    ),
                ];
                for (translated, source) in pairs {
                    if let (Some(t), Some(e)) = (translated, source) {
                        assert_ne!(t, e, "{kind}");
                    }
                }
                if lang == Locale::De {
                    let text = email.render(&instance()).text;
                    for word in text.split(|ch: char| !ch.is_alphabetic()) {
                        assert!(
                            !informal.contains(&word.to_lowercase().as_str()),
                            "{kind}: {word}"
                        );
                        assert_ne!(word, "Tokens", "{kind}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_project_without_spend_draws_no_bar() {
        use crate::notices::*;
        let links = Links {
            settings: "https://kaeso.example.com/settings".to_owned(),
            unsubscribe: None,
        };
        let project = |name: &str, cost: &str| ProjectUse {
            organization: "Acme".to_owned(),
            name: name.to_owned(),
            requests: None,
            cost: Some(Amount::new(cost, "USD")),
        };
        let email = notice(
            Locale::En,
            TO,
            None,
            &Fact::CostReport {
                month: date!(2026 - 10 - 01),
                total: &Amount::new("300.00", "USD"),
                projects: vec![project("Checkout", "300.00"), project("Support", "0.00")],
            },
            Because::Right("costs.org.view"),
            URL,
            &links,
        );
        let html = email.render(&instance()).html;
        assert_eq!(html.matches("line-height:6px;").count(), 1);
        assert_eq!(
            html.matches("width=\"100%\" bgcolor=\"#0a0a0a\"").count(),
            1
        );
    }

    #[test]
    fn only_the_release_notes_lines_are_marked_english() {
        for lang in [Locale::De, Locale::ZhCn] {
            let emails = all_in(lang);
            let email = emails
                .iter()
                .find(|e| e.kind == EmailKind::InstanceUpdates && !e.content.list.items.is_empty())
                .unwrap();
            let html = email.render(&instance()).html;
            assert_eq!(
                html.matches("lang=\"en\"").count(),
                email.content.list.items.len()
            );
            assert!(!html.contains("<table lang=\"en\""));
            assert!(!html.contains("border=\"0\" lang=\"en\""));
        }
    }

    #[test]
    fn outlook_gets_a_shape_for_each_button() {
        for email in all_in(Locale::En) {
            let html = email.render(&instance()).html;
            let buttons = [
                email.content.action.as_ref().map(|a| a.url.as_str()),
                email.content.link.as_ref().map(|l| l.url.as_str()),
            ];
            for url in buttons.into_iter().flatten() {
                assert!(html.contains(&format!("<v:roundrect xmlns:v=\"urn:schemas-microsoft-com:vml\" xmlns:w=\"urn:schemas-microsoft-com:office:word\" href=\"{url}\"")), "{url}");
            }
            assert_eq!(
                html.matches("<v:roundrect").count(),
                buttons.iter().flatten().count()
            );
        }
    }

    #[test]
    fn the_outlook_button_fits_each_language() {
        for lang in Locale::ALL {
            for email in all_in(lang) {
                if let Some(a) = &email.content.action {
                    let html = email.render(&instance()).html;
                    let min: usize = a
                        .label
                        .chars()
                        .map(|c| if c >= '\u{2e80}' { 15 } else { 9 })
                        .sum::<usize>()
                        + 44;
                    let at = html.find("v-text-anchor:middle;width:").unwrap() + 27;
                    let width: usize = html[at..].split("px").next().unwrap().parse().unwrap();
                    assert!(width >= min, "{}: {} < {min}", a.label, width);
                }
            }
        }
    }
}
