//! What a store of counters is asked, and what it answers.
//!
//! A counter says what a limit has used, under the name [`Limit::counter`] gives; its holds say
//! what running requests have reserved of it, under [`Limit::holds`]. Every amount is a whole
//! number: requests, tokens, seconds or nano-dollars rounded up. Every moment is in seconds since
//! 1970, as the caller's clock says.
//!
//! [`Limit::counter`]: super::Limit::counter
//! [`Limit::holds`]: super::Limit::holds

/// How a limit's use comes to an end, and with it how its counter counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Window {
    /// Requests of the last 60 seconds: a request counts when it is admitted.
    Requests,
    /// Tokens of the last 60 seconds: a request counts when it is charged, and holds its worst
    /// case until then.
    Tokens,
    /// A budget of one period, whose counter's name changes with it, or for ever. The counter is
    /// kept `ttl` seconds after its last charge.
    Calendar { ttl: i64 },
    /// A budget by UTC hours, of which those from `from` on count.
    Rolling { from: i64, ttl: i64 },
    /// A budget of one session. It has no past, so its counter starts at 0 and is never missing.
    Session { ttl: i64 },
    /// How long a session has run since its first request.
    Clock { ttl: i64 },
}

/// One limit of a request that asks to be admitted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    pub counter: String,
    pub holds: String,
    pub window: Window,
    /// The most it lets through.
    pub units: i64,
    /// Whether it refuses, or only counts. A soft limit holds nothing.
    pub enforced: bool,
    /// The worst the request may use.
    pub reserve: i64,
    /// Whether `reserve` is known to be the worst. If not, the average a request used stands for
    /// it.
    pub bounded: bool,
}

/// The sessions an owner started today, which one more must still fit in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gate<'a> {
    /// The name of the owner's sessions of the day. They are forgotten two days after the last new
    /// one.
    pub sessions: &'a str,
    pub session: &'a str,
    pub most: i64,
}

/// A request that asks to be admitted under all its limits at once.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Admitting<'a> {
    pub now: i64,
    pub request: &'a str,
    pub limits: Vec<Asked>,
    pub gate: Option<Gate<'a>>,
    /// How many seconds what it reserves is held without news of it.
    pub hold_for: i64,
}

/// Whether a request is admitted. Numbers name a limit by its position among those asked. Every
/// answer but [`Admit::Pass`] leaves everything as it was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Admit {
    /// Each limit's used amount and rate reset, `-1` where there is nothing to say.
    Pass(Vec<(i64, i64)>),
    /// Used up, and free again in so many seconds; 0 when only its period's end frees it.
    Refused(usize, i64),
    /// What running requests hold leaves too little.
    Busy(usize),
    /// It would fit but for what started jobs hold.
    HeldByJobs(usize),
    /// More than is left even when nothing runs.
    TooLarge(usize),
    /// Budgets that have no counter yet.
    Missing(Vec<usize>),
    /// The session would be one more than its owner may start today.
    OverCap,
}

/// One limit a finished request counts against.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Charged {
    pub counter: String,
    pub holds: String,
    pub window: Window,
    pub add: i64,
}

/// What a finished request used. It lets go of what the request held of each limit in the same
/// step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Charging<'a> {
    pub now: i64,
    pub request: &'a str,
    pub succeeded: bool,
    /// The write its usage goes out with, by which a counter that is being built knows whether it
    /// has it already.
    pub write: String,
    /// The UTC hour it counts in.
    pub hour: i64,
    pub limits: Vec<Charged>,
}

/// A counter that may lack a charge, with the requests whose holds go with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dropped {
    pub counter: String,
    pub holds: String,
    pub requests: Vec<String>,
}
