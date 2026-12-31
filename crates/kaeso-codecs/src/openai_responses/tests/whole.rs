use serde_json::json;

use super::streams::datas;
use super::*;

const STREAM_ONLY: &str = concat!(
    "event: response.queued\n",
    r#"data: {"type":"response.queued","response":{"id":"resp_mock","status":"queued","output":[]}}"#,
    "\n\nevent: response.metadata\n",
    r#"data: {"type":"response.metadata","headers":{"openai-model":"gpt-6.2-sol"},"metadata":{}}"#,
    "\n\n"
);

fn gathered(sse: &[u8], ctx: &EgressCtx) -> Option<Response> {
    let mut decoder = OpenAiResponses::stream_decoder(ctx);
    for chunk in sse.chunks(97) {
        decoder.feed(chunk);
    }
    decoder.finish();
    decoder.whole()
}

fn gathering() -> EgressCtx {
    let mut ctx = gen_ctx();
    ctx.gathered = true;
    ctx
}

fn written(reply: Response) -> Value {
    let ctx = EncodeCtx::new(RequestKind::Generate, kaeso_kpp::StreamMode::Off);
    let body = OpenAiResponses::encode_response(&Reply::Generate(reply), &ctx).unwrap();
    serde_json::from_slice(&body).unwrap()
}

#[test]
fn a_gathered_stream_is_the_response_it_ends_with() {
    let mut compared = 0;
    for (name, sse) in fixtures(DIR, "streams", "sse") {
        let events = datas(&sse);
        let ended = ["response.completed", "response.incomplete"];
        let last = events.last().unwrap();
        if !ended.iter().any(|t| last["type"] == *t) {
            assert_eq!(gathered(&sse, &gathering()), None, "{name}");
            continue;
        }
        let mut want = last["response"].clone();
        let of_type = |ty: &str| events.iter().filter(|e| e["type"] == ty).count();
        // A ChatGPT account's route leaves the output out of its last event.
        if want["output"] == json!([]) {
            let done = events
                .iter()
                .filter(|e| e["type"] == "response.output_item.done");
            want["output"] = done.map(|e| e["item"].clone()).collect();
        }
        // What the route adds between the items reaches only an app that streams.
        let item = "event: response.output_item.added";
        let more = String::from_utf8(sse.clone()).unwrap();
        let more = more.replacen(item, &format!("{STREAM_ONLY}{item}"), 1);
        assert_eq!(
            more.contains("queued"),
            of_type("response.output_item.added") > 0
        );
        for sse in [&sse, more.as_bytes()] {
            let reply = gathered(sse, &gathering()).unwrap_or_else(|| panic!("{name}: none"));
            assert_eq!(written(reply), want, "{name}");
        }
        assert_eq!(gathered(&sse, &gen_ctx()), None, "{name}");
        compared += 1;
    }
    assert!(compared >= 15, "only {compared} streams compared");
}

#[test]
fn a_stream_without_a_whole_response_leaves_it_to_its_events() {
    let sse = String::from_utf8(fixture("streams", "plan-function-call-stream", "sse")).unwrap();
    let without = |ty: &str| -> String {
        let (event, data) = (
            format!("event: {ty}\n"),
            format!(r#"data: {{"type":"{ty}""#),
        );
        let kept = sse.split_inclusive("\n\n");
        kept.filter(|e| !e.contains(&event) && !e.contains(&data))
            .collect()
    };
    assert!(gathered(sse.as_bytes(), &gathering()).is_some());
    for (missing, whole) in [
        ("response.output_item.done", false),
        ("response.completed", false),
        ("response.metadata", true),
    ] {
        let cut = without(missing);
        assert!(cut.len() < sse.len(), "{missing}");
        let reply = gathered(cut.as_bytes(), &gathering());
        assert_eq!(reply.is_some(), whole, "{missing}");
    }
    // Neither a search that never finished is left out silently, nor a message that only its text
    // tells of, beside other items or alone.
    let searched = fixture("streams", "plan-web-search-sources-stream", "sse");
    let searched = String::from_utf8(searched).unwrap();
    assert!(gathered(searched.as_bytes(), &gathering()).is_some());
    let without = |events: &[(&str, &str)]| -> String {
        let is_one = |e: &&str| {
            let mut of = events.iter();
            !of.any(|(ty, item)| e.starts_with(&format!("event: {ty}")) && e.contains(item))
        };
        searched.split_inclusive("\n\n").filter(is_one).collect()
    };
    let search = r#""type":"web_search_call""#;
    let message = r#""type":"message""#;
    let unannounced = [
        ("response.output_item.added", message),
        ("response.output_item.done", message),
    ];
    let alone = [
        &unannounced[..],
        &[
            ("response.output_item.", search),
            ("response.web_search_call.", ""),
        ],
    ]
    .concat();
    for (left_out, events) in [
        (&[("response.output_item.done", search)][..], 1),
        (&unannounced, 2),
        (&alone, 7),
    ] {
        let cut = without(left_out);
        let count = |sse: &str| sse.matches("event: ").count();
        assert_eq!(count(&cut) + events, count(&searched), "{left_out:?}");
        assert!(cut.contains("event: response.output_text.delta"));
        assert_eq!(gathered(cut.as_bytes(), &gathering()), None, "{left_out:?}");
    }
}

#[test]
fn a_reply_that_says_nothing_is_still_the_response_it_ends_with() {
    let sse = String::from_utf8(fixture("streams", "plan-function-call-stream", "sse")).unwrap();
    let states = ["created", "in_progress", "completed"];
    let silent: String = sse
        .split_inclusive("\n\n")
        .filter(|e| {
            states
                .iter()
                .any(|s| e.contains(&format!(r#""type":"response.{s}""#)))
        })
        .collect();
    let events = datas(silent.as_bytes());
    assert_eq!(events.len(), 3);
    let want = &events[2]["response"];
    assert_eq!(want["output"], json!([]));
    assert!(want["created_at"].is_number(), "{want}");
    let reply = gathered(silent.as_bytes(), &gathering()).unwrap();
    assert_eq!(&written(reply), want);
}

#[test]
fn a_gathered_call_has_the_name_and_id_the_app_knows() {
    let sse = fixture("streams", "plan-function-call-stream", "sse");
    let mut ctx = gathering();
    ctx.tool_names
        .insert("get_weather".into(), "get weather".into());
    ctx.tool_ids
        .insert("call_FZvZ4z9nfBwwEojBsK1nrJcS".into(), "call 1".into());
    let reply = gathered(&sse, &ctx).unwrap();
    let [Block::ToolCall(call)] = &reply.blocks[..] else {
        panic!("{:?}", reply.blocks);
    };
    assert_eq!(
        (call.id.as_str(), call.name.as_str()),
        ("call 1", "get weather")
    );
}

#[test]
fn gathered_reasoning_names_the_models_family() {
    let sse = fixture("streams", "reasoning-summary-stream", "sse");
    let ctx = gathering().with_family("gpt-6");
    let mut decoder = crate::dispatch::stream_decoder(R, &ctx).unwrap();
    decoder.feed(&sse);
    let reply = decoder.whole().unwrap();
    let Block::Reasoning(reasoning) = &reply.blocks[0] else {
        panic!("{:?}", reply.blocks);
    };
    let family = |o: Option<&Origin>| o.and_then(|o| o.family.clone());
    assert_eq!(family(reasoning.origin.as_ref()).as_deref(), Some("gpt-6"));
}
