use indexmap::IndexMap;
use kaeso_kpp::{DialectId, Extras, KppError, RawJson, StopReason};
use serde::Serialize;
use serde_json::Value;
use serde_json::value::RawValue;

use super::wire::Raw;
use crate::wire::{Ext, nested_extra_for, verbatim_from_form};
use crate::write::Written;

pub(crate) const D: DialectId = DialectId::AnthropicMessages;

pub(crate) fn to_raw<T: Serialize + ?Sized>(value: &T) -> Result<Raw, KppError> {
    serde_json::value::to_raw_value(value).map_err(internal)
}

pub(crate) fn to_written<T: Serialize + ?Sized>(value: &T) -> Result<Written, KppError> {
    Written::of(value).map_err(internal)
}

/// As [`to_written`], with room for a text of `len` bytes, so that a long one isn't moved while
/// it is written.
pub(crate) fn to_written_sized<T: Serialize + ?Sized>(
    value: &T,
    len: usize,
) -> Result<Written, KppError> {
    Written::sized(value, len).map_err(internal)
}

pub(crate) fn internal(e: impl std::fmt::Display) -> KppError {
    KppError::provider(format!(
        "Kaeso could not build an Anthropic Messages payload ({e}). This is a bug in Kaeso; please report it."
    ))
}

pub(crate) fn empty_object() -> Raw {
    RawJson::empty_object().into_inner()
}

pub(crate) fn is_empty_object(raw: &RawValue) -> bool {
    matches!(serde_json::from_str::<Value>(raw.get()), Ok(Value::Object(m)) if m.is_empty())
}

pub(crate) fn scoped(scope: &str, key: &str) -> String {
    if scope.is_empty() {
        key.to_owned()
    } else {
        format!("{scope}:{key}")
    }
}

pub(crate) fn nested_ext<T>(known: T, extras: &Extras, prefix: &str) -> Ext<T> {
    Ext::with(
        known,
        nested_extra_for(extras, D, prefix),
        verbatim_from_form(extras, D, prefix),
    )
}

pub(crate) fn record_spelling(
    extras: &mut Extras,
    scope: &str,
    field: &str,
    actual: Option<Value>,
) {
    let marker = match actual {
        None => serde_json::json!({ "absent": true }),
        Some(v) => serde_json::json!({ "value": v }),
    };
    extras
        .form
        .insert(scoped(scope, &format!("spelling:{field}")), marker);
}

pub(crate) fn spelling(extras: &Extras, scope: &str, field: &str) -> Option<Option<Value>> {
    if extras.form.is_empty() {
        return None;
    }
    let marker = extras.form_value(D, &scoped(scope, &format!("spelling:{field}")))?;
    if marker.get("absent").and_then(Value::as_bool) == Some(true) {
        return Some(None);
    }
    marker.get("value").map(|v| Some(v.clone()))
}

pub(crate) fn request_kind_name(kind: kaeso_kpp::RequestKind) -> &'static str {
    match kind {
        kaeso_kpp::RequestKind::Generate => "message generation request",
        kaeso_kpp::RequestKind::CountTokens => "token counting request",
        kaeso_kpp::RequestKind::Embed => "embeddings request",
        _ => "request of this kind",
    }
}

pub(crate) use crate::wire::is_data_url;

pub(crate) fn parse_base64_data_url(url: &str) -> Option<(String, String)> {
    let parsed = crate::wire::parse_data_url(url)?;
    let media_type = parsed.media_type.trim().to_ascii_lowercase();
    (!media_type.is_empty()).then(|| (media_type, parsed.data.to_owned()))
}

pub(crate) const STOP_REASONS: [&str; 8] = [
    "end_turn",
    "max_tokens",
    "stop_sequence",
    "tool_use",
    "pause_turn",
    "refusal",
    "model_context_window_exceeded",
    "schema_enforcement_failed",
];

pub(crate) fn stop_from_wire(reason: &str, sequence: Option<&str>) -> StopReason {
    match reason {
        "end_turn" => StopReason::EndTurn,
        "max_tokens" | "model_context_window_exceeded" => StopReason::MaxTokens,
        "stop_sequence" => StopReason::StopSequence(sequence.unwrap_or_default().to_owned()),
        "tool_use" => StopReason::ToolUse,
        "pause_turn" => StopReason::PauseTurn,
        "refusal" => StopReason::Refusal,
        other => StopReason::Other(other.to_owned()),
    }
}

pub(crate) fn stop_to_wire(stop: &StopReason, own: bool) -> (String, Option<String>) {
    let reason = match stop {
        StopReason::EndTurn => "end_turn",
        StopReason::MaxTokens => "max_tokens",
        StopReason::StopSequence(s) => return ("stop_sequence".to_owned(), Some(s.clone())),
        StopReason::ToolUse => "tool_use",
        StopReason::ContentFilter | StopReason::Refusal => "refusal",
        StopReason::PauseTurn => "pause_turn",
        StopReason::Other(s) if own || STOP_REASONS.contains(&s.as_str()) => s.as_str(),
        StopReason::Other(s) => match s.as_str() {
            "length" | "max_output_tokens" | "max_completion_tokens" => "max_tokens",
            "function_call" | "tool_calls" => "tool_use",
            "content_filter" => "refusal",
            other if crate::cross::stopped_broken(other) => "schema_enforcement_failed",
            _ => "end_turn",
        },
        _ => "end_turn",
    };
    (reason.to_owned(), None)
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Rewrites {
    pub(crate) ids: IndexMap<String, String>,
    pub(crate) names: IndexMap<String, String>,
    sent_ids: IndexMap<String, String>,
    sent_names: IndexMap<String, String>,
}

impl Rewrites {
    pub(crate) fn id(&mut self, original: &str) -> String {
        rewrite(
            original,
            valid_id,
            usize::MAX,
            &mut self.sent_ids,
            &mut self.ids,
        )
    }

    pub(crate) fn name(&mut self, original: &str) -> String {
        rewrite(
            original,
            valid_name,
            MAX_NAME_LEN,
            &mut self.sent_names,
            &mut self.names,
        )
    }
}

pub(crate) const MAX_NAME_LEN: usize = 128;

fn valid_chars(s: &str) -> bool {
    s.bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

pub(crate) fn valid_id(id: &str) -> bool {
    !id.is_empty() && valid_chars(id)
}

pub(crate) fn valid_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= MAX_NAME_LEN && valid_chars(name)
}

fn rewrite(
    original: &str,
    valid: fn(&str) -> bool,
    max_len: usize,
    forward: &mut IndexMap<String, String>,
    reverse: &mut IndexMap<String, String>,
) -> String {
    if let Some(sent) = forward.get(original) {
        return sent.clone();
    }
    let sent = crate::wire::rewrite_name(original, valid, max_len, reverse);
    if sent != original {
        forward.insert(original.to_owned(), sent.clone());
    }
    sent
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_values_are_kept_and_invalid_ones_rewritten_deterministically() {
        let mut r = Rewrites::default();
        assert_eq!(r.id("toolu_01ABC-x"), "toolu_01ABC-x");
        assert!(r.ids.is_empty());
        let sent = r.id("call.1:abc");
        assert!(valid_id(&sent), "{sent}");
        assert!(sent.starts_with("call_1_abc_"));
        assert_eq!(r.id("call.1:abc"), sent, "stable within a request");
        assert_eq!(Rewrites::default().id("call.1:abc"), sent, "deterministic");
        assert_eq!(r.ids.get(&sent).map(String::as_str), Some("call.1:abc"));
        assert_ne!(r.id("call_1:abc"), sent, "different originals differ");

        let long = "n".repeat(200);
        let name = r.name(&long);
        assert!(valid_name(&name) && name.len() == MAX_NAME_LEN, "{name}");
        assert_eq!(r.names.get(&name), Some(&long));
        let empty = r.name("");
        assert!(valid_name(&empty));
        assert!(valid_name(&r.name("ünïcode tool")));
    }

    #[test]
    fn base64_data_urls_parse() {
        assert_eq!(
            parse_base64_data_url("data:image/PNG;base64,AAAA"),
            Some(("image/png".into(), "AAAA".into()))
        );
        assert_eq!(
            parse_base64_data_url("DATA:application/pdf;name=x.pdf;base64,JVBE"),
            Some(("application/pdf".into(), "JVBE".into()))
        );
        assert_eq!(parse_base64_data_url("data:text/plain,hello"), None);
        assert_eq!(parse_base64_data_url("data:;base64,AAAA"), None);
        assert_eq!(parse_base64_data_url("https://x/y.png"), None);
        assert!(is_data_url("data:x") && !is_data_url("dat"));
    }

    #[test]
    fn stop_reasons_round_trip() {
        for s in [
            "end_turn",
            "max_tokens",
            "tool_use",
            "pause_turn",
            "refusal",
        ] {
            assert_eq!(
                stop_to_wire(&stop_from_wire(s, None), false),
                (s.to_owned(), None)
            );
        }
        assert_eq!(
            stop_from_wire("model_context_window_exceeded", None),
            StopReason::MaxTokens
        );
        let other = |s: &str| StopReason::Other(s.to_owned());
        assert_eq!(
            stop_to_wire(&other("future_reason"), true).0,
            "future_reason"
        );
        assert_eq!(stop_to_wire(&other("length"), false).0, "max_tokens");
        assert_eq!(stop_to_wire(&other("function_call"), false).0, "tool_use");
        assert_eq!(stop_to_wire(&other("weird"), false).0, "end_turn");
        assert_eq!(
            stop_from_wire("stop_sequence", Some("END")),
            StopReason::StopSequence("END".into())
        );
        assert_eq!(stop_to_wire(&StopReason::ContentFilter, false).0, "refusal");
    }
}
