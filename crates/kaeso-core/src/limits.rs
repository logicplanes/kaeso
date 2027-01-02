use rust_decimal::Decimal;
use serde::{Deserialize, Deserializer, Serialize};
use time::{OffsetDateTime, Time};
use uuid::Uuid;

use crate::catalogue::Fields;
use crate::currency::RateBook;

pub mod counters;
pub mod window;

pub use window::{Past, Resets, Since, Weekday};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    RequestRate,
    TokenRate,
    TokenBudget,
    SpendBudget,
    ToolCallRate,
    RequestBudget,
    /// The tool calls the models of one session make in their replies.
    ToolCallBudget,
    /// How long one session may run, in minutes from its first request.
    Duration,
}

impl Kind {
    pub const ALL: [Kind; 8] = [
        Kind::RequestRate,
        Kind::TokenRate,
        Kind::TokenBudget,
        Kind::SpendBudget,
        Kind::ToolCallRate,
        Kind::RequestBudget,
        Kind::ToolCallBudget,
        Kind::Duration,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Kind::RequestRate => "request_rate",
            Kind::TokenRate => "token_rate",
            Kind::TokenBudget => "token_budget",
            Kind::SpendBudget => "spend_budget",
            Kind::ToolCallRate => "tool_call_rate",
            Kind::RequestBudget => "request_budget",
            Kind::ToolCallBudget => "tool_call_budget",
            Kind::Duration => "duration",
        }
    }

    pub fn parse(s: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.as_str() == s)
    }

    /// Counts what one session does, so it is only a session's limit.
    pub fn only_per_session(self) -> bool {
        matches!(self, Kind::ToolCallBudget | Kind::Duration)
    }

    pub fn is_rate(self) -> bool {
        matches!(
            self,
            Kind::RequestRate | Kind::TokenRate | Kind::ToolCallRate
        )
    }

    pub fn default_thresholds(self) -> Vec<u8> {
        if self.is_rate() {
            Vec::new()
        } else {
            vec![50, 80, 100]
        }
    }

    /// The thresholds a new limit alerts at unless it names its own: none for a session's,
    /// whose every session would alert on its own.
    pub fn default_thresholds_in(self, period: Period) -> Vec<u8> {
        if period == Period::Session {
            Vec::new()
        } else {
            self.default_thresholds()
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Kind::RequestRate => "request rate",
            Kind::TokenRate => "token rate",
            Kind::TokenBudget => "token budget",
            Kind::SpendBudget => "spend budget",
            Kind::ToolCallRate => "tool call rate",
            Kind::RequestBudget => "request budget",
            Kind::ToolCallBudget => "tool call budget",
            Kind::Duration => "duration",
        }
    }

    /// Whether it counts tokens, so a measure can pick which.
    pub fn counts_tokens(self) -> bool {
        matches!(self, Kind::TokenRate | Kind::TokenBudget)
    }
}

/// Which of a request's tokens a token limit counts: all of them, or only its input, its output
/// or what it read from and wrote to the provider's cache.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Measure {
    #[default]
    All,
    Input,
    Output,
    Cached,
}

impl Measure {
    pub fn as_str(self) -> &'static str {
        match self {
            Measure::All => "all",
            Measure::Input => "input",
            Measure::Output => "output",
            Measure::Cached => "cached",
        }
    }

    pub fn parse(s: &str) -> Option<Measure> {
        [
            Measure::All,
            Measure::Input,
            Measure::Output,
            Measure::Cached,
        ]
        .into_iter()
        .find(|m| m.as_str() == s)
    }

    /// The tokens it counts of a request's input, output, cache reads and cache writes.
    pub fn of(self, input: i64, output: i64, cache_read: i64, cache_write: i64) -> i64 {
        match self {
            Measure::All => input
                .saturating_add(output)
                .saturating_add(cache_read)
                .saturating_add(cache_write),
            Measure::Input => input,
            Measure::Output => output,
            Measure::Cached => cache_read.saturating_add(cache_write),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Period {
    Minute,
    Hour,
    Day,
    Week,
    Month,
    Total,
    /// Each agent session on its own, from its first request to its last.
    Session,
}

impl Period {
    pub const ALL: [Period; 7] = [
        Period::Minute,
        Period::Hour,
        Period::Day,
        Period::Week,
        Period::Month,
        Period::Total,
        Period::Session,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Period::Minute => "minute",
            Period::Hour => "hour",
            Period::Day => "day",
            Period::Week => "week",
            Period::Month => "month",
            Period::Total => "total",
            Period::Session => "session",
        }
    }

    pub fn parse(s: &str) -> Option<Period> {
        Period::ALL.into_iter().find(|p| p.as_str() == s)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Org,
    /// The members of one of the organization's groups: together, or each on their own. Ordered
    /// from the widest to the narrowest, so a group is narrower than its organization and wider
    /// than a project.
    Group,
    Project,
    Member,
    Key,
}

impl Level {
    pub fn as_str(self) -> &'static str {
        match self {
            Level::Org => "org",
            Level::Project => "project",
            Level::Member => "member",
            Level::Key => "key",
            Level::Group => "group",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "type", content = "id")]
pub enum Subject {
    Org(Uuid),
    Project(Uuid),
    User(Uuid),
    ServiceAccount(Uuid),
    Key(Uuid),
    /// One of the organization's groups: what its members use counts.
    Group(Uuid),
}

impl Subject {
    pub fn level(self) -> Level {
        match self {
            Subject::Org(_) => Level::Org,
            Subject::Project(_) => Level::Project,
            Subject::User(_) | Subject::ServiceAccount(_) => Level::Member,
            Subject::Key(_) => Level::Key,
            Subject::Group(_) => Level::Group,
        }
    }
}

/// A catalogue model a limit names, with the provider that serves it.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ScopedModel {
    pub id: Uuid,
    pub provider: String,
    // The provider's model the entry calls, so an organization's limit on it covers this one.
    #[serde(default)]
    pub called: String,
}

/// A provider's model an organization's limit names, as every project's catalogue calls it.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct NamedModel {
    pub provider: String,
    pub model: String,
}

impl NamedModel {
    /// `provider/model`, as the Model API names a model.
    pub fn parse(s: &str) -> Option<NamedModel> {
        let (provider, model) = s.split_once('/')?;
        let valid = crate::provider::ProviderId::is_valid(provider)
            && provider.len() <= 40
            && (1..=200).contains(&model.len());
        valid.then(|| NamedModel {
            provider: provider.to_owned(),
            model: model.to_owned(),
        })
    }
}

impl std::fmt::Display for NamedModel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/{}", self.provider, self.model)
    }
}

/// What a limit counts: every request when empty, else only the requests served by one of its
/// models or by one of its providers.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Scope {
    pub models: Vec<ScopedModel>,
    #[serde(default)]
    pub named: Vec<NamedModel>,
    pub providers: Vec<String>,
}

/// The catalogue model, the provider's model it calls and the provider that serve a request, as
/// limits see it. Observed requests may have no catalogue model; a request that reached no
/// provider has no target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target<'a> {
    pub model: Option<Uuid>,
    pub model_id: &'a str,
    pub provider: &'a str,
}

impl<'a> Target<'a> {
    pub fn new(model: Uuid, model_id: &'a str, provider: &'a str) -> Target<'a> {
        Target {
            model: Some(model),
            model_id,
            provider,
        }
    }
}

pub const MAX_SCOPE: usize = 100;

impl Scope {
    pub fn new(mut models: Vec<ScopedModel>, mut providers: Vec<String>) -> Scope {
        models.sort();
        models.dedup_by(|a, b| a.id == b.id);
        providers.sort();
        providers.dedup();
        Scope {
            models,
            named: Vec::new(),
            providers,
        }
    }

    pub fn with_named(mut self, mut named: Vec<NamedModel>) -> Scope {
        named.sort();
        named.dedup();
        self.named = named;
        self
    }

    pub fn is_every(&self) -> bool {
        self.models.is_empty() && self.named.is_empty() && self.providers.is_empty()
    }

    pub fn entries(&self) -> usize {
        self.models.len() + self.named.len() + self.providers.len()
    }

    fn names_model(&self, provider: &str, model: &str) -> bool {
        self.named
            .iter()
            .any(|n| n.provider == provider && n.model == model)
    }

    pub fn model_ids(&self) -> Vec<Uuid> {
        self.models.iter().map(|m| m.id).collect()
    }

    pub fn names_provider(&self, provider: &str) -> bool {
        !provider.is_empty() && self.providers.iter().any(|p| p == provider)
    }

    pub fn matches(&self, target: Target<'_>) -> bool {
        self.is_every()
            || target
                .model
                .is_some_and(|m| self.models.iter().any(|s| s.id == m))
            || self.names_provider(target.provider)
            || self.names_model(target.provider, target.model_id)
    }

    /// Whether every request `other` counts is counted here too: a model is covered by itself,
    /// by the provider's model it calls or by its provider.
    pub fn covers(&self, other: &Scope) -> bool {
        self.is_every()
            || (!other.is_every()
                && other.providers.iter().all(|p| self.names_provider(p))
                && other.models.iter().all(|m| {
                    self.models.iter().any(|s| s.id == m.id)
                        || self.names_provider(&m.provider)
                        || self.names_model(&m.provider, &m.called)
                })
                && other.named.iter().all(|n| {
                    self.names_provider(&n.provider) || self.names_model(&n.provider, &n.model)
                }))
    }

    pub fn fingerprint(&self) -> Option<String> {
        (!self.is_every()).then(|| format!("s{:016x}", self.entries_hash()))
    }

    fn entries_hash(&self) -> u64 {
        self.models
            .iter()
            .map(|m| fnv(b'm', m.id.as_bytes()))
            .chain(
                self.named
                    .iter()
                    .map(|n| fnv(b'n', n.to_string().as_bytes())),
            )
            .chain(self.providers.iter().map(|p| fnv(b'p', p.as_bytes())))
            .fold(0u64, u64::wrapping_add)
    }

    /// Two scopes that count the same requests, whatever their order.
    pub fn same(&self, other: &Scope) -> bool {
        let ids = |s: &Scope| s.models.iter().map(|m| m.id).collect::<Vec<_>>();
        ids(self) == ids(other) && self.named == other.named && self.providers == other.providers
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Limit {
    pub id: Uuid,
    pub subject: Subject,
    pub kind: Kind,
    // Required, so a shared cache entry an earlier release wrote, with a single `model`, never
    // reads as a limit for every request: it fails to parse and is loaded from PostgreSQL.
    pub scope: Scope,
    pub period: Period,
    /// The last this many hours, or days for a daily period, instead of the calendar window.
    #[serde(default)]
    pub rolling: Option<u16>,
    #[serde(default)]
    pub resets: Resets,
    #[serde(default)]
    pub measure: Measure,
    /// The IANA time zone its calendar windows follow: its organization's, else the instance's.
    #[serde(default)]
    pub zone: Option<String>,
    /// When `zone` last changed, in Unix microseconds; part of a calendar counter's key.
    #[serde(default)]
    pub zone_changed: Option<i64>,
    pub amount: Decimal,
    #[serde(default)]
    pub currency: Option<String>,
    pub hard: bool,
    pub thresholds: Vec<u8>,
    // An organization's limit counts these projects, every one when empty.
    #[serde(default)]
    pub projects: Vec<Uuid>,
    /// The session a session's limit counts for one request, as [`SessionKey`] names it; set
    /// only while the request is admitted and charged, never stored or shared.
    #[serde(skip)]
    pub session: Option<SessionKey>,
    /// For a group's limit: whether each member counts on their own (`group_each`) rather than
    /// the group together.
    #[serde(default)]
    pub each: bool,
    /// The member a group's limit counts one request for, once [`Limit::bound_to`] found the
    /// request's member in the group; never stored or shared. An unbound group limit counts
    /// nothing.
    #[serde(skip)]
    pub bound: Option<Uuid>,
    /// The organization of the group a bound limit counts, whose usage alone it reads again.
    #[serde(skip)]
    pub bound_org: Option<Uuid>,
}

/// One agent session of one key and member: a hash of the client's session id with the key and
/// the member that sent it, so another key or member naming the same id counts apart, and the
/// id itself never becomes part of a counter's name.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SessionKey(String);

impl SessionKey {
    pub fn of(session: &str, key: Option<Uuid>, member: Option<Subject>) -> SessionKey {
        use sha2::Digest;
        let mut h = sha2::Sha256::new();
        h.update(key.map_or([0; 16], |k| *k.as_bytes()));
        match member {
            Some(Subject::User(u)) => {
                h.update(b"u");
                h.update(u.as_bytes());
            }
            Some(Subject::ServiceAccount(s)) => {
                h.update(b"s");
                h.update(s.as_bytes());
            }
            _ => h.update(b"-"),
        }
        h.update(b":");
        h.update(session.as_bytes());
        let digest = h.finalize();
        SessionKey(digest.iter().take(16).map(|b| format!("{b:02x}")).collect())
    }

    /// The one session that every session of a key and member shares once it has started more
    /// than [`MAX_SESSIONS_PER_DAY`] in a day, so the ids a client sends can't grow the counters
    /// without bound.
    pub fn overflow(key: Option<Uuid>, member: Option<Subject>) -> SessionKey {
        let mut k = SessionKey::of("", key, member);
        k.0.replace_range(..1, "o");
        k
    }

    /// A session as the people of its project see it, whichever key and member sent it: the one a
    /// person stops. Only someone who may stop the project's sessions names it, so a client's id
    /// still can't reach past its project.
    pub fn in_project(project: Uuid, session: &str) -> SessionKey {
        use sha2::Digest;
        let mut h = sha2::Sha256::new();
        h.update(b"p");
        h.update(project.as_bytes());
        h.update(b":");
        h.update(session.as_bytes());
        let digest = h.finalize();
        let mut k: String = digest.iter().take(16).map(|b| format!("{b:02x}")).collect();
        k.replace_range(..1, "p");
        SessionKey(k)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The new sessions one key and member start in a UTC day that each count on their own.
pub const MAX_SESSIONS_PER_DAY: u32 = 2_000;

// FNV-1a per entry, summed by the callers: order-free without sorting, and stable across processes
// and releases, unlike the standard library's hasher.
fn fnv(tag: u8, bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in std::iter::once(&tag).chain(bytes) {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

impl Limit {
    /// Whether the limit counts what this project, member and key do.
    pub fn counts(&self, project: Uuid, member: Option<Subject>, key: Option<Uuid>) -> bool {
        match self.subject {
            Subject::Org(_) => self.projects.is_empty() || self.projects.contains(&project),
            Subject::Project(p) => p == project,
            Subject::Key(k) => key == Some(k),
            Subject::Group(_) => {
                self.bound.is_some_and(|u| member == Some(Subject::User(u)))
                    && (self.projects.is_empty() || self.projects.contains(&project))
            }
            s => member == Some(s),
        }
    }

    /// This group limit bound to `user`, one of the group's members, so it counts their
    /// requests: the group's counter, or with `each` the member's own.
    pub fn bound_to(&self, org: Uuid, user: Uuid) -> Limit {
        Limit {
            bound: Some(user),
            bound_org: Some(org),
            ..self.clone()
        }
    }

    // Carries the scope and an organization's projects, so a change to what it counts counts afresh
    // and old rebuilds can't write into it. Without projects the key is the scope's alone.
    pub fn counter(&self, now: OffsetDateTime) -> String {
        if self.scope.is_every() && self.projects.is_empty() {
            return format!("lim:{}:{}", self.id, self.instance(now));
        }
        let hash = self
            .projects
            .iter()
            .map(|p| fnv(b'j', p.as_bytes()))
            .fold(self.scope.entries_hash(), u64::wrapping_add);
        format!("lim:{}:s{hash:016x}:{}", self.id, self.instance(now))
    }

    // Not scoped, so work admitted before a scope changed stays held and is released where held;
    // keyed by the window alone, so a zone change that leaves the window in place keeps them.
    pub fn holds(&self, now: OffsetDateTime) -> String {
        format!("lim:{}:{}", self.id, self.window(now))
    }

    /// How many UTC hours a rolling window counts.
    pub fn rolling_hours(&self) -> Option<u16> {
        self.rolling.map(|n| match self.period {
            Period::Day => n.saturating_mul(24),
            _ => n,
        })
    }

    /// When its window began: the calendar window's start, or a rolling window's first hour.
    pub fn start(&self, now: OffsetDateTime) -> Option<OffsetDateTime> {
        match self.rolling_hours() {
            Some(hours) => Some(window::rolling_start(hours, now)),
            None => {
                window::calendar(self.period, self.resets, &self.time_zone(), now).map(|(s, _)| s)
            }
        }
    }

    /// When its use starts afresh: a rate's next minute or its calendar window's end; a rolling
    /// window frees what it counted hour by hour instead.
    pub fn resets_at(&self, now: OffsetDateTime) -> Option<OffsetDateTime> {
        if self.rolling.is_some() {
            return None;
        }
        match self.period {
            Period::Minute => Some(now + time::Duration::MINUTE),
            _ => window::calendar(self.period, self.resets, &self.time_zone(), now).map(|(_, e)| e),
        }
    }

    /// The window `now` falls in. Days and months in UTC from midnight and the 1st keep the keys
    /// they had before zones and resets.
    pub fn window(&self, now: OffsetDateTime) -> String {
        let window = self.window_of_period(now);
        // A group's limit for each member keeps a window per member.
        match (self.each, self.bound) {
            (true, Some(member)) => format!("{window}u{}", member.simple()),
            _ => window,
        }
    }

    fn window_of_period(&self, now: OffsetDateTime) -> String {
        if self.period == Period::Session {
            return self
                .session
                .as_ref()
                .map_or_else(|| "session".to_owned(), |s| format!("x{}", s.as_str()));
        }
        if let Some(hours) = self.rolling_hours() {
            return format!("r{hours}");
        }
        let utc = window::is_utc(self.zone.as_deref()) && self.resets.hour == 0;
        match (self.period, self.start(now)) {
            (Period::Day, Some(s)) if utc => format!("d{}", s.date()),
            (Period::Month, Some(s)) if utc && self.resets.day == 1 => {
                format!("m{:04}-{:02}", s.year(), u8::from(s.month()))
            }
            (Period::Hour, Some(s)) => format!("h{}", s.unix_timestamp()),
            (Period::Day, Some(s)) => format!("d{}", s.unix_timestamp()),
            (Period::Week, Some(s)) => format!("w{}", s.unix_timestamp()),
            (Period::Month, Some(s)) => format!("m{}", s.unix_timestamp()),
            _ => self.period.as_str().to_owned(),
        }
    }

    /// The window's count, as part of its counter's key: once the zone has changed, a calendar
    /// window carries when, so a zone that comes back counts afresh instead of resuming.
    pub fn instance(&self, now: OffsetDateTime) -> String {
        let window = self.window(now);
        match self.zone_changed {
            Some(t) if self.rolling.is_none() && self.start(now).is_some() => {
                format!("{window}z{t}")
            }
            _ => window,
        }
    }

    /// Where its past use is read from: whole UTC days when its window starts at UTC midnight,
    /// hours otherwise.
    pub fn since(&self, now: OffsetDateTime) -> Since {
        match self.start(now) {
            None => Since::Ever,
            Some(s) if self.rolling.is_none() && s.time() == Time::MIDNIGHT => {
                Since::Days(s.date())
            }
            Some(s) => Since::At(s),
        }
    }

    /// The usage its counter is built from: its window's, whole. A rolling window reaches an hour
    /// past the current one, as the clocks of two gateways differ a little.
    pub fn past(&self, now: OffsetDateTime) -> Past {
        let until = match self.start(now) {
            None => None,
            Some(_) if self.rolling.is_some() => {
                Some(window::rolling_start(1, now) + time::Duration::hours(2))
            }
            Some(_) => self.resets_at(now),
        };
        Past {
            since: self.since(now),
            until,
        }
    }

    /// Whether its windows are the UTC days and months, or the total, Kaeso had before time zones,
    /// resets and rolling windows, whose alerts and notices keep the keys they had then.
    pub fn has_classic_window(&self) -> bool {
        self.rolling.is_none()
            && window::is_utc(self.zone.as_deref())
            && self.resets.is_default()
            && matches!(self.period, Period::Day | Period::Month | Period::Total)
    }

    fn time_zone(&self) -> jiff::tz::TimeZone {
        window::zone(self.zone.as_deref())
    }

    pub fn enforced(&self) -> bool {
        self.kind.is_rate() || self.hard
    }

    pub fn currency(&self) -> &str {
        self.currency.as_deref().unwrap_or(crate::currency::USD)
    }

    /// A spend budget in another currency is checked at the newest rate. Without any rate for
    /// it the budget counts as used up, so a hard budget never lets spend through unchecked.
    pub fn units(&self, rates: &RateBook) -> i64 {
        use rust_decimal::prelude::ToPrimitive;
        match self.kind {
            Kind::SpendBudget => rates
                .to_usd(self.amount, self.currency())
                .map_or(0, crate::cost::nano_usd),
            // Counted in seconds, so a session is stopped within a second of its last minute.
            Kind::Duration => self
                .amount
                .trunc()
                .to_i64()
                .map_or(i64::MAX, |m| m.saturating_mul(60)),
            _ => self.amount.trunc().to_i64().unwrap_or(i64::MAX),
        }
    }

    pub fn amount_usd(&self, rates: &RateBook) -> Option<Decimal> {
        match self.kind {
            Kind::SpendBudget => rates.to_usd(self.amount, self.currency()),
            _ => Some(self.amount),
        }
    }

    pub fn describe(&self) -> String {
        let period = match self.period {
            _ if self.kind.is_rate() || self.rolling.is_some() => "",
            Period::Session => "",
            Period::Minute => "per-minute ",
            Period::Hour => "hourly ",
            Period::Day => "daily ",
            Period::Week => "weekly ",
            Period::Month => "monthly ",
            Period::Total => "total ",
        };
        let n = self.amount.normalize();
        let amount = match self.kind {
            Kind::RequestRate => format!("{n} requests per minute"),
            Kind::TokenRate => format!("{n} tokens per minute"),
            Kind::TokenBudget => format!("{n} tokens"),
            Kind::SpendBudget => format!("{n} {}", self.currency()),
            Kind::ToolCallRate => format!("{n} tool calls per minute"),
            Kind::RequestBudget => format!("{n} requests"),
            Kind::ToolCallBudget => format!("{n} tool calls"),
            Kind::Duration => format!("{n} minutes"),
        };
        let measure = match self.measure {
            Measure::All => "",
            Measure::Input => "input ",
            Measure::Output => "output ",
            Measure::Cached => "cached ",
        };
        let over = match (self.rolling, self.period) {
            (Some(1), Period::Day) => " over 1 day".to_owned(),
            (Some(d), Period::Day) => format!(" over {d} days"),
            (Some(1), _) => " over 1 hour".to_owned(),
            (Some(h), _) => format!(" over {h} hours"),
            (None, Period::Session) => " per session".to_owned(),
            (None, _) => String::new(),
        };
        let each = if self.each { " per member" } else { "" };
        format!(
            "{period}{measure}{} of {amount}{over}{each}",
            self.kind.label()
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct LimitError {
    pub field: &'static str,
    pub message: String,
}

fn invalid(field: &'static str, message: impl Into<String>) -> LimitError {
    LimitError {
        field,
        message: message.into(),
    }
}

pub const MAX_COUNT: i64 = 1_000_000_000_000;
/// A session's counters live 7 days past its last request, so a longer duration couldn't hold.
pub const MAX_SESSION_MINUTES: i64 = 7 * 24 * 60;
pub const MAX_SPEND_USD: i64 = 1_000_000_000;

pub fn validate(l: &Limit, rates: &RateBook) -> Result<(), LimitError> {
    match (l.kind.is_rate(), l.period) {
        _ if l.kind.only_per_session() && l.period != Period::Session => {
            return Err(invalid(
                "period",
                "Tool call budgets and durations are per `session`.",
            ));
        }
        (true, Period::Minute)
        | (
            false,
            Period::Hour
            | Period::Day
            | Period::Week
            | Period::Month
            | Period::Total
            | Period::Session,
        ) => {}
        (true, _) => return Err(invalid("period", "Rates are per `minute`.")),
        (false, _) => {
            return Err(invalid(
                "period",
                "Budgets are per `hour`, `day`, `week`, `month`, `total` or `session`.",
            ));
        }
    }
    validate_window(l)?;
    if l.measure != Measure::All && !l.kind.counts_tokens() {
        return Err(invalid(
            "measure",
            "Only token budgets and rates count input, output or cached tokens.",
        ));
    }
    let (max, message) = if l.kind == Kind::SpendBudget {
        (
            MAX_SPEND_USD,
            "The amount must be positive and worth at most 1,000,000,000 USD.",
        )
    } else {
        (MAX_COUNT, "The amount must be positive and at most 10^12.")
    };
    let worth = l.amount_usd(rates).unwrap_or(l.amount);
    if l.amount <= Decimal::ZERO || worth > Decimal::from(max) {
        return Err(invalid("amount", message));
    }
    match l.kind {
        Kind::SpendBudget if l.amount.scale() > 9 => {
            return Err(invalid("amount", "A spend budget has at most 9 decimals."));
        }
        Kind::RequestRate
        | Kind::TokenRate
        | Kind::TokenBudget
        | Kind::ToolCallRate
        | Kind::RequestBudget
        | Kind::ToolCallBudget
        | Kind::Duration
            if !l.amount.fract().is_zero() =>
        {
            return Err(invalid("amount", "The amount must be a whole number."));
        }
        _ => {}
    }
    if l.kind == Kind::ToolCallRate && !l.scope.is_every() {
        return Err(invalid(
            scope_field(&l.scope),
            "A tool call rate counts every tool; name no models or providers.",
        ));
    }
    if l.kind == Kind::Duration && !l.scope.is_every() {
        return Err(invalid(
            scope_field(&l.scope),
            "A duration counts the whole session; name no models or providers.",
        ));
    }
    if l.kind == Kind::Duration && l.amount > Decimal::from(MAX_SESSION_MINUTES) {
        return Err(invalid(
            "amount",
            "A session's duration is at most 10,080 minutes (7 days).",
        ));
    }
    // A catalogue model belongs to one project, so an organization's limit names a provider's
    // model instead, which a project's limit never needs.
    match l.subject {
        Subject::Org(_) if !l.scope.models.is_empty() => {
            return Err(invalid(
                "models",
                "An organization's limit names models as `provider/model`, such as `openai/gpt-5.4`.",
            ));
        }
        Subject::Org(_) => {}
        _ if !l.scope.named.is_empty() => {
            return Err(invalid(
                "models",
                "A project's limit names models by their catalogue id, such as `model_…`.",
            ));
        }
        _ if !l.projects.is_empty() => {
            return Err(invalid(
                "projects",
                "Only an organization's limit names projects.",
            ));
        }
        _ => {}
    }
    if l.scope.entries() > MAX_SCOPE {
        return Err(invalid(
            scope_field(&l.scope),
            "A limit names at most 100 models and providers.",
        ));
    }
    if l.kind.is_rate() && !l.thresholds.is_empty() {
        return Err(invalid(
            "alert_thresholds",
            "Rate limits have no alerts; leave `alert_thresholds` out.",
        ));
    }
    if l.thresholds.len() > 10
        || l.thresholds.iter().any(|t| !(1..=100).contains(t))
        || l.thresholds.windows(2).any(|w| w.first() >= w.get(1))
    {
        return Err(invalid(
            "alert_thresholds",
            "Alert thresholds are up to 10 ascending percentages from 1 to 100.",
        ));
    }
    Ok(())
}

// A rolling window is hours or days long, and each reset setting belongs to the calendar windows
// it moves, so a limit never carries one that does nothing.
fn validate_window(l: &Limit) -> Result<(), LimitError> {
    match (l.rolling, l.period) {
        (None, _) => {}
        (Some(n), Period::Hour) if (1..=window::MAX_ROLLING_HOURS).contains(&n) => {}
        (Some(n), Period::Day) if (1..=window::MAX_ROLLING_DAYS).contains(&n) => {}
        (Some(_), Period::Hour) => {
            return Err(invalid("rolling", "A rolling window is 1 to 720 hours."));
        }
        (Some(_), Period::Day) => {
            return Err(invalid("rolling", "A rolling window is 1 to 90 days."));
        }
        (Some(_), _) => {
            return Err(invalid(
                "rolling",
                "Only hourly and daily budgets roll; give `hour` or `day`.",
            ));
        }
    }
    let calendar = l.rolling.is_none();
    let r = l.resets;
    if r.hour > 23 {
        return Err(invalid("reset_hour", "The reset hour is 0 to 23."));
    }
    if !(1..=28).contains(&r.day) {
        return Err(invalid("reset_day", "The month's reset day is 1 to 28."));
    }
    if r.hour != 0 && !(calendar && matches!(l.period, Period::Day | Period::Week | Period::Month))
    {
        return Err(invalid(
            "reset_hour",
            "Only daily, weekly and monthly windows reset at an hour.",
        ));
    }
    if r.weekday != Weekday::Monday && l.period != Period::Week {
        return Err(invalid(
            "week_starts_on",
            "Only weekly windows start on a chosen weekday.",
        ));
    }
    if r.day != 1 && l.period != Period::Month {
        return Err(invalid(
            "reset_day",
            "Only monthly windows reset on a chosen day of the month.",
        ));
    }
    Ok(())
}

fn scope_field(s: &Scope) -> &'static str {
    if s.models.is_empty() && s.named.is_empty() {
        "providers"
    } else {
        "models"
    }
}

pub fn amount<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Decimal>, D::Error> {
    crate::decimal::deserialize_with(d, crate::decimal::parse_non_negative)
}

pub fn applicable<'l>(
    limits: impl IntoIterator<Item = &'l Limit>,
    project: Uuid,
    member: Option<Subject>,
    key: Option<Uuid>,
    target: Target<'_>,
) -> Vec<&'l Limit> {
    limits
        .into_iter()
        .filter(|l| {
            l.counts(project, member, key)
                && l.kind != Kind::ToolCallRate
                && l.period != Period::Session
                && l.scope.matches(target)
        })
        .collect()
}

/// The limits of each session that count a request of `session`, bound to it: only requests a
/// client names a session for count in this scope, and only those the gateway itself makes.
pub fn applicable_to_session<'l>(
    limits: impl IntoIterator<Item = &'l Limit>,
    project: Uuid,
    member: Option<Subject>,
    key: Option<Uuid>,
    target: Target<'_>,
    session: &SessionKey,
) -> Vec<Limit> {
    limits
        .into_iter()
        .filter(|l| {
            l.period == Period::Session && l.counts(project, member, key) && l.scope.matches(target)
        })
        .map(|l| Limit {
            session: Some(session.clone()),
            ..l.clone()
        })
        .collect()
}

// A tool call counts against the tool call rates of its organization, project, member and key.
pub fn applicable_to_tools<'l>(
    limits: impl IntoIterator<Item = &'l Limit>,
    project: Uuid,
    member: Option<Subject>,
    key: Option<Uuid>,
) -> Vec<&'l Limit> {
    limits
        .into_iter()
        .filter(|l| {
            l.kind == Kind::ToolCallRate
                && l.period != Period::Session
                && l.counts(project, member, key)
        })
        .collect()
}

// A request that reaches a provider outside the model pipeline counts against the request rates
// of its project, its member and its key: those for every request, and those whose scope names
// its model or provider when it has them.
pub fn applicable_to_follow_ups<'l>(
    limits: impl IntoIterator<Item = &'l Limit>,
    project: Uuid,
    member: Option<Subject>,
    key: Option<Uuid>,
    target: Option<Target<'_>>,
) -> Vec<&'l Limit> {
    limits
        .into_iter()
        .filter(|l| {
            l.kind == Kind::RequestRate
                && l.period != Period::Session
                && l.counts(project, member, key)
                && target.map_or(l.scope.is_every(), |t| l.scope.matches(t))
        })
        .collect()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorstCase {
    /// Every token it may use: its input estimate and its output at most.
    pub tokens: i64,
    /// The output part of `tokens`, which an output token limit reserves.
    pub output: i64,
    pub nano_usd: i64,
    pub bounded: bool,
    /// The requests it may make, which a request budget reserves: one, or a batch's lines.
    pub requests: i64,
}

fn asks_for_one_hour_cache(request: &kaeso_kpp::Request) -> bool {
    let kaeso_kpp::Request::Generate(g) = request else {
        return false;
    };
    let one_hour = |c: Option<&kaeso_kpp::CacheHint>| {
        c.is_some_and(|c| c.ttl == Some(kaeso_kpp::CacheTtl::OneHour))
    };
    let top_level = g
        .extras
        .fields
        .get("cache_control")
        .and_then(|v| v.to_value().ok())
        .is_some_and(|v| v.get("ttl").and_then(serde_json::Value::as_str) == Some("1h"));
    top_level
        || g.all_blocks().any(|b| one_hour(b.cache()))
        || g.tools.iter().any(|t| match t {
            kaeso_kpp::ToolDef::Function(f) => one_hour(f.cache.as_ref()),
            _ => false,
        })
}

// Every input token at the dearest input and cache price and every output token at the dearest
// output and reasoning price, of the model's own prices and of each long-context tier's.
fn dearest(request: &kaeso_kpp::Request, prices: &Fields) -> Fields {
    let one_hour = asks_for_one_hour_cache(request);
    let lengths = std::iter::once(0).chain(
        prices
            .price_tiers
            .iter()
            .flatten()
            .map(|t| t.context_above.saturating_add(1)),
    );
    let (mut input, mut output) = (None, None);
    for length in lengths {
        let at = crate::cost::prices_for_prompt(prices, length);
        let written = one_hour
            .then(|| crate::cost::one_hour_cache_write_price(&at))
            .flatten();
        input = [
            input,
            at.input_price,
            at.cache_read_price,
            at.cache_write_price,
            written,
        ]
        .into_iter()
        .flatten()
        .max();
        output = [output, at.output_price, at.reasoning_price]
            .into_iter()
            .flatten()
            .max();
    }
    Fields {
        input_price: input,
        output_price: output,
        reasoning_price: None,
        price_tiers: None,
        ..prices.clone()
    }
}

impl WorstCase {
    pub fn of(
        request: &kaeso_kpp::Request,
        body_bytes: usize,
        prices: &Fields,
        served_by: (&crate::providers::ProviderRef, &str),
    ) -> WorstCase {
        WorstCase::continuing(request, body_bytes, 0, prices, served_by)
    }

    /// As [`WorstCase::continuing`] for a request the provider may run further model calls
    /// for: each call reads up to the whole context window, and every search the cap allows
    /// costs its price. Only spend grows: token limits hold the request's own input and output,
    /// so a token rate doesn't refuse every search as too large.
    pub fn running(
        request: &kaeso_kpp::Request,
        body_bytes: usize,
        earlier: u64,
        prices: &Fields,
        served_by: (&crate::providers::ProviderRef, &str),
        run: crate::cost::ProviderRun,
        input_limit: Option<u64>,
    ) -> WorstCase {
        let mut prices = std::borrow::Cow::Borrowed(prices);
        if run.long_context {
            let window = prices
                .context_limit
                .map(|c| c.max(crate::cost::LONG_CONTEXT_TOKENS));
            prices.to_mut().context_limit = window;
        }
        let worst = WorstCase::bounded(
            request,
            body_bytes,
            earlier,
            &prices,
            served_by,
            input_limit,
            run.calls == 1,
        );
        if run.searches == 0 && !run.long_context {
            return worst;
        }
        // The size estimate may fall short of the tokens the provider counts, and a long
        // prompt crosses a long-context threshold by then. A search's first call isn't bounded
        // by it either: a document the request links to is read there, so every call holds
        // the whole window.
        let input = match prices.context_limit {
            _ if run.searches == 0 => {
                u64::try_from(worst.tokens.saturating_sub(worst.output)).unwrap_or(0)
            }
            Some(window) => input_limit
                .map_or(window, |l| l.min(window))
                .saturating_mul(run.calls.max(1)),
            None => {
                return WorstCase {
                    bounded: false,
                    ..worst
                };
            }
        };
        let output = u64::try_from(worst.output).unwrap_or(0);
        let cost = crate::cost::cost(
            &kaeso_kpp::Usage::new(input, output),
            &dearest(request, &prices),
        )
        .checked_add(crate::cost::searches_cost(run.searches, &prices))
        .unwrap_or(rust_decimal::Decimal::MAX);
        WorstCase {
            nano_usd: crate::cost::nano_usd(cost).max(worst.nano_usd),
            ..worst
        }
    }

    /// As [`WorstCase::of`] for a request that continues a conversation the provider keeps:
    /// `earlier` tokens it doesn't carry are billed as its input too.
    pub fn continuing(
        request: &kaeso_kpp::Request,
        body_bytes: usize,
        earlier: u64,
        prices: &Fields,
        served_by: (&crate::providers::ProviderRef, &str),
    ) -> WorstCase {
        WorstCase::bounded(request, body_bytes, earlier, prices, served_by, None, false)
    }

    // A prompt holds no more tokens than the context window, or than the model's input limit
    // where the provider sets a smaller one.
    fn bounded(
        request: &kaeso_kpp::Request,
        body_bytes: usize,
        earlier: u64,
        prices: &Fields,
        (provider, model): (&crate::providers::ProviderRef, &str),
        input_limit: Option<u64>,
        // Whether the provider is known to run no tool for the request.
        one_call: bool,
    ) -> WorstCase {
        match request {
            kaeso_kpp::Request::Image(r) => return WorstCase::of_images(r, prices),
            kaeso_kpp::Request::Speech(r) => return WorstCase::of_speech(r, prices),
            kaeso_kpp::Request::Video(r) => return WorstCase::of_videos(r, prices),
            kaeso_kpp::Request::Transcription(r) => {
                return WorstCase::of_transcription(r, body_bytes, prices);
            }
            _ => {}
        }
        let context = prices.context_limit;
        let within = |n: u64| context.map_or(n, |c| n.min(c));
        let within_input = |n: u64| input_limit.map_or(within(n), |l| within(n).min(l));
        let bytes = u64::try_from(body_bytes).unwrap_or(u64::MAX);
        let input = match request {
            // Rerank providers bill the query once for every document, besides the documents
            // (https://www.mongodb.com/docs/voyageai/management/billing/), and the context
            // limit is per document, so it bounds nothing here.
            kaeso_kpp::Request::Rerank(r) => {
                let query = u64::try_from(r.query.len()).unwrap_or(u64::MAX);
                let documents = u64::try_from(r.documents.len()).unwrap_or(u64::MAX);
                crate::estimate::tokens_of_bytes(query)
                    .saturating_mul(documents)
                    .saturating_add(crate::estimate::tokens_of_bytes(bytes))
            }
            _ => within_input(crate::estimate::tokens_of_bytes(bytes).saturating_add(earlier)),
        };
        let prices = &crate::cost::prices_for_prompt(prices, input);
        // Grok 5 keeps to the limit except in a request with a server-side tool or a file, which
        // an earlier turn the provider keeps may have brought:
        // https://docs.grok.com/developers/grok-5-beta#important-details
        let holds_reasoning = |g: &kaeso_kpp::GenerateRequest| {
            let needs = g.required_capabilities();
            let files = needs.pdf || needs.text_documents;
            provider.reasoning_within_output_limit(model) && one_call && earlier == 0 && !files
        };
        let limit_holds = |g| {
            prices.reasoning != Some(true)
                || !provider.reasoning_beyond_output_limit()
                || holds_reasoning(g)
        };
        let output = match request {
            kaeso_kpp::Request::Generate(g) => g
                .sampling
                .max_output_tokens
                .filter(|_| limit_holds(g))
                .map(u64::from)
                .or(prices.output_limit)
                .or(context)
                .map(within),
            kaeso_kpp::Request::Embed(_)
            | kaeso_kpp::Request::Decide(_)
            | kaeso_kpp::Request::Rerank(_) => Some(0),
            _ => return WorstCase::FREE,
        };
        let usage = kaeso_kpp::Usage::new(input, output.unwrap_or(0));
        let mut priced = crate::cost::token_prices(prices);
        // The model may spend all of its output on reasoning.
        priced.output_price = [prices.output_price, prices.reasoning_price]
            .into_iter()
            .flatten()
            .max();
        let one_hour = asks_for_one_hour_cache(request)
            .then(|| crate::cost::one_hour_cache_write_price(prices))
            .flatten();
        priced.input_price = [
            prices.input_price,
            prices.cache_read_price,
            prices.cache_write_price,
            one_hour,
        ]
        .into_iter()
        .flatten()
        .max();
        let total = crate::cost::total_tokens(&usage);
        let mut cost = crate::cost::cost(&usage, &priced);
        if let kaeso_kpp::Request::Rerank(r) = request {
            let queries = crate::cost::MediaUnits {
                queries: crate::cost::rerank_queries(provider.id(), r.documents.len()),
                ..crate::cost::MediaUnits::default()
            };
            cost = cost
                .checked_add(crate::cost::media_cost(&queries, prices))
                .unwrap_or(Decimal::MAX);
        }
        WorstCase {
            output: i64::try_from(output.unwrap_or(0)).unwrap_or(i64::MAX),
            tokens: i64::try_from(total).unwrap_or(i64::MAX),
            nano_usd: crate::cost::nano_usd(cost),
            bounded: output.is_some(),
            requests: 1,
        }
    }

    // The prompt's tokens at the dearest input price, every image at its dearest unit price,
    // and output tokens up to the model's output limit; without one, token-priced output has
    // no bound, and neither have linked images at a price per megapixel of input.
    fn of_images(r: &kaeso_kpp::ImageRequest, prices: &Fields) -> WorstCase {
        let count = u64::from(r.count.unwrap_or(1).max(1));
        let prompt = r.prompt.as_deref().map_or(0, str::len);
        let input = crate::estimate::tokens_of_bytes(u64::try_from(prompt).unwrap_or(u64::MAX));
        let units = crate::cost::MediaUnits {
            input_images: r.images.len() as u64,
            input_pixels: crate::cost::input_pixels(&r.images),
            output_images: count,
            output_pixels: r
                .size
                .as_ref()
                .and_then(kaeso_kpp::ImageSize::dimensions)
                .and_then(|(w, h)| u64::from(w).checked_mul(u64::from(h))),
            ..crate::cost::MediaUnits::default()
        };
        let dearest = prices
            .unit_prices
            .as_deref()
            .map(|list| dearest_by_unit(list, crate::catalogue::UnitPrice::without_conditions));
        let output_price = prices.output_image_price.or(prices.output_price);
        let output = match (prices.output_limit, output_price) {
            (_, None) => Some(0),
            (limit, Some(_)) => limit.map(|l| l.saturating_mul(count)),
        };
        let usage = kaeso_kpp::Usage::new(input, output.unwrap_or(0));
        let mut priced = Fields {
            unit_prices: dearest,
            ..prices.clone()
        };
        priced.input_price = [prices.input_price, prices.input_image_price]
            .into_iter()
            .flatten()
            .max();
        priced.output_price = output_price;
        let cost = crate::cost::cost_with_media(&usage, &priced, Some(&units));
        WorstCase {
            output: i64::try_from(output.unwrap_or(0)).unwrap_or(i64::MAX),
            tokens: i64::try_from(crate::cost::total_tokens(&usage)).unwrap_or(i64::MAX),
            nano_usd: crate::cost::nano_usd(cost),
            bounded: output.is_some() && !units.unknown_input_pixels(prices),
            requests: 1,
        }
    }

    // Every character at the dearest price per character, the text's tokens at the input
    // price, and audio tokens up to the model's output limit; without one, token-priced audio
    // has no bound. A sound effect or music asked for by length is priced by that length, and
    // the audio a voice changer hears by the longest its upload can last; audio sent as a link
    // or a file id has no bound at a price per length.
    fn of_speech(r: &kaeso_kpp::SpeechRequest, prices: &Fields) -> WorstCase {
        let characters = r.characters();
        let input = crate::estimate::tokens_of_bytes(characters);
        let heard = r.audio.as_ref().map(crate::cost::longest_audio_ms);
        let units = crate::cost::MediaUnits {
            characters,
            input_ms: heard.flatten().unwrap_or(0),
            output_ms: r.duration.map_or(0, crate::assembler::seconds_to_ms),
            ..crate::cost::MediaUnits::default()
        };
        let output_price = prices.output_audio_price.or(prices.output_price);
        let output = match (prices.output_limit, output_price) {
            (_, None) => Some(0),
            (limit, Some(_)) => limit,
        };
        let usage = kaeso_kpp::Usage::new(input, output.unwrap_or(0));
        let dearest = prices
            .unit_prices
            .as_deref()
            .map(|list| dearest_by_unit(list, crate::catalogue::UnitPrice::without_conditions));
        let unmeasured = heard == Some(None) && priced_by_length(dearest.as_deref());
        let mut priced = Fields {
            unit_prices: dearest,
            ..prices.clone()
        };
        priced.output_price = output_price;
        let cost = crate::cost::cost_with_media(&usage, &priced, Some(&units));
        WorstCase {
            output: i64::try_from(output.unwrap_or(0)).unwrap_or(i64::MAX),
            tokens: i64::try_from(crate::cost::total_tokens(&usage)).unwrap_or(i64::MAX),
            nano_usd: crate::cost::nano_usd(cost),
            bounded: output.is_some() && !unmeasured,
            requests: 1,
        }
    }

    // The longest the uploaded audio can last at the dearest price per second, minute or hour
    // of input; audio sent as a link or a file id has no bound at such a price. A model priced
    // by the token holds the upload's tokens, estimated from its size and at most its context
    // window, at the dearest input price, and output up to its limit; without one, token-priced
    // output has no bound.
    fn of_transcription(
        r: &kaeso_kpp::TranscriptionRequest,
        body_bytes: usize,
        prices: &Fields,
    ) -> WorstCase {
        let heard = crate::cost::longest_audio_ms(&r.audio);
        let dearest = prices
            .unit_prices
            .as_deref()
            .map(|list| dearest_by_unit(list, crate::catalogue::UnitPrice::without_conditions));
        let unmeasured = heard.is_none() && priced_by_length(dearest.as_deref());
        let by_token = [
            prices.input_price,
            prices.input_audio_price,
            prices.output_price,
        ]
        .iter()
        .any(Option::is_some);
        let context = prices.context_limit;
        let input = match (by_token, r.audio.byte_len()) {
            (false, _) => Some(0),
            (true, Some(_)) => {
                let bytes = u64::try_from(body_bytes).unwrap_or(u64::MAX);
                let tokens = crate::estimate::tokens_of_bytes(bytes);
                Some(context.map_or(tokens, |c| tokens.min(c)))
            }
            (true, None) => context,
        };
        let prices = &crate::cost::prices_for_prompt(prices, input.unwrap_or(0));
        let input_price = [prices.input_price, prices.input_audio_price]
            .into_iter()
            .flatten()
            .max();
        let output = match prices.output_price {
            None => Some(0),
            Some(_) => prices.output_limit.or(context),
        };
        let usage = kaeso_kpp::Usage::new(input.unwrap_or(0), output.unwrap_or(0));
        let units = crate::cost::MediaUnits {
            input_ms: heard.unwrap_or(0),
            ..crate::cost::MediaUnits::default()
        };
        let mut priced = Fields {
            unit_prices: dearest,
            ..prices.clone().into_owned()
        };
        priced.input_price = input_price;
        let cost = crate::cost::cost_with_media(&usage, &priced, Some(&units));
        WorstCase {
            output: i64::try_from(output.unwrap_or(0)).unwrap_or(i64::MAX),
            tokens: i64::try_from(crate::cost::total_tokens(&usage)).unwrap_or(i64::MAX),
            nano_usd: crate::cost::nano_usd(cost),
            bounded: input.is_some() && output.is_some() && !unmeasured,
            requests: 1,
        }
    }

    /// Adds the longest a generation's audio can last at its dearest price per length; the flag
    /// says whether spend can be bounded: not for unmeasurable audio, always for free output.
    #[must_use]
    pub fn hearing(self, g: &kaeso_kpp::GenerateRequest, prices: &Fields) -> (WorstCase, bool) {
        let longest = crate::cost::longest_heard_ms(g);
        let dearest = prices
            .unit_prices
            .as_deref()
            .map(|list| dearest_by_unit(list, crate::catalogue::UnitPrice::without_conditions));
        let priced = Fields {
            unit_prices: dearest,
            ..Fields::default()
        };
        let units = crate::cost::MediaUnits {
            input_ms: longest.unwrap_or(0),
            ..crate::cost::MediaUnits::default()
        };
        let heard =
            crate::cost::cost_with_media(&kaeso_kpp::Usage::default(), &priced, Some(&units));
        let free_output = prices.output_price.is_none()
            && prices.reasoning_price.is_none()
            && prices.price_tiers.as_ref().is_none_or(Vec::is_empty);
        let worst = WorstCase {
            nano_usd: self.nano_usd.saturating_add(crate::cost::nano_usd(heard)),
            ..self
        };
        (worst, (self.bounded || free_output) && longest.is_some())
    }

    // Every video at the dearest price per video or second of the model, whatever its
    // resolution, sound, mode or length, and token-priced video up to the model's output limit,
    // at the dearer of its output price, which bills thinking, and its dearest price per million
    // video tokens. A job without a length priced by the second, or by the token without a limit,
    // has no bound.
    fn of_videos(r: &kaeso_kpp::VideoRequest, prices: &Fields) -> WorstCase {
        let count = u64::from(r.count.unwrap_or(1).max(1));
        let dearest = prices
            .unit_prices
            .as_deref()
            .map(|list| dearest_by_unit(list, crate::catalogue::UnitPrice::without_conditions));
        let per_time = dearest.as_ref().is_some_and(|top| {
            top.iter()
                .any(|p| matches!(p.per.as_str(), "second" | "minute" | "hour"))
        });
        let per_token = dearest
            .iter()
            .flatten()
            .any(|p| p.per == "million_video_tokens" && p.of == "output");
        let video_tokens = if per_token {
            prices.output_limit.map(|l| l.saturating_mul(count))
        } else {
            Some(0)
        };
        let units = crate::cost::MediaUnits {
            output_videos: count,
            output_ms: r.seconds.map_or(0, |s| {
                u64::from(s).saturating_mul(1000).saturating_mul(count)
            }),
            video_tokens: video_tokens.unwrap_or(0),
            ..crate::cost::MediaUnits::default()
        };
        let output = match (prices.output_limit, prices.output_price) {
            (_, None) => video_tokens,
            (limit, Some(_)) => limit.map(|l| l.saturating_mul(count)),
        };
        let usage = kaeso_kpp::Usage::new(0, output.unwrap_or(0));
        let priced = Fields {
            unit_prices: dearest,
            ..prices.clone()
        };
        let as_video = crate::cost::cost_with_media(&usage, &priced, Some(&units));
        let as_thinking = crate::cost::cost_with_media(
            &usage,
            &priced,
            Some(&crate::cost::MediaUnits {
                video_tokens: 0,
                ..units
            }),
        );
        let cost = as_video.max(as_thinking);
        WorstCase {
            output: i64::try_from(output.unwrap_or(0)).unwrap_or(i64::MAX),
            tokens: i64::try_from(crate::cost::total_tokens(&usage)).unwrap_or(i64::MAX),
            nano_usd: crate::cost::nano_usd(cost),
            bounded: output.is_some() && (r.seconds.is_some() || !per_time),
            requests: 1,
        }
    }

    /// One response of a realtime session: output up to the model's limit at the dearest output
    /// price, and input filling the rest of the context window, or up to the model's input limit
    /// when that is smaller, at the dearest input price. A session makes many responses, so it
    /// is checked against its budgets again after each one.
    pub fn of_realtime_response(prices: &Fields, input_limit: Option<u64>) -> WorstCase {
        let context = prices.context_limit;
        let output = prices
            .output_limit
            .or(context)
            .map(|o| context.map_or(o, |c| o.min(c)));
        let input = [
            context.map(|c| c.saturating_sub(output.unwrap_or(0))),
            input_limit,
        ]
        .into_iter()
        .flatten()
        .min();
        let usage = kaeso_kpp::Usage::new(input.unwrap_or(0), output.unwrap_or(0));
        let dearest = |a: Option<Decimal>, b: Option<Decimal>| [a, b].into_iter().flatten().max();
        let mut priced = prices.clone();
        priced.input_price = dearest(prices.input_price, prices.input_audio_price);
        priced.output_price = dearest(prices.output_price, prices.output_audio_price);
        WorstCase {
            output: i64::try_from(output.unwrap_or(0)).unwrap_or(i64::MAX),
            tokens: i64::try_from(crate::cost::total_tokens(&usage)).unwrap_or(i64::MAX),
            nano_usd: crate::cost::nano_usd(crate::cost::cost(&usage, &priced)),
            bounded: input.is_some() && output.is_some(),
            requests: 1,
        }
    }

    /// The worst of two models of which either may answer the request.
    #[must_use]
    pub fn or(self, other: WorstCase) -> WorstCase {
        WorstCase {
            tokens: self.tokens.max(other.tokens),
            output: self.output.max(other.output),
            nano_usd: self.nano_usd.max(other.nano_usd),
            bounded: self.bounded && other.bounded,
            requests: self.requests.max(other.requests),
        }
    }

    /// Two models that may both run for the request, one after the other.
    #[must_use]
    pub fn and(self, other: WorstCase) -> WorstCase {
        WorstCase {
            tokens: self.tokens.saturating_add(other.tokens),
            output: self.output.saturating_add(other.output),
            nano_usd: self.nano_usd.saturating_add(other.nano_usd),
            bounded: self.bounded && other.bounded,
            requests: self.requests.max(other.requests),
        }
    }

    pub const FREE: WorstCase = WorstCase {
        output: 0,
        tokens: 0,
        nano_usd: 0,
        bounded: true,
        requests: 1,
    };

    /// What a request may add to a limit: the tokens it measures at most, its spend, or itself.
    pub fn units(&self, kind: Kind, measure: Measure) -> i64 {
        match (kind, measure) {
            (Kind::RequestRate | Kind::ToolCallRate | Kind::ToolCallBudget | Kind::Duration, _) => {
                0
            }
            (Kind::RequestBudget, _) => self.requests,
            (Kind::TokenRate | Kind::TokenBudget, Measure::All) => self.tokens,
            (Kind::TokenRate | Kind::TokenBudget, Measure::Output) => self.output,
            // Input and the cache are bounded by the input estimate.
            (Kind::TokenRate | Kind::TokenBudget, Measure::Input | Measure::Cached) => {
                self.tokens.saturating_sub(self.output)
            }
            (Kind::SpendBudget, _) => self.nano_usd,
        }
    }
}

// The dearest price of each unit, with the conditions `strip` leaves on it. Of several tiers of
// one unit, the largest minimum applies too, since any of them may be the one billed.
fn dearest_by_unit(
    list: &[crate::catalogue::UnitPrice],
    strip: impl Fn(&crate::catalogue::UnitPrice) -> crate::catalogue::UnitPrice,
) -> Vec<crate::catalogue::UnitPrice> {
    let mut top: Vec<crate::catalogue::UnitPrice> = Vec::new();
    for p in list {
        match top.iter_mut().find(|t| t.per == p.per && t.of == p.of) {
            Some(t) => {
                if t.usd < p.usd {
                    t.usd = p.usd;
                }
                t.minimum_seconds = t.minimum_seconds.max(p.minimum_seconds);
            }
            None => top.push(strip(p)),
        }
    }
    top
}

fn priced_by_length(prices: Option<&[crate::catalogue::UnitPrice]>) -> bool {
    prices
        .into_iter()
        .flatten()
        .any(crate::cost::per_input_length)
}

pub fn exceeds(child: &Limit, parent: &Limit, rates: &RateBook) -> bool {
    child.kind == parent.kind
        && child.period == parent.period
        && child.rolling == parent.rolling
        && child.measure == parent.measure
        && parent.scope.covers(&child.scope)
        && match (child.amount_usd(rates), parent.amount_usd(rates)) {
            (Some(c), Some(p)) => c > p,
            _ => child.currency() == parent.currency() && child.amount > parent.amount,
        }
}

pub fn crossed(thresholds: &[u8], before: i64, after: i64, amount: i64) -> Vec<u8> {
    if amount <= 0 {
        return Vec::new();
    }
    thresholds
        .iter()
        .copied()
        .filter(|t| {
            let line = i128::from(amount) * i128::from(*t);
            i128::from(before) * 100 < line && i128::from(after) * 100 >= line
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;
    use time::macros::datetime;

    fn limit(subject: Subject, kind: Kind, period: Period, amount: Decimal) -> Limit {
        Limit {
            id: Uuid::now_v7(),
            subject,
            kind,
            scope: Scope::default(),
            period,
            rolling: None,
            resets: Resets::default(),
            measure: Measure::All,
            zone: None,
            zone_changed: None,
            amount,
            currency: (kind == Kind::SpendBudget).then(|| "USD".to_owned()),
            hard: true,
            thresholds: kind.default_thresholds(),
            projects: Vec::new(),
            session: None,
            each: false,
            bound: None,
            bound_org: None,
        }
    }

    #[test]
    fn a_groups_limit_counts_only_the_member_it_is_bound_to() {
        let (org, group, ada, bob, project) = (
            Uuid::from_u128(1),
            Uuid::from_u128(2),
            Uuid::from_u128(3),
            Uuid::from_u128(4),
            Uuid::from_u128(5),
        );
        let l = limit(
            Subject::Group(group),
            Kind::RequestRate,
            Period::Minute,
            dec!(10),
        );
        assert!(
            !l.counts(project, Some(Subject::User(ada)), None),
            "unbound counts nobody"
        );
        let bound = l.bound_to(org, ada);
        assert!(bound.counts(project, Some(Subject::User(ada)), None));
        assert!(!bound.counts(project, Some(Subject::User(bob)), None));
        assert!(!bound.counts(project, Some(Subject::ServiceAccount(ada)), None));
        let elsewhere = Limit {
            projects: vec![Uuid::from_u128(6)],
            ..bound.clone()
        };
        assert!(!elsewhere.counts(project, Some(Subject::User(ada)), None));
        assert_eq!(bound.bound_org, Some(org));
        assert_eq!(Subject::Group(group).level(), Level::Group);
        assert!(Level::Org < Level::Group && Level::Group < Level::Project);
    }

    #[test]
    fn each_members_own_window_and_counter_name_the_member_and_the_pooled_ones_dont() {
        let now = datetime!(2026-12-20 10:00 UTC);
        let (org, ada, bob) = (Uuid::from_u128(1), Uuid::from_u128(3), Uuid::from_u128(4));
        let pooled = limit(
            Subject::Group(Uuid::from_u128(2)),
            Kind::SpendBudget,
            Period::Month,
            dec!(50),
        );
        assert_eq!(
            pooled.bound_to(org, ada).counter(now),
            pooled.bound_to(org, bob).counter(now)
        );
        assert_eq!(
            pooled.bound_to(org, ada).holds(now),
            pooled.bound_to(org, bob).holds(now)
        );
        let each = Limit {
            each: true,
            ..pooled.clone()
        };
        let (a, b) = (each.bound_to(org, ada), each.bound_to(org, bob));
        assert_ne!(a.counter(now), b.counter(now));
        assert_ne!(a.holds(now), b.holds(now));
        assert!(a.window(now).ends_with(&format!("u{}", ada.simple())));
        assert!(
            each.describe().ends_with(" per member"),
            "{}",
            each.describe()
        );
        assert!(!pooled.describe().ends_with(" per member"));
    }

    fn validate_usd(l: &Limit) -> Result<(), LimitError> {
        validate(l, &RateBook::default())
    }

    fn models(list: &[(Uuid, &str)]) -> Scope {
        Scope::new(
            list.iter()
                .map(|(id, provider)| ScopedModel {
                    id: *id,
                    provider: (*provider).to_owned(),
                    called: String::new(),
                })
                .collect(),
            Vec::new(),
        )
    }

    fn providers(list: &[&str]) -> Scope {
        Scope::new(Vec::new(), list.iter().map(|p| (*p).to_owned()).collect())
    }

    fn mixed(models_of: &[(Uuid, &str)], providers_of: &[&str]) -> Scope {
        let m = models(models_of);
        Scope::new(m.models, providers(providers_of).providers)
    }

    #[test]
    fn a_scope_counts_a_request_its_model_or_its_provider_matches() {
        let (opus, sonnet, flash) = (Uuid::from_u128(1), Uuid::from_u128(2), Uuid::from_u128(3));
        let every = Scope::default();
        assert!(every.matches(Target::new(opus, "", "anthropic")));
        assert!(every.matches(Target {
            model: None,
            model_id: "",
            provider: ""
        }));

        let two_models = models(&[(opus, "anthropic"), (sonnet, "anthropic")]);
        assert!(two_models.matches(Target::new(sonnet, "", "anthropic")));
        assert!(
            !two_models.matches(Target::new(Uuid::from_u128(9), "", "anthropic")),
            "another model of the same provider"
        );

        let anthropic_and_flash = mixed(&[(flash, "deepseek")], &["anthropic"]);
        assert!(anthropic_and_flash.matches(Target::new(Uuid::from_u128(9), "", "anthropic")));
        assert!(anthropic_and_flash.matches(Target::new(flash, "", "deepseek")));
        assert!(!anthropic_and_flash.matches(Target::new(Uuid::from_u128(8), "", "deepseek")));
        assert!(
            anthropic_and_flash.matches(Target {
                model: None,
                model_id: "",
                provider: "anthropic"
            }),
            "an observed request without a catalogue model counts by its provider"
        );
        assert!(!providers(&["anthropic"]).matches(Target {
            model: None,
            model_id: "",
            provider: ""
        }));
        assert_eq!(anthropic_and_flash.entries(), 2);
        assert!(!anthropic_and_flash.is_every());
    }

    #[test]
    fn scopes_are_sets() {
        let a = Uuid::from_u128(1);
        let scope = mixed(
            &[(a, "openai"), (a, "openai")],
            &["openai", "anthropic", "openai"],
        );
        assert_eq!(scope.models.len(), 1);
        assert_eq!(scope.providers, ["anthropic", "openai"]);
        assert!(scope.same(&mixed(&[(a, "openai")], &["openai", "anthropic"])));
        assert!(!scope.same(&mixed(&[(a, "openai")], &["openai"])));
        let mut l = limit(
            Subject::Project(Uuid::nil()),
            Kind::SpendBudget,
            Period::Month,
            dec!(5),
        );
        l.scope = providers(&[]);
        assert!(l.scope.is_every());
        let many: Vec<String> = (0..=MAX_SCOPE).map(|i| format!("p{i}")).collect();
        l.scope = Scope::new(Vec::new(), many);
        let refused = validate_usd(&l).unwrap_err();
        assert_eq!(
            (refused.field, refused.message.as_str()),
            (
                "providers",
                "A limit names at most 100 models and providers."
            )
        );
    }

    #[test]
    fn a_scoped_limit_counts_on_counters_of_its_scope() {
        let (opus, flash) = (Uuid::from_u128(1), Uuid::from_u128(3));
        let now = datetime!(2026-11-30 9:00 UTC);
        let mut l = limit(
            Subject::Project(Uuid::nil()),
            Kind::SpendBudget,
            Period::Month,
            dec!(5),
        );
        assert_eq!(l.counter(now), format!("lim:{}:m2026-11", l.id));
        l.scope = mixed(
            &[(flash, "deepseek"), (opus, "anthropic")],
            &["openai", "anthropic"],
        );
        let scoped = l.counter(now);
        let same = mixed(
            &[(opus, "anthropic"), (flash, "deepseek")],
            &["anthropic", "openai"],
        );
        assert_eq!(
            same.fingerprint(),
            l.scope.fingerprint(),
            "order doesn't matter"
        );
        assert_eq!(
            l.scope.fingerprint().as_deref(),
            Some("s7e08acdd0ed66bda"),
            "the same in every release"
        );
        assert!(scoped.starts_with(&format!("lim:{}:s", l.id)) && scoped.ends_with(":m2026-11"));
        assert_eq!(
            l.holds(now),
            format!("lim:{}:m2026-11", l.id),
            "holds stay with the limit"
        );
        l.scope = mixed(&[(opus, "anthropic")], &["openai", "anthropic"]);
        assert_ne!(
            l.counter(now),
            scoped,
            "a model leaving starts fresh counters"
        );
        assert_ne!(
            providers(&["ab"]).fingerprint(),
            providers(&["a", "b"]).fingerprint()
        );
        assert_eq!(Scope::default().fingerprint(), None);
        assert_eq!(
            l.counter(now),
            format!("lim:{}:{}:m2026-11", l.id, l.scope.fingerprint().unwrap()),
            "a project's limit keeps the scope's key"
        );

        let (a, b) = (Uuid::from_u128(10), Uuid::from_u128(11));
        let mut org = limit(
            Subject::Org(Uuid::nil()),
            Kind::SpendBudget,
            Period::Month,
            dec!(5),
        );
        org.projects = vec![a, b];
        let both = org.counter(now);
        assert!(both.starts_with(&format!("lim:{}:s", org.id)) && both.ends_with(":m2026-11"));
        org.projects = vec![b, a];
        assert_eq!(org.counter(now), both, "order doesn't matter");
        org.projects = vec![a];
        assert_ne!(
            org.counter(now),
            both,
            "a project leaving starts fresh counters"
        );
        org.scope = providers(&["anthropic"]);
        let scoped = org.counter(now);
        org.projects.clear();
        assert_ne!(org.counter(now), scoped);
        assert_eq!(
            org.counter(now),
            format!(
                "lim:{}:{}:m2026-11",
                org.id,
                org.scope.fingerprint().unwrap()
            )
        );
        org.scope = Scope::default();
        assert_eq!(
            org.counter(now),
            org.holds(now),
            "every project, every request"
        );
    }

    fn named(list: &[&str]) -> Scope {
        Scope::default().with_named(list.iter().map(|n| NamedModel::parse(n).unwrap()).collect())
    }

    #[test]
    fn an_organizations_limit_counts_its_projects_and_names_models_by_provider_and_id() {
        let (org, first, second) = (
            Uuid::from_u128(10),
            Uuid::from_u128(11),
            Uuid::from_u128(12),
        );
        let mut l = limit(
            Subject::Org(org),
            Kind::SpendBudget,
            Period::Month,
            dec!(200),
        );
        assert!(l.counts(first, None, None) && l.counts(second, None, None));
        l.projects = vec![first];
        assert!(l.counts(first, None, None) && !l.counts(second, None, None));
        l.scope = named(&["anthropic/claude-opus-5-5"]);
        let opus = Target::new(Uuid::from_u128(1), "claude-opus-5-5", "anthropic");
        assert!(l.scope.matches(opus));
        assert!(!l.scope.matches(Target::new(
            Uuid::from_u128(1),
            "claude-sonnet-5-5",
            "anthropic"
        )));
        assert!(
            !l.scope.matches(Target::new(
                Uuid::from_u128(1),
                "claude-opus-5-5",
                "bedrock"
            )),
            "the same model at another provider is another model"
        );
        let all = [l];
        assert_eq!(applicable(&all, first, None, None, opus).len(), 1);
        assert!(applicable(&all, second, None, None, opus).is_empty());
        assert_eq!(Level::Org.as_str(), "org");
        assert!(Level::Org < Level::Project, "the least specific level");
    }

    #[test]
    fn a_named_model_covers_the_catalogue_entries_that_call_it() {
        let parent = named(&["anthropic/claude-opus-5-5"]);
        let entry = |id: u128, called: &str| {
            Scope::new(
                vec![ScopedModel {
                    id: Uuid::from_u128(id),
                    provider: "anthropic".to_owned(),
                    called: called.to_owned(),
                }],
                Vec::new(),
            )
        };
        assert!(parent.covers(&entry(1, "claude-opus-5-5")));
        assert!(!parent.covers(&entry(2, "claude-sonnet-5-5")));
        assert!(providers(&["anthropic"]).covers(&parent));
        assert!(!parent.covers(&providers(&["anthropic"])));
        assert!(parent.same(&named(&["anthropic/claude-opus-5-5"])));
        assert!(!parent.same(&named(&["anthropic/claude-sonnet-5-5"])));
        assert_eq!(parent.entries(), 1);
        assert_ne!(
            parent.fingerprint(),
            providers(&["anthropic"]).fingerprint()
        );
        assert_eq!(
            NamedModel::parse("openai/gpt-5.4").unwrap().to_string(),
            "openai/gpt-5.4"
        );
        for bad in ["gpt-5.4", "OpenAI/gpt-5.4", "openai/", "/gpt-5.4"] {
            assert!(NamedModel::parse(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn only_an_organizations_limit_names_models_by_id_and_projects() {
        let org = limit(
            Subject::Org(Uuid::nil()),
            Kind::TokenBudget,
            Period::Month,
            dec!(1000),
        );
        let with_entry = Limit {
            scope: models(&[(Uuid::from_u128(1), "anthropic")]),
            ..org.clone()
        };
        let refused = validate_usd(&with_entry).unwrap_err();
        assert_eq!(refused.field, "models");
        assert!(
            refused.message.contains("`provider/model`"),
            "{}",
            refused.message
        );
        assert!(
            validate_usd(&Limit {
                scope: named(&["anthropic/claude-opus-5-5"]),
                projects: vec![Uuid::from_u128(5)],
                ..org.clone()
            })
            .is_ok()
        );
        let project = limit(
            Subject::Project(Uuid::nil()),
            Kind::TokenBudget,
            Period::Month,
            dec!(1000),
        );
        let named_entry = Limit {
            scope: named(&["anthropic/claude-opus-5-5"]),
            ..project.clone()
        };
        assert_eq!(validate_usd(&named_entry).unwrap_err().field, "models");
        let with_projects = Limit {
            projects: vec![Uuid::from_u128(5)],
            ..project
        };
        assert_eq!(validate_usd(&with_projects).unwrap_err().field, "projects");
    }

    #[test]
    fn a_parent_covers_a_child_whose_every_model_and_provider_it_counts() {
        let (opus, flash) = (Uuid::from_u128(1), Uuid::from_u128(3));
        let anthropic = providers(&["anthropic"]);
        assert!(anthropic.covers(&models(&[(opus, "anthropic")])));
        assert!(!anthropic.covers(&models(&[(flash, "deepseek")])));
        assert!(!anthropic.covers(&Scope::default()), "every request");
        assert!(Scope::default().covers(&anthropic));
        assert!(mixed(&[(flash, "deepseek")], &["anthropic"]).covers(&mixed(
            &[(flash, "deepseek"), (opus, "anthropic")],
            &["anthropic"]
        )));
        assert!(!anthropic.covers(&providers(&["anthropic", "openai"])));

        let p = Subject::Project(Uuid::nil());
        let k = Subject::Key(Uuid::nil());
        let mut parent = limit(p, Kind::SpendBudget, Period::Month, dec!(200));
        parent.scope = anthropic.clone();
        let mut child = limit(k, Kind::SpendBudget, Period::Month, dec!(300));
        child.scope = models(&[(opus, "anthropic")]);
        assert!(
            exceeds(&child, &parent, &RateBook::default()),
            "$300 on Claude Opus is more than $200 on all of Anthropic"
        );
        child.scope = mixed(&[(opus, "anthropic"), (flash, "deepseek")], &[]);
        assert!(
            !exceeds(&child, &parent, &RateBook::default()),
            "DeepSeek's model is outside Anthropic's budget"
        );
    }

    #[test]
    fn provider_limits_apply_only_to_requests_their_providers_serve() {
        let project = Uuid::from_u128(1);
        let (opus, gpt) = (Uuid::from_u128(2), Uuid::from_u128(3));
        let mut anthropic = limit(
            Subject::Project(project),
            Kind::SpendBudget,
            Period::Month,
            dec!(200),
        );
        anthropic.scope = providers(&["anthropic"]);
        let every = limit(
            Subject::Project(project),
            Kind::TokenRate,
            Period::Minute,
            dec!(1000),
        );
        let mut requests = limit(
            Subject::Project(project),
            Kind::RequestRate,
            Period::Minute,
            dec!(10),
        );
        requests.scope = providers(&["openai"]);
        let all = [anthropic.clone(), every.clone(), requests.clone()];
        assert_eq!(
            applicable(
                &all,
                project,
                None,
                None,
                Target::new(opus, "", "anthropic")
            ),
            [&anthropic, &every]
        );
        assert_eq!(
            applicable(&all, project, None, None, Target::new(gpt, "", "openai")),
            [&every, &requests]
        );
        assert_eq!(
            applicable_to_follow_ups(
                &all,
                project,
                None,
                None,
                Some(Target {
                    model: None,
                    model_id: "",
                    provider: "openai"
                })
            ),
            [&requests]
        );
        assert!(applicable_to_follow_ups(&all, project, None, None, None).is_empty());
    }

    fn euros() -> RateBook {
        let day = time::macros::date!(2026 - 11 - 16);
        RateBook::new([
            (day, "USD".to_owned(), dec!(1.25)),
            (day, "JPY".to_owned(), dec!(125)),
        ])
    }

    #[derive(Debug, Deserialize)]
    struct Amount {
        #[serde(default, deserialize_with = "amount")]
        amount: Option<Decimal>,
    }

    fn parse_amount(json: &str) -> Result<Option<Decimal>, String> {
        serde_json::from_str::<Amount>(json)
            .map(|a| a.amount)
            .map_err(|e| e.to_string())
    }

    #[test]
    fn amounts_are_not_capped_like_prices() {
        assert_eq!(
            parse_amount(r#"{"amount": 20000000}"#),
            Ok(Some(dec!(20000000)))
        );
        assert_eq!(
            parse_amount(r#"{"amount": "1000000000000"}"#),
            Ok(Some(dec!(1000000000000)))
        );
        assert_eq!(parse_amount(r#"{"amount": "12.50"}"#), Ok(Some(dec!(12.5))));
        assert_eq!(parse_amount(r#"{"amount": null}"#), Ok(None));
        assert_eq!(parse_amount("{}"), Ok(None));
        assert!(
            parse_amount(r#"{"amount": 0.5}"#)
                .unwrap_err()
                .contains("decimal string")
        );
        for refused in ["-5", "+5", "5.", "1_000", " 5", "5 ", ""] {
            assert!(
                parse_amount(&format!(r#"{{"amount": "{refused}"}}"#))
                    .unwrap_err()
                    .contains("not a decimal"),
                "{refused:?}"
            );
        }
        assert!(parse_amount(r#"{"amount": -5}"#).is_err());
        assert!(
            parse_amount(r#"{"amount": "lots"}"#)
                .unwrap_err()
                .contains("not a decimal")
        );
        let budget = limit(
            Subject::Project(Uuid::nil()),
            Kind::TokenBudget,
            Period::Month,
            dec!(20000000),
        );
        assert!(validate_usd(&budget).is_ok());
        let too_big = limit(
            Subject::Project(Uuid::nil()),
            Kind::TokenBudget,
            Period::Month,
            dec!(1000000000001),
        );
        assert_eq!(validate_usd(&too_big).unwrap_err().field, "amount");
    }

    #[test]
    fn spend_budgets_stop_at_a_billion_dollars() {
        let p = Subject::Project(Uuid::nil());
        let spend = |amount: Decimal| limit(p, Kind::SpendBudget, Period::Total, amount);
        assert!(validate_usd(&spend(dec!(1000000000))).is_ok());
        assert!(validate_usd(&spend(dec!(999999999.999999999))).is_ok());
        let beyond = validate_usd(&spend(dec!(1000000000.000000001))).unwrap_err();
        assert_eq!(beyond.field, "amount");
        assert_eq!(
            beyond.message,
            "The amount must be positive and worth at most 1,000,000,000 USD."
        );
        assert!(beyond.message.len() <= 90);
        assert_eq!(
            validate_usd(&spend(dec!(0))).unwrap_err().message,
            beyond.message
        );
        let tokens = limit(p, Kind::TokenBudget, Period::Total, dec!(1000000000000));
        assert!(validate_usd(&tokens).is_ok());
        let rate = limit(p, Kind::RequestRate, Period::Minute, dec!(1000000000000));
        assert!(validate_usd(&rate).is_ok());
    }

    fn openai() -> (&'static crate::providers::ProviderRef, &'static str) {
        static OPENAI: std::sync::LazyLock<crate::providers::ProviderRef> =
            std::sync::LazyLock::new(|| crate::provider::provider("openai").unwrap().into());
        (&OPENAI, "gpt-5.6")
    }

    fn priced(input: &str, output: &str) -> Fields {
        Fields {
            input_price: Some(input.parse().unwrap()),
            output_price: Some(output.parse().unwrap()),
            output_limit: Some(64_000),
            ..Fields::default()
        }
    }

    fn generate(max_output: Option<u32>) -> kaeso_kpp::Request {
        let mut g = kaeso_kpp::GenerateRequest::new("m");
        g.sampling.max_output_tokens = max_output;
        kaeso_kpp::Request::Generate(g)
    }

    #[test]
    fn a_prompt_is_held_to_the_input_limit_where_it_is_below_the_context_window() {
        let mut prices = priced("1", "5");
        prices.context_limit = Some(400_000);
        prices.output_limit = Some(128_000);
        let request = generate(Some(1_000));
        let bytes = 4_000_000;
        let worst = |input_limit: Option<u64>| {
            WorstCase::running(
                &request,
                bytes,
                0,
                &prices,
                openai(),
                crate::cost::ProviderRun::default(),
                input_limit,
            )
        };
        assert_eq!(worst(None).tokens, 401_000);
        assert_eq!(worst(Some(272_000)).tokens, 273_000);
        assert_eq!(
            worst(Some(272_000)).nano_usd,
            crate::cost::nano_usd(dec!(0.272) + dec!(0.005))
        );
        assert_eq!(
            worst(Some(500_000)).tokens,
            401_000,
            "the context window still holds"
        );
    }

    #[test]
    fn web_searches_reserve_a_context_window_for_every_later_model_call_and_their_price() {
        use crate::cost::ProviderRun;
        let mut prices = priced("1", "5");
        prices.context_limit = Some(200_000);
        prices.cache_write_price = Some(dec!(1.25));
        prices.unit_prices = Some(vec![crate::catalogue::UnitPrice {
            per: "search".into(),
            of: "input".into(),
            usd: dec!(0.01),
            ..crate::catalogue::UnitPrice::default()
        }]);
        let request = generate(Some(1000));
        let plain = WorstCase::of(&request, 4000, &prices, openai());
        let run = |searches, calls, prices: &Fields| {
            WorstCase::running(
                &request,
                4000,
                0,
                prices,
                openai(),
                ProviderRun {
                    searches,
                    calls,
                    long_context: false,
                },
                None,
            )
        };
        assert_eq!(run(0, 1, &prices), plain);
        let worst = run(5, 6, &prices);
        assert_eq!(
            worst.nano_usd,
            crate::cost::nano_usd(
                dec!(1200000) * dec!(1.25) / dec!(1000000)
                    + dec!(1000) * dec!(5) / dec!(1000000)
                    + dec!(0.05)
            ),
            "six windows at the cache write price, the output once, five searches"
        );
        assert_eq!(
            (worst.tokens, worst.output, worst.bounded),
            (plain.tokens, plain.output, true),
            "token limits hold what they held"
        );
        let tiny = WorstCase::running(
            &request,
            40,
            0,
            &prices,
            openai(),
            ProviderRun {
                searches: 5,
                calls: 6,
                long_context: false,
            },
            None,
        );
        assert_eq!(
            tiny.nano_usd, worst.nano_usd,
            "a document the request links to can fill the first call's window, however small \
             the body"
        );
        assert_eq!(
            run(5, 10, &prices).nano_usd,
            crate::cost::nano_usd(dec!(2000000) * dec!(1.25) / dec!(1000000) + dec!(0.055)),
            "Claude's loop of ten calls reads ten windows"
        );
        prices.price_tiers = Some(vec![crate::catalogue::PriceTier {
            context_above: 100_000,
            input_price: Some(dec!(2)),
            output_price: Some(dec!(10)),
            ..crate::catalogue::PriceTier::default()
        }]);
        assert_eq!(
            run(5, 6, &prices).nano_usd,
            crate::cost::nano_usd(dec!(2.4) + dec!(0.01) + dec!(0.05)),
            "a window is longer than the tier's threshold, so all of it pays the tier"
        );
        let asks = {
            let mut g = kaeso_kpp::GenerateRequest::new("m");
            g.sampling.max_output_tokens = Some(1000);
            g.extras = kaeso_kpp::Extras::new(kaeso_kpp::DialectId::AnthropicMessages).with_field(
                "cache_control",
                kaeso_kpp::RawJson::from_serialize(
                    &serde_json::json!({ "type": "ephemeral", "ttl": "1h" }),
                )
                .unwrap(),
            );
            kaeso_kpp::Request::Generate(g)
        };
        let one_hour = WorstCase::running(
            &asks,
            4000,
            0,
            &prices,
            openai(),
            ProviderRun {
                searches: 5,
                calls: 6,
                long_context: false,
            },
            None,
        );
        assert_eq!(
            one_hour.nano_usd,
            crate::cost::nano_usd(dec!(4.8) + dec!(0.01) + dec!(0.05)),
            "a one-hour cache write costs twice the tier's input price"
        );
        prices.context_limit = None;
        assert!(!run(5, 6, &prices).bounded);
        let unlimited = WorstCase::running(
            &generate(None),
            4000,
            0,
            &Fields {
                context_limit: Some(200_000),
                output_limit: None,
                ..prices.clone()
            },
            openai(),
            ProviderRun {
                searches: u64::MAX,
                calls: u64::MAX,
                long_context: false,
            },
            None,
        );
        assert_eq!(unlimited.nano_usd, i64::MAX);
    }

    #[test]
    fn the_long_context_beta_reserves_input_beyond_the_listed_window_at_the_tiers_price() {
        use crate::cost::ProviderRun;
        let mut prices = priced("3", "15");
        prices.context_limit = Some(200_000);
        prices.price_tiers = Some(vec![crate::catalogue::PriceTier {
            context_above: 200_000,
            input_price: Some(dec!(6)),
            output_price: Some(dec!(22.5)),
            ..crate::catalogue::PriceTier::default()
        }]);
        let request = generate(Some(1000));
        let bytes = 2_000_000;
        let input = crate::estimate::tokens_of_bytes(bytes as u64);
        assert_eq!(input, 500_000);
        let long = WorstCase::running(
            &request,
            bytes,
            0,
            &prices,
            openai(),
            ProviderRun {
                searches: 0,
                calls: 1,
                long_context: true,
            },
            None,
        );
        assert_eq!(
            long.nano_usd,
            crate::cost::nano_usd(dec!(3) + dec!(1000) * dec!(22.5) / dec!(1000000))
        );
        let short = WorstCase::running(
            &request,
            4000,
            0,
            &prices,
            openai(),
            ProviderRun {
                searches: 0,
                calls: 1,
                long_context: true,
            },
            None,
        );
        assert_eq!(
            short.nano_usd,
            crate::cost::nano_usd(dec!(1000) * dec!(6) / dec!(1000000) + dec!(0.0225)),
            "a prompt estimated below the threshold holds the tier's prices all the same"
        );
        let listed = WorstCase::of(&request, bytes, &prices, openai());
        assert!(
            listed.nano_usd < long.nano_usd,
            "without the beta the listed window bounds the input"
        );
    }

    #[test]
    fn a_decision_reserves_its_input_at_the_dearest_input_price_and_no_output() {
        let decide = kaeso_kpp::Request::Decide(kaeso_kpp::DecideRequest::new(
            "m",
            kaeso_kpp::DecisionInput::Text("state".into()),
        ));
        let mut prices = priced("0.1", "0.5");
        prices.cache_write_price = Some(dec!(0.125));
        let worst = WorstCase::of(&decide, 4000, &prices, openai());
        let input = crate::estimate::tokens_of_bytes(4000);
        assert!(worst.bounded);
        assert_eq!(worst.tokens, i64::try_from(input).unwrap());
        assert_eq!(
            worst.nano_usd,
            crate::cost::nano_usd(Decimal::from(input) * dec!(0.125) / dec!(1000000))
        );
    }

    #[test]
    fn a_generation_reserves_its_output_at_the_reasoning_price_when_that_is_dearer() {
        let plain = priced("1", "1.2");
        let mut thinking = plain.clone();
        thinking.reasoning_price = Some(dec!(4));
        let request = generate(Some(1000));
        let input = crate::estimate::tokens_of_bytes(4000);
        let at = |output_price: Decimal| {
            crate::cost::nano_usd(
                (Decimal::from(input) + Decimal::from(1000) * output_price) / dec!(1000000),
            )
        };
        assert_eq!(
            WorstCase::of(&request, 4000, &plain, openai()).nano_usd,
            at(dec!(1.2))
        );
        assert_eq!(
            WorstCase::of(&request, 4000, &thinking, openai()).nano_usd,
            at(dec!(4))
        );
        thinking.reasoning_price = Some(dec!(0.5));
        assert_eq!(
            WorstCase::of(&request, 4000, &thinking, openai()).nano_usd,
            at(dec!(1.2))
        );
    }

    // 16 kHz, mono, 16-bit PCM: 32,000 bytes a second, whatever the header states as its
    // average bytes per second and its data size.
    fn pcm_stating(ms: u32, bytes_per_second: u32, data_size: Option<u32>) -> Vec<u8> {
        let data = ms * 32;
        let mut b = b"RIFF".to_vec();
        b.extend_from_slice(&(36 + data).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
        b.extend_from_slice(&16_000u32.to_le_bytes());
        b.extend_from_slice(&bytes_per_second.to_le_bytes());
        b.extend_from_slice(b"\x02\0\x10\0data");
        b.extend_from_slice(&data_size.unwrap_or(data).to_le_bytes());
        b.resize(b.len() + data as usize, 0);
        b
    }

    fn wav(ms: u32) -> Vec<u8> {
        pcm_stating(ms, 32_000, None)
    }

    // An M4A file whose movie header states `stated_ms`, followed by `media` bytes of audio.
    fn m4a(stated_ms: u32, media: usize) -> Vec<u8> {
        let boxed = |kind: &[u8; 4], body: &[u8]| {
            let mut b = u32::try_from(body.len() + 8)
                .unwrap()
                .to_be_bytes()
                .to_vec();
            b.extend_from_slice(kind);
            b.extend_from_slice(body);
            b
        };
        let mut mvhd = vec![0u8; 12];
        mvhd.extend_from_slice(&1000u32.to_be_bytes());
        mvhd.extend_from_slice(&stated_ms.to_be_bytes());
        let mut file = boxed(b"ftyp", b"M4A \0\0\0\0");
        file.extend(boxed(b"moov", &boxed(b"mvhd", &mvhd)));
        file.extend(boxed(b"mdat", &vec![0u8; media]));
        file
    }

    #[test]
    fn a_realtime_response_reserves_its_context_window_at_the_audio_prices() {
        let prices = Fields {
            context_limit: Some(100),
            output_limit: Some(40),
            input_price: Some(dec!(4)),
            output_price: Some(dec!(24)),
            cache_read_price: Some(dec!(0.4)),
            input_audio_price: Some(dec!(32)),
            output_audio_price: Some(dec!(64)),
            ..Fields::default()
        };
        assert_eq!(
            WorstCase::of_realtime_response(&prices, None),
            WorstCase {
                tokens: 100,
                output: 40,
                nano_usd: 4_480_000,
                bounded: true,
                requests: 1,
            },
            "60 tokens in at $32 and 40 out at $64, per million"
        );
        assert_eq!(
            WorstCase::of_realtime_response(&prices, Some(30)).nano_usd,
            3_520_000,
            "an input limit below the rest of the window bounds the input"
        );
        assert_eq!(
            WorstCase::of_realtime_response(&prices, Some(90)).tokens,
            100,
            "input never fills more than the window leaves"
        );
        let text_only = Fields {
            input_audio_price: None,
            output_audio_price: None,
            output_limit: None,
            ..prices.clone()
        };
        let worst = WorstCase::of_realtime_response(&text_only, None);
        assert_eq!((worst.output, worst.nano_usd), (100, 2_400_000));
        let open_ended = Fields {
            context_limit: None,
            output_limit: None,
            ..prices.clone()
        };
        assert!(!WorstCase::of_realtime_response(&open_ended, None).bounded);
        let no_window = Fields {
            context_limit: None,
            ..prices
        };
        assert!(WorstCase::of_realtime_response(&no_window, Some(60)).bounded);
        assert!(!WorstCase::of_realtime_response(&no_window, None).bounded);
    }

    fn by_length(per: &str, usd: Decimal) -> Fields {
        Fields {
            unit_prices: Some(vec![crate::catalogue::UnitPrice {
                per: per.into(),
                of: "input".into(),
                usd,
                ..crate::catalogue::UnitPrice::default()
            }]),
            ..Fields::default()
        }
    }

    fn transcription(
        operation: kaeso_kpp::TranscriptionOperation,
        audio: kaeso_kpp::Source,
    ) -> kaeso_kpp::Request {
        kaeso_kpp::Request::Transcription(kaeso_kpp::TranscriptionRequest::new(
            "m",
            operation,
            kaeso_kpp::AudioInput::new(audio),
        ))
    }

    fn transcribe(audio: kaeso_kpp::Source) -> kaeso_kpp::Request {
        transcription(kaeso_kpp::TranscriptionOperation::Transcribe, audio)
    }

    fn link() -> kaeso_kpp::Source {
        kaeso_kpp::Source::Url("https://example.com/memo.wav".into())
    }

    #[test]
    fn a_transcription_reserves_the_longest_its_audio_can_last_at_the_dearest_price_per_length() {
        use kaeso_kpp::{Source, TranscriptionOperation};
        let minute = Source::bytes("audio/wav", wav(60_000));
        for operation in [
            TranscriptionOperation::Transcribe,
            TranscriptionOperation::Translate,
        ] {
            let request = transcription(operation, minute.clone());
            assert_eq!(
                WorstCase::of(
                    &request,
                    1_920_500,
                    &by_length("minute", dec!(0.006)),
                    openai()
                ),
                WorstCase {
                    output: 0,
                    tokens: 0,
                    nano_usd: 6_000_000,
                    bounded: true,
                    requests: 1
                },
                "a minute at $0.006 a minute"
            );
        }
        let request = transcribe(minute);
        let nano = |prices: &Fields| WorstCase::of(&request, 1_920_500, prices, openai()).nano_usd;
        assert_eq!(nano(&by_length("second", dec!(0.000035))), 2_100_000);
        assert_eq!(nano(&by_length("hour", dec!(0.22))), 3_666_667);
        let mut tiers = by_length("minute", dec!(0.004));
        if let Some(list) = tiers.unit_prices.as_mut() {
            list.push(crate::catalogue::UnitPrice {
                per: "minute".into(),
                of: "input".into(),
                usd: dec!(0.008),
                quality: Some("high".into()),
                ..crate::catalogue::UnitPrice::default()
            });
        }
        assert_eq!(nano(&tiers), 8_000_000, "the dearest price per minute");

        let mut at_least_ten_seconds = by_length("hour", dec!(0.111));
        if let Some(p) = at_least_ten_seconds
            .unit_prices
            .as_mut()
            .and_then(|l| l.first_mut())
        {
            p.minimum_seconds = Some(10);
        }
        let second = transcribe(Source::bytes("audio/wav", wav(1_000)));
        let w = WorstCase::of(&second, 32_500, &at_least_ten_seconds, openai());
        assert_eq!(
            (w.nano_usd, w.bounded),
            (308_334, true),
            "ten seconds at $0.111 an hour"
        );

        let tier = |usd: Decimal, minimum_seconds: Option<u64>| crate::catalogue::UnitPrice {
            per: "hour".into(),
            of: "input".into(),
            usd,
            minimum_seconds,
            ..crate::catalogue::UnitPrice::default()
        };
        let tiers = Fields {
            unit_prices: Some(vec![tier(dec!(0.111), None), tier(dec!(0.04), Some(10))]),
            ..Fields::default()
        };
        let w = WorstCase::of(&second, 32_500, &tiers, openai());
        assert_eq!(
            w.nano_usd, 308_334,
            "the dearest tier with the largest minimum"
        );
    }

    fn hears(parts: Vec<kaeso_kpp::Block>) -> kaeso_kpp::GenerateRequest {
        let mut g = kaeso_kpp::GenerateRequest::new("qwen3-asr-flash");
        g.messages
            .push(kaeso_kpp::Message::new(kaeso_kpp::Role::User, parts));
        g
    }

    #[test]
    fn a_chat_request_to_a_model_billed_by_audio_length_reserves_the_longest_its_audio_lasts() {
        use kaeso_kpp::{Block, Source};
        let prices = by_length("second", dec!(0.000035));
        let worst = |g: &kaeso_kpp::GenerateRequest, prices: &Fields| {
            let request = kaeso_kpp::Request::Generate(g.clone());
            WorstCase::of(&request, 2_000_000, prices, openai()).hearing(g, prices)
        };
        let minute = hears(vec![
            Block::text("Transcribe this."),
            Block::audio(Source::bytes("audio/wav", wav(60_000))),
        ]);
        let (w, spend) = worst(&minute, &prices);
        assert_eq!(
            (w.nano_usd, w.bounded, spend),
            (2_100_000, false, true),
            "a minute at $0.000035 a second; output tokens without a price bound no spend, \
             though without a limit they bound no token count"
        );
        let mut limited = prices.clone();
        limited.output_limit = Some(4_096);
        let (w, spend) = worst(&minute, &limited);
        assert_eq!((w.bounded, spend), (true, true));
        let two = hears(vec![
            Block::audio(Source::bytes("audio/wav", wav(60_000))),
            Block::audio(Source::bytes("audio/wav", wav(30_000))),
        ]);
        assert_eq!(worst(&two, &prices).0.nano_usd, 3_150_000, "both files");

        let mut tokens_too = by_length("second", dec!(0.000035));
        tokens_too.output_price = Some(dec!(1));
        let (w, spend) = worst(&minute, &tokens_too);
        assert!(
            !w.bounded && !spend,
            "priced output without a limit has no bound"
        );
        tokens_too.output_limit = Some(1_000);
        let (w, spend) = worst(&minute, &tokens_too);
        assert_eq!(
            (w.nano_usd, w.bounded, spend),
            (2_100_000 + 1_000_000, true, true)
        );

        for unreadable in [
            Block::audio(link()),
            Block::Unknown(kaeso_kpp::RawItem::new(
                kaeso_kpp::DialectId::OpenAiChat,
                kaeso_kpp::RawJson::from_string(
                    r#"{"type":"input_audio","input_audio":{"data":"https://example.com/a.wav"}}"#
                        .into(),
                )
                .unwrap(),
            )),
        ] {
            let g = hears(vec![
                Block::audio(Source::bytes("audio/wav", wav(1_000))),
                unreadable,
            ]);
            let (w, spend) = worst(&g, &limited);
            assert!(!spend, "{g:?}");
            assert!(
                w.bounded,
                "the tokens of unmeasurable audio stay bounded: {g:?}"
            );
        }
    }

    #[test]
    fn audio_sent_as_a_link_or_a_file_id_has_no_bound_at_a_price_per_length() {
        use kaeso_kpp::{DialectId, Source};
        let whisper = by_length("minute", dec!(0.006));
        for audio in [
            link(),
            Source::file_id(DialectId::OpenAiTranscriptions, "file-abc"),
        ] {
            let w = WorstCase::of(&transcribe(audio.clone()), 4000, &whisper, openai());
            assert_eq!((w.nano_usd, w.bounded), (0, false), "{audio:?}");
        }
        assert_eq!(
            WorstCase::of(&transcribe(link()), 4000, &Fields::default(), openai()),
            WorstCase::FREE,
            "a model without prices is refused by spend budgets before this"
        );
    }

    #[test]
    fn an_upload_whose_length_cannot_be_read_holds_what_its_size_allows_at_4_kbits() {
        use kaeso_kpp::Source;
        let whisper = by_length("minute", dec!(0.006));
        let unknown = transcribe(Source::bytes("audio/mpeg", vec![0u8; 30_000]));
        assert_eq!(
            WorstCase::of(&unknown, 30_500, &whisper, openai()),
            WorstCase {
                output: 0,
                tokens: 0,
                nano_usd: 6_000_000,
                bounded: true,
                requests: 1
            },
            "30,000 bytes last at most a minute at 500 bytes a second"
        );
        let stub = transcribe(Source::bytes(
            "audio/mpeg",
            b"ID3\x04\0\0\0\0\0\x23TSSE".to_vec(),
        ));
        let w = WorstCase::of(&stub, 400, &whisper, openai());
        assert_eq!((w.nano_usd, w.bounded), (2_800, true), "14 bytes, 28 ms");
    }

    #[test]
    fn a_header_that_understates_the_length_neither_shrinks_the_reservation_nor_the_bill() {
        use kaeso_kpp::{AudioInput, Source};
        let whisper = by_length("minute", dec!(0.006));
        let fast = pcm_stating(60_000, 32_000_000, Some(1_000));
        assert_eq!(
            kaeso_codecs::audio_length::audio_duration(&fast),
            None,
            "the header alone says under a millisecond"
        );
        let fast = AudioInput::new(Source::bytes("audio/wav", fast));
        assert_eq!(crate::cost::longest_audio_ms(&fast), Some(60_000));
        assert_eq!(crate::cost::billed_audio_ms(&fast), Some(60_000));
        let request = kaeso_kpp::Request::Transcription(kaeso_kpp::TranscriptionRequest::new(
            "m",
            kaeso_kpp::TranscriptionOperation::Transcribe,
            fast,
        ));
        assert_eq!(
            WorstCase::of(&request, 1_920_500, &whisper, openai()).nano_usd,
            6_000_000,
            "the bytes after the data header at 16 kHz in 2-byte frames"
        );

        let short = m4a(1_000, 100_000);
        let size = i64::try_from(short.len()).unwrap();
        assert_eq!(
            kaeso_codecs::audio_length::audio_duration(&short),
            Some(std::time::Duration::from_secs(1))
        );
        let short = AudioInput::new(Source::bytes("audio/mp4", short));
        let w = WorstCase::of(
            &transcribe(short.source.clone()),
            100_500,
            &whisper,
            openai(),
        );
        assert_eq!(
            (w.nano_usd, w.bounded),
            (size * 2 * 100, true),
            "two milliseconds a byte at $0.0001 a second"
        );
        assert_eq!(
            crate::cost::billed_audio_ms(&short),
            None,
            "a second is too short for 100 kB, so the cost is unknown"
        );

        let honest = AudioInput::new(Source::bytes("audio/mp4", m4a(10_000, 100_000)));
        assert_eq!(crate::cost::billed_audio_ms(&honest), Some(10_000));
        assert_eq!(
            crate::cost::longest_audio_ms(&honest),
            Some(u64::try_from(size).unwrap() * 2),
            "the size allows longer than it states"
        );
    }

    #[test]
    fn a_wav_file_with_a_second_format_chunk_is_measured_by_its_size() {
        use kaeso_kpp::{AudioInput, Source};
        let honest = pcm_stating(60_000, 32_000, None);
        let mut second = b"fmt \x10\0\0\0\x01\0\x08\0".to_vec();
        second.extend_from_slice(&384_000u32.to_le_bytes());
        second.extend_from_slice(&(384_000u32 * 32).to_le_bytes());
        second.extend_from_slice(b"\x20\0\x20\0");
        let data = honest
            .windows(4)
            .position(|w| w == b"data")
            .expect("a data chunk");
        let mut doubled = honest[..data].to_vec();
        doubled.extend_from_slice(&second);
        doubled.extend_from_slice(&honest[data..]);
        let size = u64::try_from(doubled.len()).unwrap();
        let doubled = AudioInput::new(Source::bytes("audio/wav", doubled));
        assert_eq!(
            crate::cost::longest_audio_ms(&doubled),
            Some(size * 2),
            "a decoder plays the first format, so only the size bounds the length"
        );
        assert_eq!(
            crate::cost::billed_audio_ms(&doubled),
            None,
            "the second format makes a minute look like a fraction of a second"
        );
    }

    #[test]
    fn a_token_priced_transcription_reserves_its_upload_and_the_models_output_limit() {
        use kaeso_kpp::Source;
        let gpt_4o_transcribe = Fields {
            input_price: Some(dec!(2.5)),
            output_price: Some(dec!(10)),
            context_limit: Some(16_000),
            output_limit: Some(2_000),
            ..Fields::default()
        };
        let upload = transcribe(Source::bytes("audio/mpeg", vec![0u8; 300]));
        assert_eq!(
            WorstCase::of(&upload, 400, &gpt_4o_transcribe, openai()),
            WorstCase {
                output: 2_000,
                tokens: 2_100,
                nano_usd: 20_250_000,
                bounded: true,
                requests: 1
            },
            "100 tokens at $2.50 and 2,000 at $10 a million"
        );
        let large = WorstCase::of(&upload, 20_000_000, &gpt_4o_transcribe, openai());
        assert_eq!(
            (large.tokens, large.bounded),
            (18_000, true),
            "at most the context window"
        );
        let linked = WorstCase::of(&transcribe(link()), 400, &gpt_4o_transcribe, openai());
        assert_eq!((linked.tokens, linked.bounded), (18_000, true));

        let audio_dearer = Fields {
            input_audio_price: Some(dec!(5)),
            ..gpt_4o_transcribe.clone()
        };
        assert_eq!(
            WorstCase::of(&upload, 400, &audio_dearer, openai()).nano_usd,
            20_500_000
        );

        let no_limits = Fields {
            context_limit: None,
            output_limit: None,
            ..gpt_4o_transcribe.clone()
        };
        assert!(!WorstCase::of(&upload, 400, &no_limits, openai()).bounded);
        assert!(!WorstCase::of(&transcribe(link()), 400, &no_limits, openai()).bounded);

        let input_only = Fields {
            input_price: Some(dec!(0.03)),
            ..Fields::default()
        };
        assert_eq!(
            WorstCase::of(&upload, 400, &input_only, openai()),
            WorstCase {
                output: 0,
                tokens: 100,
                nano_usd: 3_000,
                bounded: true,
                requests: 1
            }
        );
    }

    #[test]
    fn a_voice_change_reserves_the_longest_its_audio_can_last() {
        use kaeso_kpp::{AudioInput, Request, Source, SpeechOperation, SpeechRequest};
        let sts = by_length("minute", dec!(0.12));
        let mut change = SpeechRequest::new("m", SpeechOperation::VoiceChange);
        change.audio = Some(AudioInput::new(Source::bytes("audio/wav", wav(30_000))));
        assert_eq!(
            WorstCase::of(&Request::Speech(change.clone()), 960_500, &sts, openai()),
            WorstCase {
                output: 0,
                tokens: 0,
                nano_usd: 60_000_000,
                bounded: true,
                requests: 1
            },
            "half a minute at $0.12 a minute"
        );
        change.audio = Some(AudioInput::new(link()));
        let w = WorstCase::of(&Request::Speech(change.clone()), 400, &sts, openai());
        assert_eq!((w.nano_usd, w.bounded), (0, false));
        let per_character = Fields {
            unit_prices: Some(vec![crate::catalogue::UnitPrice {
                per: "million_characters".into(),
                of: "input".into(),
                usd: dec!(30),
                ..crate::catalogue::UnitPrice::default()
            }]),
            ..Fields::default()
        };
        assert!(
            WorstCase::of(&Request::Speech(change), 400, &per_character, openai()).bounded,
            "only a price per length needs the length"
        );
    }

    #[test]
    fn input_megapixels_are_reserved_from_the_images_and_unbounded_for_a_linked_one() {
        use kaeso_kpp::{ImageInput, ImageOperation, ImageRequest, Request, Source};
        let mut png = b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR".to_vec();
        png.extend(2000u32.to_be_bytes());
        png.extend(1000u32.to_be_bytes());
        png.extend([8, 2, 0, 0, 0, 0, 0, 0, 0]);
        let per_megapixel = Fields {
            unit_prices: Some(vec![crate::catalogue::UnitPrice {
                per: "megapixel".into(),
                of: "input".into(),
                usd: dec!(0.06),
                ..crate::catalogue::UnitPrice::default()
            }]),
            ..Fields::default()
        };
        let edit = |source: Source| {
            Request::Image(
                ImageRequest::new("m", ImageOperation::Edit)
                    .with_prompt("hat")
                    .with_image(ImageInput::new(source)),
            )
        };
        let uploaded = WorstCase::of(
            &edit(Source::bytes("image/png", png)),
            5_000,
            &per_megapixel,
            openai(),
        );
        assert_eq!(
            (uploaded.nano_usd, uploaded.bounded),
            (crate::cost::nano_usd(dec!(0.12)), true)
        );
        let linked = WorstCase::of(
            &edit(Source::Url("https://example.com/cat.png".into())),
            5_000,
            &per_megapixel,
            openai(),
        );
        assert!(!linked.bounded);
    }

    #[test]
    fn an_image_request_reserves_every_image_at_its_dearest_price() {
        use kaeso_kpp::{ImageInput, ImageOperation, ImageRequest, Request, Source};
        let unit = |of: &str, usd: Decimal, quality: Option<&str>| crate::catalogue::UnitPrice {
            per: "image".into(),
            of: of.into(),
            usd,
            quality: quality.map(str::to_owned),
            ..crate::catalogue::UnitPrice::default()
        };
        let per_image = Fields {
            unit_prices: Some(vec![
                unit("output", dec!(0.04), Some("low")),
                unit("output", dec!(0.08), Some("medium")),
                unit("input", dec!(0.01), None),
            ]),
            ..Fields::default()
        };
        let mut edit = ImageRequest::new("m", ImageOperation::Edit)
            .with_prompt("hat")
            .with_image(ImageInput::new(
                Source::base64("image/png", "AA==").unwrap(),
            ));
        edit.count = Some(3);
        let worst = WorstCase::of(
            &Request::Image(edit.clone()),
            5_000_000,
            &per_image,
            openai(),
        );
        assert_eq!(worst.nano_usd, 250_000_000);
        assert!(worst.bounded);
        let tokens = Fields {
            input_price: Some(dec!(5)),
            input_image_price: Some(dec!(8)),
            output_image_price: Some(dec!(30)),
            output_limit: Some(10_000),
            ..Fields::default()
        };
        let worst = WorstCase::of(&Request::Image(edit.clone()), 5_000_000, &tokens, openai());
        assert_eq!(worst.nano_usd, 900_000_000 + 8_000);
        let unbounded = WorstCase::of(
            &Request::Image(edit),
            5_000_000,
            &Fields {
                output_limit: None,
                ..tokens
            },
            openai(),
        );
        assert!(!unbounded.bounded);
    }

    #[test]
    fn a_video_reserves_its_dearest_mode_and_video_tokens_up_to_the_output_limit() {
        use kaeso_kpp::{Request, VideoOperation, VideoRequest};
        let price = |per: &str, usd: Decimal, mode: Option<&str>, video: Option<bool>| {
            crate::catalogue::UnitPrice {
                per: per.into(),
                of: "output".into(),
                usd,
                mode: mode.map(str::to_owned),
                input_video: video,
                voice_control: Some(false),
                ..crate::catalogue::UnitPrice::default()
            }
        };
        let kling = Fields {
            unit_prices: Some(vec![
                price("second", dec!(0.042), Some("std"), None),
                price("second", dec!(0.07), Some("pro"), None),
            ]),
            ..Fields::default()
        };
        let mut r = VideoRequest::new("m", VideoOperation::Generate).with_prompt("a fox");
        r.seconds = Some(10);
        r.count = Some(2);
        let w = WorstCase::of(&Request::Video(r.clone()), 400, &kling, openai());
        assert_eq!(
            (w.nano_usd, w.bounded),
            (1_400_000_000, true),
            "two clips of 10 s at pro"
        );
        let seedance = Fields {
            unit_prices: Some(vec![
                price("million_video_tokens", dec!(7), None, Some(false)),
                price("million_video_tokens", dec!(4.3), None, Some(true)),
            ]),
            output_limit: Some(500_000),
            ..Fields::default()
        };
        let w = WorstCase::of(&Request::Video(r.clone()), 400, &seedance, openai());
        assert_eq!(
            (w.nano_usd, w.output, w.bounded),
            (7_000_000_000, 1_000_000, true),
            "up to 500,000 video tokens a clip at the dearest price"
        );
        let omni = Fields {
            input_price: Some(dec!(1.5)),
            output_price: Some(dec!(9)),
            unit_prices: Some(vec![price("million_video_tokens", dec!(12), None, None)]),
            output_limit: Some(500_000),
            ..Fields::default()
        };
        let w = WorstCase::of(&Request::Video(r.clone()), 400, &omni, openai());
        assert_eq!(
            (w.nano_usd, w.output, w.bounded),
            (12_000_000_000, 1_000_000, true),
            "video tokens at their price per million only, not also at the output price"
        );
        let dear_thinking = Fields {
            output_price: Some(dec!(15)),
            ..omni
        };
        let w = WorstCase::of(&Request::Video(r.clone()), 400, &dear_thinking, openai());
        assert_eq!(
            w.nano_usd, 15_000_000_000,
            "1,000,000 tokens of thinking at $15 per million cost more than as video at $12"
        );
        let unlimited = Fields {
            output_limit: None,
            ..seedance
        };
        let w = WorstCase::of(&Request::Video(r), 400, &unlimited, openai());
        assert!(!w.bounded, "video tokens without a limit have no bound");
    }

    #[test]
    fn a_continued_conversation_reserves_its_earlier_tokens_too() {
        let prices = priced("3", "15");
        let fresh = WorstCase::of(&generate(Some(0)), 4000, &prices, openai());
        let continued = WorstCase::continuing(&generate(Some(0)), 4000, 9000, &prices, openai());
        assert_eq!(continued.tokens - fresh.tokens, 9000);
        assert_eq!(continued.nano_usd - fresh.nano_usd, 9000 * 3000);
    }

    #[test]
    fn a_request_that_asks_for_one_hour_caching_reserves_its_write_price() {
        let mut prices = priced("3", "15");
        prices.cache_write_price = Some(dec!(3.75));
        let plain = WorstCase::of(&generate(Some(0)), 4000, &prices, openai());
        assert_eq!(plain.nano_usd, 1000 * 3750);
        let kaeso_kpp::Request::Generate(mut g) = generate(Some(0)) else {
            unreachable!()
        };
        let mut system = kaeso_kpp::TextBlock::new("You are terse.");
        system.cache = Some(kaeso_kpp::CacheHint::new(Some(
            kaeso_kpp::CacheTtl::OneHour,
        )));
        g.system.push(kaeso_kpp::Block::Text(system));
        let request = kaeso_kpp::Request::Generate(g);
        let one_hour = WorstCase::of(&request, 4000, &prices, openai());
        assert_eq!(one_hour.nano_usd, 1000 * 6000, "twice the input price");
        prices.cache_write_1h_price = Some(dec!(7));
        let listed = WorstCase::of(&request, 4000, &prices, openai());
        assert_eq!(
            listed.nano_usd,
            1000 * 7000,
            "the catalogue's one-hour price"
        );
    }

    #[test]
    fn a_long_request_reserves_at_its_long_context_prices() {
        let mut prices = priced("1", "5");
        prices.price_tiers = Some(vec![crate::catalogue::PriceTier {
            context_above: 999,
            input_price: Some(dec!(2)),
            output_price: Some(dec!(10)),
            ..crate::catalogue::PriceTier::default()
        }]);
        let short = WorstCase::of(&generate(Some(1000)), 3996, &prices, openai());
        assert_eq!(short.nano_usd, 999 * 1000 + 1000 * 5000);
        let long = WorstCase::of(&generate(Some(1000)), 4000, &prices, openai());
        assert_eq!(long.nano_usd, 1000 * 2000 + 1000 * 10_000);
    }

    #[test]
    fn a_reasoning_model_whose_limit_leaves_reasoning_out_holds_its_own_output_limit() {
        let spacex = crate::providers::ProviderRef::from(crate::provider::provider("xai").unwrap());
        let xai = (&spacex, "grok-4.7");
        let mut prices = priced("1", "5");
        prices.reasoning = Some(true);
        for model in [
            "grok-4.3",
            "grok-4.5",
            "grok-4.7",
            "grok-4.20-0309-reasoning",
        ] {
            let w = WorstCase::of(&generate(Some(60)), 4000, &prices, (&spacex, model));
            assert_eq!(w.tokens, 1000 + 64_000, "{model}");
        }
        prices.reasoning = Some(false);
        assert_eq!(
            WorstCase::of(&generate(Some(60)), 4000, &prices, xai).tokens,
            1060
        );
        prices.reasoning = Some(true);
        assert_eq!(
            WorstCase::of(&generate(Some(60)), 4000, &prices, openai()).tokens,
            1060
        );
    }

    #[test]
    fn a_grok_5_request_holds_the_limit_it_asks_for_unless_spacex_runs_a_tool_or_reads_a_file() {
        let spacex = crate::providers::ProviderRef::from(crate::provider::provider("xai").unwrap());
        let mut prices = priced("1", "5");
        prices.reasoning = Some(true);
        prices.context_limit = Some(576_000);
        let held = |model, g: &kaeso_kpp::GenerateRequest, earlier| {
            let request = kaeso_kpp::Request::Generate(g.clone());
            let egress = kaeso_kpp::DialectId::OpenAiResponses;
            let run = crate::cost::provider_run(&request, egress, spacex.responses(), &prices);
            let served_by = (&spacex, model);
            let run = run.unwrap_or_default();
            WorstCase::running(&request, 4000, earlier, &prices, served_by, run, None).output
        };
        let kaeso_kpp::Request::Generate(plain) = generate(Some(60)) else {
            unreachable!()
        };
        for model in ["grok-5-beta", "grok-5"] {
            assert_eq!(held(model, &plain, 0), 60, "{model}");
        }
        assert_eq!(held("grok-4.7", &plain, 0), 64_000);

        let mut uncapped = plain.clone();
        uncapped.sampling.max_output_tokens = None;
        let mut function = plain.clone();
        let tool = kaeso_kpp::FunctionTool::new("get_weather", None);
        function.tools = vec![kaeso_kpp::ToolDef::Function(tool)];
        let hosted = |ty: &str| {
            let raw =
                kaeso_kpp::RawJson::from_serialize(&serde_json::json!({ "type": ty })).unwrap();
            let mut g = plain.clone();
            g.tools = vec![kaeso_kpp::ToolDef::Unknown(kaeso_kpp::RawItem::new(
                kaeso_kpp::DialectId::OpenAiResponses,
                raw,
            ))];
            g
        };
        let mut file = plain.clone();
        let source = kaeso_kpp::Source::Url("https://example.com/report.pdf".into());
        let document = kaeso_kpp::Block::Document(kaeso_kpp::DocumentBlock::new(source));
        file.messages = vec![kaeso_kpp::Message::new(
            kaeso_kpp::Role::User,
            vec![document],
        )];
        assert_eq!(held("grok-5-beta", &function, 0), 60, "the app runs it");
        for (why, g, earlier) in [
            ("no limit", &uncapped, 0),
            ("a web search", &hosted("web_search"), 0),
            ("an X search", &hosted("x_search"), 0),
            ("a file", &file, 0),
            ("a conversation SpaceX keeps", &plain, 900),
        ] {
            assert_eq!(held("grok-5-beta", g, earlier), 64_000, "{why}");
        }
    }

    #[test]
    fn a_request_costs_at_most_its_input_and_its_output_limit() {
        let prices = priced("1", "5");
        let w = WorstCase::of(&generate(Some(1000)), 4000, &prices, openai());
        assert_eq!(
            w,
            WorstCase {
                output: 1000,
                tokens: 2000,
                nano_usd: 1000 * 1000 + 1000 * 5000,
                bounded: true,
                requests: 1
            }
        );
        assert_eq!(w.units(Kind::TokenBudget, Measure::All), 2000);
        assert_eq!(w.units(Kind::TokenRate, Measure::All), 2000);
        assert_eq!(w.units(Kind::SpendBudget, Measure::All), 6_000_000);
        assert_eq!(w.units(Kind::RequestRate, Measure::All), 0);

        let model_cap = WorstCase::of(&generate(None), 4000, &prices, openai());
        assert_eq!(model_cap.tokens, 65_000);
        assert!(model_cap.bounded);

        let mut cached = prices.clone();
        cached.cache_write_price = Some(dec!(1.25));
        assert_eq!(
            WorstCase::of(&generate(Some(0)), 4000, &cached, openai()).nano_usd,
            1250 * 1000
        );

        let windowed = Fields {
            context_limit: Some(1500),
            ..Fields::default()
        };
        let w = WorstCase::of(&generate(None), 40_000, &windowed, openai());
        assert_eq!((w.tokens, w.nano_usd, w.bounded), (3000, 0, true));

        let unknown = WorstCase::of(&generate(None), 400, &Fields::default(), openai());
        assert_eq!((unknown.tokens, unknown.bounded), (100, false));

        let embed = kaeso_kpp::Request::Embed(kaeso_kpp::EmbedRequest::new("e", Vec::new()));
        let w = WorstCase::of(&embed, 400, &prices, openai());
        assert_eq!((w.tokens, w.nano_usd, w.bounded), (100, 100_000, true));

        // A rerank request pays its 40-byte query once per document, and the context limit,
        // which is per document, bounds nothing.
        let docs = vec![kaeso_kpp::RerankDocument::new("d"); 3];
        let rerank =
            kaeso_kpp::Request::Rerank(kaeso_kpp::RerankRequest::new("r", "q".repeat(40), docs));
        let w = WorstCase::of(&rerank, 400, &prices, openai());
        assert_eq!((w.tokens, w.nano_usd, w.bounded), (130, 130_000, true));
        let small = Fields {
            context_limit: Some(50),
            ..prices.clone()
        };
        assert_eq!(WorstCase::of(&rerank, 400, &small, openai()).tokens, 130);

        let count = kaeso_kpp::Request::CountTokens(kaeso_kpp::GenerateRequest::new("m"));
        assert_eq!(
            WorstCase::of(&count, 400, &prices, openai()),
            WorstCase::FREE
        );
    }

    #[test]
    fn a_rerank_holds_the_queries_its_provider_counts_besides_its_tokens() {
        let cohere: crate::providers::ProviderRef =
            crate::provider::provider("cohere").unwrap().into();
        let cohere = (&cohere, "rerank-v3.5");
        let per_query = Fields {
            unit_prices: Some(vec![crate::catalogue::UnitPrice {
                per: "query".into(),
                of: "input".into(),
                usd: dec!(0.002),
                ..crate::catalogue::UnitPrice::default()
            }]),
            ..Fields::default()
        };
        let rerank = |documents: usize| {
            kaeso_kpp::Request::Rerank(kaeso_kpp::RerankRequest::new(
                "rerank-v3.5",
                "q",
                vec![kaeso_kpp::RerankDocument::new("d"); documents],
            ))
        };
        let nano = |r: &kaeso_kpp::Request, p| WorstCase::of(r, 4000, &per_query, p).nano_usd;
        assert_eq!(nano(&rerank(100), cohere), 2_000_000);
        assert_eq!(
            nano(&rerank(250), cohere),
            6_000_000,
            "Cohere bills a search unit for every 100 documents"
        );
        assert_eq!(nano(&rerank(250), openai()), 2_000_000, "one a request");
        let both = Fields {
            input_price: Some(dec!(1)),
            ..per_query.clone()
        };
        let w = WorstCase::of(&rerank(250), 4000, &both, cohere);
        assert_eq!(w.nano_usd, 6_000_000 + w.tokens * 1_000);
        assert!(w.bounded);
    }

    #[test]
    fn the_largest_budget_fits_a_counter_many_times_over() {
        let p = Subject::Project(Uuid::nil());
        let cap = limit(
            p,
            Kind::SpendBudget,
            Period::Total,
            Decimal::from(MAX_SPEND_USD),
        );
        assert_eq!(cap.units(&RateBook::default()), 1_000_000_000_000_000_000);
        assert!(cap.units(&RateBook::default()).checked_mul(9).is_some());
        assert!(cap.units(&RateBook::default()) < (1_i64 << 62));
        let nano = limit(
            p,
            Kind::SpendBudget,
            Period::Total,
            dec!(999999999.999999999),
        );
        assert_eq!(nano.units(&RateBook::default()), 999_999_999_999_999_999);
        assert_eq!(
            crossed(
                &[50, 100],
                cap.units(&RateBook::default()) - 1,
                cap.units(&RateBook::default()),
                cap.units(&RateBook::default())
            ),
            vec![100]
        );
    }

    #[test]
    fn periods_roll_over_at_utc_boundaries() {
        let at = |period| {
            limit(
                Subject::Project(Uuid::nil()),
                Kind::TokenBudget,
                period,
                dec!(5),
            )
        };
        let late = datetime!(2026-01-31 23:59:59 UTC);
        assert_eq!(at(Period::Day).instance(late), "d2026-01-31");
        assert_eq!(at(Period::Month).instance(late), "m2026-01");
        assert_eq!(
            at(Period::Day).resets_at(late),
            Some(datetime!(2026-02-01 0:00 UTC))
        );
        assert_eq!(
            at(Period::Month).resets_at(late),
            Some(datetime!(2026-02-01 0:00 UTC))
        );
        let next = datetime!(2026-02-01 00:00:00 UTC);
        assert_eq!(at(Period::Day).instance(next), "d2026-02-01");
        assert_eq!(at(Period::Month).instance(next), "m2026-02");
        let berlin = datetime!(2026-02-01 00:30 +01:00);
        assert_eq!(at(Period::Day).instance(berlin), "d2026-01-31");
        assert_eq!(
            at(Period::Month).resets_at(datetime!(2026-12-15 8:00 UTC)),
            Some(datetime!(2027-01-01 0:00 UTC))
        );
        assert_eq!(at(Period::Total).instance(late), "total");
        assert_eq!(at(Period::Total).resets_at(late), None);
        assert_eq!(at(Period::Total).since(late), Since::Ever);
        assert_eq!(
            at(Period::Month).since(late),
            Since::Days(time::macros::date!(2026 - 01 - 01))
        );
    }

    #[test]
    fn calendar_windows_follow_the_zone_and_the_resets() {
        let now = datetime!(2026-03-10 07:30 UTC); // a Tuesday, 08:30 in Berlin
        let mut l = limit(
            Subject::Project(Uuid::nil()),
            Kind::SpendBudget,
            Period::Hour,
            dec!(5),
        );
        assert_eq!(l.start(now), Some(datetime!(2026-03-10 7:00 UTC)));
        assert_eq!(l.resets_at(now), Some(datetime!(2026-03-10 8:00 UTC)));
        // Once the zone has changed, the counter carries when; what is held stays the window's.
        let changed = Limit {
            zone_changed: Some(42),
            ..l.clone()
        };
        let hour = datetime!(2026-03-10 7:00 UTC).unix_timestamp();
        assert_eq!(changed.instance(now), format!("h{hour}z42"));
        assert_eq!(changed.holds(now), l.holds(now));
        assert_ne!(changed.counter(now), l.counter(now));
        assert_eq!(
            l.instance(now),
            format!("h{}", datetime!(2026-03-10 7:00 UTC).unix_timestamp())
        );
        assert_eq!(l.since(now), Since::At(datetime!(2026-03-10 7:00 UTC)));

        l.zone = Some("Asia/Kolkata".into());
        assert_eq!(
            l.start(now),
            Some(datetime!(2026-03-10 7:30 UTC)),
            "13:00 in India"
        );

        l.zone = Some("Europe/Berlin".into());
        l.period = Period::Day;
        assert_eq!(l.start(now), Some(datetime!(2026-03-09 23:00 UTC)));
        assert_eq!(l.resets_at(now), Some(datetime!(2026-03-10 23:00 UTC)));
        assert_eq!(
            l.instance(now),
            format!("d{}", datetime!(2026-03-09 23:00 UTC).unix_timestamp())
        );
        assert_eq!(l.since(now), Since::At(datetime!(2026-03-09 23:00 UTC)));
        l.resets.hour = 9;
        assert_eq!(
            l.start(now),
            Some(datetime!(2026-03-09 8:00 UTC)),
            "before 9:00 it's yesterday's"
        );

        l.period = Period::Week;
        l.resets = Resets {
            hour: 0,
            weekday: Weekday::Wednesday,
            day: 1,
        };
        assert_eq!(
            l.start(now),
            Some(datetime!(2026-03-03 23:00 UTC)),
            "last Wednesday"
        );
        assert_eq!(l.resets_at(now), Some(datetime!(2026-03-10 23:00 UTC)));
        l.resets.weekday = Weekday::Tuesday;
        assert_eq!(l.start(now), Some(datetime!(2026-03-09 23:00 UTC)), "today");

        l.period = Period::Month;
        l.resets = Resets {
            hour: 6,
            weekday: Weekday::Monday,
            day: 15,
        };
        assert_eq!(l.start(now), Some(datetime!(2026-02-15 5:00 UTC)));
        assert_eq!(l.resets_at(now), Some(datetime!(2026-03-15 5:00 UTC)));

        // Daylight saving time moves the clock, not the reset: Berlin's day on 29 March is 23 hours.
        l.period = Period::Day;
        l.resets = Resets::default();
        let spring = datetime!(2026-03-29 12:00 UTC);
        assert_eq!(l.start(spring), Some(datetime!(2026-03-28 23:00 UTC)));
        assert_eq!(l.resets_at(spring), Some(datetime!(2026-03-29 22:00 UTC)));

        l.zone = Some("Not/AZone".into());
        assert_eq!(
            l.start(now),
            Some(datetime!(2026-03-10 0:00 UTC)),
            "an unknown zone is UTC"
        );
    }

    #[test]
    fn windows_go_on_without_a_gap_when_the_clocks_change() {
        let mut l = limit(
            Subject::Project(Uuid::nil()),
            Kind::SpendBudget,
            Period::Hour,
            dec!(5),
        );
        l.zone = Some("Europe/Berlin".into());
        let window = |l: &Limit, now| (l.start(now).unwrap(), l.resets_at(now).unwrap());

        // The hour from 2:00 comes twice, and each has a budget of its own.
        let (first, again) = (
            datetime!(2026-10-25 0:30 UTC),
            datetime!(2026-10-25 1:30 UTC),
        );
        assert_eq!(
            window(&l, first),
            (
                datetime!(2026-10-25 0:00 UTC),
                datetime!(2026-10-25 1:00 UTC)
            )
        );
        assert_eq!(
            window(&l, again),
            (
                datetime!(2026-10-25 1:00 UTC),
                datetime!(2026-10-25 2:00 UTC)
            )
        );
        assert_ne!(l.instance(first), l.instance(again));

        // A day of 25 hours, the week and the month around it.
        l.period = Period::Day;
        assert_eq!(
            window(&l, again),
            (
                datetime!(2026-10-24 22:00 UTC),
                datetime!(2026-10-25 23:00 UTC)
            )
        );
        l.period = Period::Week;
        assert_eq!(
            window(&l, again),
            (
                datetime!(2026-10-18 22:00 UTC),
                datetime!(2026-10-25 23:00 UTC)
            )
        );
        l.period = Period::Month;
        assert_eq!(
            window(&l, again),
            (
                datetime!(2026-09-30 22:00 UTC),
                datetime!(2026-10-31 23:00 UTC)
            )
        );

        // A reset at 2:00 on the day that has no such hour comes at 3:00, and the window before
        // ends there.
        l.period = Period::Day;
        l.resets.hour = 2;
        let reset = datetime!(2026-03-29 1:00 UTC);
        assert_eq!(
            window(&l, datetime!(2026-03-29 0:59 UTC)),
            (datetime!(2026-03-28 1:00 UTC), reset)
        );
        assert_eq!(window(&l, reset), (reset, datetime!(2026-03-30 0:00 UTC)));
        // The first of two hours from 2:00 resets it, the second doesn't again.
        assert_eq!(l.start(again), Some(datetime!(2026-10-25 0:00 UTC)));

        // One that rolls counts hours, whatever the clocks show.
        l.resets = Resets::default();
        l.rolling = Some(1);
        assert_eq!(l.start(again), Some(datetime!(2026-10-24 2:00 UTC)));
        l.period = Period::Hour;
        l.rolling = Some(3);
        assert_eq!(l.start(again), Some(datetime!(2026-10-24 23:00 UTC)));
    }

    #[test]
    fn rolling_windows_count_the_last_hours_or_days() {
        let now = datetime!(2026-03-10 07:30 UTC);
        let mut l = limit(
            Subject::Project(Uuid::nil()),
            Kind::TokenBudget,
            Period::Hour,
            dec!(5),
        );
        l.rolling = Some(5);
        assert_eq!(l.rolling_hours(), Some(5));
        assert_eq!(
            l.start(now),
            Some(datetime!(2026-03-10 3:00 UTC)),
            "this hour and the 4 before"
        );
        assert_eq!(l.resets_at(now), None);
        assert_eq!(l.instance(now), "r5");
        assert_eq!(l.since(now), Since::At(datetime!(2026-03-10 3:00 UTC)));
        l.period = Period::Day;
        l.rolling = Some(7);
        assert_eq!(l.rolling_hours(), Some(168));
        assert_eq!(l.instance(now), "r168");
        assert_eq!(l.start(now), Some(datetime!(2026-03-03 8:00 UTC)));
        assert_eq!(
            l.since(now),
            Since::At(datetime!(2026-03-03 8:00 UTC)),
            "never whole days"
        );
        assert!(validate_usd(&l).is_ok());
        assert_eq!(l.describe(), "token budget of 5 tokens over 7 days");
    }

    #[test]
    fn a_counter_is_built_from_its_windows_usage_alone() {
        let now = datetime!(2026-03-10 07:30 UTC);
        let mut l = limit(
            Subject::Project(Uuid::nil()),
            Kind::TokenBudget,
            Period::Month,
            dec!(5),
        );
        let past = l.past(now);
        assert_eq!(
            past.since,
            Since::Days(datetime!(2026-03-01 0:00 UTC).date())
        );
        assert_eq!(past.until, Some(datetime!(2026-04-01 0:00 UTC)));
        assert_eq!(past.last_day(), Some(datetime!(2026-03-31 0:00 UTC).date()));
        // Berlin's March ends within the last UTC day it reaches into.
        l.zone = Some("Europe/Berlin".into());
        let past = l.past(now);
        assert_eq!(past.until, Some(datetime!(2026-03-31 22:00 UTC)));
        assert_eq!(past.last_day(), Some(datetime!(2026-03-31 0:00 UTC).date()));
        l.period = Period::Hour;
        l.rolling = Some(5);
        assert_eq!(l.past(now).until, Some(datetime!(2026-03-10 9:00 UTC)));
        l.rolling = None;
        l.period = Period::Total;
        assert_eq!((l.past(now).since, l.past(now).until), (Since::Ever, None));
        assert_eq!(l.past(now).last_day(), None);
    }

    #[test]
    fn windows_resets_and_measures_are_validated_where_they_apply() {
        let p = Subject::Project(Uuid::nil());
        let field = |l: &Limit| validate_usd(l).err().map(|e| e.field);
        let mut l = limit(p, Kind::SpendBudget, Period::Week, dec!(5));
        assert_eq!(field(&l), None);
        l.rolling = Some(2);
        assert_eq!(field(&l), Some("rolling"));
        l.period = Period::Hour;
        l.rolling = Some(721);
        assert_eq!(field(&l), Some("rolling"));
        l.rolling = Some(720);
        assert_eq!(field(&l), None);
        l.resets.hour = 3;
        assert_eq!(
            field(&l),
            Some("reset_hour"),
            "a rolling window doesn't reset"
        );
        l.rolling = None;
        assert_eq!(field(&l), Some("reset_hour"), "nor does an hour");
        l.period = Period::Day;
        assert_eq!(field(&l), None);
        l.resets.hour = 24;
        assert_eq!(field(&l), Some("reset_hour"));
        l.resets = Resets {
            hour: 0,
            weekday: Weekday::Friday,
            day: 1,
        };
        assert_eq!(field(&l), Some("week_starts_on"));
        l.period = Period::Week;
        assert_eq!(field(&l), None);
        l.resets = Resets {
            hour: 0,
            weekday: Weekday::Monday,
            day: 29,
        };
        l.period = Period::Month;
        assert_eq!(field(&l), Some("reset_day"));
        l.resets.day = 28;
        assert_eq!(field(&l), None);
        l.period = Period::Total;
        assert_eq!(field(&l), Some("reset_day"));

        let mut rate = limit(p, Kind::RequestRate, Period::Minute, dec!(5));
        rate.measure = Measure::Output;
        assert_eq!(field(&rate), Some("measure"));
        rate.kind = Kind::TokenRate;
        assert_eq!(field(&rate), None);
        rate.period = Period::Hour;
        assert_eq!(field(&rate), Some("period"));

        let mut requests = limit(p, Kind::RequestBudget, Period::Day, dec!(1000));
        assert_eq!(field(&requests), None);
        assert_eq!(requests.describe(), "daily request budget of 1000 requests");
        requests.amount = dec!(1.5);
        assert_eq!(field(&requests), Some("amount"));
    }

    #[test]
    fn measures_pick_tokens_and_name_the_limit() {
        assert_eq!(Measure::All.of(10, 20, 3, 4), 37);
        assert_eq!(Measure::Input.of(10, 20, 3, 4), 10);
        assert_eq!(Measure::Output.of(10, 20, 3, 4), 20);
        assert_eq!(Measure::Cached.of(10, 20, 3, 4), 7);
        let mut l = limit(
            Subject::Project(Uuid::nil()),
            Kind::TokenBudget,
            Period::Week,
            dec!(5),
        );
        l.measure = Measure::Output;
        assert_eq!(l.describe(), "weekly output token budget of 5 tokens");
        l.period = Period::Hour;
        l.rolling = Some(1);
        l.measure = Measure::Cached;
        assert_eq!(l.describe(), "cached token budget of 5 tokens over 1 hour");
        let w = WorstCase {
            output: 1500,
            tokens: 2000,
            nano_usd: 6,
            bounded: true,
            requests: 1,
        };
        assert_eq!(w.units(Kind::TokenBudget, Measure::Output), 1500);
        assert_eq!(w.units(Kind::TokenBudget, Measure::Input), 500);
        assert_eq!(w.units(Kind::TokenBudget, Measure::All), 2000);
        assert_eq!(w.units(Kind::RequestBudget, Measure::All), 1);

        let parent = l.clone();
        let mut child = l.clone();
        child.amount = dec!(6);
        assert!(exceeds(&child, &parent, &RateBook::default()));
        child.measure = Measure::Input;
        assert!(
            !exceeds(&child, &parent, &RateBook::default()),
            "other tokens"
        );
        child.measure = Measure::Cached;
        child.rolling = Some(2);
        assert!(
            !exceeds(&child, &parent, &RateBook::default()),
            "another window"
        );
    }

    #[test]
    fn limits_are_validated() {
        let p = Subject::Project(Uuid::nil());
        assert!(validate_usd(&limit(p, Kind::RequestRate, Period::Minute, dec!(10))).is_ok());
        assert_eq!(
            validate_usd(&limit(p, Kind::RequestRate, Period::Day, dec!(10)))
                .unwrap_err()
                .field,
            "period"
        );
        assert_eq!(
            validate_usd(&limit(p, Kind::SpendBudget, Period::Minute, dec!(10)))
                .unwrap_err()
                .field,
            "period"
        );
        assert_eq!(
            validate_usd(&limit(p, Kind::TokenBudget, Period::Day, dec!(1.5)))
                .unwrap_err()
                .field,
            "amount"
        );
        assert!(validate_usd(&limit(p, Kind::SpendBudget, Period::Month, dec!(1.5))).is_ok());
        assert_eq!(
            validate_usd(&limit(p, Kind::SpendBudget, Period::Month, dec!(0)))
                .unwrap_err()
                .field,
            "amount"
        );
        let mut l = limit(p, Kind::SpendBudget, Period::Month, dec!(5));
        l.thresholds = vec![80, 50];
        assert_eq!(validate_usd(&l).unwrap_err().field, "alert_thresholds");
        let mut rate = limit(p, Kind::TokenRate, Period::Minute, dec!(5));
        assert!(rate.thresholds.is_empty());
        rate.thresholds = vec![50];
        assert_eq!(
            validate_usd(&rate).unwrap_err().message,
            "Rate limits have no alerts; leave `alert_thresholds` out."
        );
        assert_eq!(Kind::TokenBudget.default_thresholds(), [50, 80, 100]);
        assert!(Kind::RequestRate.default_thresholds().is_empty());
        assert!(Kind::ToolCallRate.default_thresholds().is_empty());
    }

    #[test]
    fn three_levels_and_model_scopes_apply() {
        let (project, user, key, other_key, model, other_model) = (
            Uuid::now_v7(),
            Uuid::now_v7(),
            Uuid::now_v7(),
            Uuid::now_v7(),
            Uuid::now_v7(),
            Uuid::now_v7(),
        );
        let mut scoped = limit(Subject::Key(key), Kind::TokenBudget, Period::Day, dec!(100));
        scoped.scope = models(&[(model, "openai")]);
        let mut elsewhere = limit(Subject::Key(key), Kind::TokenBudget, Period::Day, dec!(100));
        elsewhere.scope = models(&[(other_model, "openai")]);
        let all = vec![
            limit(
                Subject::Project(project),
                Kind::RequestRate,
                Period::Minute,
                dec!(60),
            ),
            limit(
                Subject::User(user),
                Kind::SpendBudget,
                Period::Month,
                dec!(50),
            ),
            scoped.clone(),
            elsewhere,
            limit(
                Subject::Key(other_key),
                Kind::RequestRate,
                Period::Minute,
                dec!(1),
            ),
            limit(
                Subject::User(Uuid::now_v7()),
                Kind::RequestRate,
                Period::Minute,
                dec!(1),
            ),
        ];
        let at = Target::new(model, "", "openai");
        let got = applicable(&all, project, Some(Subject::User(user)), Some(key), at);
        assert_eq!(got.len(), 3);
        assert!(got.contains(&&scoped));
        let got = applicable(&all, project, Some(Subject::User(user)), None, at);
        assert_eq!(got.len(), 2);
        assert!(got.iter().all(|l| !matches!(l.subject, Subject::Key(_))));
    }

    #[test]
    fn children_never_exceed_parents() {
        let p = Subject::Project(Uuid::nil());
        let k = Subject::Key(Uuid::nil());
        let parent = limit(p, Kind::SpendBudget, Period::Month, dec!(50));
        let child = limit(k, Kind::SpendBudget, Period::Month, dec!(60));
        assert!(exceeds(&child, &parent, &RateBook::default()));
        assert!(!exceeds(
            &limit(k, Kind::SpendBudget, Period::Month, dec!(50)),
            &parent,
            &RateBook::default()
        ));
        assert!(
            !exceeds(
                &limit(k, Kind::SpendBudget, Period::Day, dec!(60)),
                &parent,
                &RateBook::default()
            ),
            "other periods are independent"
        );
        let mut scoped = child.clone();
        scoped.scope = models(&[(Uuid::now_v7(), "openai")]);
        assert!(
            exceeds(&scoped, &parent, &RateBook::default()),
            "an all-models parent covers model limits"
        );
        let mut scoped_parent = parent.clone();
        scoped_parent.scope = models(&[(Uuid::now_v7(), "openai")]);
        assert!(
            !exceeds(&child, &scoped_parent, &RateBook::default()),
            "a model parent does not cover other models"
        );
    }

    #[test]
    fn spend_budgets_in_another_currency_are_checked_in_dollars_at_the_newest_rate() {
        let p = Subject::Project(Uuid::nil());
        let mut budget = limit(p, Kind::SpendBudget, Period::Month, dec!(40));
        budget.currency = Some("EUR".into());
        // 1.25 dollars to the euro: €40 is $50.
        assert_eq!(budget.units(&euros()), 50_000_000_000);
        assert_eq!(budget.amount_usd(&euros()), Some(dec!(50)));
        // Without a rate the budget counts as used up.
        assert_eq!(budget.units(&RateBook::default()), 0);
        let dollars = limit(p, Kind::SpendBudget, Period::Month, dec!(55));
        assert!(exceeds(&dollars, &budget, &euros()), "$55 is more than €40");
        assert!(!exceeds(&budget, &dollars, &euros()));
        let mut yen = limit(p, Kind::SpendBudget, Period::Month, dec!(5000));
        yen.currency = Some("JPY".into());
        assert!(!exceeds(&yen, &budget, &euros()), "¥5,000 is $50");
        yen.amount = dec!(5001);
        assert!(exceeds(&yen, &budget, &euros()));
        let mut huge = limit(p, Kind::SpendBudget, Period::Total, dec!(100000000000));
        huge.currency = Some("JPY".into());
        assert!(validate(&huge, &euros()).is_ok(), "¥10^11 is $10^9");
        huge.amount = dec!(100000000001);
        assert_eq!(
            validate(&huge, &euros()).unwrap_err().message,
            "The amount must be positive and worth at most 1,000,000,000 USD."
        );
        let mut beyond = limit(p, Kind::SpendBudget, Period::Total, Decimal::MAX);
        beyond.currency = Some("EUR".into());
        assert_eq!(
            validate(&beyond, &euros()).unwrap_err().message,
            "The amount must be positive and worth at most 1,000,000,000 USD."
        );
        assert_eq!(beyond.units(&euros()), 0);
    }

    #[test]
    fn thresholds_cross_once() {
        assert_eq!(crossed(&[50, 80, 100], 0, 49, 100), Vec::<u8>::new());
        assert_eq!(crossed(&[50, 80, 100], 49, 50, 100), vec![50]);
        assert_eq!(crossed(&[50, 80, 100], 50, 120, 100), vec![80, 100]);
        assert_eq!(crossed(&[50, 80, 100], 100, 130, 100), Vec::<u8>::new());
        assert_eq!(crossed(&[50], 0, 10, 0), Vec::<u8>::new());
    }

    #[test]
    fn every_limit_has_its_own_counter() {
        let now = datetime!(2026-10-11 9:00 UTC);
        let user = Subject::User(Uuid::now_v7());
        let here = limit(user, Kind::SpendBudget, Period::Month, dec!(50));
        let there = limit(user, Kind::SpendBudget, Period::Month, dec!(50));
        assert_ne!(here.counter(now), there.counter(now));
        let rate = limit(user, Kind::RequestRate, Period::Minute, dec!(5));
        let other_rate = limit(user, Kind::RequestRate, Period::Minute, dec!(5));
        assert_ne!(rate.counter(now), other_rate.counter(now));
        assert_eq!(rate.counter(now), format!("lim:{}:minute", rate.id));
        assert_eq!(
            here.counter(now),
            here.counter(datetime!(2026-10-31 23:59:59 UTC))
        );
        assert_ne!(
            here.counter(now),
            here.counter(datetime!(2026-11-01 0:00 UTC))
        );
        let total = limit(user, Kind::TokenBudget, Period::Total, dec!(5));
        assert_eq!(total.counter(now), format!("lim:{}:total", total.id));
    }

    #[test]
    fn counters_and_descriptions() {
        let mut l = limit(
            Subject::Key(Uuid::nil()),
            Kind::SpendBudget,
            Period::Month,
            dec!(50),
        );
        assert_eq!(
            l.counter(datetime!(2026-10-11 9:00 UTC)),
            format!("lim:{}:m2026-10", l.id)
        );
        assert_eq!(l.units(&RateBook::default()), 50_000_000_000);
        assert_eq!(l.describe(), "monthly spend budget of 50 USD");
        l.currency = Some("EUR".into());
        assert_eq!(l.describe(), "monthly spend budget of 50 EUR");
        l.currency = Some("USD".into());
        l.kind = Kind::RequestRate;
        l.period = Period::Minute;
        l.amount = dec!(60);
        assert_eq!(l.describe(), "request rate of 60 requests per minute");
        assert!(l.enforced());
    }

    #[test]
    fn tool_call_rates_count_tools_only() {
        let project = Uuid::from_u128(1);
        let key = Uuid::from_u128(2);
        let mut tools = limit(
            Subject::Key(key),
            Kind::ToolCallRate,
            Period::Minute,
            dec!(30),
        );
        let requests = limit(
            Subject::Project(project),
            Kind::RequestRate,
            Period::Minute,
            dec!(30),
        );
        assert_eq!(
            tools.describe(),
            "tool call rate of 30 tool calls per minute"
        );
        assert!(validate_usd(&tools).is_ok());
        let all = [tools.clone(), requests.clone()];
        let model = Uuid::from_u128(3);
        assert_eq!(
            applicable(
                &all,
                project,
                None,
                Some(key),
                Target::new(model, "", "openai")
            ),
            [&requests]
        );
        assert_eq!(
            applicable_to_tools(&all, project, None, Some(key)),
            [&tools]
        );
        assert!(applicable_to_tools(&all, project, None, None).is_empty());
        tools.scope = models(&[(model, "openai")]);
        assert_eq!(validate_usd(&tools).map_err(|e| e.field), Err("models"));
        tools.scope = providers(&["openai"]);
        assert_eq!(validate_usd(&tools).map_err(|e| e.field), Err("providers"));
        tools.scope = Scope::default();
        tools.amount = dec!(1.5);
        assert_eq!(validate_usd(&tools).map_err(|e| e.field), Err("amount"));
    }

    #[test]
    fn follow_ups_count_against_request_rates_for_every_model_and_their_own() {
        let project = Uuid::from_u128(1);
        let key = Uuid::from_u128(2);
        let model = Uuid::from_u128(3);
        let every = limit(
            Subject::Key(key),
            Kind::RequestRate,
            Period::Minute,
            dec!(30),
        );
        let mut own = every.clone();
        own.scope = models(&[(model, "openai")]);
        let mut other = every.clone();
        other.scope = models(&[(Uuid::from_u128(4), "openai")]);
        let tokens = limit(
            Subject::Project(project),
            Kind::TokenRate,
            Period::Minute,
            dec!(1000),
        );
        let tools = limit(
            Subject::Project(project),
            Kind::ToolCallRate,
            Period::Minute,
            dec!(5),
        );
        let all = [every.clone(), own.clone(), other, tokens, tools];
        assert_eq!(
            applicable_to_follow_ups(
                &all,
                project,
                None,
                Some(key),
                Some(Target::new(model, "", "openai"))
            ),
            [&every, &own]
        );
        assert_eq!(
            applicable_to_follow_ups(&all, project, None, Some(key), None),
            [&every]
        );
        assert!(
            applicable_to_follow_ups(
                &all,
                project,
                None,
                None,
                Some(Target::new(model, "", "openai"))
            )
            .is_empty()
        );
    }

    #[test]
    fn a_session_key_belongs_to_one_key_and_member() {
        let (key, other) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let ada = Some(Subject::User(Uuid::from_u128(3)));
        let bot = Some(Subject::ServiceAccount(Uuid::from_u128(3)));
        let k = SessionKey::of("s-1", Some(key), ada);
        assert_eq!(k, SessionKey::of("s-1", Some(key), ada));
        assert_eq!(k.as_str().len(), 32);
        assert!(k.as_str().bytes().all(|b| b.is_ascii_hexdigit()));
        assert_ne!(k, SessionKey::of("s-2", Some(key), ada));
        assert_ne!(k, SessionKey::of("s-1", Some(other), ada));
        assert_ne!(k, SessionKey::of("s-1", Some(key), bot));
        assert_ne!(k, SessionKey::of("s-1", Some(key), None));
        assert_ne!(k, SessionKey::of("s-1", None, ada));
        assert!(!k.as_str().contains("s-1"));
    }

    #[test]
    fn a_session_in_its_project_is_apart_from_every_key_and_other_project() {
        let (p, q) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let k = SessionKey::in_project(p, "s-1");
        assert_eq!(k, SessionKey::in_project(p, "s-1"));
        assert_ne!(k, SessionKey::in_project(q, "s-1"));
        assert_ne!(k, SessionKey::in_project(p, "s-2"));
        assert!(k.as_str().starts_with('p'));
        assert_eq!(k.as_str().len(), 32);
        assert_ne!(k, SessionKey::of("s-1", None, None));
    }

    #[test]
    fn a_session_limit_counts_each_session_apart_and_never_resets() {
        let project = Uuid::from_u128(9);
        let now = datetime!(2026-12-20 10:00 UTC);
        let mut l = limit(
            Subject::Project(project),
            Kind::SpendBudget,
            Period::Session,
            dec!(5),
        );
        assert_eq!(validate_usd(&l), Ok(()));
        assert_eq!(l.window(now), "session");
        let a = SessionKey::of("a", None, None);
        let b = SessionKey::of("b", None, None);
        l.session = Some(a.clone());
        let in_a = l.counter(now);
        assert_eq!(in_a, format!("lim:{}:x{}", l.id, a.as_str()));
        assert_eq!(l.holds(now), in_a);
        assert_eq!(l.counter(now + time::Duration::days(40)), in_a);
        l.session = Some(b);
        assert_ne!(l.counter(now), in_a);
        assert_eq!(l.start(now), None);
        assert_eq!(l.resets_at(now), None);
        assert_eq!(l.describe(), "spend budget of 5 USD per session");
        let scoped = Limit {
            scope: providers(&["anthropic"]),
            ..l.clone()
        };
        assert!(scoped.counter(now).ends_with(
            &format!(":x{}", l.session.as_ref().map(SessionKey::as_str).unwrap_or_default())
        ));
    }

    #[test]
    fn session_limits_are_left_to_the_session_scope() {
        let project = Uuid::from_u128(9);
        let key = Uuid::from_u128(4);
        let ada = Subject::User(Uuid::from_u128(3));
        let target = Target::new(Uuid::from_u128(1), "claude", "anthropic");
        let every = limit(
            Subject::Project(project),
            Kind::SpendBudget,
            Period::Month,
            dec!(50),
        );
        let per_session = limit(
            Subject::Project(project),
            Kind::SpendBudget,
            Period::Session,
            dec!(5),
        );
        let of_key = limit(
            Subject::Key(key),
            Kind::ToolCallBudget,
            Period::Session,
            dec!(300),
        );
        let of_other_key = limit(
            Subject::Key(Uuid::from_u128(5)),
            Kind::Duration,
            Period::Session,
            dec!(60),
        );
        let all = [
            every.clone(),
            per_session.clone(),
            of_key.clone(),
            of_other_key,
        ];
        let plain = applicable(&all, project, Some(ada), Some(key), target);
        assert_eq!(
            plain.iter().map(|l| l.id).collect::<Vec<_>>(),
            vec![every.id]
        );
        assert!(applicable_to_follow_ups(&all, project, Some(ada), Some(key), None).is_empty());
        let session = SessionKey::of("s", Some(key), Some(ada));
        let bound = applicable_to_session(&all, project, Some(ada), Some(key), target, &session);
        assert_eq!(
            bound.iter().map(|l| l.id).collect::<Vec<_>>(),
            vec![per_session.id, of_key.id]
        );
        assert!(bound.iter().all(|l| l.session.as_ref() == Some(&session)));
    }

    #[test]
    fn tool_call_budgets_and_durations_are_only_per_session() {
        let p = Subject::Project(Uuid::from_u128(9));
        for kind in [Kind::ToolCallBudget, Kind::Duration] {
            let monthly = limit(p, kind, Period::Month, dec!(10));
            assert_eq!(validate_usd(&monthly).map_err(|e| e.field), Err("period"));
            let per_session = limit(p, kind, Period::Session, dec!(10));
            assert_eq!(validate_usd(&per_session), Ok(()));
            let half = limit(p, kind, Period::Session, dec!(1.5));
            assert_eq!(validate_usd(&half).map_err(|e| e.field), Err("amount"));
        }
        let rate = limit(p, Kind::RequestRate, Period::Session, dec!(10));
        assert_eq!(validate_usd(&rate).map_err(|e| e.field), Err("period"));
        let rolling = Limit {
            rolling: Some(2),
            ..limit(p, Kind::SpendBudget, Period::Session, dec!(5))
        };
        assert_eq!(validate_usd(&rolling).map_err(|e| e.field), Err("rolling"));
        let scoped = Limit {
            scope: providers(&["openai"]),
            ..limit(p, Kind::Duration, Period::Session, dec!(60))
        };
        assert_eq!(validate_usd(&scoped).map_err(|e| e.field), Err("providers"));
        let long = limit(p, Kind::Duration, Period::Session, dec!(10081));
        assert_eq!(validate_usd(&long).map_err(|e| e.field), Err("amount"));
        assert_eq!(
            limit(p, Kind::Duration, Period::Session, dec!(120)).describe(),
            "duration of 120 minutes per session"
        );
        assert_eq!(
            limit(p, Kind::ToolCallBudget, Period::Session, dec!(300)).describe(),
            "tool call budget of 300 tool calls per session"
        );
    }

    #[test]
    fn a_member_session_limit_is_checked_against_the_projects_session_limit_only() {
        let project = limit(
            Subject::Project(Uuid::from_u128(9)),
            Kind::SpendBudget,
            Period::Session,
            dec!(5),
        );
        let member = limit(
            Subject::User(Uuid::from_u128(3)),
            Kind::SpendBudget,
            Period::Session,
            dec!(8),
        );
        let monthly = limit(
            Subject::Project(Uuid::from_u128(9)),
            Kind::SpendBudget,
            Period::Month,
            dec!(1),
        );
        let rates = RateBook::default();
        assert!(exceeds(&member, &project, &rates));
        assert!(!exceeds(&member, &monthly, &rates));
    }
}
