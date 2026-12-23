//! Hetzner Inference's plain-text errors. Its API answers what fails before a request reaches the
//! model, such as a refused token, an unknown model or a used-up limit, as text instead of JSON,
//! whatever the request's format
//! (<https://docs.hetzner.com/ai/inference-api/troubleshooting/error-codes/>).

use kaeso_kpp::ErrorKind;

const TOKEN_CAP: &str = "ResourceExhausted - token limit exceeded";
const WHOLE: &[&str] = &["unauthorized", "route not found"];
const STARTS: &[&str] = &[
    "ResourceExhausted - ",
    "inference error: ",
    "failed to process LLM request: ",
];

/// The text of one of Hetzner's plain-text errors, with its kind where the status alone says
/// something else: a token at its monthly consumption cap answers 429 like one at its rate
/// limit, and only the text tells them apart. `None` for any other body.
pub(crate) fn plain_error(body: &[u8]) -> Option<(Option<ErrorKind>, &str)> {
    let text = std::str::from_utf8(body).ok()?.trim();
    if text.starts_with(TOKEN_CAP) {
        return Some((Some(ErrorKind::Billing), text));
    }
    (WHOLE.contains(&text) || STARTS.iter().any(|s| text.starts_with(s))).then_some((None, text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_hetzners_texts_and_tells_the_consumption_cap_from_the_rate_limit() {
        assert_eq!(
            plain_error(b"ResourceExhausted - token limit exceeded\n"),
            Some((
                Some(ErrorKind::Billing),
                "ResourceExhausted - token limit exceeded"
            ))
        );
        for text in [
            "ResourceExhausted - rate limit exceeded",
            "inference error: Unauthorized - unauthorized",
            "failed to process LLM request: failed to parse Completions request",
            "unauthorized",
            "route not found",
        ] {
            assert_eq!(plain_error(text.as_bytes()), Some((None, text)));
        }
    }

    #[test]
    fn any_other_body_is_not_hetzners() {
        for body in [
            &b"unauthorized request"[..],
            b"<html>route not found</html>",
            br#"{"error":{"message":"unauthorized"}}"#,
            br#""unauthorized""#,
            b"",
            b"\xff",
        ] {
            assert_eq!(plain_error(body), None);
        }
    }
}
