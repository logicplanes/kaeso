#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::sync::{Arc, Mutex};

use axum::extract::Path;
use axum::http::{HeaderMap, HeaderValue, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use kaeso_update::RELEASE_WORKFLOW;
use kaeso_updater::source::{Endpoints, Source};
use kaeso_updater::verify::{NO_PROMISE, Sigstore, Subject, Trust, Verify, VerifyError};
use time::OffsetDateTime;

const GATEWAY_ATTESTATIONS: &[u8] = include_bytes!("fixtures/attestations-gateway-0.1.0.json");
const CONSOLE_ATTESTATIONS: &[u8] = include_bytes!("fixtures/attestations-console-0.1.0.json");
const GATEWAY_INDEX: &[u8] = include_bytes!("fixtures/index-gateway-0.1.0.json");
const CONSOLE_INDEX: &[u8] = include_bytes!("fixtures/index-console-0.1.0.json");
const COMMIT: &str = "5388ad0b98aa3d957fea99e200259842bf746680";
const GATEWAY: &str = "ghcr.io/logicplanes/kaeso-gateway";
const CONSOLE: &str = "ghcr.io/logicplanes/kaeso-console";

fn sigstore(identity: &str) -> Sigstore {
    Sigstore::new(
        Trust::embedded().unwrap(),
        identity,
        Source::new(Endpoints::github().unwrap()).unwrap(),
    )
}

fn subject<'a>(name: &'a str, content: &'a [u8], commit: &'a str) -> Subject<'a> {
    Subject {
        name,
        content,
        commit,
    }
}

#[tokio::test]
async fn the_released_images_of_0_1_0_verify_against_the_release_workflow() {
    let s = sigstore(RELEASE_WORKFLOW);
    s.check(
        GATEWAY_ATTESTATIONS,
        subject(GATEWAY, GATEWAY_INDEX, COMMIT),
    )
    .await
    .unwrap();
    s.check(
        CONSOLE_ATTESTATIONS,
        subject(CONSOLE, CONSOLE_INDEX, COMMIT),
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn another_image_another_commit_or_another_workflow_is_untrusted() {
    let s = sigstore(RELEASE_WORKFLOW);
    for (attestations, subject) in [
        (
            GATEWAY_ATTESTATIONS,
            subject(GATEWAY, CONSOLE_INDEX, COMMIT),
        ),
        (
            GATEWAY_ATTESTATIONS,
            subject(CONSOLE, GATEWAY_INDEX, COMMIT),
        ),
        (
            GATEWAY_ATTESTATIONS,
            subject(
                GATEWAY,
                GATEWAY_INDEX,
                "0000000000000000000000000000000000000000",
            ),
        ),
        (
            CONSOLE_ATTESTATIONS,
            subject(GATEWAY, GATEWAY_INDEX, COMMIT),
        ),
    ] {
        let err = s.check(attestations, subject).await.unwrap_err();
        assert!(matches!(err, VerifyError::Untrusted { .. }), "{err}");
    }
    let forked =
        sigstore("https://github.com/someone/kaeso/.github/workflows/release.yml@refs/heads/prod");
    let err = forked
        .check(
            GATEWAY_ATTESTATIONS,
            subject(GATEWAY, GATEWAY_INDEX, COMMIT),
        )
        .await
        .unwrap_err();
    assert!(err.to_string().contains("SubjectAltName"), "{err}");
}

fn tampered(change: impl Fn(&mut serde_json::Value)) -> Vec<u8> {
    let mut doc: serde_json::Value = serde_json::from_slice(GATEWAY_ATTESTATIONS).unwrap();
    change(&mut doc["attestations"][0]["bundle"]);
    serde_json::to_vec(&doc).unwrap()
}

#[tokio::test]
async fn a_tampered_signature_statement_or_log_entry_is_untrusted() {
    let s = sigstore(RELEASE_WORKFLOW);
    let cases = [
        tampered(|b| {
            let sig = b["dsseEnvelope"]["signatures"][0]["sig"]
                .as_str()
                .unwrap()
                .to_owned();
            let flipped = if sig.starts_with('M') {
                sig.replacen('M', "N", 1)
            } else {
                sig.replacen(|_| true, "M", 1)
            };
            b["dsseEnvelope"]["signatures"][0]["sig"] = flipped.into();
        }),
        tampered(|b| {
            b["verificationMaterial"]["tlogEntries"][0]["integratedTime"] = "1792193617".into();
        }),
        tampered(|b| {
            b["verificationMaterial"]["tlogEntries"][0]["logId"]["keyId"] =
                "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=".into();
        }),
    ];
    for doc in cases {
        let err = s
            .check(&doc, subject(GATEWAY, GATEWAY_INDEX, COMMIT))
            .await
            .unwrap_err();
        assert!(matches!(err, VerifyError::Untrusted { .. }), "{err}");
    }
}

#[tokio::test]
async fn a_log_entry_field_the_log_did_not_sign_is_untrusted_under_either_name() {
    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;

    let s = sigstore(RELEASE_WORKFLOW);
    let cases = [
        tampered(|b| {
            let entry = &mut b["verificationMaterial"]["tlogEntries"][0];
            let signed: i64 = entry["integratedTime"].as_str().unwrap().parse().unwrap();
            entry["integrated_time"] = (signed + 60).to_string().into();
        }),
        tampered(|b| {
            let entry = &mut b["verificationMaterial"]["tlogEntries"][0];
            let signed = STANDARD
                .decode(entry["canonicalizedBody"].as_str().unwrap())
                .unwrap();
            let mut body: serde_json::Value = serde_json::from_slice(&signed).unwrap();
            body["never"] = "logged".into();
            entry["canonicalized_body"] = STANDARD.encode(body.to_string()).into();
        }),
        tampered(|b| {
            let mut entry = b["verificationMaterial"]["tlogEntries"][0].clone();
            let signed: i64 = entry["integratedTime"].as_str().unwrap().parse().unwrap();
            entry["integratedTime"] = (signed + 60).to_string().into();
            b["verificationMaterial"]["tlog_entries"] = serde_json::json!([entry]);
        }),
    ];
    for doc in cases {
        let err = s
            .check(&doc, subject(GATEWAY, GATEWAY_INDEX, COMMIT))
            .await
            .unwrap_err();
        assert!(matches!(err, VerifyError::Untrusted { .. }), "{err}");
    }
}

#[tokio::test]
async fn no_attestation_at_all_is_its_own_refusal() {
    let s = sigstore(RELEASE_WORKFLOW);
    let err = s
        .check(
            br#"{"attestations":[]}"#,
            subject(GATEWAY, GATEWAY_INDEX, COMMIT),
        )
        .await
        .unwrap_err();
    assert!(matches!(err, VerifyError::Missing(_)), "{err}");
}

#[test]
fn a_trust_root_without_keys_is_refused() {
    assert!(Trust::parse("{}").is_err());
    assert!(Trust::parse("not json").is_err());
    assert!(Trust::embedded().is_ok());
}

#[tokio::test]
async fn a_bundle_without_a_signed_entry_timestamp_names_what_it_is() {
    let s = sigstore(RELEASE_WORKFLOW);
    let doc = tampered(|b| {
        b["verificationMaterial"]["tlogEntries"][0]
            .as_object_mut()
            .unwrap()
            .remove("inclusionPromise");
    });
    let err = s
        .check(&doc, subject(GATEWAY, GATEWAY_INDEX, COMMIT))
        .await
        .unwrap_err();
    assert!(err.to_string().contains(NO_PROMISE), "{err}");
}

const TRUSTED_ROOT: &str = include_str!("../data/trusted_root.json");

fn root(change: impl Fn(&mut serde_json::Value)) -> Trust {
    let mut doc: serde_json::Value = serde_json::from_str(TRUSTED_ROOT).unwrap();
    change(&mut doc);
    Trust::parse(&doc.to_string()).unwrap()
}

async fn check_with(trust: Trust) -> Result<(), VerifyError> {
    Sigstore::new(
        trust,
        RELEASE_WORKFLOW,
        Source::new(Endpoints::github().unwrap()).unwrap(),
    )
    .check(
        GATEWAY_ATTESTATIONS,
        subject(GATEWAY, GATEWAY_INDEX, COMMIT),
    )
    .await
}

#[tokio::test]
async fn keys_and_authorities_count_only_within_their_validity() {
    let later = "2099-01-01T00:00:00Z";
    let rekor = root(|r| {
        for log in r["tlogs"].as_array_mut().unwrap() {
            log["publicKey"]["validFor"]["start"] = later.into();
        }
    });
    let err = check_with(rekor).await.unwrap_err();
    assert!(
        err.to_string().contains("outside its log key's validity"),
        "{err}"
    );
    let fulcio = root(|r| {
        for ca in r["certificateAuthorities"].as_array_mut().unwrap() {
            ca["validFor"]["end"] = "2022-01-01T00:00:00Z".into();
        }
    });
    let err = check_with(fulcio).await.unwrap_err();
    assert!(err.to_string().contains("for the time of signing"), "{err}");
    let ct = root(|r| {
        for log in r["ctlogs"].as_array_mut().unwrap() {
            log["publicKey"]["validFor"]["start"] = later.into();
        }
    });
    let err = check_with(ct).await.unwrap_err();
    assert!(err.to_string().contains("for the time of signing"), "{err}");
    let mut broken: serde_json::Value = serde_json::from_str(TRUSTED_ROOT).unwrap();
    broken["certificateAuthorities"][0]
        .as_object_mut()
        .unwrap()
        .remove("validFor");
    assert!(Trust::parse(&broken.to_string()).is_err());
}

type Asked = Arc<Mutex<Vec<String>>>;

struct GitHub {
    source: Source,
    asked: Asked,
}

/// GitHub's API and the host it keeps the bundles on, each answering as a test wants. `asked` holds the API version of
/// every request for a list, and the address of every request for a bundle.
async fn github<L, B>(list: L, bundle: B) -> GitHub
where
    L: Fn(&str, &HeaderMap, &str) -> Response + Clone + Send + Sync + 'static,
    B: Fn(&str) -> Response + Clone + Send + Sync + 'static,
{
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/", listener.local_addr().unwrap());
    let asked = Asked::default();
    let (lists, bundles, here) = (asked.clone(), asked.clone(), base.clone());
    let app = axum::Router::new()
        .route(
            "/repos/logicplanes/kaeso/attestations/{subject}",
            get(
                move |Path(subject): Path<String>, uri: Uri, headers: HeaderMap| async move {
                    let version = headers["x-github-api-version"].to_str().unwrap().to_owned();
                    assert_eq!(uri.query(), Some("predicate_type=provenance"));
                    lists.lock().unwrap().push(version);
                    list(&subject, &headers, &here)
                },
            ),
        )
        .route(
            "/bundles/{file}",
            get(move |uri: Uri| async move {
                bundles.lock().unwrap().push(uri.to_string());
                bundle(uri.path())
            }),
        );
    tokio::spawn(async move { axum::serve(listener, app).await });
    let source = Source::new(Endpoints {
        attestations: url::Url::parse(&base)
            .unwrap()
            .join("repos/logicplanes/kaeso/attestations/")
            .unwrap(),
        ..Endpoints::github().unwrap()
    })
    .unwrap();
    GitHub { source, asked }
}

const CURRENT: &str = "2026-03-10";
const WITH_BUNDLES: &str = "2022-11-28";

fn gateway_bundle() -> serde_json::Value {
    serde_json::from_slice::<serde_json::Value>(GATEWAY_ATTESTATIONS).unwrap()["attestations"][0]
        ["bundle"]
        .clone()
}

fn packed(bundle: &serde_json::Value) -> Response {
    snap::raw::Encoder::new()
        .compress_vec(&serde_json::to_vec(bundle).unwrap())
        .unwrap()
        .into_response()
}

fn elsewhere(base: &str) -> Response {
    let url = format!("{base}bundles/1.json.sn?sig=opens-the-file");
    axum::Json(serde_json::json!({ "attestations": [{ "bundle_url": url }] })).into_response()
}

async fn verify(github: &GitHub) -> Result<(), VerifyError> {
    Sigstore::new(
        Trust::embedded().unwrap(),
        RELEASE_WORKFLOW,
        github.source.clone(),
    )
    .verify(subject(GATEWAY, GATEWAY_INDEX, COMMIT))
    .await
}

#[tokio::test]
async fn attestations_are_fetched_from_the_repository_by_digest_with_the_bundles_github_keeps_elsewhere()
 {
    let digest = subject(GATEWAY, GATEWAY_INDEX, COMMIT).sha256();
    let github = github(
        move |asked, _, base| {
            if asked == format!("sha256:{digest}") {
                elsewhere(base)
            } else {
                StatusCode::NOT_FOUND.into_response()
            }
        },
        |_| packed(&gateway_bundle()),
    )
    .await;
    verify(&github).await.unwrap();
    assert_eq!(
        *github.asked.lock().unwrap(),
        [CURRENT, "/bundles/1.json.sn?sig=opens-the-file"]
    );
    assert!(matches!(
        github.source.attestations("0000").await,
        Err(VerifyError::Missing(_))
    ));
}

#[tokio::test]
async fn a_bundle_from_elsewhere_is_checked_like_any_other() {
    let github = github(
        |_, _, base| elsewhere(base),
        |_| {
            let mut bundle = gateway_bundle();
            bundle["verificationMaterial"]["tlogEntries"][0]["integratedTime"] =
                "1792193617".into();
            packed(&bundle)
        },
    )
    .await;
    let err = verify(&github).await.unwrap_err();
    assert!(matches!(err, VerifyError::Untrusted { .. }), "{err}");
}

// GitHub's caches don't tell its API versions apart, so either answer can come to either question.
#[tokio::test]
async fn a_list_that_holds_its_bundles_needs_nothing_else() {
    let github = github(
        |_, _, _| GATEWAY_ATTESTATIONS.into_response(),
        |_| StatusCode::NOT_FOUND.into_response(),
    )
    .await;
    verify(&github).await.unwrap();
    assert_eq!(*github.asked.lock().unwrap(), [CURRENT]);
}

#[tokio::test]
async fn an_install_that_cannot_reach_the_bundles_host_gets_them_in_the_list() {
    let accepts = Arc::new(Mutex::new(Vec::new()));
    let seen = accepts.clone();
    let github = github(
        move |_, headers, base| {
            seen.lock().unwrap().push(headers["accept"].clone());
            if headers["x-github-api-version"] == WITH_BUNDLES {
                GATEWAY_ATTESTATIONS.into_response()
            } else {
                elsewhere(base)
            }
        },
        |_| StatusCode::FORBIDDEN.into_response(),
    )
    .await;
    verify(&github).await.unwrap();
    let asked = github.asked.lock().unwrap().clone();
    assert_eq!(asked.first().unwrap(), CURRENT);
    assert_eq!(asked.last().unwrap(), WITH_BUNDLES);
    let accepts = accepts.lock().unwrap();
    assert_ne!(
        accepts[0], accepts[1],
        "a cache could answer with the first list"
    );
}

#[tokio::test]
async fn bundles_no_version_of_the_api_brings_are_not_fetched_and_the_address_stays_secret() {
    type Bundle = fn(&str) -> Response;
    let cases: [(Bundle, &str); 3] = [
        (|_| StatusCode::FORBIDDEN.into_response(), "answered 403"),
        (|_| "not packed".into_response(), "cannot be read"),
        // Larger than a bundle may be once it is unpacked, and small before.
        (
            |_| {
                let mut bundle = gateway_bundle();
                bundle["padding"] = "x".repeat(1 << 20).into();
                packed(&bundle)
            },
            "cannot be read",
        ),
    ];
    for (bundle, says) in cases {
        let github = github(|_, _, base| elsewhere(base), bundle).await;
        let err = verify(&github).await.unwrap_err();
        assert!(matches!(err, VerifyError::Fetch(..)), "{err}");
        assert!(err.to_string().contains(says), "{err}");
        assert!(err.to_string().contains("on 127.0.0.1"), "{err}");
        assert!(!err.to_string().contains("opens-the-file"), "{err}");
    }
}

// From March 2028 GitHub answers the older version with 410; what is wrong is still the host nobody can reach.
#[tokio::test]
async fn once_the_older_version_is_gone_the_bundles_host_is_what_the_update_names() {
    let github = github(
        |_, headers, base| {
            if headers["x-github-api-version"] == WITH_BUNDLES {
                StatusCode::GONE.into_response()
            } else {
                elsewhere(base)
            }
        },
        |_| StatusCode::FORBIDDEN.into_response(),
    )
    .await;
    let err = verify(&github).await.unwrap_err();
    assert!(
        err.to_string().ends_with("on 127.0.0.1 answered 403"),
        "{err}"
    );
}

#[tokio::test]
async fn a_bundle_is_only_fetched_over_the_api_s_own_scheme() {
    let github = github(
        |_, _, _| {
            axum::Json(
                serde_json::json!({ "attestations": [{ "bundle_url": "file:///etc/passwd" }] }),
            )
            .into_response()
        },
        |_| StatusCode::NOT_FOUND.into_response(),
    )
    .await;
    let err = verify(&github).await.unwrap_err();
    assert!(err.to_string().contains("is not a valid address"), "{err}");
}

#[tokio::test]
async fn github_s_limit_says_when_it_answers_again() {
    let reset = 1_798_043_100;
    let answer = |status: u16, headers: &'static [(&'static str, &'static str)]| {
        move |_: &str, _: &HeaderMap, _: &str| {
            let mut response = StatusCode::from_u16(status).unwrap().into_response();
            for (name, value) in headers {
                response
                    .headers_mut()
                    .insert(*name, HeaderValue::from_static(value));
            }
            response
        }
    };
    let bundle = |_: &str| StatusCode::NOT_FOUND.into_response();
    let used_up: &[_] = &[
        ("x-ratelimit-remaining", "0"),
        ("x-ratelimit-reset", "1798043100"),
    ];
    for status in [403, 429] {
        let github = github(answer(status, used_up), bundle).await;
        let err = verify(&github).await.unwrap_err();
        assert_eq!(
            err.to_string(),
            "GitHub answers no more requests from this address for now; it answers again at 2026-12-23T16:25:00Z"
        );
        let VerifyError::Limited(limit) = err else {
            panic!("{err}")
        };
        assert_eq!(limit.until.unwrap().unix_timestamp(), reset);
        assert_eq!(
            github.asked.lock().unwrap().len(),
            1,
            "it doesn't ask again"
        );
    }

    let before = OffsetDateTime::now_utc().unix_timestamp();
    let soon = github(answer(403, &[("retry-after", "90")]), bundle).await;
    let Err(VerifyError::Limited(limit)) = verify(&soon).await else {
        panic!("not limited")
    };
    let wait = limit.until.unwrap().unix_timestamp() - before;
    assert!((90..150).contains(&wait), "{wait}");

    let unsaid = github(answer(429, &[]), bundle).await;
    let Err(VerifyError::Limited(limit)) = verify(&unsaid).await else {
        panic!("not limited")
    };
    assert_eq!(limit.until, None);

    let left: &[_] = &[
        ("x-ratelimit-remaining", "12"),
        ("x-ratelimit-reset", "1798043100"),
    ];
    let refused = github(answer(403, left), bundle).await;
    let err = verify(&refused).await.unwrap_err();
    assert!(matches!(err, VerifyError::Fetch(..)), "{err}");
}

#[tokio::test]
async fn an_attestation_that_cannot_be_fetched_does_not_hide_the_one_that_verifies() {
    let github = github(
        |_, headers, base| {
            if headers["x-github-api-version"] == WITH_BUNDLES {
                return StatusCode::GONE.into_response();
            }
            axum::Json(serde_json::json!({ "attestations": [
                { "bundle_url": format!("{base}bundles/lost") },
                { "bundle_url": format!("{base}bundles/kept") },
            ] }))
            .into_response()
        },
        |file| match file {
            "/bundles/kept" => packed(&gateway_bundle()),
            _ => StatusCode::NOT_FOUND.into_response(),
        },
    )
    .await;
    verify(&github).await.unwrap();
}

#[tokio::test]
async fn the_logs_first_entry_reaches_the_check_of_the_logs_signature() {
    let s = sigstore(RELEASE_WORKFLOW);
    let first = tampered(|b| {
        b["verificationMaterial"]["tlogEntries"][0]["logIndex"] = "0".into();
    });
    let err = s
        .check(&first, subject(GATEWAY, GATEWAY_INDEX, COMMIT))
        .await
        .unwrap_err();
    assert!(
        err.to_string()
            .ends_with("the transparency log's signature does not match"),
        "{err}"
    );
}
