use std::fmt::Debug;
use std::sync::Arc;

use futures::future::BoxFuture;
use kaeso_core::limits::Limit;
use kaeso_core::limits::counters::{Admit, Admitting, Charging, Dropped, Window};
use time::OffsetDateTime;
use tokio::sync::RwLockReadGuard;
use uuid::Uuid;

use super::LimitsError;

pub type Counted<'a, T> = BoxFuture<'a, Result<T, LimitsError>>;

/// Held by a finishing request from before its usage is counted until it is charged.
pub type Finishing<'a> = RwLockReadGuard<'a, ()>;

/// Where limits count what is used and what is held. Only [`super`] asks it: which limits apply,
/// what a refusal says and whether a request passes when nothing can be counted is decided there,
/// once for every implementation.
///
/// Each call is one step for everybody else: nobody sees an admission, a charge or a release in
/// the middle. An implementation that fails says so and never lets a request pass by itself; what
/// it was asked may have happened all the same.
pub trait Counters: Debug + Send + Sync {
    /// Taken before a request's usage is added to what waits to be written, and let go of after
    /// its charge. Many may hold it at once, and [`Counters::build`] holds it alone while it reads
    /// the usage and sets a counter. It is never empty, not even where building and charging
    /// exclude each other: a counter built between the two steps would have the usage already, and
    /// the charge would add it a second time.
    fn finishing(&self) -> BoxFuture<'_, Finishing<'_>>;

    /// Admits a request under all its limits or none, and reserves what it may use.
    fn admit<'a>(&'a self, asks: Admitting<'a>) -> Counted<'a, Admit>;

    /// Adds what a request used and lets go of what it held; for each limit what it had used
    /// before and after, or `None` for a rate and for a budget without a counter, which a charge
    /// never makes.
    fn charge<'a>(&'a self, charge: Charging<'a>) -> Counted<'a, Vec<Option<(i64, i64)>>>;

    /// Lets go of what `request` holds. What it doesn't hold stays as it is.
    fn release<'a>(&'a self, request: &'a str, holds: &'a [String]) -> Counted<'a, ()>;

    /// Holds what `request` still holds until `until`.
    fn extend<'a>(
        &'a self,
        request: &'a str,
        holds: &'a [String],
        until: i64,
        hold_for: i64,
    ) -> Counted<'a, ()>;

    /// Counts one request in each of these rates; for each the seconds of the last minute with
    /// what they counted, this one included.
    fn count<'a>(&'a self, now: i64, rates: &'a [String]) -> Counted<'a, Vec<Vec<(i64, i64)>>>;

    /// Takes back what [`Counters::count`] counted `now`.
    fn uncount<'a>(&'a self, now: i64, rates: &'a [String]) -> Counted<'a, ()>;

    /// As [`Counters::count`], counting nothing.
    fn rates<'a>(&'a self, now: i64, rates: &'a [String]) -> Counted<'a, Vec<Vec<(i64, i64)>>>;

    /// Which of these budgets have a counter.
    fn built<'a>(&'a self, budgets: &'a [(String, Window)]) -> Counted<'a, Vec<bool>>;

    /// What each of these budgets has used; `None` for one without a counter.
    fn used<'a>(&'a self, budgets: &'a [(String, Window)]) -> Counted<'a, Vec<Option<i64>>>;

    /// What a budget has used by the usage itself, whatever its counter says.
    fn spent<'a>(&'a self, project: Uuid, limit: &'a Limit, at: OffsetDateTime)
    -> Counted<'a, i64>;

    /// Makes the counters of budgets that have none from the usage so far, each once however many
    /// ask; one that is there stays. Gives what went wrong, and builds the others all the same if
    /// `each`, or else none after the first that can't be built.
    fn build<'a>(
        &'a self,
        project: Uuid,
        limits: &'a [&'a Limit],
        at: OffsetDateTime,
        each: bool,
    ) -> BoxFuture<'a, Vec<Arc<LimitsError>>>;

    /// Forgets counters that may lack a charge, so they are built before they are read again.
    fn forget<'a>(&'a self, counters: &'a [Dropped]) -> Counted<'a, ()>;

    /// Keeps what `request` holds of these budgets for the job it started, for `hold_for` seconds
    /// without news of it, and lets go of the rest.
    fn hold_job<'a>(
        &'a self,
        now: i64,
        request: &'a str,
        holds: &'a [(String, Window)],
        hold_for: i64,
    ) -> Counted<'a, ()>;

    fn extend_job<'a>(&'a self, now: i64, request: &'a str, hold_for: i64) -> Counted<'a, ()>;

    fn release_job<'a>(&'a self, request: &'a str) -> Counted<'a, ()>;

    /// Notes where a batch holds, for its release long after, and keeps it whole meanwhile.
    fn note_batch<'a>(
        &'a self,
        request: &'a str,
        holds: &'a [String],
        ttl: i64,
    ) -> BoxFuture<'a, ()>;

    /// Where a batch holds, as far as that was noted and can be read.
    fn batch_holds<'a>(&'a self, request: &'a str) -> BoxFuture<'a, Vec<String>>;

    fn forget_batch<'a>(&'a self, request: &'a str) -> BoxFuture<'a, ()>;
}
