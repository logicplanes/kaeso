use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const SCORERS_MAX: usize = 16;
pub const PATTERN_MAX: usize = 1_000;
pub const RUBRIC_MAX: usize = 4_000;
pub const SCHEMA_BYTES_MAX: usize = 64 * 1024;

/// How a reply is scored. Each scorer gives a score from 0 to 1, and passes at its threshold.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Scorer {
    /// 1 when the reply is what the item expects: the same text, trimmed, or the same JSON.
    ExactMatch {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        threshold: Option<f64>,
    },
    /// 1 when the reply holds the item's expected text, or `text` when given; case counts.
    Contains {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        text: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        threshold: Option<f64>,
    },
    /// 1 when the pattern matches somewhere in the reply.
    Regex {
        pattern: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        threshold: Option<f64>,
    },
    /// 1 when the reply is JSON.
    ValidJson {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        threshold: Option<f64>,
    },
    /// 1 when the reply is JSON that the schema accepts.
    JsonSchema {
        schema: Value,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        threshold: Option<f64>,
    },
    /// A model reads the rubric, the request, what the item expects and the reply, and gives a
    /// score from 0 to 1 with a reason.
    Judge {
        model: String,
        rubric: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        threshold: Option<f64>,
    },
}

/// The scorers of a run as people see them, without the settings a newer release stored. A run
/// isn't scored by them: a setting left out could change its scores. None when one is of a kind
/// this release doesn't know, since scores name their scorer by its place.
pub fn stored(scorers: &Value) -> Vec<Scorer> {
    let items = scorers.as_array().into_iter().flatten();
    items
        .map(|s| known(s.clone()))
        .collect::<Option<_>>()
        .unwrap_or_default()
}

// Its settings are its own fields, so one that isn't known can only be one of them.
fn known(mut scorer: Value) -> Option<Scorer> {
    loop {
        let refused = match serde_json::from_value(scorer.clone()) {
            Ok(s) => return Some(s),
            Err(e) => e.to_string(),
        };
        let name = refused.strip_prefix("unknown field `")?.split('`').next()?;
        scorer.as_object_mut()?.remove(name)?;
    }
}

/// Why a scorer can't be used, with the field it concerns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BadScorer {
    pub field: &'static str,
    pub message: &'static str,
}

impl Scorer {
    pub fn name(&self) -> &'static str {
        match self {
            Scorer::ExactMatch { .. } => "exact_match",
            Scorer::Contains { .. } => "contains",
            Scorer::Regex { .. } => "regex",
            Scorer::ValidJson { .. } => "valid_json",
            Scorer::JsonSchema { .. } => "json_schema",
            Scorer::Judge { .. } => "judge",
        }
    }

    pub fn threshold(&self) -> f64 {
        let (set, default) = match self {
            Scorer::Judge { threshold, .. } => (threshold, 0.5),
            Scorer::ExactMatch { threshold }
            | Scorer::Contains { threshold, .. }
            | Scorer::Regex { threshold, .. }
            | Scorer::ValidJson { threshold }
            | Scorer::JsonSchema { threshold, .. } => (threshold, 1.0),
        };
        set.unwrap_or(default)
    }

    /// Checks a scorer before a run stores it.
    pub fn check(&self) -> Result<(), BadScorer> {
        let bad = |field, message| Err(BadScorer { field, message });
        if !(0.0..=1.0).contains(&self.threshold()) {
            return bad("threshold", "A threshold is a number from 0 to 1.");
        }
        match self {
            Scorer::Contains { text: Some(t), .. } if t.is_empty() || t.len() > PATTERN_MAX => {
                bad("text", "`text` holds 1 to 1,000 characters.")
            }
            Scorer::Regex { pattern, .. } => {
                if pattern.is_empty() || pattern.len() > PATTERN_MAX {
                    return bad("pattern", "A pattern holds 1 to 1,000 characters.");
                }
                regex_of(pattern).map(|_| ()).ok_or(BadScorer {
                    field: "pattern",
                    message: "Kaeso can't read this pattern as a regular expression.",
                })
            }
            Scorer::JsonSchema { schema, .. } => {
                if serde_json::to_vec(schema).map_or(usize::MAX, |v| v.len()) > SCHEMA_BYTES_MAX {
                    return bad("schema", "A schema holds at most 64 KiB.");
                }
                jsonschema::validator_for(schema)
                    .map(|_| ())
                    .map_err(|_| BadScorer {
                        field: "schema",
                        message: "Kaeso can't read this as a JSON Schema; references to other documents aren't followed.",
                    })
            }
            Scorer::Judge { model, rubric, .. } => {
                if model.trim().is_empty() || model.len() > 200 {
                    return bad("model", "Name the model that judges, up to 200 characters.");
                }
                if rubric.trim().is_empty() || rubric.chars().count() > RUBRIC_MAX {
                    return bad("rubric", "A rubric holds 1 to 4,000 characters.");
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

fn regex_of(pattern: &str) -> Option<regex::Regex> {
    regex::RegexBuilder::new(pattern)
        .size_limit(1 << 20)
        .build()
        .ok()
}

/// One scorer's verdict on one reply.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Score {
    pub scorer: usize,
    pub name: String,
    /// From 0 to 1; `None` when the scorer couldn't score, such as without an expected reply.
    pub score: Option<f64>,
    pub passed: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

impl Score {
    pub fn of(scorer: usize, s: &Scorer, score: f64, reason: Option<String>) -> Score {
        let score = score.clamp(0.0, 1.0);
        Score {
            scorer,
            name: s.name().to_owned(),
            score: Some(score),
            passed: Some(score >= s.threshold()),
            reason,
        }
    }

    pub fn none(scorer: usize, s: &Scorer, reason: &str) -> Score {
        Score {
            scorer,
            name: s.name().to_owned(),
            score: None,
            passed: None,
            reason: Some(reason.to_owned()),
        }
    }
}

pub const NOTHING_EXPECTED: &str = "The item expects nothing to compare with.";

/// The reply read as JSON: as written, or inside one Markdown code fence, as models often answer.
pub fn reply_json(reply: &str) -> Option<Value> {
    let text = reply.trim();
    if let Ok(v) = serde_json::from_str(text) {
        return Some(v);
    }
    let inner = text.strip_prefix("```")?.strip_suffix("```")?;
    let inner = inner.split_once('\n').map_or(inner, |(first, rest)| {
        if first.trim().chars().all(|c| c.is_ascii_alphanumeric()) {
            rest
        } else {
            inner
        }
    });
    serde_json::from_str(inner.trim()).ok()
}

fn expected_text(expected: &Value) -> String {
    match expected {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// Scores a reply with every scorer that needs no model; a judge gets `None` here.
pub fn score(index: usize, s: &Scorer, reply: &str, expected: Option<&Value>) -> Option<Score> {
    let yes = |b: bool| if b { 1.0 } else { 0.0 };
    Some(match s {
        Scorer::ExactMatch { .. } => match expected {
            None => Score::none(index, s, NOTHING_EXPECTED),
            Some(Value::String(e)) => Score::of(index, s, yes(reply.trim() == e.trim()), None),
            Some(e) => Score::of(index, s, yes(reply_json(reply).as_ref() == Some(e)), None),
        },
        Scorer::Contains { text, .. } => match (text, expected) {
            (Some(t), _) => Score::of(index, s, yes(reply.contains(t.as_str())), None),
            (None, Some(e)) => Score::of(index, s, yes(reply.contains(&expected_text(e))), None),
            (None, None) => Score::none(index, s, NOTHING_EXPECTED),
        },
        Scorer::Regex { pattern, .. } => match regex_of(pattern) {
            Some(re) => Score::of(index, s, yes(re.is_match(reply)), None),
            None => Score::none(index, s, "The pattern isn't a regular expression."),
        },
        Scorer::ValidJson { .. } => Score::of(index, s, yes(reply_json(reply).is_some()), None),
        Scorer::JsonSchema { schema, .. } => {
            let Ok(validator) = jsonschema::validator_for(schema) else {
                return Some(Score::none(index, s, "The schema isn't a JSON Schema."));
            };
            match reply_json(reply) {
                None => Score::of(index, s, 0.0, Some("The reply isn't JSON.".into())),
                Some(v) => match validator.iter_errors(&v).next() {
                    None => Score::of(index, s, 1.0, None),
                    Some(e) => {
                        let at = e.instance_path().to_string();
                        let reason = if at.is_empty() {
                            "The reply doesn't match the schema.".to_owned()
                        } else {
                            format!("The reply doesn't match the schema at `{at}`.")
                        };
                        Score::of(index, s, 0.0, Some(reason))
                    }
                },
            }
        }
        Scorer::Judge { .. } => return None,
    })
}

/// What the judge is asked: the rubric, the request's last user text, what the item expects and
/// the reply. Its answer is read with [`judgement`].
pub fn judge_request(rubric: &str, asked: &str, expected: Option<&Value>, reply: &str) -> Value {
    let expected = expected.map(expected_text).unwrap_or_default();
    serde_json::json!({
        "messages": [
            {
                "role": "system",
                "content": include_str!("judge.txt").trim_end()
            },
            {
                "role": "user",
                "content": format!(
                    "<rubric>\n{rubric}\n</rubric>\n\n<request>\n{asked}\n</request>\n\n<expected>\n{expected}\n</expected>\n\n<reply>\n{reply}\n</reply>"
                )
            }
        ],
        "temperature": 0,
        "max_tokens": 300
    })
}

/// The judge's score and reason from its answer: the first JSON object in it with a `score`.
pub fn judgement(answer: &str) -> Option<(f64, Option<String>)> {
    let start = answer.find('{')?;
    let end = answer.rfind('}')?;
    let v: Value = serde_json::from_str(answer.get(start..=end)?).ok()?;
    let score = v.get("score")?.as_f64().filter(|s| s.is_finite())?;
    let reason = v
        .get("reason")
        .and_then(Value::as_str)
        .map(|r| r.chars().take(500).collect());
    Some((score.clamp(0.0, 1.0), reason))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use serde_json::json;

    fn scorer(v: Value) -> Scorer {
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn a_runs_scorers_are_shown_without_unknown_settings_and_not_at_all_with_an_unknown_kind() {
        let newer = json!([
            { "type": "exact_match", "tomorrow": 1, "after": { "tomorrow": 2 } },
            { "type": "contains", "text": "Hi" },
        ]);
        assert!(serde_json::from_value::<Vec<Scorer>>(newer.clone()).is_err());
        let read = stored(&newer);
        assert_eq!(read.len(), 2);
        assert_eq!(
            (read[0].name(), read[1].name()),
            ("exact_match", "contains")
        );
        assert!(stored(&json!([{ "type": "tomorrow" }, { "type": "exact_match" }])).is_empty());
        assert!(stored(&json!(null)).is_empty());
    }

    #[test]
    fn scorers_read_from_json_and_check_their_settings() {
        assert_eq!(scorer(json!({"type": "exact_match"})).threshold(), 1.0);
        assert_eq!(
            scorer(json!({"type": "judge", "model": "m", "rubric": "r"})).threshold(),
            0.5
        );
        assert!(serde_json::from_value::<Scorer>(json!({"type": "nope"})).is_err());
        assert!(serde_json::from_value::<Scorer>(json!({"type": "regex"})).is_err());
        let bad = |v: Value| scorer(v).check().unwrap_err().field;
        assert_eq!(
            bad(json!({"type": "valid_json", "threshold": 2})),
            "threshold"
        );
        assert_eq!(bad(json!({"type": "regex", "pattern": "("})), "pattern");
        assert_eq!(bad(json!({"type": "regex", "pattern": ""})), "pattern");
        assert_eq!(bad(json!({"type": "contains", "text": ""})), "text");
        assert_eq!(
            bad(json!({"type": "json_schema", "schema": {"type": 12}})),
            "schema"
        );
        assert_eq!(
            bad(json!({"type": "json_schema", "schema": {"$ref": "https://example.com/s.json"}})),
            "schema"
        );
        assert_eq!(
            bad(json!({"type": "judge", "model": " ", "rubric": "r"})),
            "model"
        );
        assert_eq!(
            bad(json!({"type": "judge", "model": "m", "rubric": ""})),
            "rubric"
        );
        scorer(json!({"type": "json_schema", "schema": {"type": "object"}}))
            .check()
            .unwrap();
    }

    #[test]
    fn each_scorer_scores_a_reply_against_what_the_item_expects() {
        let at = |v: Value, reply: &str, expected: Option<Value>| {
            score(0, &scorer(v), reply, expected.as_ref()).unwrap()
        };
        let exact = json!({"type": "exact_match"});
        assert_eq!(
            at(exact.clone(), " Tomorrow. ", Some(json!("Tomorrow."))).score,
            Some(1.0)
        );
        assert_eq!(
            at(exact.clone(), "Today.", Some(json!("Tomorrow."))).passed,
            Some(false)
        );
        assert_eq!(
            at(
                exact.clone(),
                "```json\n{\"a\": 1}\n```",
                Some(json!({"a": 1}))
            )
            .score,
            Some(1.0)
        );
        assert_eq!(at(exact, "x", None).score, None);
        let contains = json!({"type": "contains"});
        assert_eq!(
            at(contains.clone(), "It is tomorrow.", Some(json!("tomorrow"))).score,
            Some(1.0)
        );
        assert_eq!(
            at(contains.clone(), "It is Tomorrow.", Some(json!("tomorrow"))).score,
            Some(0.0)
        );
        assert_eq!(at(contains, "x", None).passed, None);
        assert_eq!(
            at(
                json!({"type": "contains", "text": "refund"}),
                "No refund.",
                None
            )
            .score,
            Some(1.0)
        );
        assert_eq!(
            at(
                json!({"type": "regex", "pattern": "^\\d{4}$"}),
                "2026",
                None
            )
            .score,
            Some(1.0)
        );
        assert_eq!(
            at(json!({"type": "valid_json"}), "{\"a\":1}", None).score,
            Some(1.0)
        );
        assert_eq!(
            at(json!({"type": "valid_json"}), "{a:1}", None).score,
            Some(0.0)
        );
        let schema = json!({"type": "json_schema", "schema": {
            "type": "object", "required": ["answer"], "properties": {"answer": {"type": "string"}}
        }});
        assert_eq!(
            at(schema.clone(), "{\"answer\": \"yes\"}", None).score,
            Some(1.0)
        );
        let wrong = at(schema.clone(), "{\"answer\": 1}", None);
        assert_eq!(wrong.score, Some(0.0));
        assert_eq!(
            wrong.reason.as_deref(),
            Some("The reply doesn't match the schema at `/answer`.")
        );
        assert_eq!(
            at(schema, "Yes", None).reason.as_deref(),
            Some("The reply isn't JSON.")
        );
        assert!(
            score(
                0,
                &scorer(json!({"type": "judge", "model": "m", "rubric": "r"})),
                "x",
                None
            )
            .is_none()
        );
        let loose = at(
            json!({"type": "exact_match", "threshold": 0}),
            "no",
            Some(json!("yes")),
        );
        assert_eq!(loose.passed, Some(true));
    }

    #[test]
    fn a_judge_answer_gives_a_score_and_a_reason() {
        assert_eq!(
            judgement("Sure: {\"score\": 0.8, \"reason\": \"Close.\"} done"),
            Some((0.8, Some("Close.".into())))
        );
        assert_eq!(judgement("{\"score\": 7}"), Some((1.0, None)));
        assert_eq!(judgement("{\"reason\": \"no score\"}"), None);
        assert_eq!(judgement("no json"), None);
        let req = judge_request("Be kind.", "Hi", Some(&json!({"a": 1})), "Hello");
        let user = req["messages"][1]["content"].as_str().unwrap();
        assert!(user.contains("<rubric>\nBe kind.\n</rubric>") && user.contains("{\"a\":1}"));
    }

    // `n` definitions, each naming the next, under `unevaluatedProperties`; `twice` names it from
    // two `allOf` branches, so a naive evaluation doubles its work at every level.
    fn chained(n: usize, twice: bool) -> Value {
        let mut defs = serde_json::Map::new();
        for i in 0..n {
            let next = json!({ "$ref": format!("#/$defs/d{}", i + 1) });
            let def = if twice {
                json!({ "allOf": [next.clone(), next] })
            } else {
                next
            };
            defs.insert(format!("d{i}"), def);
        }
        defs.insert(format!("d{n}"), json!({ "properties": { "x": {} } }));
        json!({ "type": "json_schema", "schema": {
            "$defs": defs, "$ref": "#/$defs/d0", "unevaluatedProperties": false
        } })
    }

    // Runs `f` on a thread with a Tokio worker's 2 MiB stack, where the gateway checks and scores,
    // and gives up after 30 seconds.
    fn on_a_worker<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .stack_size(2 << 20)
            .spawn(move || {
                let _ = tx.send(f());
            })
            .unwrap();
        rx.recv_timeout(std::time::Duration::from_secs(30)).unwrap()
    }

    fn fits_and_extra(schema: Value) -> (Option<f64>, Option<f64>) {
        let s = scorer(schema);
        s.check().unwrap();
        let at = |reply: &str| score(0, &s, reply, None).unwrap().score;
        (at(r#"{"x": 1}"#), at(r#"{"x": 1, "y": 2}"#))
    }

    #[test]
    fn a_schema_whose_references_chain_as_deep_as_its_size_allows_is_checked() {
        let schema = chained(2000, false);
        assert!(serde_json::to_vec(&schema["schema"]).unwrap().len() < SCHEMA_BYTES_MAX);
        on_a_worker(move || scorer(schema).check().unwrap());
    }

    #[test]
    fn a_schema_whose_references_chain_a_hundred_deep_scores_replies() {
        let schema = chained(100, false);
        assert_eq!(
            on_a_worker(move || fits_and_extra(schema)),
            (Some(1.0), Some(0.0))
        );
    }

    #[test]
    fn references_that_apply_each_other_twice_are_scored_in_moments() {
        let schema = chained(24, true);
        assert_eq!(
            on_a_worker(move || fits_and_extra(schema)),
            (Some(1.0), Some(0.0))
        );
    }
}
