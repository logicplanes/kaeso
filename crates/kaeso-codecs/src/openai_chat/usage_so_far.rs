use kaeso_kpp::{KppError, Origin, RawJson, Usage};
use serde_json::{Map, Number, Value};

use super::response::decode_usage;

// What a stream has used so far, from the `usage` its chunks carry. Most providers count
// everything so far on every chunk; one with `ReplyProfile::incremental_usage` counts each
// chunk's own tokens, and those counts add up here, so the rest of Kaeso reads them as the
// others. Such a provider ends with its total in a chunk after the finish.
pub(crate) struct UsageSoFar {
    incremental: bool,
    sum: Option<Usage>,
}

impl UsageSoFar {
    pub(crate) fn new(incremental: bool) -> Self {
        UsageSoFar {
            incremental,
            sum: None,
        }
    }

    // The usage after a chunk's `usage`, and its JSON when that isn't what the chunk says.
    pub(crate) fn read(
        &mut self,
        raw: &RawJson,
        origin: &Origin,
    ) -> Result<(Usage, Option<RawJson>), KppError> {
        let usage = decode_usage(raw, origin)?;
        if !self.incremental {
            return Ok((usage, None));
        }
        let read = match self.sum.take() {
            // A count at least as high as the sum in every token is everything so far: the
            // provider's total, or a model behind the gateway that counts cumulatively. One of a
            // chunk's own tokens lacks the prompt tokens the first chunk counted.
            Some(sum) if !covers(&usage, &sum) => {
                let earlier = sum.raw.map(|r| r.value).unwrap_or(Value::Null);
                let added = add(&earlier, &raw.to_value().unwrap_or(Value::Null), false);
                let summed = RawJson::try_from(&added).map_err(|e| {
                    KppError::provider(format!(
                        "Kaeso could not add up the provider's streamed usage: {e}."
                    ))
                })?;
                (decode_usage(&summed, origin)?, Some(summed))
            }
            _ => (usage, None),
        };
        self.sum = Some(read.0.clone());
        Ok(read)
    }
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

    #[test]
    fn cumulative_usage_is_read_as_sent() {
        for incremental in [false, true] {
            let mut so_far = UsageSoFar::new(incremental);
            let origin = Origin::from(DialectId::OpenAiChat);
            for n in [1, 2, 2, 3] {
                let sent =
                    json!({"prompt_tokens": 5, "completion_tokens": n, "total_tokens": 5 + n});
                let (usage, summed) = so_far.read(&raw(sent), &origin).unwrap();
                assert_eq!(counted(&usage), (5, n, 0), "incremental {incremental}");
                assert!(
                    summed.is_none(),
                    "a count of everything so far goes as sent"
                );
            }
        }
    }

    #[test]
    fn increments_add_up_and_the_total_takes_their_place() {
        let mut so_far = UsageSoFar::new(true);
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
            (chunk(13, 0, 4, 0.5), (13, 0, 4)),
            (chunk(0, 2, 0, 0.25), (13, 2, 4)),
            (chunk(0, 3, 0, 0.25), (13, 5, 4)),
            (chunk(0, 0, 0, 0.0), (13, 5, 4)),
        ];
        for (sent, expected) in steps {
            let (usage, summed) = so_far.read(&sent, &origin).unwrap();
            assert_eq!(counted(&usage), expected);
            let summed = summed.map(|s| s.to_value().unwrap());
            if let Some(s) = &summed {
                assert_eq!(s["total_tokens"], expected.0 + expected.1, "{s}");
                assert_eq!(s["unit"], "token", "{s}");
                assert_eq!(usage.raw.as_ref().unwrap().value, *s);
            }
        }
        let (usage, summed) = so_far.read(&chunk(13, 5, 4, 1.0), &origin).unwrap();
        assert_eq!(counted(&usage), (13, 5, 4));
        assert!(summed.is_none(), "the provider's own total goes as sent");
        assert_eq!(usage.raw.unwrap().value["neurons"], 1.0);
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
        let mut so_far = UsageSoFar::new(true);
        let origin = Origin::from(DialectId::OpenAiChat);
        so_far
            .read(&raw(json!({"prompt_tokens": 1})), &origin)
            .unwrap();
        assert!(
            so_far
                .read(&raw(json!({"prompt_tokens": "many"})), &origin)
                .is_err()
        );
    }
}
