use axum::http::{HeaderName, HeaderValue};
use kaeso_core::limits::Measure;
use kaeso_kpp::DialectId;
use time::OffsetDateTime;

use super::hooks::{Counts, Left};

/// The headers an API format has for its rate limits, written from the limits `kaeso-limits`
/// reports, so apps and coding tools that read their provider's headers see Kaeso's limits.
/// Each counter comes from its binding limit: the one with the fewest left, of those that count
/// it. Formats without such headers, such as Gemini, get none.
pub(super) fn for_format(
    dialect: DialectId,
    left: &[Left],
    with_spend: bool,
    now: OffsetDateTime,
) -> Vec<(HeaderName, HeaderValue)> {
    let left: Vec<&Left> = left.iter().filter(|l| with_spend || !l.spend).collect();
    let mut out = Vec::new();
    if left.is_empty() {
        return out;
    }
    match dialect {
        DialectId::AnthropicMessages => anthropic(&left, now, &mut out),
        DialectId::OpenAiResponses => {
            openai(&left, &mut out);
            codex(&left, now, &mut out);
        }
        DialectId::OpenAiChat
        | DialectId::OpenAiEmbeddings
        | DialectId::OpenAiImages
        | DialectId::OpenAiSpeech
        | DialectId::OpenAiTranscriptions
        | DialectId::OpenAiVideos
        | DialectId::OpenAiDecisions => openai(&left, &mut out),
        _ => {}
    }
    out
}

// The limit that refuses first: the fewest left, and of those the one free last.
fn binding<'a>(left: &[&'a Left], counts: Counts) -> Option<&'a Left> {
    left.iter()
        .copied()
        .filter(|l| l.counts == counts)
        .min_by_key(|l| (l.remaining, std::cmp::Reverse(l.reset.unwrap_or(i64::MAX))))
}

fn push(out: &mut Vec<(HeaderName, HeaderValue)>, name: &'static str, value: String) {
    if let Ok(v) = HeaderValue::from_str(&value) {
        out.push((HeaderName::from_static(name), v));
    }
}

// https://platform.claude.com/docs/en/api/rate-limits#response-headers: resets in RFC 3339.
fn anthropic(left: &[&Left], now: OffsetDateTime, out: &mut Vec<(HeaderName, HeaderValue)>) {
    let rows: [(Counts, [&'static str; 3]); 4] = [
        (
            Counts::Requests,
            [
                "anthropic-ratelimit-requests-limit",
                "anthropic-ratelimit-requests-remaining",
                "anthropic-ratelimit-requests-reset",
            ],
        ),
        (
            Counts::Tokens(Measure::All),
            [
                "anthropic-ratelimit-tokens-limit",
                "anthropic-ratelimit-tokens-remaining",
                "anthropic-ratelimit-tokens-reset",
            ],
        ),
        (
            Counts::Tokens(Measure::Input),
            [
                "anthropic-ratelimit-input-tokens-limit",
                "anthropic-ratelimit-input-tokens-remaining",
                "anthropic-ratelimit-input-tokens-reset",
            ],
        ),
        (
            Counts::Tokens(Measure::Output),
            [
                "anthropic-ratelimit-output-tokens-limit",
                "anthropic-ratelimit-output-tokens-remaining",
                "anthropic-ratelimit-output-tokens-reset",
            ],
        ),
    ];
    for (counts, [limit, remaining, reset]) in rows {
        let Some(l) = binding(left, counts) else {
            continue;
        };
        push(out, limit, l.limit.to_string());
        push(out, remaining, l.remaining.to_string());
        if let Some(at) = l.reset.and_then(|secs| at(now, secs)) {
            push(
                out,
                reset,
                at.format(&time::format_description::well_known::Rfc3339)
                    .unwrap_or_default(),
            );
        }
    }
}

// https://developers.openai.com/api/docs/guides/rate-limits#rate-limits-in-headers: resets as
// durations such as `1s` and `6m0s`.
fn openai(left: &[&Left], out: &mut Vec<(HeaderName, HeaderValue)>) {
    let rows: [(Counts, [&'static str; 3]); 2] = [
        (
            Counts::Requests,
            [
                "x-ratelimit-limit-requests",
                "x-ratelimit-remaining-requests",
                "x-ratelimit-reset-requests",
            ],
        ),
        (
            Counts::Tokens(Measure::All),
            [
                "x-ratelimit-limit-tokens",
                "x-ratelimit-remaining-tokens",
                "x-ratelimit-reset-tokens",
            ],
        ),
    ];
    for (counts, [limit, remaining, reset]) in rows {
        let Some(l) = binding(left, counts) else {
            continue;
        };
        push(out, limit, l.limit.to_string());
        push(out, remaining, l.remaining.to_string());
        if let Some(secs) = l.reset {
            push(out, reset, duration(secs));
        }
    }
}

// Codex shows the share used of a primary and a secondary limit, warns at 75, 90 and 95 % and
// names a window by its length in minutes (openai/codex `codex-rs/codex-api/src/rate_limits.rs`,
// `codex-rs/tui/src/chatwidget/rate_limits.rs`). The primary is the most used budget, so the
// warning is about what lasts; the secondary the most used rate.
fn codex(left: &[&Left], now: OffsetDateTime, out: &mut Vec<(HeaderName, HeaderValue)>) {
    let most_used = |budget: bool| {
        left.iter()
            .copied()
            .filter(|l| l.budget == budget)
            .max_by_key(|l| used_basis_points(l))
    };
    let (primary, secondary) = match (most_used(true), most_used(false)) {
        (Some(b), rate) => (b, rate),
        (None, Some(r)) => (r, None),
        (None, None) => return,
    };
    let headers = [
        (
            Some(primary),
            [
                "x-codex-primary-used-percent",
                "x-codex-primary-window-minutes",
                "x-codex-primary-reset-at",
            ],
        ),
        (
            secondary,
            [
                "x-codex-secondary-used-percent",
                "x-codex-secondary-window-minutes",
                "x-codex-secondary-reset-at",
            ],
        ),
    ];
    for (l, [used, window, reset_at]) in headers {
        let Some(l) = l else { continue };
        push(out, used, used_percent(l).to_string());
        if let Some(minutes) = l.window_minutes {
            push(out, window, minutes.to_string());
        }
        if let Some(at) = l.reset.and_then(|secs| at(now, secs)) {
            push(out, reset_at, at.unix_timestamp().to_string());
        }
    }
}

fn used_basis_points(l: &Left) -> i128 {
    if l.limit <= 0 {
        return 10_000;
    }
    let used = i128::from(l.limit.saturating_sub(l.remaining).max(0));
    used * 10_000 / i128::from(l.limit)
}

// Whole percent, rounded down; 100 only once nothing is left, since a client takes 100 to mean
// its next request is refused.
fn used_percent(l: &Left) -> i128 {
    let pct = used_basis_points(l) / 100;
    if l.remaining > 0 { pct.min(99) } else { 100 }
}

fn at(now: OffsetDateTime, secs: i64) -> Option<OffsetDateTime> {
    now.checked_add(time::Duration::seconds(secs.max(0)))
        .map(|t| t.replace_nanosecond(0).unwrap_or(t))
}

fn duration(secs: i64) -> String {
    let secs = secs.max(0);
    let (h, m, s) = (secs / 3600, secs % 3600 / 60, secs % 60);
    if h > 0 {
        format!("{h}h{m}m{s}s")
    } else if m > 0 {
        format!("{m}m{s}s")
    } else {
        format!("{s}s")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn left(name: &str, counts: Counts, limit: i64, remaining: i64, reset: Option<i64>) -> Left {
        let budget = !name.ends_with(".minute") && !name.ends_with(".hour");
        Left {
            name: name.to_owned(),
            model: false,
            provider: false,
            spend: counts == Counts::Spend,
            limit,
            remaining,
            reset,
            counts,
            budget,
            window_minutes: match name.rsplit('.').next() {
                Some("minute") => Some(1),
                Some("hour") => Some(60),
                Some("day") => Some(1440),
                Some("month") => Some(43_200),
                _ => None,
            },
        }
    }

    fn now() -> OffsetDateTime {
        time::macros::datetime!(2026-12-19 21:00:00.250 UTC)
    }

    fn names(dialect: DialectId, left: &[Left], with_spend: bool) -> Vec<String> {
        for_format(dialect, left, with_spend, now())
            .into_iter()
            .map(|(n, v)| format!("{n}: {}", v.to_str().unwrap()))
            .collect()
    }

    fn sample() -> Vec<Left> {
        vec![
            left("key.requests.minute", Counts::Requests, 60, 41, Some(17)),
            left(
                "project.requests.day",
                Counts::Requests,
                10_000,
                9_000,
                Some(3 * 3600),
            ),
            left(
                "key.tokens.minute",
                Counts::Tokens(Measure::All),
                100_000,
                64_000,
                Some(42),
            ),
            left(
                "key.input_tokens.hour",
                Counts::Tokens(Measure::Input),
                500_000,
                12,
                Some(3723),
            ),
            left(
                "member.spend.month",
                Counts::Spend,
                50_000_000_000,
                9_000_000_000,
                Some(1_033_200),
            ),
        ]
    }

    #[test]
    fn openai_formats_get_the_binding_request_and_token_limits_with_durations() {
        assert_eq!(
            names(DialectId::OpenAiChat, &sample(), true),
            [
                "x-ratelimit-limit-requests: 60",
                "x-ratelimit-remaining-requests: 41",
                "x-ratelimit-reset-requests: 17s",
                "x-ratelimit-limit-tokens: 100000",
                "x-ratelimit-remaining-tokens: 64000",
                "x-ratelimit-reset-tokens: 42s",
            ]
        );
        assert_eq!(duration(360), "6m0s");
        assert_eq!(duration(3723), "1h2m3s");
        assert_eq!(duration(1_033_200), "287h0m0s");
        assert_eq!(duration(-3), "0s");
    }

    #[test]
    fn the_binding_limit_is_the_one_with_the_fewest_left_and_then_the_one_free_last() {
        let tied = [
            left("key.requests.minute", Counts::Requests, 60, 5, Some(17)),
            left("project.requests.total", Counts::Requests, 100, 5, None),
            left("org.requests.day", Counts::Requests, 1_000, 5, Some(3600)),
        ];
        assert_eq!(
            names(DialectId::OpenAiEmbeddings, &tied, true),
            [
                "x-ratelimit-limit-requests: 100",
                "x-ratelimit-remaining-requests: 5",
            ]
        );
    }

    #[test]
    fn anthropic_gets_each_kind_of_token_limit_with_resets_in_rfc_3339() {
        assert_eq!(
            names(DialectId::AnthropicMessages, &sample(), true),
            [
                "anthropic-ratelimit-requests-limit: 60",
                "anthropic-ratelimit-requests-remaining: 41",
                "anthropic-ratelimit-requests-reset: 2026-12-19T21:00:17Z",
                "anthropic-ratelimit-tokens-limit: 100000",
                "anthropic-ratelimit-tokens-remaining: 64000",
                "anthropic-ratelimit-tokens-reset: 2026-12-19T21:00:42Z",
                "anthropic-ratelimit-input-tokens-limit: 500000",
                "anthropic-ratelimit-input-tokens-remaining: 12",
                "anthropic-ratelimit-input-tokens-reset: 2026-12-19T22:02:03Z",
            ]
        );
    }

    #[test]
    fn responses_also_get_codex_usage_from_the_most_used_budget_and_rate() {
        let all = names(DialectId::OpenAiResponses, &sample(), true);
        let codex: Vec<&String> = all.iter().filter(|h| h.starts_with("x-codex")).collect();
        assert_eq!(
            codex,
            [
                "x-codex-primary-used-percent: 82",
                "x-codex-primary-window-minutes: 43200",
                "x-codex-primary-reset-at: 1798747200",
                "x-codex-secondary-used-percent: 99",
                "x-codex-secondary-window-minutes: 60",
                "x-codex-secondary-reset-at: 1797717723",
            ]
        );
        assert!(
            all.iter()
                .any(|h| h == "x-ratelimit-remaining-requests: 41")
        );
    }

    #[test]
    fn spend_stays_out_for_someone_who_may_not_see_costs() {
        let codex: Vec<String> = names(DialectId::OpenAiResponses, &sample(), false)
            .into_iter()
            .filter(|h| h.starts_with("x-codex"))
            .collect();
        assert_eq!(
            codex,
            [
                "x-codex-primary-used-percent: 10",
                "x-codex-primary-window-minutes: 1440",
                "x-codex-primary-reset-at: 1797724800",
                "x-codex-secondary-used-percent: 99",
                "x-codex-secondary-window-minutes: 60",
                "x-codex-secondary-reset-at: 1797717723",
            ]
        );
        let only_spend = [left("key.spend.month", Counts::Spend, 10, 1, Some(5))];
        assert!(names(DialectId::OpenAiResponses, &only_spend, false).is_empty());
    }

    #[test]
    fn a_used_up_limit_is_100_percent_and_one_with_any_left_at_most_99() {
        let used_up = [left("key.spend.total", Counts::Spend, 10, 0, None)];
        assert_eq!(
            names(DialectId::OpenAiResponses, &used_up, true),
            ["x-codex-primary-used-percent: 100"]
        );
        let nearly = [left(
            "key.tokens.day",
            Counts::Tokens(Measure::All),
            100_000,
            1,
            Some(60),
        )];
        assert!(
            names(DialectId::OpenAiResponses, &nearly, true)
                .contains(&"x-codex-primary-used-percent: 99".to_owned())
        );
        let zero = [left("key.requests.day", Counts::Requests, 0, 0, Some(60))];
        assert!(
            names(DialectId::OpenAiResponses, &zero, true)
                .contains(&"x-codex-primary-used-percent: 100".to_owned())
        );
    }

    #[test]
    fn formats_without_limit_headers_and_counts_they_have_no_header_for_get_none() {
        assert!(names(DialectId::Gemini, &sample(), true).is_empty());
        let tools = [left(
            "key.tool_calls.minute",
            Counts::ToolCalls,
            10,
            2,
            Some(5),
        )];
        assert!(names(DialectId::OpenAiChat, &tools, true).is_empty());
        assert!(names(DialectId::AnthropicMessages, &[], true).is_empty());
    }
}
