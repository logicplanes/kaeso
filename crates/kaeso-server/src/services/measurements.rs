use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::{Duration, Instant};

use kaeso_core::catalogue::Entry;
use kaeso_core::catalogue::resolve::Catalogue;
use kaeso_core::catalogue::route::{BestBy, Numbers, Sampled, Scores, Step};
use kaeso_core::id::CatalogueModelId;
use kaeso_core::providers::OrgProviders;
use kaeso_kpp::Usage;
use kaeso_store::valkey::Valkey;
use redis::Script;
use time::OffsetDateTime;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::state::AppState;

// A sample counts with e^(-age / WINDOW): the samples of about the last ten minutes make up an
// average, and its weight is about how many requests the model answered in that time.
const WINDOW_MS: f64 = 600_000.0;
// After two hours without a sample a weight is below 0.0001 of what it was; the key can go.
const KEPT_MS: u64 = 7_200_000;
const VALKEY_DEADLINE: Duration = Duration::from_millis(500);
const FORMAT: &str = "2";

/// How long a gateway's requests share the records it read. With `WRITE_EVERY`, a choice trails
/// what another gateway measured by at most a second: a thousandth of the ten minutes an
/// average spans.
pub const REFRESH: time::Duration = time::Duration::milliseconds(500);
/// How often a gateway writes the samples its requests took, all models in one call.
pub const WRITE_EVERY: Duration = Duration::from_millis(500);
// Models a gateway keeps read records or unwritten samples of; more are read or written by the
// requests themselves.
const MOST_KEPT: usize = 4096;
// Models one call writes.
const WRITE_BATCH: usize = 128;

// The figures a model's record holds, each as a sum and a weight: first token, whole reply,
// stream rate, reply rate and output tokens, in this order.
const FIGURES: usize = 5;

// KEYS: the models' records; ARGV: now in ms, the window in ms, how long to keep a key in ms,
// the number of figures, then for each key each figure's sum and weight of new samples, already
// aged to now. A record is the format, a sum and a weight for each figure, and when it was last
// aged: the format gateways that write one sample at a time also write.
const MERGE: &str = r"
local now, window, kept, n = tonumber(ARGV[1]), tonumber(ARGV[2]), ARGV[3], tonumber(ARGV[4])
for k = 1, #KEYS do
  local sums, weights, at = {}, {}, now
  for i = 1, n do sums[i], weights[i] = 0, 0 end
  local stored = redis.call('GET', KEYS[k])
  if stored then
    local parts = {}
    for p in string.gmatch(stored, '%S+') do parts[#parts + 1] = p end
    if parts[1] == '2' and #parts == 2 * n + 2 then
      for i = 1, n do
        sums[i], weights[i] = tonumber(parts[2 * i]) or 0, tonumber(parts[2 * i + 1]) or 0
      end
      at = tonumber(parts[2 * n + 2]) or now
    end
  end
  if now > at then
    local keep = math.exp((at - now) / window)
    for i = 1, n do sums[i], weights[i] = sums[i] * keep, weights[i] * keep end
    at = now
  end
  local out = {'2'}
  local base = 4 + (k - 1) * 2 * n
  for i = 1, n do
    local s, w = tonumber(ARGV[base + 2 * i - 1]), tonumber(ARGV[base + 2 * i])
    if w > 0 then sums[i], weights[i] = sums[i] + s, weights[i] + w end
    out[#out + 1] = string.format('%.3f %.4f', sums[i], weights[i])
  end
  out[#out + 1] = string.format('%.0f', at)
  redis.call('SET', KEYS[k], table.concat(out, ' '), 'PX', kept)
end
return #KEYS
";

static MERGE_SCRIPT: LazyLock<Script> = LazyLock::new(|| Script::new(MERGE));

// The organization's account at a provider and the model it calls: a line such as
// `claude-opus-latest` is measured as the model it points at now.
pub fn key(valkey: &Valkey, org: Uuid, provider: &str, model: &str) -> String {
    valkey.key(&format!("measured:{org}:{provider}:{model}"))
}

// The requests a gateway is sending to a model are counted under this, for `least_busy`.
pub fn busy_key(org: Uuid, provider: &str, model: &str) -> u64 {
    let mut hash = DefaultHasher::new();
    (org, provider, model).hash(&mut hash);
    hash.finish()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Measuring {
    pub org: Uuid,
    pub provider: String,
    pub model: String,
}

impl Measuring {
    pub fn of(org: Uuid, entry: &Entry) -> Measuring {
        Measuring {
            org,
            provider: entry.provider.clone(),
            model: entry.called().to_owned(),
        }
    }

    pub fn key(&self, valkey: &Valkey) -> String {
        key(valkey, self.org, &self.provider, &self.model)
    }
}

/// When the attempt that answered sent its request, saw its first output (a stream) or had
/// the whole reply (any other request), and when the request ended.
#[derive(Clone, Copy, Debug)]
pub struct Timing {
    pub sent: Instant,
    pub first_output: Option<Instant>,
    pub replied: Option<Instant>,
    pub ended: Instant,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sample {
    pub first_token: Option<Duration>,
    pub reply: Option<Duration>,
    pub stream_rate: Option<f64>,
    pub reply_rate: Option<f64>,
    pub output: Option<u64>,
}

impl Sample {
    // A stream's speed counts from its first output, so the wait for it isn't counted twice;
    // a whole reply has only its own time to divide by. Estimated usage counts no tokens.
    #[allow(clippy::cast_precision_loss)]
    pub fn of(streamed: bool, t: Timing, usage: Option<&Usage>) -> Sample {
        let output = usage.map(|u| u.output_tokens);
        let rate = |writing: Duration| {
            output
                .filter(|n| *n > 0 && !writing.is_zero())
                .map(|n| n as f64 / writing.as_secs_f64())
        };
        if streamed {
            let Some(first) = t.first_output else {
                return Sample {
                    output,
                    ..Sample::default()
                };
            };
            Sample {
                first_token: Some(first.saturating_duration_since(t.sent)),
                stream_rate: rate(t.ended.saturating_duration_since(first)),
                output,
                ..Sample::default()
            }
        } else {
            let Some(replied) = t.replied else {
                return Sample {
                    output,
                    ..Sample::default()
                };
            };
            let took = replied.saturating_duration_since(t.sent);
            Sample {
                reply: Some(took),
                reply_rate: rate(took),
                output,
                ..Sample::default()
            }
        }
    }

    fn values(&self) -> [f64; FIGURES] {
        let ms = |d: Option<Duration>| d.map_or(-1.0, |d| d.as_secs_f64() * 1000.0);
        let rate = |r: Option<f64>| r.filter(|r| r.is_finite() && *r >= 0.0).unwrap_or(-1.0);
        #[allow(clippy::cast_precision_loss)]
        let output = self.output.map_or(-1.0, |n| n as f64);
        [
            ms(self.first_token),
            ms(self.reply),
            rate(self.stream_rate),
            rate(self.reply_rate),
            output,
        ]
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Figure {
    mean: f64,
    weight: f64,
}

impl Figure {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    fn sampled(self, scale: f64) -> Option<Sampled> {
        (self.weight > 0.0).then(|| Sampled {
            value: (self.mean * scale).round().clamp(0.0, u64::MAX as f64) as u64,
            samples: self.weight.round().clamp(0.0, f64::from(u32::MAX)) as u32,
        })
    }
}

/// A model's measurements as Valkey holds them, aged to now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Measured {
    first_token: Figure,
    reply: Figure,
    stream_rate: Figure,
    reply_rate: Figure,
    output: Figure,
}

impl Measured {
    /// Milliseconds to the first output of streamed requests, or to the whole reply of others.
    pub fn latency(&self, streamed: bool) -> Option<Sampled> {
        let f = if streamed {
            self.first_token
        } else {
            self.reply
        };
        f.sampled(1.0)
    }

    /// Output tokens per 1000 seconds of streamed requests, or of the others.
    pub fn throughput(&self, streamed: bool) -> Option<Sampled> {
        let f = if streamed {
            self.stream_rate
        } else {
            self.reply_rate
        };
        f.sampled(1000.0)
    }

    pub fn output(&self) -> Option<Sampled> {
        self.output.sampled(1.0)
    }
}

fn millis(at: OffsetDateTime) -> i64 {
    i64::try_from(at.unix_timestamp_nanos() / 1_000_000).unwrap_or(i64::MAX)
}

/// A model's record as Valkey holds it: a sum and a weight for each figure, aged to `at`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Record {
    pairs: [[f64; 2]; FIGURES],
    at: f64,
}

impl Record {
    pub fn parse(stored: &str) -> Option<Record> {
        let mut parts = stored.split(' ');
        if parts.next()? != FORMAT {
            return None;
        }
        let numbers: Vec<f64> = parts
            .map(|p| p.parse::<f64>().ok().filter(|n| n.is_finite() && *n >= 0.0))
            .collect::<Option<_>>()?;
        let (&at, pairs) = numbers.split_last()?;
        let (pairs, []) = pairs.as_chunks::<2>() else {
            return None;
        };
        Some(Record {
            pairs: <[[f64; 2]; FIGURES]>::try_from(pairs).ok()?,
            at,
        })
    }

    #[allow(clippy::cast_precision_loss)]
    pub fn aged(&self, now: OffsetDateTime) -> Measured {
        let keep = (-(millis(now) as f64 - self.at).max(0.0) / WINDOW_MS).exp();
        let figure = |&[sum, weight]: &[f64; 2]| {
            if weight > 0.0 {
                Figure {
                    mean: sum / weight,
                    weight: weight * keep,
                }
            } else {
                Figure::default()
            }
        };
        let [first_token, reply, stream_rate, reply_rate, output] = &self.pairs;
        Measured {
            first_token: figure(first_token),
            reply: figure(reply),
            stream_rate: figure(stream_rate),
            reply_rate: figure(reply_rate),
            output: figure(output),
        }
    }
}

pub fn parse(stored: &str, now: OffsetDateTime) -> Option<Measured> {
    Record::parse(stored).map(|r| r.aged(now))
}

/// Reads measurements on their own, for the console; a request reads them with its cooldowns.
pub async fn read(valkey: &Valkey, keys: &[String]) -> Option<Vec<Option<String>>> {
    if keys.is_empty() {
        return Some(Vec::new());
    }
    let mut conn = valkey.conn();
    let read = tokio::time::timeout(
        VALKEY_DEADLINE,
        redis::cmd("MGET")
            .arg(keys)
            .query_async::<Vec<Option<String>>>(&mut conn),
    )
    .await;
    match read {
        Ok(Ok(values)) => Some(values),
        Ok(Err(e)) => {
            tracing::warn!(error = %e, "cannot read route measurements from Valkey");
            None
        }
        Err(_) => {
            tracing::warn!("reading route measurements from Valkey took too long");
            None
        }
    }
}

// Samples a gateway took since its last write, a sum and a weight for each figure, aged to `at`
// the way Valkey ages a record, so one write adds what writing each sample would have.
#[derive(Clone, Copy, Debug)]
struct Unwritten {
    pairs: [[f64; 2]; FIGURES],
    at: f64,
}

impl Unwritten {
    fn age_to(&mut self, now: f64) {
        if now > self.at {
            let keep = ((self.at - now) / WINDOW_MS).exp();
            for [sum, weight] in &mut self.pairs {
                *sum *= keep;
                *weight *= keep;
            }
            self.at = now;
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Read {
    record: Option<Record>,
    at: OffsetDateTime,
}

/// What one gateway holds of the measurements: the records it read in the last `REFRESH`,
/// which its requests share instead of reading them each, and the samples it hasn't written.
#[derive(Debug, Default)]
pub struct Measurements {
    read: Mutex<HashMap<String, Read>>,
    unwritten: Mutex<HashMap<String, Unwritten>>,
}

impl Measurements {
    /// The keys a request has to read: those this gateway read longer than `REFRESH` ago, or never.
    pub fn stale(&self, keys: &[String], now: OffsetDateTime) -> Vec<String> {
        let read = self.read.lock().unwrap_or_else(PoisonError::into_inner);
        keys.iter()
            .filter(|k| read.get(*k).is_none_or(|r| now - r.at >= REFRESH))
            .cloned()
            .collect()
    }

    /// Keeps what a request read for its `stale` keys, then gives the records of all its keys.
    /// Without an answer from Valkey the stale keys are forgotten, and a request whose keys
    /// aren't all fresh compares nothing, as when nothing can be read.
    #[allow(clippy::significant_drop_tightening)]
    pub fn records(
        &self,
        keys: &[String],
        stale: &[String],
        answer: Option<Vec<Option<String>>>,
        now: OffsetDateTime,
    ) -> Option<Vec<Option<Record>>> {
        let mut read = self.read.lock().unwrap_or_else(PoisonError::into_inner);
        match answer {
            Some(values) => {
                if read.len() + stale.len() > MOST_KEPT {
                    read.retain(|_, r| now - r.at < REFRESH);
                }
                for (key, value) in stale.iter().zip(values) {
                    if read.len() < MOST_KEPT || read.contains_key(key) {
                        let record = value.as_deref().and_then(Record::parse);
                        read.insert(key.clone(), Read { record, at: now });
                    }
                }
            }
            None => {
                for key in stale {
                    read.remove(key);
                }
            }
        }
        keys.iter()
            .map(|k| {
                read.get(k)
                    .filter(|r| now - r.at < REFRESH)
                    .map(|r| r.record)
            })
            .collect()
    }

    /// Keeps a sample of the model whose record is `key` for the next write.
    #[allow(clippy::cast_precision_loss)]
    pub fn add(&self, key: String, sample: Sample, now: OffsetDateTime) {
        let values = sample.values();
        if values.iter().all(|v| *v < 0.0) {
            return;
        }
        let now = millis(now) as f64;
        let mut unwritten = self
            .unwritten
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if unwritten.len() >= MOST_KEPT && !unwritten.contains_key(&key) {
            return;
        }
        let kept = unwritten.entry(key).or_insert(Unwritten {
            pairs: [[0.0; 2]; FIGURES],
            at: now,
        });
        kept.age_to(now);
        for ([sum, weight], v) in kept.pairs.iter_mut().zip(values) {
            if v >= 0.0 {
                *sum += v;
                *weight += 1.0;
            }
        }
    }

    /// Writes every sample kept since the last write, up to `WRITE_BATCH` models a call. A call
    /// that fails drops the samples it and the calls after it held: Valkey is likely unreachable,
    /// and a stopping gateway shouldn't wait out every call's deadline.
    pub async fn write(&self, valkey: &Valkey, now: OffsetDateTime) {
        let taken = std::mem::take(
            &mut *self
                .unwritten
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
        );
        if taken.is_empty() {
            return;
        }
        #[allow(clippy::cast_precision_loss)]
        let ms = millis(now) as f64;
        let models: Vec<(String, Unwritten)> = taken.into_iter().collect();
        let mut left = models.len();
        for batch in models.chunks(WRITE_BATCH) {
            let mut script = MERGE_SCRIPT.prepare_invoke();
            script
                .arg(millis(now))
                .arg(WINDOW_MS)
                .arg(KEPT_MS)
                .arg(FIGURES);
            for (key, unwritten) in batch {
                let mut unwritten = *unwritten;
                unwritten.age_to(ms);
                script.key(key);
                for [sum, weight] in unwritten.pairs {
                    script.arg(sum).arg(weight);
                }
            }
            let mut conn = valkey.bulk();
            match tokio::time::timeout(VALKEY_DEADLINE, script.invoke_async::<i64>(&mut conn)).await
            {
                Ok(Ok(_)) => left -= batch.len(),
                Ok(Err(e)) => {
                    tracing::warn!(error = %e, models = left, "cannot share route measurements through Valkey");
                    return;
                }
                Err(_) => {
                    tracing::warn!(
                        models = left,
                        "sharing route measurements through Valkey took too long"
                    );
                    return;
                }
            }
        }
    }
}

/// Writes the gateway's samples every `WRITE_EVERY`, and once more when it stops.
pub fn spawn_writer(state: AppState, stop: CancellationToken) {
    tokio::spawn(async move {
        loop {
            tokio::select! {
                () = stop.cancelled() => return,
                () = tokio::time::sleep(WRITE_EVERY) => {}
            }
            state
                .measurements
                .write(&state.valkey, state.clock.now())
                .await;
        }
    });
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ask {
    pub input: u64,
    pub cap: Option<u64>,
    pub streamed: bool,
}

struct Model {
    id: CatalogueModelId,
    // Where its measurements are kept, when the route compares by them.
    at: Option<String>,
    busy: Option<u64>,
}

/// The models a route's `best` steps may compare, with where their numbers are kept.
pub struct Compared {
    pub by: Vec<BestBy>,
    models: Vec<Model>,
}

impl Compared {
    /// None for a route without a `best` step, which reads nothing.
    pub fn of(valkey: &Valkey, org: Uuid, route: &Step, catalogue: &Catalogue) -> Option<Self> {
        let by = route.compares_by();
        if by.is_empty() {
            return None;
        }
        let reads = by.iter().any(|b| *b != BestBy::LeastBusy);
        let models = route
            .models_in_order()
            .into_iter()
            .map(|id| {
                let entry = catalogue.model(id);
                Model {
                    id,
                    at: entry
                        .filter(|_| reads)
                        .map(|e| key(valkey, org, &e.provider, e.called())),
                    busy: entry.map(|e| busy_key(org, &e.provider, e.called())),
                }
            })
            .collect();
        Some(Compared { by, models })
    }

    /// Whether a step compares by cost, the only comparison that reads the input's tokens.
    pub fn counts_input(&self) -> bool {
        self.by.contains(&BestBy::Cost)
    }

    pub fn models(&self) -> impl Iterator<Item = CatalogueModelId> + '_ {
        self.models.iter().map(|m| m.id)
    }

    pub fn keys(&self) -> Vec<String> {
        self.models.iter().filter_map(|m| m.at.clone()).collect()
    }

    // Each record once: a line and the model it points at share theirs.
    fn distinct(&self, measured: &[Measured]) -> Vec<Measured> {
        let mut seen = std::collections::HashSet::new();
        self.models
            .iter()
            .zip(measured)
            .filter(|(m, _)| m.at.as_deref().is_some_and(|k| seen.insert(k)))
            .map(|(_, x)| *x)
            .collect()
    }

    /// `read` holds a record for each of `keys()`, or nothing when Valkey gave no answer.
    #[allow(clippy::too_many_arguments)]
    pub fn scores(
        &self,
        state: &AppState,
        catalogue: &Catalogue,
        providers: &OrgProviders,
        ask: Ask,
        read: Option<&[Option<Record>]>,
        now: OffsetDateTime,
        usable: &dyn Fn(CatalogueModelId) -> bool,
    ) -> Scores {
        let wants = |by: BestBy| self.by.contains(&by);
        let mut values = read.map(|r| r.iter());
        let measured: Vec<Measured> = self
            .models
            .iter()
            .map(|m| {
                let stored = match (&m.at, values.as_mut()) {
                    (Some(_), Some(values)) => values.next().copied().flatten(),
                    _ => None,
                };
                stored.map(|r| r.aged(now)).unwrap_or_default()
            })
            .collect();
        let output =
            wants(BestBy::Cost).then(|| expected_output(&self.distinct(&measured), ask.cap));
        let mut scores = Scores {
            live: read.is_some(),
            ..Scores::default()
        };
        for (m, measured) in self.models.iter().zip(&measured) {
            if !usable(m.id) {
                scores.unusable.insert(m.id);
                continue;
            }
            let cost = output.and_then(|output| {
                catalogue
                    .model(m.id)
                    .and_then(|e| estimate(state, e, providers, ask.input, output))
            });
            scores.models.insert(
                m.id,
                Numbers {
                    cost,
                    latency: measured
                        .latency(ask.streamed)
                        .filter(|_| wants(BestBy::Latency)),
                    throughput: measured
                        .throughput(ask.streamed)
                        .filter(|_| wants(BestBy::Throughput)),
                    in_flight: m
                        .busy
                        .filter(|_| wants(BestBy::LeastBusy))
                        .map(|k| state.in_flight.busy(k)),
                },
            );
        }
        scores
    }
}

// The output a request will likely write, the same for every model compared: what the route's
// models wrote for recent requests, older ones counting less, but no more than the request's
// limit. Before any of them has answered, only the input counts.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
fn expected_output(measured: &[Measured], cap: Option<u64>) -> u64 {
    let (sum, weight) = measured
        .iter()
        .map(|m| m.output)
        .fold((0.0, 0.0), |(s, w), f| {
            (s + f.mean * f.weight, w + f.weight)
        });
    let usual = if weight > 0.0 {
        (sum / weight).round().clamp(0.0, u64::MAX as f64) as u64
    } else {
        0
    };
    cap.map_or(usual, |cap| usual.min(cap))
}

// In nano-dollars at the prices of the request's prompt size; none for a model that can't be
// compared: one without an input price, or without an output price while output counts.
fn estimate(
    state: &AppState,
    entry: &Entry,
    providers: &OrgProviders,
    input: u64,
    output: u64,
) -> Option<u64> {
    let eff = crate::services::catalogue::effective(state, entry, providers)?;
    let prices = kaeso_core::cost::prices_for_prompt(&eff.fields, input);
    prices.input_price?;
    if output > 0 {
        prices.output_price?;
    }
    let cost = kaeso_core::cost::cost(&Usage::new(input, output), &eff.fields);
    u64::try_from(kaeso_core::cost::nano_usd(cost)).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(stored: &[(f64, f64)], at: OffsetDateTime) -> String {
        let pairs: Vec<String> = stored.iter().map(|(s, w)| format!("{s} {w}")).collect();
        format!("2 {} {}", pairs.join(" "), millis(at))
    }

    #[test]
    fn stored_measurements_read_as_averages_and_their_samples_fade() {
        let at = OffsetDateTime::from_unix_timestamp(1_800_000_000).unwrap();
        let stored = record(
            &[
                (12_000.0, 30.0),
                (90_000.0, 10.0),
                (900.0, 20.0),
                (400.0, 10.0),
                (20_000.0, 40.0),
            ],
            at,
        );
        let m = parse(&stored, at).unwrap();
        let s = |value, samples| Some(Sampled { value, samples });
        assert_eq!(m.latency(true), s(400, 30));
        assert_eq!(m.latency(false), s(9_000, 10));
        assert_eq!(m.throughput(true), s(45_000, 20));
        assert_eq!(m.throughput(false), s(40_000, 10));
        assert_eq!(m.output(), s(500, 40));
        let later = parse(&stored, at + time::Duration::minutes(10)).unwrap();
        assert_eq!(later.latency(true), s(400, 11), "e^-1 of 30");
        assert_eq!(later.output().map(|o| o.samples), Some(15));
        let none = parse(&record(&[(0.0, 0.0); 5], at), at).unwrap();
        assert_eq!((none.latency(true), none.output()), (None, None));
        for unread in [
            "",
            "1 1 1 1 1 1",
            "2 a 1 1 1 1 1 1 1 1 1 0",
            "2 1 1 1 1",
            "2 -1 1 1 1 1 1 1 1 1 1 0",
        ] {
            assert_eq!(parse(unread, at), None, "{unread}");
        }
    }

    #[test]
    fn a_gateway_reads_a_record_again_only_after_the_refresh() {
        let at = OffsetDateTime::from_unix_timestamp(1_800_000_000).unwrap();
        let m = Measurements::default();
        let keys = vec!["fast".to_owned(), "new".to_owned()];
        assert_eq!(m.stale(&keys, at), keys, "never read");
        let stored = record(&[(300.0, 1.0); FIGURES], at);
        let read = m
            .records(&keys, &keys, Some(vec![Some(stored.clone()), None]), at)
            .unwrap();
        assert_eq!(read, vec![Record::parse(&stored), None]);

        let soon = at + REFRESH - time::Duration::milliseconds(1);
        assert!(m.stale(&keys, soon).is_empty());
        assert_eq!(
            m.records(&keys, &[], None, soon),
            Some(read),
            "a request that reads nothing keeps the shared records, whatever its cooldowns got"
        );

        let later = at + REFRESH;
        assert_eq!(m.stale(&keys, later), keys);
        assert_eq!(
            m.records(&keys, &keys, None, later),
            None,
            "no answer from Valkey: nothing to compare"
        );
        assert_eq!(m.stale(&keys, later), keys, "and nothing kept");
    }

    #[test]
    fn samples_kept_for_a_write_add_up_as_if_written_one_at_a_time() {
        let at = OffsetDateTime::from_unix_timestamp(1_800_000_000).unwrap();
        let m = Measurements::default();
        let whole = |ms: u64, output: u64| Sample {
            reply: Some(Duration::from_millis(ms)),
            output: Some(output),
            ..Sample::default()
        };
        m.add("model".to_owned(), whole(1000, 100), at);
        m.add(
            "model".to_owned(),
            whole(400, 300),
            at + time::Duration::minutes(10),
        );
        m.add("model".to_owned(), Sample::default(), at);
        let kept = m.unwritten.lock().unwrap();
        assert_eq!(kept.len(), 1, "a sample without numbers keeps nothing");
        let model = kept.get("model").unwrap();
        let fade = (-1.0f64).exp();
        let [streams, [reply, replies], _, _, [output, outputs]] = model.pairs;
        assert!((reply - (1000.0 * fade + 400.0)).abs() < 1e-6, "{reply}");
        assert!((replies - (fade + 1.0)).abs() < 1e-9, "{replies}");
        assert!((output - (100.0 * fade + 300.0)).abs() < 1e-6, "{output}");
        assert!((outputs - replies).abs() < 1e-9);
        assert!(
            streams.iter().all(|v| v.abs() < f64::EPSILON),
            "streams stay unmeasured"
        );
        #[allow(clippy::cast_precision_loss)]
        let ten = millis(at + time::Duration::minutes(10)) as f64;
        assert!((model.at - ten).abs() < 1.0);
    }

    #[test]
    fn only_a_comparison_by_cost_counts_the_input() {
        let compared = |by: &[BestBy]| Compared {
            by: by.to_vec(),
            models: Vec::new(),
        };
        assert!(compared(&[BestBy::Cost]).counts_input());
        assert!(compared(&[BestBy::Latency, BestBy::Cost]).counts_input());
        for by in [BestBy::Latency, BestBy::Throughput, BestBy::LeastBusy] {
            assert!(!compared(&[by]).counts_input(), "{by:?}");
        }
    }

    #[test]
    fn a_sample_times_the_attempt_that_answered() {
        let sent = Instant::now();
        let at = |ms: u64| sent + Duration::from_millis(ms);
        let usage = Usage::new(1000, 200);
        let streamed = Sample::of(
            true,
            Timing {
                sent,
                first_output: Some(at(300)),
                replied: None,
                ended: at(2_300),
            },
            Some(&usage),
        );
        assert_eq!(streamed.first_token, Some(Duration::from_millis(300)));
        assert_eq!(streamed.stream_rate, Some(100.0), "200 tokens in 2 seconds");
        assert_eq!((streamed.reply, streamed.reply_rate), (None, None));
        assert_eq!(streamed.output, Some(200));
        let whole = Sample::of(
            false,
            Timing {
                sent,
                first_output: None,
                replied: Some(at(4_000)),
                ended: at(4_100),
            },
            Some(&usage),
        );
        assert_eq!(whole.reply, Some(Duration::from_millis(4_000)));
        assert_eq!(whole.reply_rate, Some(50.0));
        assert_eq!(whole.first_token, None);
        let estimated = Sample::of(
            true,
            Timing {
                sent,
                first_output: Some(at(300)),
                replied: None,
                ended: at(900),
            },
            None,
        );
        assert_eq!(estimated.stream_rate, None);
        assert_eq!(estimated.output, None);
        assert_eq!(estimated.first_token, Some(Duration::from_millis(300)));
    }

    #[test]
    fn the_expected_output_is_what_the_models_wrote_lately_within_the_limit() {
        let at = OffsetDateTime::from_unix_timestamp(1_800_000_000).unwrap();
        let wrote = |output: f64, weight: f64| {
            let none = (0.0, 0.0);
            parse(
                &record(&[none, none, none, none, (output * weight, weight)], at),
                at,
            )
            .unwrap()
        };
        let measured = [wrote(300.0, 30.0), wrote(900.0, 10.0), Measured::default()];
        assert_eq!(expected_output(&measured, None), 450);
        assert_eq!(expected_output(&measured, Some(100)), 100);
        assert_eq!(expected_output(&[Measured::default()], Some(4000)), 0);

        let model = |n: u128, at: &str| Model {
            id: CatalogueModelId::from_uuid(Uuid::from_u128(n)),
            at: Some(at.to_owned()),
            busy: None,
        };
        let compared = Compared {
            by: vec![BestBy::Cost],
            models: vec![
                model(1, "line and target"),
                model(2, "line and target"),
                model(3, "other"),
            ],
        };
        let shared = wrote(900.0, 10.0);
        let distinct = compared.distinct(&[shared, shared, wrote(100.0, 10.0)]);
        assert_eq!(
            expected_output(&distinct, None),
            500,
            "a record two entries share counts once"
        );
    }
}
