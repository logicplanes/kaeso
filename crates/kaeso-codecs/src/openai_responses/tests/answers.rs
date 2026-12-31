use bytes::Bytes;

use super::*;
use crate::openai_responses::AnswerFilter;

const SESSION: &str = "0b9b4f7e-54a4-8f0e-9f1c-3c1d2a6f7b10";
const STATE: &str = "turn-state-of-the-first-account";

fn filter(own_key: Option<&str>) -> AnswerFilter {
    let mut filter = AnswerFilter::new(own_key);
    filter.also(SESSION);
    filter.also(STATE);
    filter
}

fn passed(own_key: Option<&str>, chunks: &[&[u8]]) -> String {
    let mut filter = filter(own_key);
    let mut out = Vec::new();
    for chunk in chunks {
        out.extend_from_slice(&filter.pass(Some(Bytes::copy_from_slice(chunk))));
    }
    out.extend_from_slice(&filter.pass(None));
    assert!(filter.pass(None).is_empty());
    String::from_utf8(out).unwrap()
}

// A reply as the account streams it, by what it names as the response's `prompt_cache_key`.
fn stream(named: Option<&str>) -> String {
    let queued = r#"event: response.queued
data: {"type":"response.queued","response":{"id":"resp_1","output":[],"tools":[{"type":"function","name":"f","parameters":{"properties":{"prompt_cache_key":{"type":"string"}}}}]},"sequence_number":0}

"#;
    let text = String::from_utf8(fixture("streams", "text-basic-stream", "sse")).unwrap();
    let text = format!("{queued}{text}");
    match named {
        Some(key) => text
            .replace(
                r#""response":{"id""#,
                &format!(r#""response":{{"prompt_cache_key":"{key}","id""#),
            )
            .replace(
                r#""delta":"Hi""#,
                r#""delta":"\"prompt_cache_key\":\"mine\"""#,
            ),
        None => text.replace(
            r#""delta":"Hi""#,
            r#""delta":"\"prompt_cache_key\":\"mine\"""#,
        ),
    }
}

#[test]
fn the_app_reads_its_own_key_where_the_account_named_its_session() {
    let came = stream(Some(SESSION));
    assert_eq!(came.matches(SESSION).count(), 4);
    assert!(came.contains(r#"\"prompt_cache_key\":\"mine\""#), "{came}");
    assert_eq!(passed(None, &[came.as_bytes()]), stream(None));
    let own = "thread \"1\"";
    assert_eq!(
        passed(Some(own), &[came.as_bytes()]),
        stream(Some(r#"thread \"1\""#))
    );
    // An account that names nothing leaves the reply as it came.
    assert_eq!(passed(Some(own), &[stream(None).as_bytes()]), stream(None));
}

#[test]
fn it_reads_the_same_wherever_the_stream_is_cut_and_however_its_lines_end() {
    for end in ["\n", "\r\n", "\r"] {
        let came = stream(Some(SESSION)).replace('\n', end);
        let want = stream(Some("mine")).replace('\n', end);
        let bytes = came.as_bytes();
        for at in 0..bytes.len() {
            let (a, b) = bytes.split_at(at);
            assert_eq!(passed(Some("mine"), &[a, b]), want, "{end:?} at {at}");
        }
        let single: Vec<&[u8]> = bytes.chunks(1).collect();
        assert_eq!(passed(Some("mine"), &single), want);
    }
}

#[test]
fn the_pieces_of_the_output_pass_as_the_bytes_they_came_in() {
    let came = stream(Some(SESSION));
    let mut filter = filter(None);
    let (mut pieces, mut written) = (0, Vec::new());
    for event in came.split_inclusive("\n\n") {
        let name = event.lines().next().unwrap();
        let bytes = Bytes::copy_from_slice(event.as_bytes());
        let out = filter.pass(Some(bytes.clone()));
        if name.ends_with(".delta") {
            assert_eq!(out.as_ptr(), bytes.as_ptr(), "{name}");
            pieces += 1;
        }
        if out != bytes {
            written.push(name.to_owned());
        }
    }
    assert_eq!(
        written,
        [
            "event: response.queued",
            "event: response.created",
            "event: response.in_progress",
            "event: response.completed"
        ]
    );
    assert_eq!(pieces, 6);
}

#[test]
fn an_event_nobody_knows_yet_is_looked_at_whatever_its_name() {
    let event = |ty: &str, response: &str, headers: &str, note: &str| {
        format!(
            "event: {ty}\ndata: {{\"type\":\"{ty}\",\"response\":{response},\"headers\":{headers},\"note\":\"{note}\"}}\n\n"
        )
    };
    for ty in [
        "response.session.updated",
        "response.a.b.c",
        "session",
        "delta",
    ] {
        let came = event(
            ty,
            &format!(r#"{{"prompt_cache_key":"{SESSION}","id":"resp_1"}}"#),
            &format!(r#"{{"x-codex-turn-state":"{STATE}"}}"#),
            SESSION,
        );
        let want = event(ty, r#"{"id":"resp_1"}"#, "{}", "[redacted]");
        assert_eq!(passed(None, &[came.as_bytes()]), want);
    }
}

#[test]
fn a_metadata_event_keeps_all_but_the_turn_state() {
    let event = |headers: &str| {
        format!(
            "event: response.metadata\ndata: {{\"type\":\"response.metadata\",\"headers\":{headers},\"metadata\":{{\"a\":1.0}}}}\n\n"
        )
    };
    for (came, want) in [
        (
            r#"{"openai-model":"m","X-Codex-Turn-State":"another"}"#,
            r#"{"openai-model":"m"}"#,
        ),
        (r#"{"openai-model":"m"}"#, r#"{"openai-model":"m"}"#),
        ("null", "null"),
    ] {
        assert_eq!(passed(None, &[event(came).as_bytes()]), event(want));
    }
}

#[test]
fn an_error_quotes_neither_the_session_nor_the_state() {
    let said = format!("No session {SESSION} with {STATE}.");
    let clear = "No session [redacted] with [redacted].";
    for error in [
        r#"{"error":{"message":"SAID","param":null}}"#,
        "{\n  \"error\": {\n    \"message\": \"SAID\"\n  }\n}\n",
        "<html>SAID</html>",
        "event: error\ndata: {\"type\":\"error\",\"message\":\"SAID\"}\n\n",
        "data:{\"type\":\"response.failed\",\"response\":{\"error\":{\"message\":\"SAID\"}}}\n\n",
        ": SAID\n\n",
        // An event that broke off, which a decoder quotes.
        "data: {\"type\":\"response.created\",\"response\":{\"prompt_cache_key\":\"SAID",
    ] {
        let came = error.replace("SAID", &said);
        assert_eq!(
            passed(None, &[came.as_bytes()]),
            error.replace("SAID", clear)
        );
    }
    let mut broken = b"\xff ".to_vec();
    broken.extend_from_slice(said.as_bytes());
    assert_eq!(passed(None, &[&broken]), format!("\u{fffd} {clear}"));
}

#[test]
fn what_is_too_short_to_name_anything_is_no_name() {
    let mut filter = AnswerFilter::new(None);
    filter.also("");
    filter.also("state");
    let body = Bytes::from_static(b"{\"error\":\"a state\"}\n");
    assert_eq!(filter.pass(Some(body.clone())), body);
}

#[test]
fn a_line_longer_than_any_event_is_not_held_for_its_end() {
    let mut filter = filter(None);
    let part = Bytes::from(vec![b'x'; crate::sse::DEFAULT_MAX_FRAME_BYTES]);
    assert!(filter.pass(Some(part.clone())).is_empty());
    let out = filter.pass(Some(Bytes::from_static(b"yz")));
    assert_eq!(out.len(), part.len() + 2);
    assert!(filter.pass(None).is_empty());
}
