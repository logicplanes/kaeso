// Encrypted reasoning and signatures mean something to the provider that wrote them alone: each has to
// get its own back, and none another's, whether the catalogue knows the model's family or not. It
// knows none of a custom provider's, of a model a project adds by hand and of some it lists.

use kaeso_codecs::{EgressCtx, EncodeCtx, HeaderList, dispatch, passthrough};
use kaeso_kpp::{DialectId, RequestKind, StreamMode};
use serde_json::{Value, json};

use crate::check::{ANTHROPIC, RESPONSES, Target, context};
use crate::switches::{FAMILIES, Found, SEALED, problems, report, request, takers_of_tools, turn};

fn with_and_without_a_family() -> impl Iterator<Item = Target> {
    takers_of_tools().into_iter().flat_map(|target| {
        let unknown = Target {
            family: None,
            ..target.clone()
        };
        let known = target.family.is_some().then_some(target);
        known.into_iter().chain([unknown])
    })
}

#[test]
fn no_model_but_openais_gets_the_reasoning_only_openai_can_read() {
    let gpt = turn(RESPONSES, &FAMILIES[0], "first", true);
    let req = request(RESPONSES, gpt.items.clone(), Some("next"), Vec::new());
    let mut found = Found::new();
    for target in with_and_without_a_family() {
        let body = target.send(&req).unwrap().body;
        for what in problems(&target, &body, &[], std::slice::from_ref(&gpt)) {
            found.entry(what).or_default().insert(named(&target));
        }
    }
    report(&found);
}

/// The reasoning a provider's own API can answer with, and what of it has to come back.
fn own_reasoning(target: &Target) -> Vec<(Value, &'static str)> {
    let thinking = |signature: &str| json!({"type": "thinking", "thinking": "own-thought", "signature": signature});
    let encrypted = |data: &str| {
        json!({"type": "reasoning", "id": "rs_1", "encrypted_content": data,
            "summary": [{"type": "summary_text", "text": "own-summary"}]})
    };
    let plain = json!({"type": "reasoning", "id": "rs_1", "summary": [],
        "content": [{"type": "reasoning_text", "text": "own-thought"}]});
    let local = target
        .provider
        .custom()
        .is_some_and(|c| c.server().is_some());
    match (target.dialect, target.provider.id()) {
        (ANTHROPIC, _) if target.serves_claude() || !local => {
            vec![(thinking("own-signature"), "own-signature")]
        }
        // Ollama signs nothing, vLLM each block with a random id.
        (ANTHROPIC, _) => vec![
            (thinking(""), "own-thought"),
            (thinking("own-signature"), "own-signature"),
        ],
        (_, "hetzner") => vec![(plain, "own-thought")],
        (_, "xai") => vec![(encrypted("own-ciphertext"), "own-ciphertext")],
        // They write none into `encrypted_content`; see `REFUSE_FOREIGN`.
        (_, "vllm" | "nim" | "docker-model-runner") => vec![(plain, "own-thought")],
        // They leave it empty, and take no item without text in its `content`.
        (_, "llama-cpp" | "jan") => {
            let mut own = encrypted("");
            own["content"] = plain["content"].clone();
            vec![(own, "own-thought"), (encrypted(""), "own-summary")]
        }
        // Ollama and SGLang write their own thinking into `encrypted_content`.
        _ if local => vec![
            (plain, "own-thought"),
            (encrypted("own-ciphertext"), "own-ciphertext"),
        ],
        _ => vec![(encrypted(SEALED), SEALED)],
    }
}

fn reply(target: &Target, reasoning: Value) -> Value {
    let arguments = json!({"location": "Paris"});
    if target.dialect == ANTHROPIC {
        json!({"id": "msg_1", "type": "message", "role": "assistant", "model": "m", "stop_reason": "tool_use",
            "stop_sequence": null, "usage": {"input_tokens": 1, "output_tokens": 1}, "content": [
                reasoning, {"type": "tool_use", "id": "call_1", "name": "get_weather", "input": arguments}]})
    } else {
        json!({"id": "resp_1", "object": "response", "created_at": 1, "status": "completed", "model": "m",
            "usage": {"input_tokens": 1, "output_tokens": 1, "total_tokens": 2}, "output": [
                reasoning, {"type": "function_call", "id": "fc_1", "call_id": "call_1", "name": "get_weather",
                    "arguments": arguments.to_string(), "status": "completed"}]})
    }
}

/// The reply as the app gets it: read and written anew, and as it came where Kaeso passes a stream
/// on without a change.
fn as_the_app_gets_it(target: &Target, reply: &Value) -> Vec<(&'static str, Value)> {
    let of = |mode| {
        let ctx = EgressCtx::for_kind(RequestKind::Generate, mode);
        let enc = EncodeCtx::new(RequestKind::Generate, mode).with_created_at(1);
        (context(ctx, &target.provider, target.family), enc)
    };
    let (ctx, enc) = of(StreamMode::Off);
    let body = serde_json::to_vec(reply).unwrap();
    let read =
        dispatch::decode_response(target.dialect, 200, &HeaderList::new(), &body, &ctx).unwrap();
    let written = dispatch::encode_response(target.dialect, &read, &enc).unwrap();
    let mut all = vec![("written anew", serde_json::from_slice(&written).unwrap())];
    let (ctx, enc) = of(StreamMode::on(true));
    if passthrough::for_stream(target.dialect, &ctx, &enc).is_some() {
        all.push(("passed on", reply.clone()));
    }
    all
}

/// A conversation with `got`, a reply as the app has it, and the result of its call.
fn history(app: DialectId, got: &Value) -> Vec<Value> {
    if app == ANTHROPIC {
        return vec![
            json!({"role": "user", "content": "first"}),
            json!({"role": "assistant", "content": got["content"]}),
            json!({"role": "user", "content": [
                {"type": "tool_result", "tool_use_id": "call_1", "content": "Sunny"}]}),
        ];
    }
    let mut items = vec![json!({"type": "message", "role": "user", "content": "first"})];
    items.extend(got["output"].as_array().unwrap().iter().cloned());
    items.push(json!({"type": "function_call_output", "call_id": "call_1", "output": "Sunny"}));
    items
}

/// Every reply with a provider's own reasoning, as each way through Kaeso leaves it in the app.
fn every_reply(of: DialectId, mut each: impl FnMut(&Target, &'static str, &str, Vec<Value>)) {
    let mut tried = 0;
    for target in with_and_without_a_family().filter(|t| t.dialect == of) {
        for (reasoning, own) in own_reasoning(&target) {
            for (how, got) in as_the_app_gets_it(&target, &reply(&target, reasoning.clone())) {
                each(&target, own, how, history(of, &got));
                tried += 1;
            }
        }
    }
    assert!(tried > 40, "only {tried} replies");
}

fn named(target: &Target) -> String {
    format!("{}, family {:?}", target.name(), target.family)
}

#[test]
fn a_provider_gets_its_own_reasoning_back() {
    let mut found = Found::new();
    for app in [RESPONSES, ANTHROPIC] {
        every_reply(app, |target, own, how, history| {
            let req = request(app, history, None, Vec::new());
            let sent = target.send(&req).unwrap().body.to_string();
            if !sent.contains(own) {
                let what = format!("loses its own reasoning, {how}");
                found.entry(what).or_default().insert(named(target));
            }
        });
    }
    report(&found);
}

// They refuse any encrypted reasoning, or can have vLLM behind them, which does.
const NONE_ENCRYPTED: [&str; 4] = ["vllm", "nim", "docker-model-runner", "hetzner"];

fn is_local(target: &Target) -> bool {
    let server = target.provider.custom().map(|c| c.server().is_some());
    server.unwrap_or_default()
}

/// Whether what `from` encrypted or signed may go to `to`, because it can read it, passes over it, or
/// nobody can tell whose it is.
fn may_go(from: &Target, to: &Target) -> bool {
    if from.provider.id() == to.provider.id() {
        return true;
    }
    if to.dialect == ANTHROPIC {
        // It may be Claude's own. `UNPROVEN` names those that get it and don't serve Claude.
        return from.may_serve_claude();
    }
    let proxy = to.provider.custom().is_some() && !is_local(to);
    proxy
        || from.may_be_openai() && to.may_be_openai()
        || is_local(from) && is_local(to) && !NONE_ENCRYPTED.contains(&to.provider.id())
}

fn holds_sealed(body: &Value, own: &str) -> bool {
    let text = body.to_string();
    [r#""signature":"#, r#""encrypted_content":"#]
        .iter()
        .any(|field| text.contains(&format!("{field}\"{own}\"")))
}

#[test]
fn nobody_gets_what_another_provider_encrypted_or_signed() {
    let mut found = Found::new();
    for app in [RESPONSES, ANTHROPIC] {
        let everybody: Vec<Target> = with_and_without_a_family()
            .filter(|t| t.dialect == app)
            .collect();
        every_reply(app, |from, own, how, history| {
            let req = request(app, history, None, Vec::new());
            for to in everybody.iter().filter(|to| !may_go(from, to)) {
                if holds_sealed(&to.send(&req).unwrap().body, own) {
                    let what = format!("{} gets what another provider sealed, {how}", named(to));
                    found.entry(what).or_default().insert(named(from));
                }
            }
        });
    }
    report(&found);
}

// One family each of the vendors whose models a gateway serves over Responses.
const VENDORS: [&str; 4] = ["gpt-sol", "claude-opus", "grok", "kimi"];

// A known gap: whose reasoning it is, only the family says. A model without one may be of the same
// vendor, so it gets what the others encrypted and they get its own, and a 400 is possible.
#[test]
fn a_gateway_gives_another_vendors_reasoning_only_to_a_model_without_a_family() {
    let families = || VENDORS.map(Some).into_iter().chain([None]);
    let gateways: Vec<Target> = takers_of_tools()
        .into_iter()
        .filter(|t| t.dialect == RESPONSES && t.provider.custom().is_none())
        .filter(|t| !["openai", "xai", "hetzner"].contains(&t.provider.id()))
        .collect();
    assert_eq!(gateways.len(), 5, "gateways");
    for gateway in gateways {
        let of = |family| Target {
            family,
            ..gateway.clone()
        };
        for wrote in families() {
            let from = of(wrote);
            for (reasoning, own) in own_reasoning(&from) {
                for (how, got) in as_the_app_gets_it(&from, &reply(&from, reasoning.clone())) {
                    let req = request(RESPONSES, history(RESPONSES, &got), None, Vec::new());
                    for reads in families() {
                        let sent = of(reads).send(&req).unwrap().body;
                        assert_eq!(
                            holds_sealed(&sent, own),
                            wrote == reads || wrote.is_none() || reads.is_none(),
                            "{}: {wrote:?} to {reads:?}, {how}",
                            gateway.name()
                        );
                    }
                }
            }
        }
    }
}
