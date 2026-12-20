use axum::http::{HeaderName, HeaderValue};
use kaeso_core::limits::Measure;
use kaeso_kpp::DialectId;
use time::OffsetDateTime;

use super::hooks::{Counts, Left};

// A limit as the formats' headers say it: what is left after the request. `kaeso-limits` says
// what was left before it, except for rates, which already count it; for an admitted request a
// request budget holds one less, while token and spend budgets learn the request's share only
// once it ends.
#[derive(Clone, Copy)]
struct View<'a> {
    limit: &'a Left,
    remaining: i64,
}

/// The headers an API format has for its rate limits, written from the limits `kaeso-limits`
/// reports, so apps and coding tools that read their provider's headers see Kaeso's limits.
/// Each counter comes from its binding limit: the one with the fewest left, of those that count
/// it. Formats without such headers, such as Gemini, get none.
pub(super) fn for_format(
    dialect: DialectId,
    left: &[Left],
    with_spend: bool,
    admitted: bool,
    now: OffsetDateTime,
) -> Vec<(HeaderName, HeaderValue)> {
    let views: Vec<View<'_>> = left
        .iter()
        .filter(|l| with_spend || !l.spend)
        .map(|l| View {
            limit: l,
            remaining: if admitted && l.budget && l.counts == Counts::Requests {
                l.remaining.saturating_sub(1).max(0)
            } else {
                l.remaining
            },
        })
        .collect();
    let mut out = Vec::new();
    if views.is_empty() {
        return out;
    }
    match dialect {
        DialectId::AnthropicMessages => anthropic(&views, now, &mut out),
        DialectId::OpenAiResponses => {
            openai(&views, now, &mut out);
            codex(&views, now, &mut out);
        }
        DialectId::OpenAiChat
        | DialectId::OpenAiEmbeddings
        | DialectId::OpenAiImages
        | DialectId::OpenAiSpeech
        | DialectId::OpenAiTranscriptions
        | DialectId::OpenAiVideos
        | DialectId::OpenAiDecisions => openai(&views, now, &mut out),
        _ => {}
    }
    out
}

// A limit with no reset frees up last.
fn free_at(v: &View<'_>) -> i64 {
    v.limit.reset.unwrap_or(i64::MAX)
}

// The limit that refuses first: the fewest left, and of those the one free last.
fn binding<'a>(views: &[View<'a>], counts: Counts) -> Option<View<'a>> {
    views
        .iter()
        .copied()
        .filter(|v| v.limit.counts == counts)
        .min_by_key(|v| (v.remaining, std::cmp::Reverse(free_at(v))))
}

fn push(out: &mut Vec<(HeaderName, HeaderValue)>, name: &'static str, value: String) {
    if let Ok(v) = HeaderValue::from_str(&value) {
        out.push((HeaderName::from_static(name), v));
    }
}

// When the limit frees up, in whole seconds rounded up: admission counts the seconds to the
// reset from a moment inside a second, so rounding down would name a time a retry is refused at.
fn reset_at(now: OffsetDateTime, secs: i64) -> Option<OffsetDateTime> {
    let at = now.checked_add(time::Duration::seconds(secs.max(0)))?;
    let whole = at.replace_nanosecond(0).ok()?;
    if whole == at {
        Some(whole)
    } else {
        whole.checked_add(time::Duration::SECOND)
    }
}

// https://platform.claude.com/docs/en/api/rate-limits#response-headers: resets in RFC 3339.
fn anthropic(views: &[View<'_>], now: OffsetDateTime, out: &mut Vec<(HeaderName, HeaderValue)>) {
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
        let Some(v) = binding(views, counts) else {
            continue;
        };
        push(out, limit, v.limit.limit.to_string());
        push(out, remaining, v.remaining.to_string());
        if let Some(at) = v.limit.reset.and_then(|secs| reset_at(now, secs)) {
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
fn openai(views: &[View<'_>], now: OffsetDateTime, out: &mut Vec<(HeaderName, HeaderValue)>) {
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
        let Some(v) = binding(views, counts) else {
            continue;
        };
        push(out, limit, v.limit.limit.to_string());
        push(out, remaining, v.remaining.to_string());
        if let Some(at) = v.limit.reset.and_then(|secs| reset_at(now, secs)) {
            let wait = at - now;
            push(
                out,
                reset,
                duration(wait.whole_seconds() + i64::from(wait.subsec_nanoseconds() > 0)),
            );
        }
    }
}

// Codex shows the share used of a primary and a secondary limit, warns at 75, 90 and 95 % and
// names a window by its length in minutes (openai/codex `codex-rs/codex-api/src/rate_limits.rs`,
// `codex-rs/tui/src/chatwidget/rate_limits.rs`). The primary is the most used budget, so the
// warning is about what lasts; the secondary the most used rate.
fn codex(views: &[View<'_>], now: OffsetDateTime, out: &mut Vec<(HeaderName, HeaderValue)>) {
    let most_used = |budget: bool| {
        views
            .iter()
            .copied()
            .filter(|v| v.limit.budget == budget)
            .max_by_key(|v| (used_basis_points(v), free_at(v)))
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
    for (v, [used, window, reset]) in headers {
        let Some(v) = v else { continue };
        push(out, used, used_percent(&v).to_string());
        if let Some(minutes) = v.limit.window_minutes {
            push(out, window, minutes.to_string());
        }
        if let Some(at) = v.limit.reset.and_then(|secs| reset_at(now, secs)) {
            push(out, reset, at.unix_timestamp().to_string());
        }
    }
}

fn used_basis_points(v: &View<'_>) -> i128 {
    let limit = v.limit.limit;
    if limit <= 0 {
        return 10_000;
    }
    let used = i128::from(limit.saturating_sub(v.remaining).max(0));
    used * 10_000 / i128::from(limit)
}

// Whole percent, rounded down; 100 only once nothing is left, since a client takes 100 to mean
// its next request is refused.
fn used_percent(v: &View<'_>) -> i128 {
    let pct = used_basis_points(v) / 100;
    if v.remaining > 0 { pct.min(99) } else { 100 }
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
        for_format(dialect, left, with_spend, true, now())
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
                "x-ratelimit-reset-requests: 18s",
                "x-ratelimit-limit-tokens: 100000",
                "x-ratelimit-remaining-tokens: 64000",
                "x-ratelimit-reset-tokens: 43s",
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
                "x-ratelimit-remaining-requests: 4",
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
                "anthropic-ratelimit-requests-reset: 2026-12-19T21:00:18Z",
                "anthropic-ratelimit-tokens-limit: 100000",
                "anthropic-ratelimit-tokens-remaining: 64000",
                "anthropic-ratelimit-tokens-reset: 2026-12-19T21:00:43Z",
                "anthropic-ratelimit-input-tokens-limit: 500000",
                "anthropic-ratelimit-input-tokens-remaining: 12",
                "anthropic-ratelimit-input-tokens-reset: 2026-12-19T22:02:04Z",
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
                "x-codex-primary-reset-at: 1798747201",
                "x-codex-secondary-used-percent: 99",
                "x-codex-secondary-window-minutes: 60",
                "x-codex-secondary-reset-at: 1797717724",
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
                "x-codex-primary-reset-at: 1797724801",
                "x-codex-secondary-used-percent: 99",
                "x-codex-secondary-window-minutes: 60",
                "x-codex-secondary-reset-at: 1797717724",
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
    fn an_admitted_request_counts_in_its_request_budget_and_a_refused_one_finds_it_as_it_was() {
        let budget = [left("key.requests.day", Counts::Requests, 10, 3, Some(60))];
        let headers = |admitted| {
            for_format(DialectId::OpenAiChat, &budget, true, admitted, now())
                .into_iter()
                .find(|(n, _)| n == "x-ratelimit-remaining-requests")
                .map(|(_, v)| v.to_str().unwrap().to_owned())
        };
        assert_eq!(headers(true).as_deref(), Some("2"));
        assert_eq!(headers(false).as_deref(), Some("3"));
        let tokens = [left(
            "key.tokens.day",
            Counts::Tokens(Measure::All),
            100,
            40,
            Some(60),
        )];
        let after = for_format(DialectId::OpenAiChat, &tokens, true, true, now());
        assert!(
            after
                .iter()
                .any(|(n, v)| n == "x-ratelimit-remaining-tokens" && v == "40"),
            "a token budget learns the request's share only once it ends"
        );
    }

    #[test]
    fn a_reset_is_never_named_before_the_limit_frees_up() {
        let at = |now: OffsetDateTime, secs| reset_at(now, secs).unwrap();
        let whole = time::macros::datetime!(2026-12-19 23:00:00 UTC);
        assert_eq!(
            at(whole, 3600),
            time::macros::datetime!(2026-12-20 00:00:00 UTC)
        );
        let inside = time::macros::datetime!(2026-12-19 23:59:59.250 UTC);
        assert_eq!(
            at(inside, 0),
            time::macros::datetime!(2026-12-20 00:00:00 UTC)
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
