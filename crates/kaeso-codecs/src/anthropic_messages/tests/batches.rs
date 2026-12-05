use kaeso_kpp::{ErrorKind, Reply, Request, StreamMode};
use serde_json::{Value, json};

use super::*;
use crate::anthropic_messages::batches::{
    self, BatchOutcome, BatchStatus, EncodedLine, MessageBatch,
};

const FOLDER: &str = "batches";

fn fixture(name: &str, extension: &str) -> Vec<u8> {
    fixtures(DIALECT, FOLDER, extension)
        .into_iter()
        .find(|(n, _)| n == name)
        .unwrap_or_else(|| panic!("no fixture {name}"))
        .1
}

fn result_ctx() -> EgressCtx {
    EgressCtx::for_kind(RequestKind::Generate, StreamMode::Off)
}

fn encode_ctx() -> EncodeCtx {
    EncodeCtx::new(RequestKind::Generate, StreamMode::Off)
}

fn create(body: Value) -> Result<Vec<batches::BatchRequest>, kaeso_kpp::KppError> {
    batches::decode_create(&serde_json::to_vec(&body).unwrap(), &HeaderList::new())
}

fn params() -> Value {
    json!({"model": "claude-opus-5-5", "max_tokens": 16, "messages": [{"role": "user", "content": "Hi"}]})
}

#[test]
fn every_create_fixture_decodes_each_params_to_kpp_and_encodes_it_again() {
    for (name, body) in fixtures(DIALECT, FOLDER, "json") {
        if !name.starts_with("create") {
            continue;
        }
        let requests = batches::decode_create(&body, &HeaderList::new())
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        let lines: Vec<EncodedLine> = requests
            .iter()
            .map(|r| {
                assert!(matches!(r.request, Request::Generate(_)), "{name}");
                let (enc, _) = encode(&r.request);
                EncodedLine::new(r.custom_id.clone(), enc)
            })
            .collect();
        let out = batches::encode_create(&lines).unwrap();
        assert_eq!(out.method, "POST");
        assert_eq!(out.path, "/v1/messages/batches");
        assert!(
            out.headers
                .iter()
                .any(|(k, v)| k == "anthropic-version" && v == ANTHROPIC_VERSION)
        );
        assert_json_eq(&name, &body, &out.body);
    }
}

#[test]
fn create_reads_the_typed_request_of_a_line() {
    let requests =
        batches::decode_create(&fixture("create-doc", "json"), &HeaderList::new()).unwrap();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[1].custom_id, "my-second-request");
    let Request::Generate(r) = &requests[1].request else {
        panic!()
    };
    assert_eq!(r.model, "claude-opus-5-5");
    assert_eq!(r.sampling.max_output_tokens, Some(1024));
}

#[test]
fn create_refuses_what_a_batch_cannot_hold() {
    let cases = [
        (json!({}), "requests"),
        (json!({"requests": []}), "requests"),
        (
            json!({"requests": [{"params": params()}]}),
            "requests.0.custom_id",
        ),
        (
            json!({"requests": [{"custom_id": "", "params": params()}]}),
            "requests.0.custom_id",
        ),
        (
            json!({"requests": [{"custom_id": "has space", "params": params()}]}),
            "requests.0.custom_id",
        ),
        (
            json!({"requests": [{"custom_id": "a".repeat(65), "params": params()}]}),
            "requests.0.custom_id",
        ),
        (
            json!({"requests": [
                {"custom_id": "a", "params": params()},
                {"custom_id": "a", "params": params()},
            ]}),
            "requests.1.custom_id",
        ),
        (
            json!({"requests": [{"custom_id": "a"}]}),
            "requests.0.params",
        ),
        (
            json!({"requests": [{"custom_id": "a", "params": {"model": "m", "messages": []}}]}),
            "requests.0.params.max_tokens",
        ),
        (
            json!({"requests": [{"custom_id": "a", "params": params(), "x_other": 1}]}),
            "requests.0.x_other",
        ),
        (
            json!({"requests": [{"custom_id": "a", "params": params()}], "x_other": 1}),
            "x_other",
        ),
    ];
    for (body, param) in cases {
        let err = create(body.clone()).unwrap_err();
        assert_eq!(err.kind, ErrorKind::InvalidRequest, "{body}");
        assert_eq!(err.param.as_deref(), Some(param), "{body}: {}", err.message);
    }
}

#[test]
fn create_refuses_what_a_batch_request_cannot_take() {
    for (field, value) in [
        ("stream", json!(true)),
        ("max_tokens", json!(0)),
        ("speed", json!("fast")),
        ("fallbacks", json!([{"model": "claude-sonnet-5-5"}])),
    ] {
        let mut p = params();
        p[field] = value;
        let err = create(json!({"requests": [{"custom_id": "a", "params": p}]})).unwrap_err();
        assert_eq!(err.kind, ErrorKind::InvalidRequest, "{field}");
        assert_eq!(
            err.param.as_deref(),
            Some(format!("requests.0.params.{field}").as_str()),
            "{field}: {}",
            err.message
        );
    }
    let mut p = params();
    p["stream"] = json!(false);
    assert!(create(json!({"requests": [{"custom_id": "a", "params": p}]})).is_ok());
}

#[test]
fn every_batch_fixture_round_trips() {
    let mut n = 0;
    for (name, body) in fixtures(DIALECT, FOLDER, "json") {
        if ["create", "list", "deleted"]
            .iter()
            .any(|prefix| name.starts_with(prefix))
        {
            continue;
        }
        let batch = batches::decode_batch(&body).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_json_eq(&name, &body, &batches::encode_batch(&batch).unwrap());
        n += 1;
    }
    assert_eq!(n, 4);
}

#[test]
fn every_list_fixture_round_trips() {
    let mut n = 0;
    for (name, body) in fixtures(DIALECT, FOLDER, "json") {
        if !name.starts_with("list") {
            continue;
        }
        let list = batches::decode_batch_list(&body).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_json_eq(&name, &body, &batches::encode_batch_list(&list).unwrap());
        n += 1;
    }
    assert_eq!(n, 2);
}

#[test]
fn a_deleted_batch_round_trips_and_is_typed() {
    let body = fixture("deleted-doc", "json");
    let deleted = batches::decode_deleted(&body).unwrap();
    assert_eq!(deleted.id, "msgbatch_013Zva2CMHLNnXjNJJKqJ2EF");
    assert_json_eq(
        "deleted-doc",
        &body,
        &batches::encode_deleted(&deleted).unwrap(),
    );
    let built: Value = serde_json::from_slice(
        &batches::encode_deleted(&batches::DeletedBatch::new("msgbatch_kso")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        built,
        json!({"id": "msgbatch_kso", "type": "message_batch_deleted"})
    );
    let other = br#"{"id":"msgbatch_1","type":"x_future_deleted","x_extra":1}"#;
    assert_json_eq(
        "other type",
        other,
        &batches::encode_deleted(&batches::decode_deleted(other).unwrap()).unwrap(),
    );
    let err = batches::decode_deleted(b"{}").unwrap_err();
    assert_eq!(err.kind, ErrorKind::ProviderError);
}

#[test]
fn a_batch_is_typed() {
    let b = batches::decode_batch(&fixture("batch-ended", "json")).unwrap();
    assert_eq!(b.id, "msgbatch_01HkcTjaV5uDC8jWR4ZsDV8d");
    assert_eq!(b.status, BatchStatus::Ended);
    assert_eq!(
        (b.counts.succeeded, b.counts.errored, b.counts.processing),
        (1, 1, 0)
    );
    assert_eq!(b.ended_at.as_deref(), Some("2024-09-24T18:41:10.552301Z"));
    assert!(b.results_url.as_deref().unwrap().ends_with("/results"));
    let canceling = batches::decode_batch(&fixture("batch-canceling", "json")).unwrap();
    assert_eq!(canceling.status, BatchStatus::Canceling);
    assert!(canceling.cancel_initiated_at.is_some());
    let unknown = batches::decode_batch(&fixture("unknown-fields", "json")).unwrap();
    assert_eq!(
        unknown.status,
        BatchStatus::Other("x_future_status".to_owned())
    );
}

#[test]
fn a_batch_built_by_the_gateway_has_every_documented_field() {
    let mut b = MessageBatch::new(
        "msgbatch_kso",
        BatchStatus::InProgress,
        "2026-01-01T00:00:00Z",
        "2026-01-02T00:00:00Z",
    );
    b.counts.processing = 2;
    let out: Value = serde_json::from_slice(&batches::encode_batch(&b).unwrap()).unwrap();
    assert_eq!(
        out,
        json!({
            "id": "msgbatch_kso",
            "type": "message_batch",
            "processing_status": "in_progress",
            "request_counts": {"processing": 2, "succeeded": 0, "errored": 0, "canceled": 0, "expired": 0},
            "ended_at": null,
            "created_at": "2026-01-01T00:00:00Z",
            "expires_at": "2026-01-02T00:00:00Z",
            "archived_at": null,
            "cancel_initiated_at": null,
            "results_url": null,
        })
    );
}

#[test]
fn every_results_fixture_round_trips_line_by_line() {
    let mut n = 0;
    for (name, body) in fixtures(DIALECT, FOLDER, "jsonl") {
        for line in body.split(|b| *b == b'\n').filter(|l| !l.is_empty()) {
            let result = batches::decode_result(line, &result_ctx())
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            let out = batches::encode_result(&result, &encode_ctx()).unwrap();
            assert_json_eq(&name, line, &out);
            n += 1;
        }
    }
    assert_eq!(n, 7);
}

#[test]
fn results_are_typed() {
    let body = fixture("results-outcomes", "jsonl");
    let results: Vec<_> = body
        .split(|b| *b == b'\n')
        .filter(|l| !l.is_empty())
        .map(|l| batches::decode_result(l, &result_ctx()).unwrap())
        .collect();
    assert_eq!(results[0].custom_id, "request-succeeded");
    let BatchOutcome::Succeeded(reply) = &results[0].outcome else {
        panic!()
    };
    let Reply::Generate(r) = reply.as_ref() else {
        panic!()
    };
    assert_eq!((r.usage.input_tokens, r.usage.output_tokens), (11, 4));
    let BatchOutcome::Errored(e) = &results[1].outcome else {
        panic!()
    };
    assert_eq!(e.kind, ErrorKind::InvalidRequest);
    let BatchOutcome::Errored(e) = &results[2].outcome else {
        panic!()
    };
    assert_eq!(e.kind, ErrorKind::Overloaded);
    assert!(matches!(results[3].outcome, BatchOutcome::Canceled));
    assert!(matches!(results[4].outcome, BatchOutcome::Expired));
}

#[test]
fn a_result_of_an_unknown_type_is_kept_as_it_came() {
    let line = br#"{"custom_id":"a","result":{"type":"x_future","detail":{"n":1}},"x_extra":true}"#;
    let result = batches::decode_result(line, &result_ctx()).unwrap();
    assert!(matches!(result.outcome, BatchOutcome::Other(_)));
    assert_json_eq(
        "unknown",
        line,
        &batches::encode_result(&result, &encode_ctx()).unwrap(),
    );
}

#[test]
fn a_result_that_is_not_a_result_is_a_provider_error() {
    for line in [
        &b"{}"[..],
        b"[]",
        br#"{"custom_id":"a"}"#,
        br#"{"custom_id":"a","result":{"type":"succeeded"}}"#,
    ] {
        let err = batches::decode_result(line, &result_ctx()).unwrap_err();
        assert_eq!(err.kind, ErrorKind::ProviderError);
    }
}

#[test]
fn the_list_query_takes_a_limit_and_one_cursor() {
    let q = batches::decode_list_query("limit=5&after_id=msgbatch_1").unwrap();
    assert_eq!(q.limit, Some(5));
    assert_eq!(q.after_id.as_deref(), Some("msgbatch_1"));
    assert_eq!(batches::decode_list_query("").unwrap().limit, None);
    for bad in [
        "limit=0",
        "limit=1001",
        "limit=x",
        "after_id=a&before_id=b",
        "other=1",
    ] {
        let err = batches::decode_list_query(bad).unwrap_err();
        assert_eq!(err.kind, ErrorKind::InvalidRequest, "{bad}");
    }
}

#[test]
fn the_requests_for_a_batch_name_it_in_the_path() {
    let get = batches::retrieve_request("msgbatch_1");
    assert_eq!(
        (get.method, get.path.as_str()),
        ("GET", "/v1/messages/batches/msgbatch_1")
    );
    let cancel = batches::cancel_request("msgbatch_1");
    assert_eq!(
        (cancel.method, cancel.path.as_str()),
        ("POST", "/v1/messages/batches/msgbatch_1/cancel")
    );
    let delete = batches::delete_request("msgbatch_1");
    assert_eq!(
        (delete.method, delete.path.as_str()),
        ("DELETE", "/v1/messages/batches/msgbatch_1")
    );
    assert!(delete.body.is_empty());
    let results = batches::results_request("msgbatch 1");
    assert_eq!(
        (results.method, results.path.as_str()),
        ("GET", "/v1/messages/batches/msgbatch%201/results")
    );
}
