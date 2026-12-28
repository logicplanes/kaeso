//! OrcaRouter's own errors, which mean more than their status says: a used-up free allowance, a
//! prompt too long for a free model and a key's spending cap each need something else from the
//! person who reads them (<https://docs.orcarouter.ai/operations/errors.md>,
//! <https://docs.orcarouter.ai/routing/free-models.md>, read 2026-12-28).

use std::time::Duration;

use kaeso_kpp::{DialectId, ErrorKind, KppError, Usage};
use serde_json::Value;

use crate::codec::HeaderList;
use crate::cost::{Amount, decimal};

// "token cycle spend limit reached, resets at <UTC timestamp>", under the code of any other
// refusal of a request.
const SPEND_LIMIT: &str = "token cycle spend limit reached";

/// The model that answered, as OrcaRouter names it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Chosen {
    pub model: String,
    pub by: Choice,
}

/// How a model came to answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Choice {
    /// A router of the account's or of OrcaRouter's chose it.
    Router,
    /// The model asked for failed, and this one of the app's `models` list answered.
    Fallback,
    /// The route every answer names, whoever chose it.
    Route,
}

/// Reads `X-Orca-Resolved-Model`, "the concrete model the router resolved to at request time"
/// (<https://docs.orcarouter.ai/routing/response-headers.md>), else the model of `x-orca-route`
/// (`model=z-ai/glm-5.3-flash-free; fallback=0`, seen live).
pub fn chosen_model(headers: &HeaderList) -> Option<Chosen> {
    let named = |model: &str| Some(model.trim().to_owned()).filter(|m| !m.is_empty());
    for (header, by) in [
        ("x-orca-fallback-model", Choice::Fallback),
        ("x-orca-resolved-model", Choice::Router),
    ] {
        if let Some(model) = headers.get(header).and_then(named) {
            return Some(Chosen { model, by });
        }
    }
    headers
        .get("x-orca-route")?
        .split(';')
        .find_map(|part| part.trim().strip_prefix("model="))
        .and_then(named)
        .map(|model| Chosen {
            model,
            by: Choice::Route,
        })
}

/// Whether the workspace's own key at the model's provider answered: `X-Orca-Byok`, which every
/// answer has (seen live as `false`). OrcaRouter then charges only a fee, 0% for now, and the
/// provider bills the key itself (<https://docs.orcarouter.ai/operations/byok.md>).
pub fn on_own_key(headers: &HeaderList) -> bool {
    headers
        .get("x-orca-byok")
        .is_some_and(|v| v.trim().eq_ignore_ascii_case("true"))
}

/// What OrcaRouter says it charged for a request, in US dollars: `cost_usd`, "a calculation made
/// as the response is emitted, with the same formula settlement uses"
/// (<https://docs.orcarouter.ai/operations/per-request-cost.md>). Absent, it is unknown.
pub fn charged(usage: &Usage) -> Option<Amount> {
    let raw = usage.raw.as_ref()?;
    let said = [DialectId::OpenAiChat, DialectId::AnthropicMessages]
        .into_iter()
        .any(|d| raw.origin.is(d));
    if !said {
        return None;
    }
    Amount::parse(&decimal(raw.value.as_object()?.get("cost_usd")?)?)
}

/// Gives `err`, decoded from `body`, what OrcaRouter means. Its answers in Anthropic's form carry
/// the code as the error's `type`.
pub(crate) fn read_error(err: &mut KppError, body: &[u8]) {
    let Ok(body) = serde_json::from_slice::<Value>(body) else {
        return;
    };
    let Some(error) = body.get("error") else {
        return;
    };
    let text = |v: Option<&Value>| v.and_then(Value::as_str).unwrap_or_default().to_owned();
    let metadata = error.get("metadata");
    let reason = text(metadata.and_then(|m| m.get("reason")));
    let code = match text(error.get("code")) {
        code if code.is_empty() => text(error.get("type")),
        code => code,
    };
    match (reason.as_str(), code.as_str()) {
        ("err_free_rate", _) => {
            let stated = metadata
                .and_then(|m| m.get("retry_after_seconds"))
                .and_then(Value::as_u64)
                .map(Duration::from_secs);
            err.retry_after = err.retry_after.or(stated);
            err.kind = ErrorKind::RateLimited;
            err.message = match err.retry_after {
                Some(wait) => format!(
                    "OrcaRouter's limit for this free model is reached; try again in {}.",
                    in_words(wait)
                ),
                None => "OrcaRouter has no room for this free model right now; try again shortly."
                    .to_owned(),
            };
        }
        // It names no time, so neither does Kaeso.
        ("err_free_used", _) | (_, "free_quota_exhausted") => {
            err.kind = ErrorKind::RateLimited;
            err.status = Some(429);
            err.message = "OrcaRouter's free allowance for this model is used up; try again later or use another model.".to_owned();
        }
        ("err_free_prompt_cap", _) => {
            err.kind = ErrorKind::ContextTooLong;
            err.message = "The prompt is longer than OrcaRouter allows for this free model; shorten it or use another model.".to_owned();
        }
        // The account may not use this model, and its other models answer. The parameter says that
        // the 404 is about the model and not about something else the request names.
        ("err_free_access_denied", _)
        | (
            _,
            "zdr_model_unsupported"
            | "no_channel_in_region"
            | "model_not_yet_available"
            | "model_not_found",
        ) => {
            err.kind = ErrorKind::NotFound;
            err.status = Some(404);
            err.param = Some("model".to_owned());
        }
        (_, "budget_exceeded" | "pre_consume_token_quota_failed") => err.kind = ErrorKind::Billing,
        _ if err.message.contains(SPEND_LIMIT) => err.kind = ErrorKind::Billing,
        _ => {}
    }
}

// Rounded up, so nobody comes back too early.
fn in_words(wait: Duration) -> String {
    let secs = wait.as_secs().max(1);
    let (n, unit) = match secs {
        ..=120 => (secs, "second"),
        121..=7200 => (secs.div_ceil(60), "minute"),
        _ => (secs.div_ceil(3600), "hour"),
    };
    format!("{n} {unit}{}", if n == 1 { "" } else { "s" })
}

#[cfg(test)]
mod tests {
    use super::*;

    macro_rules! fixture {
        ($name:literal) => {
            include_bytes!(concat!(
                "../fixtures/openai_chat/providers/orcarouter/errors/",
                $name,
                ".json"
            ))
        };
    }

    fn read(kind: ErrorKind, status: u16, body: &[u8]) -> KppError {
        let mut err = KppError::new(kind, "as decoded").with_status(status);
        read_error(&mut err, body);
        err
    }

    #[test]
    fn a_free_models_refusals_say_whether_waiting_helps() {
        let rate = read(
            ErrorKind::RateLimited,
            429,
            fixture!("doc-free-rate-limited"),
        );
        assert_eq!(rate.retry_after, Some(Duration::from_secs(37)));
        assert_eq!(
            rate.message,
            "OrcaRouter's limit for this free model is reached; try again in 37 seconds."
        );
        let full = read(
            ErrorKind::RateLimited,
            429,
            br#"{"error":{"message":"x","code":"free_rate_limited","metadata":{"reason":"err_free_rate"}}}"#,
        );
        assert_eq!(full.retry_after, None);
        assert_eq!(
            full.message,
            "OrcaRouter has no room for this free model right now; try again shortly."
        );
        let used = read(
            ErrorKind::Billing,
            402,
            fixture!("recorded-free-router-used-up"),
        );
        assert_eq!(
            (used.kind, used.status),
            (ErrorKind::RateLimited, Some(429))
        );
        assert_eq!(used.retry_after, None);
        assert!(used.message.contains("is used up"), "{}", used.message);
        let long = read(
            ErrorKind::InvalidRequest,
            400,
            fixture!("recorded-free-prompt-cap"),
        );
        assert_eq!(long.kind, ErrorKind::ContextTooLong);
        assert!(long.message.contains("shorten it"), "{}", long.message);
    }

    #[test]
    fn an_empty_account_and_a_spending_cap_are_billing_and_a_withheld_model_is_not() {
        let empty = read(ErrorKind::Billing, 402, fixture!("recorded-out-of-credits"));
        assert_eq!(
            (empty.kind, empty.message.as_str()),
            (ErrorKind::Billing, "as decoded")
        );
        let claude = include_bytes!(
            "../fixtures/anthropic_messages/providers/orcarouter/errors/recorded-out-of-credits.json"
        );
        assert_eq!(
            read(ErrorKind::Billing, 402, claude).kind,
            ErrorKind::Billing
        );
        for code in ["budget_exceeded", "pre_consume_token_quota_failed"] {
            let body = format!(r#"{{"error":{{"message":"x","code":"{code}"}}}}"#);
            let e = read(ErrorKind::PermissionDenied, 403, body.as_bytes());
            assert_eq!(e.kind, ErrorKind::Billing, "{code}");
        }
        let mut cycle = KppError::new(
            ErrorKind::PermissionDenied,
            "token cycle spend limit reached, resets at 2027-01-01T00:00:00Z",
        );
        read_error(
            &mut cycle,
            br#"{"error":{"message":"x","code":"access_denied"}}"#,
        );
        assert_eq!(cycle.kind, ErrorKind::Billing);
        let denied = read(
            ErrorKind::PermissionDenied,
            403,
            br#"{"error":{"message":"x","code":"access_denied"}}"#,
        );
        assert_eq!(denied.kind, ErrorKind::PermissionDenied);
        let region = read(
            ErrorKind::PermissionDenied,
            403,
            br#"{"error":{"message":"x","code":"no_channel_in_region"}}"#,
        );
        assert_eq!(
            (region.kind, region.status, region.param.as_deref()),
            (ErrorKind::NotFound, Some(404), Some("model"))
        );
        let file = read(
            ErrorKind::NotFound,
            404,
            br#"{"error":{"message":"No such file.","code":"file_not_found"}}"#,
        );
        assert_eq!((file.kind, file.param), (ErrorKind::NotFound, None));
        assert_eq!(
            read(ErrorKind::ProviderError, 502, b"<html>").kind,
            ErrorKind::ProviderError
        );
    }

    #[test]
    fn the_model_a_router_chose_is_read_from_either_header() {
        let read = |headers: &[(&str, &str)]| {
            let list = headers
                .iter()
                .fold(HeaderList::new(), |l, (n, v)| l.with(*n, *v));
            chosen_model(&list).map(|c| (c.model, c.by))
        };
        let route = ("x-orca-route", "model=z-ai/glm-5.3-flash-free; fallback=0");
        assert_eq!(
            read(&[route]),
            Some(("z-ai/glm-5.3-flash-free".to_owned(), Choice::Route))
        );
        assert_eq!(
            read(&[route, ("X-Orca-Resolved-Model", "openai/gpt-4o-mini")]),
            Some(("openai/gpt-4o-mini".to_owned(), Choice::Router))
        );
        assert_eq!(
            read(&[
                ("X-Orca-Resolved-Model", "openai/gpt-4o-mini"),
                ("X-Orca-Fallback-Model", "google/gemini-2.5-pro"),
            ]),
            Some(("google/gemini-2.5-pro".to_owned(), Choice::Fallback)),
            "the model that answered, not the one that failed"
        );
        assert_eq!(read(&[("x-orca-route", "fallback=0; model=")]), None);
        assert_eq!(read(&[]), None);
    }

    #[test]
    fn only_what_orcarouter_itself_names_is_its_charge() {
        let said = |raw: Value| {
            let mut u = Usage::new(1100, 420);
            u.raw = Some(kaeso_kpp::RawUsage::new(
                kaeso_kpp::Origin::new(DialectId::OpenAiChat),
                raw,
            ));
            charged(&u).map(|a| a.as_str().to_owned())
        };
        let json = |text: &str| serde_json::from_str::<Value>(text).unwrap();
        assert_eq!(
            said(json(r#"{"cost":0,"cost_usd":0.00846}"#)).as_deref(),
            Some("0.00846"),
            "a member of the provider behind it doesn't count"
        );
        for unknown in [
            r#"{"cost":0.5}"#,
            r#"{"cost_usd":null}"#,
            r#"{"cost_usd":-1}"#,
            "{}",
        ] {
            assert_eq!(said(json(unknown)), None, "{unknown}");
        }
    }

    #[test]
    fn a_wait_is_told_in_the_unit_that_fits_and_never_too_short() {
        for (secs, said) in [
            (0, "1 second"),
            (37, "37 seconds"),
            (121, "3 minutes"),
            (7200, "120 minutes"),
            (34_201, "10 hours"),
        ] {
            assert_eq!(in_words(Duration::from_secs(secs)), said);
        }
    }
}
