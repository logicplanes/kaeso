use std::collections::BTreeMap;
use std::sync::LazyLock;
use std::time::Duration;

use kaeso_core::catalogue::resolve::Catalogue;
use kaeso_core::catalogue::route::{BestBy, Numbers, Sampled, Scores, Step};
use kaeso_core::id::CatalogueModelId;
use kaeso_core::providers::OrgProviders;
use kaeso_kpp::Usage;
use kaeso_store::valkey::Valkey;
use redis::Script;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::state::AppState;

// A sample counts with e^(-age / WINDOW): the samples of about the last five minutes make up
// the average, and a model's weight is about how many requests it answered in that time.
const WINDOW_MS: f64 = 300_000.0;
// After an hour without a sample a weight is below 0.001 of what it was; the key can go.
const KEPT_MS: u64 = 3_600_000;
const VALKEY_DEADLINE: Duration = Duration::from_millis(500);

// KEYS[1] the model's measurements; ARGV: now in ms, the window in ms, how long to keep the
// key in ms, the time to first token in ms or -1, the output tokens per second or -1.
const RECORD: &str = r"
local now, window = tonumber(ARGV[1]), tonumber(ARGV[2])
local ls, lw, ts, tw, at = 0, 0, 0, 0, now
local stored = redis.call('GET', KEYS[1])
if stored then
  local a, b, c, d, e = string.match(stored, '^1 (%S+) (%S+) (%S+) (%S+) (%S+)$')
  if e then
    ls, lw, ts, tw, at = tonumber(a), tonumber(b), tonumber(c), tonumber(d), tonumber(e)
  end
end
if now > at then
  local keep = math.exp((at - now) / window)
  ls, lw, ts, tw = ls * keep, lw * keep, ts * keep, tw * keep
  at = now
end
local latency, throughput = tonumber(ARGV[4]), tonumber(ARGV[5])
if latency >= 0 then
  ls, lw = ls + latency, lw + 1
end
if throughput >= 0 then
  ts, tw = ts + throughput, tw + 1
end
redis.call('SET', KEYS[1], string.format('1 %.3f %.4f %.3f %.4f %.0f', ls, lw, ts, tw, at), 'PX', ARGV[3])
return 1
";

static RECORD_SCRIPT: LazyLock<Script> = LazyLock::new(|| Script::new(RECORD));

/// What a finished request adds to its model's measurements.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub org: Uuid,
    pub model: Uuid,
    /// Time to first token.
    pub latency: Option<Duration>,
    /// Output tokens per second.
    pub throughput: Option<f64>,
}

/// A model's measurements as Valkey holds them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Measured {
    pub latency: Option<Sampled>,
    pub throughput: Option<Sampled>,
}

// The provider's id stands for the organization's account at it: an organization has one
// set of credentials for each provider, and a custom provider's id is its own.
pub fn key(valkey: &Valkey, org: Uuid, provider: &str, model: Uuid) -> String {
    valkey.key(&format!("measured:{org}:{provider}:{model}"))
}

fn millis(at: OffsetDateTime) -> i64 {
    i64::try_from(at.unix_timestamp_nanos() / 1_000_000).unwrap_or(i64::MAX)
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
pub fn parse(stored: &str, now: OffsetDateTime) -> Option<Measured> {
    let mut parts = stored.split(' ');
    if parts.next()? != "1" {
        return None;
    }
    let mut number = || parts.next()?.parse::<f64>().ok().filter(|n| n.is_finite());
    let (ls, lw, ts, tw, at) = (number()?, number()?, number()?, number()?, number()?);
    let age = (millis(now) as f64 - at).max(0.0);
    let keep = (-age / WINDOW_MS).exp();
    let sampled = |sum: f64, weight: f64| {
        (weight > 0.0 && sum >= 0.0).then(|| Sampled {
            value: (sum / weight).round().min(u64::MAX as f64) as u64,
            samples: (weight * keep).round().min(f64::from(u32::MAX)) as u32,
        })
    };
    Some(Measured {
        latency: sampled(ls, lw),
        throughput: sampled(ts, tw),
    })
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

pub async fn record(valkey: &Valkey, provider: &str, sample: Sample, now: OffsetDateTime) {
    if sample.latency.is_none() && sample.throughput.is_none() {
        return;
    }
    let latency = sample.latency.map_or(-1.0, |d| d.as_secs_f64() * 1000.0);
    let throughput = sample
        .throughput
        .filter(|t| t.is_finite() && *t >= 0.0)
        .map_or(-1.0, |t| t * 1000.0);
    let mut conn = valkey.conn();
    let mut script = RECORD_SCRIPT.key(key(valkey, sample.org, provider, sample.model));
    script
        .arg(millis(now))
        .arg(WINDOW_MS)
        .arg(KEPT_MS)
        .arg(latency)
        .arg(throughput);
    match tokio::time::timeout(VALKEY_DEADLINE, script.invoke_async::<i64>(&mut conn)).await {
        Ok(Ok(_)) => {}
        Ok(Err(e)) => {
            tracing::warn!(error = %e, "cannot share a route measurement through Valkey");
        }
        Err(_) => tracing::warn!("sharing a route measurement through Valkey took too long"),
    }
}

/// The models a route's `best` steps may compare, with where their measurements are kept.
pub struct Compared {
    pub by: Vec<BestBy>,
    models: Vec<(CatalogueModelId, Option<String>)>,
}

impl Compared {
    /// None for a route without a `best` step, which reads nothing.
    pub fn of(valkey: &Valkey, org: Uuid, route: &Step, catalogue: &Catalogue) -> Option<Self> {
        let by = route.compares_by();
        if by.is_empty() {
            return None;
        }
        let sampled = by
            .iter()
            .any(|b| matches!(b, BestBy::Latency | BestBy::Throughput));
        let models = route
            .models_in_order()
            .into_iter()
            .map(|id| {
                let at = catalogue
                    .model(id)
                    .filter(|_| sampled)
                    .map(|e| key(valkey, org, &e.provider, e.id));
                (id, at)
            })
            .collect();
        Some(Compared { by, models })
    }

    pub fn models(&self) -> impl Iterator<Item = CatalogueModelId> + '_ {
        self.models.iter().map(|(id, _)| *id)
    }

    pub fn keys(&self) -> Vec<String> {
        self.models.iter().filter_map(|(_, k)| k.clone()).collect()
    }

    /// `read` holds a value for each of `keys()`, or nothing when Valkey gave no answer.
    pub fn scores(
        &self,
        state: &AppState,
        catalogue: &Catalogue,
        providers: &OrgProviders,
        tokens: Tokens,
        read: Option<&[Option<String>]>,
        now: OffsetDateTime,
    ) -> Scores {
        let wants = |by: BestBy| self.by.contains(&by);
        let mut values = read.map(|r| r.iter());
        let mut models = BTreeMap::new();
        for (id, at) in &self.models {
            let stored = match (at, values.as_mut()) {
                (Some(_), Some(values)) => values.next().and_then(Option::as_deref),
                _ => None,
            };
            let measured = stored.and_then(|s| parse(s, now)).unwrap_or_default();
            let cost = if wants(BestBy::Cost) {
                catalogue
                    .model(*id)
                    .and_then(|e| estimate(state, e, providers, tokens))
            } else {
                None
            };
            let in_flight = wants(BestBy::LeastBusy).then(|| state.in_flight.busy(id.uuid()));
            models.insert(
                *id,
                Numbers {
                    cost,
                    latency: measured.latency.filter(|_| wants(BestBy::Latency)),
                    throughput: measured.throughput.filter(|_| wants(BestBy::Throughput)),
                    in_flight,
                },
            );
        }
        Scores {
            live: read.is_some(),
            models,
        }
    }
}

/// What a request's cost is estimated from before it is sent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tokens {
    pub input: u64,
    /// The request's output limit; none counts no output.
    pub output: Option<u64>,
}

// In nano-dollars; none for a model without an input price, which can't be compared.
fn estimate(
    state: &AppState,
    entry: &kaeso_core::catalogue::Entry,
    providers: &OrgProviders,
    tokens: Tokens,
) -> Option<u64> {
    let eff = crate::services::catalogue::effective(state, entry, providers)?;
    eff.fields.input_price?;
    let usage = Usage::new(tokens.input, tokens.output.unwrap_or(0));
    let cost = kaeso_core::cost::cost(&usage, &eff.fields);
    u64::try_from(kaeso_core::cost::nano_usd(cost)).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_measurements_read_as_averages_and_their_samples_fade() {
        let at = OffsetDateTime::from_unix_timestamp(1_800_000_000).unwrap();
        let stored = format!("1 12000.000 30.0000 900000.000 20.0000 {}", millis(at));
        assert_eq!(
            parse(&stored, at),
            Some(Measured {
                latency: Some(Sampled {
                    value: 400,
                    samples: 30
                }),
                throughput: Some(Sampled {
                    value: 45_000,
                    samples: 20
                }),
            })
        );
        let later = parse(&stored, at + time::Duration::minutes(5)).unwrap();
        assert_eq!(
            later.latency,
            Some(Sampled {
                value: 400,
                samples: 11
            })
        );
        assert_eq!(later.throughput.map(|t| t.samples), Some(7));
        assert_eq!(
            parse("1 0.000 0.0000 0.000 0.0000 0", at),
            Some(Measured::default())
        );
        for unread in ["", "2 1 1 1 1 1", "1 a 1 1 1 1", "1 1 1 1"] {
            assert_eq!(parse(unread, at), None, "{unread}");
        }
    }
}
