#![cfg(test)]

// The only test in its binary: the allocator counts every thread of the process.

use bytes::Bytes;
use kaeso_codecs::limits::Checked;
use kaeso_codecs::{EgressCtx, HeaderList, dispatch};
use kaeso_kpp::{DialectId, Request, RequestKind};
use peak_alloc::PeakAlloc;

#[global_allocator]
static ALLOC: PeakAlloc = PeakAlloc;

// The gateway charges a streamed reply this much memory per byte received (`PER_ANSWER_BYTE`).
const CHARGED_PER_BYTE: usize = 4;
const STREAM_BYTES: usize = 8 << 20;
const PIECE: usize = 64 << 10;

fn request() -> Request {
    let body = serde_json::to_vec(&serde_json::json!({
        "model": "gpt-4o",
        "stream": true,
        "messages": [{"role": "user", "content": "Hi"}],
        "tools": [{"type": "function", "function": {"name": "f", "parameters": {"type": "object"}}}],
    }))
    .unwrap();
    let checked = Checked::new(DialectId::OpenAiChat, Bytes::from(body)).unwrap();
    dispatch::decode_checked_request(RequestKind::Generate, &checked, &HeaderList::new()).unwrap()
}

fn stream(first: &str) -> Vec<u8> {
    let delta =
        "data: {\"choices\":[{\"index\":0,\"delta\":{\"tool_calls\":[{\"index\":0}]}}]}\n\n";
    let mut out = format!("data: {first}\n\n").into_bytes();
    while out.len() < STREAM_BYTES {
        out.extend_from_slice(delta.as_bytes());
    }
    out
}

// The most a decoder holds while it reads `raw` in network-sized pieces, each piece's events
// dropped as the gateway drops them once it has written them to the app.
fn peak_while_decoding(raw: &[u8]) -> usize {
    let req = request();
    let ctx = EgressCtx::new(&req);
    let mut decoder = dispatch::stream_decoder(DialectId::OpenAiChat, &ctx).unwrap();
    let before = ALLOC.current_usage();
    ALLOC.reset_peak_usage();
    for piece in raw.chunks(PIECE) {
        drop(decoder.feed(piece));
    }
    let peak = ALLOC.peak_usage().saturating_sub(before);
    drop(decoder.finish());
    peak
}

#[test]
fn a_call_that_never_gets_an_id_holds_no_more_than_the_gateway_charges_its_stream() {
    let named = stream(
        r#"{"id":"x","model":"m","choices":[{"index":0,"delta":{"tool_calls":[{"index":0,"id":"call_1","type":"function","function":{"name":"f","arguments":""}}]}}]}"#,
    );
    let unnamed = stream(
        r#"{"id":"x","model":"m","choices":[{"index":0,"delta":{"tool_calls":[{"index":0,"type":"function","function":{"arguments":""}}]}}]}"#,
    );
    let charged = STREAM_BYTES * CHARGED_PER_BYTE;
    let streamed = peak_while_decoding(&named);
    assert!(streamed < charged, "a named call held {streamed} bytes");
    let held = peak_while_decoding(&unnamed);
    assert!(
        held < charged,
        "a call without an id held {held} bytes of a {STREAM_BYTES}-byte stream; the gateway charges {charged}"
    );
}
