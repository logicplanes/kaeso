#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

use crate::common;

use axum::response::IntoResponse;
use base64::Engine;
use kaeso_codecs::dispatch;
use kaeso_kpp::{DialectId, ErrorKind, KppError};
use kaeso_server::platform::error::ApiError;
use serde_json::Value;
use sha2::{Digest, Sha256};

fn compose() -> String {
    std::fs::read_to_string(format!(
        "{}/../../deploy/compose.yaml",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

fn config(name: &str) -> String {
    let text = compose();
    let start = text
        .find(&format!("\n  {name}:\n    content: |\n"))
        .unwrap_or_else(|| panic!("compose.yaml has no config {name}"));
    let body = &text[start..];
    let body = &body[body.find("|\n").unwrap() + 2..];
    let mut out = String::new();
    for line in body.lines() {
        if line.is_empty() {
            out.push('\n');
        } else if let Some(rest) = line.strip_prefix("      ") {
            out.push_str(rest);
            out.push('\n');
        } else {
            break;
        }
    }
    out.trim_end_matches('\n').to_owned() + "\n"
}

fn responses(caddyfile: &str) -> Vec<(String, u16)> {
    caddyfile
        .lines()
        .filter_map(|l| {
            let rest = l.trim().strip_prefix("respond `")?;
            let (body, status) = rest.split_once("` ")?;
            Some((body.to_owned(), status.trim().parse().unwrap()))
        })
        .collect()
}

fn unavailable(caddyfile: &str) -> Vec<(String, u16)> {
    let all = responses(caddyfile);
    all.into_iter().filter(|(_, s)| *s != 404).collect()
}

#[tokio::test]
async fn both_edges_answer_the_rest_of_the_model_apis_host_as_the_gateway_does() {
    let gateway =
        ApiError::NotFound("This address serves only the model API.".into()).into_response();
    let body = axum::body::to_bytes(gateway.into_body(), 1 << 16)
        .await
        .unwrap();
    let answer: Value = serde_json::from_slice(&body).unwrap();
    let paths = "@model_api path /v1 /v1/* /v1beta /v1beta/* /v2 /v2/*";
    for caddyfile in [config("caddyfile"), edge_caddyfile()] {
        assert_eq!(matcher(&caddyfile, "model_api"), paths);
        let refused: Vec<Value> = responses(&caddyfile)
            .into_iter()
            .filter(|(_, status)| *status == 404)
            .map(|(body, _)| serde_json::from_str(&body).unwrap())
            .collect();
        assert_eq!(refused, std::slice::from_ref(&answer));
    }
}

fn messages(caddyfile: &str) -> Vec<String> {
    caddyfile
        .lines()
        .filter_map(|l| {
            let l = l.trim().strip_prefix("vars ")?;
            let start = l.find('"')?;
            Some(l[start + 1..l.len() - 1].to_owned())
        })
        .collect()
}

#[test]
fn the_edge_answers_each_api_in_the_gateways_own_error_format() {
    let caddyfile = config("caddyfile");
    let bodies = unavailable(&caddyfile);
    assert_eq!(bodies.len(), 7, "{bodies:?}");
    let texts = messages(&caddyfile);
    assert_eq!(texts.len(), 2, "{texts:?}");
    let anthropic = caddyfile
        .lines()
        .find(|l| l.trim().starts_with("@anthropic "))
        .unwrap();
    for path in [
        "'/v1/decisions'",
        "'/v1/systemone'",
        "'/v1/embeddings'",
        "'/v1/rerank'",
    ] {
        assert!(
            anthropic.contains(path),
            "an Anthropic-Version header must not turn {path} errors into Anthropic's shape"
        );
    }
    for message in &texts {
        assert_eq!(common::copy::sent_problem(message), None, "{message}");
        let filled: Vec<(Value, u16)> = bodies
            .iter()
            .map(|(b, s)| {
                (
                    serde_json::from_str(&b.replace("{vars.message}", message)).unwrap(),
                    *s,
                )
            })
            .collect();
        let platform = ApiError::Unavailable(message.clone()).into_response();
        assert_eq!(filled[0].1, platform.status().as_u16());
        let platform_body = tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(axum::body::to_bytes(platform.into_body(), 1 << 16))
            .unwrap();
        assert_eq!(
            filled[0].0,
            serde_json::from_slice::<Value>(&platform_body).unwrap()
        );
        for (dialect, (body, status)) in [
            (DialectId::AnthropicMessages, &filled[1]),
            (DialectId::Gemini, &filled[2]),
            (DialectId::SystemOne, &filled[3]),
            (DialectId::CohereRerank, &filled[4]),
            (DialectId::ElevenLabs, &filled[5]),
            (DialectId::OpenAiChat, &filled[6]),
        ] {
            let encoded = dispatch::encode_error(
                dialect,
                &KppError::new(ErrorKind::Overloaded, message.clone()),
            );
            assert_eq!(*status, encoded.status, "{dialect:?}");
            assert_eq!(
                *body,
                serde_json::from_slice::<Value>(&encoded.body).unwrap(),
                "{dialect:?}"
            );
        }
    }
}

fn matcher(caddyfile: &str, name: &str) -> String {
    caddyfile
        .lines()
        .find(|l| l.trim().starts_with(&format!("@{name} ")))
        .unwrap_or_else(|| panic!("no matcher @{name}"))
        .trim()
        .to_owned()
}

fn edge_caddyfile() -> String {
    std::fs::read_to_string(format!(
        "{}/../../deploy/console/edge.Caddyfile",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

#[test]
fn the_edge_takes_the_client_address_from_the_nearest_untrusted_hop() {
    let edge = edge_caddyfile();
    let servers: Vec<&str> = edge
        .lines()
        .map(str::trim)
        .skip_while(|l| *l != "servers {")
        .skip(1)
        .take_while(|l| *l != "}")
        .filter(|l| !l.starts_with('#'))
        .collect();
    assert_eq!(
        servers,
        [
            "trusted_proxies static {$KAESO_EDGE_TRUSTED_PROXIES:private_ranges}",
            "trusted_proxies_strict",
            "client_ip_headers {$KAESO_EDGE_CLIENT_IP_HEADERS:X-Forwarded-For}",
        ],
        "X-Forwarded-For is read from the right, so a proxy that appends to it names the caller"
    );
    let forwarded: Vec<&str> = edge
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("header_up X-Forwarded-For"))
        .collect();
    assert_eq!(
        forwarded, ["header_up X-Forwarded-For {client_ip}"; 2],
        "the gateway and the console get one address"
    );
}

// A model call costs money, so Caddy tries again only while it has no connection to a gateway. In the
// Compose package it leaves a gateway that refused one out for `fail_duration`; were that longer than
// the tries, requests would fail while the only gateway left is one that refused as it started.
#[test]
fn both_edges_try_again_only_while_they_have_no_connection() {
    let tries = |caddyfile: &str| -> Vec<String> {
        caddyfile
            .lines()
            .map(str::trim)
            .skip_while(|l| *l != "(gateway) {")
            .take_while(|l| !l.starts_with("transport"))
            .skip_while(|l| !l.starts_with("fail_duration") && !l.starts_with("lb_try"))
            .filter(|l| !l.starts_with('#'))
            .take_while(|l| !l.starts_with("flush_interval"))
            .map(str::to_owned)
            .collect()
    };
    let only_without_a_connection = [
        "lb_try_interval 250ms",
        "lb_retry_match {",
        "expression false",
        "}",
    ];
    let compose = tries(&config("caddyfile"));
    assert_eq!(compose[..2], ["fail_duration 1s", "lb_retries 5"]);
    assert_eq!(compose[2..], only_without_a_connection);
    let edge = tries(&edge_caddyfile());
    assert_eq!(edge[..1], ["lb_try_duration 1250ms"]);
    assert_eq!(edge[1..], only_without_a_connection);
}

#[test]
fn gemini_calls_under_v1_and_requests_with_geminis_key_get_geminis_shape() {
    let edge = edge_caddyfile();
    let gemini = matcher(&config("caddyfile"), "gemini");
    assert_eq!(gemini, matcher(&edge, "gemini"));
    let methods: Vec<&str> = kaeso_codecs::gemini::GeminiAction::ALL
        .iter()
        .map(|a| a.as_str())
        .collect();
    assert!(
        gemini.contains(&format!(
            "path_regexp('^/v1/models/.+:({})$')",
            methods.join("|")
        )),
        "every Gemini method under /v1/models, and no other: {gemini}"
    );
    for part in [
        "path('/v1beta', '/v1beta/*')",
        "header({'X-Goog-Api-Key': '*'}) || query({'key': '*'})",
        "!header({'Authorization': '*'})",
        "path('/v1/models', '/v1/models/*', '/v1/decisions')",
    ] {
        assert!(gemini.contains(part), "{part} missing in {gemini}");
    }
}

fn inline(page: &str, tag: &str) -> String {
    let open = format!("<{tag}>");
    let start = page.find(&open).unwrap() + open.len();
    let end = page[start..].find(&format!("</{tag}>")).unwrap() + start;
    page[start..end].to_owned()
}

fn hash(text: &str) -> String {
    format!(
        "'sha256-{}'",
        base64::engine::general_purpose::STANDARD.encode(Sha256::digest(text.as_bytes()))
    )
}

#[test]
fn the_updating_page_is_allowed_exactly_its_own_style_and_script() {
    let page = config("updating_page");
    let caddyfile = config("caddyfile");
    let csp = caddyfile
        .lines()
        .find_map(|l| l.trim().strip_prefix("header Content-Security-Policy "))
        .unwrap()
        .trim_matches('"')
        .to_owned();
    assert!(csp.starts_with("default-src 'none';"), "{csp}");
    assert!(
        csp.contains(&format!("style-src {};", hash(&inline(&page, "style")))),
        "{csp}"
    );
    assert!(
        csp.contains(&format!("script-src {};", hash(&inline(&page, "script")))),
        "{csp}"
    );
    assert!(csp.contains("connect-src 'self';"));
    assert_eq!(page.matches("<style>").count(), 1);
    assert_eq!(page.matches("<script>").count(), 1);
}

#[test]
fn the_updating_page_loads_nothing_from_elsewhere_and_speaks_three_languages() {
    let page = config("updating_page");
    for forbidden in ["src=", "href=", "http:", "https:", "@import", "url("] {
        assert!(!page.contains(forbidden), "the page contains {forbidden}");
    }
    let script = inline(&page, "script");
    let keys = |lang: &str| -> Vec<String> {
        let start = script.find(&format!("{lang}: {{")).unwrap();
        let block = &script[start..start + script[start..].find("\n    }").unwrap()];
        block
            .lines()
            .skip(1)
            .filter_map(|l| l.trim().split_once(':').map(|(k, _)| k.to_owned()))
            .collect()
    };
    let english = keys("en");
    assert!(english.len() >= 10, "{english:?}");
    assert_eq!(keys("de"), english);
    assert_eq!(keys("\"zh-CN\""), english);
    assert!(page.starts_with("<!doctype html>\n<html lang=\"en\">"));
}
