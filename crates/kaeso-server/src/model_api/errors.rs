use std::time::Duration;

use axum::body::Body;
use axum::http::{HeaderName, HeaderValue, StatusCode};
use axum::response::Response;
use kaeso_codecs::{dispatch, names_in_header};
use kaeso_kpp::{DialectId, ErrorKind, KppError, Retry};

use crate::http::request_id;

pub const MODEL_HEADER: &str = "kaeso-model";
pub const PROVIDER_HEADER: &str = "kaeso-provider";
pub const LEFT_OUT_HEADER: &str = "kaeso-left-out";
pub const ADAPTED_HEADER: &str = "kaeso-adapted";
pub const ROUTE_HEADER: &str = "kaeso-route";
pub const TIMING_HEADER: &str = "server-timing";
pub const UPSTREAM_REQUEST_ID_HEADER: &str = "kaeso-upstream-request-id";
pub const DEPRECATION_HEADER: &str = "deprecation";
pub const SUNSET_HEADER: &str = "sunset";

#[derive(Clone, Debug, Default)]
pub struct Served {
    pub model: Option<String>,
    pub provider: Option<String>,
    pub left_out: Vec<String>,
    pub adapted: Vec<String>,
    pub route: Vec<Walked>,
    /// The id the provider gave its answer, for its support: `request-id`, `x-request-id` or
    /// Cloudflare AI Gateway's `cf-aig-log-id`. Absent on a cache hit and before any answer.
    pub upstream_request_id: Option<String>,
    /// The turn state a ChatGPT account's reply hands out, sealed for the app that sends it back.
    pub turn_state: Option<String>,
    /// For a model its provider retires: the dates and links its replies carry.
    pub lifecycle: Option<LifecycleHeaders>,
}

/// What a reply of a deprecated model says about its retirement.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LifecycleHeaders {
    pub deprecated_on: Option<time::Date>,
    pub shutdown_on: Option<time::Date>,
    /// The replacement's page.
    pub successor: Option<String>,
    /// The provider's announcement.
    pub announcement: Option<String>,
}

impl LifecycleHeaders {
    /// `Deprecation` as an RFC 9651 date (`@` and Unix seconds), `Sunset` as an HTTP date and
    /// `Link` with `successor-version` and `deprecation` relations.
    pub fn stamp(&self, resp: &mut Response) {
        if let Some(d) = self.deprecated_on {
            let at = d.midnight().assume_utc().unix_timestamp();
            if let Ok(v) = HeaderValue::from_str(&format!("@{at}")) {
                resp.headers_mut().insert(DEPRECATION_HEADER, v);
            }
        }
        if let Some(d) = self.shutdown_on
            && let Ok(v) = HeaderValue::from_str(&http_date(d))
        {
            resp.headers_mut().insert(SUNSET_HEADER, v);
        }
        let links: Vec<String> = [
            self.successor
                .as_ref()
                .map(|u| format!("<{u}>; rel=\"successor-version\"")),
            self.announcement
                .as_ref()
                .map(|u| format!("<{u}>; rel=\"deprecation\"; type=\"text/html\"")),
        ]
        .into_iter()
        .flatten()
        .collect();
        if !links.is_empty()
            && let Ok(v) = HeaderValue::from_str(&links.join(", "))
        {
            resp.headers_mut().append(axum::http::header::LINK, v);
        }
    }
}

/// An IMF-fixdate at midnight UTC, as `Sunset` takes it.
pub fn http_date(d: time::Date) -> String {
    d.format(time::macros::format_description!(
        "[weekday repr:short], [day] [month repr:short] [year] 00:00:00 GMT"
    ))
    .unwrap_or_default()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Walked {
    pub path: String,
    pub model: Option<String>,
    pub tried: Option<Tried>,
    /// Set for a `best` step, which names no model of its own.
    pub best: Option<super::hooks::Chose>,
    /// Set for a `classify` step: the label its decision model gave the request.
    pub classified: Option<super::hooks::Classified>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tried {
    pub status: u16,
    pub duration_ms: Option<u64>,
    /// How many requests the step sent: its retries and the keys of the project's pool it tried.
    pub tries: u32,
}

pub fn stamp(resp: &mut Response, served: &Served) {
    if let Some(m) = &served.model
        && let Ok(v) = HeaderValue::from_str(m)
    {
        resp.headers_mut().insert(MODEL_HEADER, v);
    }
    if let Some(p) = &served.provider
        && let Ok(v) = HeaderValue::from_str(p)
    {
        resp.headers_mut().insert(PROVIDER_HEADER, v);
    }
    if !served.left_out.is_empty()
        && let Ok(v) = HeaderValue::from_str(&names_in_header(&served.left_out))
    {
        resp.headers_mut().insert(LEFT_OUT_HEADER, v);
    }
    if !served.adapted.is_empty()
        && let Ok(v) = HeaderValue::from_str(&names_in_header(&served.adapted))
    {
        resp.headers_mut().insert(ADAPTED_HEADER, v);
    }
    if let Some(id) = &served.upstream_request_id
        && let Ok(v) = HeaderValue::from_str(id)
    {
        resp.headers_mut().insert(UPSTREAM_REQUEST_ID_HEADER, v);
    }
    if let Some(state) = &served.turn_state
        && let Ok(mut v) = HeaderValue::from_str(state)
    {
        v.set_sensitive(true);
        resp.headers_mut().insert(super::affinity::TURN_STATE, v);
    }
    if let Some(l) = &served.lifecycle {
        l.stamp(resp);
    }
    stamp_route(resp, &served.route);
}

/// How much of each enforced rate limit and hard budget the app has left, as an RFC 9651 list:
/// `"key.requests.minute";limit=60;remaining=41;reset=17`. Spend is a USD string.
pub const LIMITS_HEADER: &str = "kaeso-limits";

/// The `kaeso-limits` value for what admission found; spend only for someone who may see costs.
pub fn limits_header(left: &[super::hooks::Left], with_spend: bool) -> Option<HeaderValue> {
    let usd = |nano: i64| {
        let d = rust_decimal::Decimal::new(nano, 9).normalize();
        format!("\"{d}\"")
    };
    let items: Vec<String> = left
        .iter()
        .filter(|l| with_spend || !l.spend)
        .map(|l| {
            let mut item = format!("\"{}\"", l.name);
            if l.model {
                item.push_str(";model");
            }
            if l.provider {
                item.push_str(";provider");
            }
            if l.spend {
                item.push_str(&format!(
                    ";limit={};remaining={}",
                    usd(l.limit),
                    usd(l.remaining)
                ));
            } else {
                item.push_str(&format!(";limit={};remaining={}", l.limit, l.remaining));
            }
            if let Some(reset) = l.reset {
                item.push_str(&format!(";reset={reset}"));
            }
            item
        })
        .collect();
    if items.is_empty() {
        return None;
    }
    HeaderValue::from_str(&items.join(", ")).ok()
}

pub fn stamp_route(resp: &mut Response, route: &[Walked]) {
    if let Some(v) = route_header(route) {
        resp.headers_mut().insert(ROUTE_HEADER, v);
    }
}

// An RFC 9651 structured-field list: each step as a string with parameters, so apps can
// parse it with any structured-field library.
fn route_header(route: &[Walked]) -> Option<HeaderValue> {
    if route.is_empty() {
        return None;
    }
    let items: Vec<String> = route
        .iter()
        .map(|w| {
            let mut item = sf_string(&w.path).unwrap_or_else(|| "\"\"".to_owned());
            if let Some(best) = &w.best {
                item.push_str(&chose(best));
                return item;
            }
            if let Some(c) = &w.classified {
                item.push_str(&labelled(c));
                return item;
            }
            if let Some(model) = w.model.as_deref().and_then(sf_string) {
                item.push_str(";model=");
                item.push_str(&model);
            }
            match w.tried {
                Some(t) => {
                    item.push_str(&format!(";status={}", t.status));
                    if let Some(ms) = t.duration_ms {
                        item.push_str(&format!(";dur={ms}"));
                    }
                    if t.tries > 1 {
                        item.push_str(&format!(";tries={}", t.tries));
                    }
                }
                None => item.push_str(";skipped"),
            }
            item
        })
        .collect();
    HeaderValue::from_str(&items.join(", ")).ok()
}

// A `best` step's parameters: what it compared by, the branch it took first and each
// branch's number as `b0`, `b1`, …: milliseconds to the first token, output tokens per
// second, billionths of a US dollar, or requests in flight. A branch without a number
// has no parameter.
fn chose(best: &super::hooks::Chose) -> String {
    use kaeso_core::catalogue::route::BestBy;
    let mut out = format!(";by={};branch={}", best.by.as_str(), best.branch);
    if best.explored {
        out.push_str(";explored");
    }
    for (i, b) in best.branches.iter().enumerate() {
        let Some(value) = b.value else { continue };
        match best.by {
            BestBy::Throughput => {
                out.push_str(&format!(";b{i}={}.{:03}", value / 1000, value % 1000));
            }
            _ => out.push_str(&format!(";b{i}={value}")),
        }
    }
    out
}

// A `classify` step's parameters: its decision model, the label (`else` without one), the
// label's probability in percent, `cached` for a label an earlier request was given, and why the
// request took `else`. `dur` is the time the step waited, in milliseconds.
fn labelled(c: &super::hooks::Classified) -> String {
    let mut out = ";classify".to_owned();
    if let Some(model) = c.model.as_deref().and_then(sf_string) {
        out.push_str(";model=");
        out.push_str(&model);
    }
    out.push_str(";label=");
    out.push_str(&sf_string(&c.label).unwrap_or_else(|| "\"else\"".to_owned()));
    if let Some(bp) = c.basis_points {
        out.push_str(&format!(";p={}", (u32::from(bp) + 50) / 100));
    }
    if c.cached {
        out.push_str(";cached");
    }
    if let Some(why) = c.unclassified {
        out.push_str(";else=");
        out.push_str(&format!("\"{}\"", why.as_str()));
    }
    out.push_str(&format!(";dur={}", c.duration_ms));
    out
}

fn sf_string(text: &str) -> Option<String> {
    if !text.chars().all(|c| matches!(c, ' '..='~')) {
        return None;
    }
    Some(format!(
        "\"{}\"",
        text.replace('\\', "\\\\").replace('"', "\\\"")
    ))
}

pub fn server_timing(
    upload: Option<Duration>,
    kaeso: Duration,
    upstream: Option<Duration>,
) -> HeaderValue {
    use std::fmt::Write;
    let mut value = String::with_capacity(80);
    for (name, d) in [
        ("upload", upload),
        ("kaeso", Some(kaeso)),
        ("upstream", upstream),
    ] {
        let Some(d) = d else { continue };
        if !value.is_empty() {
            value.push_str(", ");
        }
        let micros = d.as_nanos().saturating_add(500) / 1000;
        let _ = write!(value, "{name};dur={}.{:03}", micros / 1000, micros % 1000);
    }
    HeaderValue::from_str(&value).unwrap_or_else(|_| HeaderValue::from_static("kaeso"))
}

pub fn respond(dialect: DialectId, err: &KppError, served: &Served) -> Response {
    respond_for(dialect, kaeso_codecs::ErrorReader::App, err, served)
}

/// [`respond`] in the shape the client that sent the request shows best.
pub fn respond_for(
    dialect: DialectId,
    reader: kaeso_codecs::ErrorReader,
    err: &KppError,
    served: &Served,
) -> Response {
    let clean = super::pipeline::without_key_fragments(err.clone());
    let id = request_id::current().map(|id| id.to_string());
    let encoded = dispatch::encode_error_for_reader(dialect, &clean, id.as_deref(), reader);
    let mut resp = Response::new(Body::from(encoded.body));
    // The codecs choose a status by the error's kind, and no kind means 415: the gateway's own
    // refusal of a content encoding keeps it, as a refused method keeps 405, and its refusals of
    // a retired model and of an address that doesn't serve the model API keep 410 and 421.
    *resp.status_mut() = match clean.status {
        Some(415) if clean.origin.is_none() => StatusCode::UNSUPPORTED_MEDIA_TYPE,
        Some(410) if clean.origin.is_none() => StatusCode::GONE,
        Some(421) if clean.origin.is_none() => StatusCode::MISDIRECTED_REQUEST,
        _ => StatusCode::from_u16(encoded.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
    };
    for (name, value) in encoded.headers.iter() {
        if let (Ok(n), Ok(v)) = (
            HeaderName::from_bytes(name.as_bytes()),
            HeaderValue::from_str(value),
        ) {
            resp.headers_mut().append(n, v);
        }
    }
    stamp(&mut resp, served);
    resp
}

pub fn error(kind: ErrorKind, status: u16, message: impl Into<String>) -> KppError {
    KppError::new(kind, message).with_status(status)
}

// PostgreSQL and Valkey answer again within seconds of a blip or a restart, and rebuilding the limit counters takes
// about as long, so an app that waits this long and tries again usually gets through.
pub(crate) const STORE_RETRY_AFTER: Duration = Duration::from_secs(5);

/// What Kaeso itself needs for the request can't be reached. It isn't the provider's error, which some formats answer
/// with 500: every format has a way to say that trying again soon is worth it.
pub(crate) fn unavailable(message: impl Into<String>) -> KppError {
    error(ErrorKind::Overloaded, 503, message).with_retry_after(STORE_RETRY_AFTER)
}

/// The provider has begun the work and Kaeso can't keep it: the same request again would begin, and cost, another one.
pub(crate) fn unkept(message: &str) -> KppError {
    error(ErrorKind::ProviderError, 503, message).with_retry(Retry::Futile)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_timing_gives_milliseconds_to_the_microsecond() {
        let value = server_timing(
            Some(Duration::from_secs(2)),
            Duration::from_nanos(249_600),
            Some(Duration::from_nanos(20_004_499)),
        );
        assert_eq!(
            value,
            "upload;dur=2000.000, kaeso;dur=0.250, upstream;dur=20.004"
        );
        assert_eq!(
            server_timing(None, Duration::from_millis(1), None),
            "kaeso;dur=1.000"
        );
    }

    fn step(path: &str, model: Option<&str>, tried: Option<Tried>) -> Walked {
        Walked {
            path: path.to_owned(),
            model: model.map(str::to_owned),
            tried,
            best: None,
            classified: None,
        }
    }

    #[test]
    fn the_route_header_shows_what_a_best_step_chose_and_by_which_numbers() {
        use crate::model_api::hooks::{Chose, ChoseBranch};
        use kaeso_core::catalogue::route::BestBy;
        let branch = |value: Option<u64>| ChoseBranch {
            model: None,
            value,
            samples: None,
        };
        let best = |by, branch_taken, explored, values: &[Option<u64>]| Walked {
            path: "route".to_owned(),
            model: None,
            tried: None,
            best: Some(Chose {
                path: "route".to_owned(),
                by,
                branch: branch_taken,
                explored,
                branches: values.iter().copied().map(branch).collect(),
            }),
            classified: None,
        };
        let header = |w: Walked| route_header(&[w]).unwrap().to_str().unwrap().to_owned();
        assert_eq!(
            header(best(
                BestBy::Latency,
                1,
                false,
                &[Some(812), Some(304), None]
            )),
            r#""route";by=latency;branch=1;b0=812;b1=304"#
        );
        assert_eq!(
            header(best(
                BestBy::Throughput,
                2,
                true,
                &[Some(42_500), None, Some(7)]
            )),
            r#""route";by=throughput;branch=2;explored;b0=42.500;b2=0.007"#
        );
        assert_eq!(
            header(best(BestBy::Cost, 0, false, &[Some(1200), Some(98_000)])),
            r#""route";by=cost;branch=0;b0=1200;b1=98000"#
        );
        assert_eq!(
            header(best(BestBy::LeastBusy, 0, false, &[Some(0), Some(3)])),
            r#""route";by=least_busy;branch=0;b0=0;b1=3"#
        );
    }

    #[test]
    fn the_route_header_names_each_label_and_why_a_request_took_else() {
        use crate::model_api::hooks::Classified;
        use kaeso_core::catalogue::route::Unclassified;
        let walked = |label: &str, bp, cached, why, dur| Walked {
            path: "route".to_owned(),
            model: Some("perplexity/pplx-decider-flash-v1.2".to_owned()),
            tried: None,
            best: None,
            classified: Some(Classified {
                path: "route".to_owned(),
                model: Some("perplexity/pplx-decider-flash-v1.2".to_owned()),
                label: label.to_owned(),
                unclassified: why,
                basis_points: bp,
                cached,
                duration_ms: dur,
                request_id: None,
            }),
        };
        let header = |w: Walked| route_header(&[w]).unwrap().to_str().unwrap().to_owned();
        assert_eq!(
            header(walked("complex", Some(9_051), false, None, 184)),
            r#""route";classify;model="perplexity/pplx-decider-flash-v1.2";label="complex";p=91;dur=184"#
        );
        assert_eq!(
            header(walked("simple", None, true, None, 1)),
            r#""route";classify;model="perplexity/pplx-decider-flash-v1.2";label="simple";cached;dur=1"#
        );
        assert_eq!(
            header(walked(
                "else",
                Some(4_400),
                false,
                Some(Unclassified::Unsure),
                212
            )),
            r#""route";classify;model="perplexity/pplx-decider-flash-v1.2";label="else";p=44;else="unsure";dur=212"#
        );
        assert_eq!(
            header(walked(
                "else",
                None,
                false,
                Some(Unclassified::Timeout),
                1500
            )),
            r#""route";classify;model="perplexity/pplx-decider-flash-v1.2";label="else";else="timeout";dur=1500"#
        );
    }

    #[test]
    fn the_route_header_is_a_structured_field_list_of_the_steps_tried() {
        assert!(route_header(&[]).is_none());
        let value = route_header(&[
            step("route", None, None),
            step(
                "route.fallback",
                Some("anthropic/claude-sonnet-4-5"),
                Some(Tried {
                    status: 529,
                    duration_ms: Some(1204),
                    tries: 2,
                }),
            ),
            step(
                "route.fallback.fallback",
                Some("custom/a \"quoted\" \\ model"),
                Some(Tried {
                    status: 200,
                    duration_ms: None,
                    tries: 1,
                }),
            ),
            step(
                "route.else",
                Some("custom/modèle"),
                Some(Tried {
                    status: 200,
                    duration_ms: None,
                    tries: 1,
                }),
            ),
        ])
        .unwrap();
        assert_eq!(
            value.to_str().unwrap(),
            r#""route";skipped, "route.fallback";model="anthropic/claude-sonnet-4-5";status=529;dur=1204;tries=2, "route.fallback.fallback";model="custom/a \"quoted\" \\ model";status=200, "route.else";status=200"#
        );
    }
}
