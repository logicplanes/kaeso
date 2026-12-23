//! Hetzner Inference's own errors. Its API answers what fails before a request reaches the model,
//! such as a refused token, an unknown model or a used-up limit, as plain text whatever the
//! request's format
//! (<https://docs.hetzner.com/ai/inference-api/troubleshooting/error-codes/>), and a body that is
//! too large in OpenAI's shape on every path.

use kaeso_kpp::{ErrorKind, KppError};

use crate::openai_chat::error::nested_message;
use crate::wire::Short;

const TOKEN_CAP: &str = "ResourceExhausted - token limit exceeded";
const WHOLE: &[&str] = &["unauthorized", "route not found"];
const STARTS: &[&str] = &[
    "ResourceExhausted - ",
    "inference error: ",
    "failed to process LLM request: ",
];

fn plain_text(body: &[u8]) -> Option<&str> {
    let text = std::str::from_utf8(body).ok()?.trim();
    (WHOLE.contains(&text) || STARTS.iter().any(|s| text.starts_with(s))).then_some(text)
}

/// Gives `err`, decoded from `body`, Hetzner's words, and their meaning where the status alone
/// says something else: a token at its monthly consumption cap answers 429 like one at its rate
/// limit, and only the text tells them apart.
pub(crate) fn read_error(err: &mut KppError, status: u16, body: &[u8]) {
    if let Some(text) = plain_text(body) {
        err.message = Short(text, 500).to_string();
        if text.starts_with(TOKEN_CAP) {
            err.kind = ErrorKind::Billing;
        }
        return;
    }
    // OpenAI's `invalid_request_error`, which Hetzner answers here, isn't a size to Anthropic.
    if status == 413 {
        err.kind = ErrorKind::RequestTooLarge;
    }
    if let Some(message) = nested_message(&err.message) {
        err.message = message;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(status: u16, body: &[u8]) -> KppError {
        let mut err = KppError::new(ErrorKind::RateLimited, "as decoded");
        read_error(&mut err, status, body);
        err
    }

    #[test]
    fn tells_the_consumption_cap_from_the_rate_limit() {
        let cap = read(429, b"ResourceExhausted - token limit exceeded\n");
        assert_eq!(cap.kind, ErrorKind::Billing);
        assert_eq!(cap.message, "ResourceExhausted - token limit exceeded");
        let rate = read(429, b"ResourceExhausted - rate limit exceeded");
        assert_eq!(rate.kind, ErrorKind::RateLimited);
        assert_eq!(rate.message, "ResourceExhausted - rate limit exceeded");
    }

    #[test]
    fn a_long_text_is_cut_and_any_other_body_keeps_what_was_decoded() {
        let long = format!("inference error: {}", "x".repeat(2000));
        assert!(read(400, long.as_bytes()).message.len() < 510);
        for body in [
            &b"unauthorized request"[..],
            b"<html>route not found</html>",
            br#""unauthorized""#,
            b"",
            b"\xff",
        ] {
            assert_eq!(read(400, body).message, "as decoded");
        }
    }
}
