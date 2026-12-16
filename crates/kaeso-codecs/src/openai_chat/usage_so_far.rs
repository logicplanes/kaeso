use kaeso_kpp::{KppError, Origin, RawJson, Usage};
use serde_json::{Map, Number, Value};

use super::profile::CacheCounts;
use super::response::decode_usage;

// The models `ReplyProfile::incremental_usage` names count each chunk's own tokens; those counts
// add up here, so the rest of Kaeso reads them as the cumulative counts of every other model.
pub(crate) struct UsageSoFar {
    prefixes: &'static [&'static str],
    cache: CacheCounts,
    incremental: Option<bool>,
    sum: Option<Usage>,
}

impl UsageSoFar {
    pub(crate) fn new(prefixes: &'static [&'static str], cache: CacheCounts) -> Self {
        UsageSoFar {
            prefixes,
            cache,
            incremental: None,
            sum: None,
        }
    }

    // The usage after a chunk's `usage`, and its JSON when that isn't what the chunk says. The
    // stream's first model decides how its counts are read; until one is named, the sum waits.
    pub(crate) fn read(
        &mut self,
        raw: &RawJson,
        model: &str,
        finished: bool,
        origin: &Origin,
    ) -> Result<(Usage, Option<RawJson>), KppError> {
        let usage = decode_usage(raw, self.cache, model, origin)?;
        if self.incremental.is_none() && !model.is_empty() {
            self.incremental = Some(self.prefixes.iter().any(|p| model.starts_with(p)));
        }
        if self.prefixes.is_empty() || self.incremental == Some(false) {
            let whole = self
                .cache
                .beside(model)
                .then(|| whole_prompt(raw, &usage))
                .flatten();
            return Ok((usage, whole));
        }
        let read = match self.sum.take() {
            // Only the total, after the finish, holds every count at least as high as the sum:
            // before it, a count of a chunk's own tokens may cover a sum without prompt tokens.
            Some(sum) if !(finished && covers(&usage, &sum)) => {
                let earlier = sum.raw.map(|r| r.value).unwrap_or(Value::Null);
                let added = add(&earlier, &raw.to_value().unwrap_or(Value::Null), false);
                let summed = RawJson::try_from(&added).map_err(|e| {
                    KppError::provider(format!(
                        "Kaeso could not add up the provider's streamed usage: {e}."
                    ))
                })?;
                (
                    decode_usage(&summed, self.cache, model, origin)?,
                    Some(summed),
                )
            }
            _ => (usage.clone(), None),
        };
        self.sum = Some(read.0.clone());
        Ok(if self.incremental == Some(true) {
            read
        } else {
            (usage, None)
        })
    }
}

// A usage whose `prompt_tokens` leaves the cache out, as the profile says, written the way every
// other Chat usage counts it: the whole prompt, with the cache in `prompt_tokens_details`.
fn whole_prompt(raw: &RawJson, usage: &Usage) -> Option<RawJson> {
    let mut value = raw.to_value().ok()?;
    let fields = value.as_object_mut()?;
    let prompt = usage.total_input_tokens();
    let completion = fields
        .get("completion_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    fields.insert("prompt_tokens".to_owned(), Value::from(prompt));
    fields.insert(
        "total_tokens".to_owned(),
        Value::from(prompt.saturating_add(completion)),
    );
    let details = fields
        .entry("prompt_tokens_details")
        .or_insert_with(|| Value::Object(Map::new()));
    let details = details.as_object_mut()?;
    details.insert(
        "cached_tokens".to_owned(),
        Value::from(usage.cache_read_tokens),
    );
    if usage.cache_write_tokens > 0 {
        details.insert(
            "cache_write_tokens".to_owned(),
            Value::from(usage.cache_write_tokens),
        );
    }
    RawJson::try_from(&value).ok()
}

fn covers(usage: &Usage, sum: &Usage) -> bool {
    usage.total_input_tokens() >= sum.total_input_tokens()
        && usage.output_tokens >= sum.output_tokens
}

// Token counts add up, and so does Workers AI's `neurons`, whose recorded counts add up to the
// total's; any other value is the newest one.
fn counts(key: &str) -> bool {
    key.ends_with("_tokens") || key == "neurons"
}

fn add(earlier: &Value, more: &Value, count: bool) -> Value {
    match (earlier, more) {
        (Value::Object(a), Value::Object(b)) => {
            let mut out: Map<String, Value> = a.clone();
            for (key, value) in b {
                let next = match out.get(key) {
                    Some(seen) => add(seen, value, counts(key)),
                    None => value.clone(),
                };
                out.insert(key.clone(), next);
            }
            Value::Object(out)
        }
        (Value::Number(a), Value::Number(b)) if count => Value::Number(add_numbers(a, b)),
        (seen, Value::Null) => seen.clone(),
        (_, newer) => newer.clone(),
    }
}

fn add_numbers(a: &Number, b: &Number) -> Number {
    if let (Some(a), Some(b)) = (a.as_u64(), b.as_u64()) {
        return Number::from(a.saturating_add(b));
    }
    if let (Some(a), Some(b)) = (a.as_i64(), b.as_i64()) {
        return Number::from(a.saturating_add(b));
    }
    a.as_f64()
        .zip(b.as_f64())
        .and_then(|(a, b)| Number::from_f64(a + b))
        .unwrap_or_else(|| b.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use kaeso_kpp::DialectId;
    use serde_json::json;

    fn raw(value: Value) -> RawJson {
        RawJson::try_from(&value).unwrap()
    }

    fn counted(u: &Usage) -> (u64, u64, u64) {
        (u.total_input_tokens(), u.output_tokens, u.cache_read_tokens)
    }

    const WORKERS_AI: &str = "@cf/deepseek-ai/deepseek-v4.1-flash-1017";

    #[test]
    fn models_the_profile_doesnt_name_are_read_as_counting_everything_so_far() {
        for (prefixes, model) in [(&[][..], WORKERS_AI), (&["@cf/"][..], "openai/gpt-6-luna")] {
            let mut so_far = UsageSoFar::new(prefixes, CacheCounts::Details);
            let origin = Origin::from(DialectId::OpenAiChat);
            for (n, finished) in [(1, false), (2, false), (2, true), (3, true)] {
                let sent =
                    json!({"prompt_tokens": 5, "completion_tokens": n, "total_tokens": 5 + n});
                let (usage, summed) = so_far.read(&raw(sent), model, finished, &origin).unwrap();
                assert_eq!(counted(&usage), (5, n, 0), "{model}");
                assert!(summed.is_none(), "{model}");
            }
        }
    }

    #[test]
    fn increments_add_up_and_the_total_after_the_finish_takes_their_place() {
        let mut so_far = UsageSoFar::new(&["@cf/"], CacheCounts::Details);
        let origin = Origin::from(DialectId::OpenAiChat);
        let chunk = |p: u64, c: u64, cached: u64, neurons: f64| {
            raw(json!({
                "prompt_tokens": p,
                "completion_tokens": c,
                "total_tokens": p + c,
                "prompt_tokens_details": {"cached_tokens": cached},
                "neurons": neurons,
                "unit": "token",
            }))
        };
        let steps = [
            (chunk(13, 0, 4, 0.5), false, (13, 0, 4)),
            (chunk(0, 2, 0, 0.25), false, (13, 2, 4)),
            (chunk(0, 3, 0, 0.25), true, (13, 5, 4)),
            (chunk(0, 0, 0, 0.0), true, (13, 5, 4)),
        ];
        for (sent, finished, expected) in steps {
            let (usage, summed) = so_far.read(&sent, WORKERS_AI, finished, &origin).unwrap();
            assert_eq!(counted(&usage), expected);
            let summed = summed.map(|s| s.to_value().unwrap());
            if let Some(s) = &summed {
                assert_eq!(s["total_tokens"], expected.0 + expected.1, "{s}");
                assert_eq!(s["unit"], "token", "{s}");
                assert_eq!(usage.raw.as_ref().unwrap().value, *s);
            }
        }
        let (usage, summed) = so_far
            .read(&chunk(13, 5, 4, 1.0), WORKERS_AI, true, &origin)
            .unwrap();
        assert_eq!(counted(&usage), (13, 5, 4));
        assert!(summed.is_none(), "the provider's own total goes as sent");
        assert_eq!(usage.raw.unwrap().value["neurons"], 1.0);
    }

    #[test]
    fn counts_before_the_stream_names_its_model_wait_for_it() {
        let origin = Origin::from(DialectId::OpenAiChat);
        let sent = |p: u64, c: u64| raw(json!({"prompt_tokens": p, "completion_tokens": c}));
        for (model, expected) in [
            (WORKERS_AI, [(13, 0), (13, 1), (13, 3)]),
            ("openai/gpt-6-luna", [(13, 0), (0, 1), (0, 2)]),
        ] {
            let mut so_far = UsageSoFar::new(&["@cf/"], CacheCounts::Details);
            let mut seen = Vec::new();
            for (named, p, c) in [("", 13, 0), (model, 0, 1), (model, 0, 2)] {
                let (usage, _) = so_far.read(&sent(p, c), named, false, &origin).unwrap();
                seen.push((usage.total_input_tokens(), usage.output_tokens));
            }
            assert_eq!(seen, expected, "{model}");
        }
    }

    #[test]
    fn increments_add_up_before_the_finish_even_when_one_covers_the_sum() {
        let mut so_far = UsageSoFar::new(&["@cf/"], CacheCounts::Details);
        let origin = Origin::from(DialectId::OpenAiChat);
        let sent = |c: u64| raw(json!({"prompt_tokens": 0, "completion_tokens": c}));
        let mut seen = Vec::new();
        for c in [1, 2, 2] {
            let (usage, _) = so_far.read(&sent(c), WORKERS_AI, false, &origin).unwrap();
            seen.push(usage.output_tokens);
        }
        assert_eq!(seen, [1, 3, 5]);
        let (usage, _) = so_far.read(&sent(5), WORKERS_AI, true, &origin).unwrap();
        assert_eq!(usage.output_tokens, 5, "the total after the finish");
    }

    #[test]
    fn only_counts_add_up_and_other_values_follow_the_newest() {
        assert_eq!(
            add(
                &json!({"prompt_tokens": 1, "neurons": 0.5, "ratio": 0.5, "created": 7,
                    "unit": "x", "list": [1], "seconds": 3, "details": {"audio_tokens": 1}}),
                &json!({"prompt_tokens": 2, "neurons": 0.25, "ratio": 0.25, "created": 9,
                    "unit": "y", "list": [2], "seconds": null, "extra": 4,
                    "details": {"audio_tokens": 2}}),
                false,
            ),
            json!({"prompt_tokens": 3, "neurons": 0.75, "ratio": 0.25, "created": 9,
                "unit": "y", "list": [2], "seconds": 3, "extra": 4,
                "details": {"audio_tokens": 3}})
        );
        assert_eq!(
            add(&json!(u64::MAX), &json!(1), true),
            json!(u64::MAX),
            "counts stop at the largest number"
        );
        assert_eq!(add(&json!(-2), &json!(-3), true), json!(-5));
        assert_eq!(add(&json!(1), &json!(-1.5), true), json!(-0.5));
    }

    #[test]
    fn an_unreadable_count_is_refused_like_any_other_usage() {
        let mut so_far = UsageSoFar::new(&["@cf/"], CacheCounts::Details);
        let origin = Origin::from(DialectId::OpenAiChat);
        so_far
            .read(
                &raw(json!({"prompt_tokens": 1})),
                WORKERS_AI,
                false,
                &origin,
            )
            .unwrap();
        assert!(
            so_far
                .read(
                    &raw(json!({"prompt_tokens": "many"})),
                    WORKERS_AI,
                    false,
                    &origin
                )
                .is_err()
        );
    }
}
