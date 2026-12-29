use kaeso_kpp::{
    Block, DialectId, ErrorKind, GenerateRequest, KppError, Message, Origin, RawJson, Reply,
    Request, RequestKind, Role, StreamMode,
};
use serde_json::{Value, json};

use super::profile::sends_known;
use super::tests::decode;
use super::wire::ChatRequest;
use super::{ChatProfile, OpenAiChat, OptionDefault, OutputLimit, RequestProfile, SeedField};
use crate::codec::{Codec, EgressCtx, HeaderList};
use crate::test_support::fixtures;
use crate::{ToolPatterns, dispatch};

const STRICT: ChatProfile = ChatProfile::compatible("Example Cloud")
    .max_tokens()
    .system_role()
    .random_seed()
    .without_end_user()
    .without_prefill()
    .refusing(&["logit_bias", "store"])
    .refusing_in_messages(&["name", "refusal"]);

fn encode_with(req: &Request, profile: ChatProfile) -> Result<Value, KppError> {
    let mut ctx = EgressCtx::new(req).with_chat_profile(profile);
    let out = OpenAiChat::encode_request(req, &mut ctx)?;
    Ok(serde_json::from_slice(&out.body).unwrap())
}

fn chat(body: Value) -> Request {
    decode(body.to_string().as_bytes()).unwrap()
}

fn foreign(dialect: DialectId) -> GenerateRequest {
    let mut req = GenerateRequest::new("example-model");
    req.extras.origin = Some(Origin::new(dialect));
    req.messages = vec![Message::user("Hi")];
    req
}

fn refusal(err: &KppError) -> (Option<&str>, Option<&str>, String) {
    assert!(matches!(err.kind, ErrorKind::Unsupported { .. }), "{err:?}");
    (
        err.unsupported_feature(),
        err.param.as_deref(),
        err.message.clone(),
    )
}

#[test]
fn the_openai_profile_is_the_default_and_a_bare_compatible_profile_drops_only_verbosity() {
    assert_eq!(ChatProfile::default(), ChatProfile::OPENAI);
    assert_eq!(
        EgressCtx::new(&chat(json!({"model": "m", "messages": []}))).chat_profile,
        ChatProfile::OPENAI
    );
    let bare = ChatProfile::compatible("Example Cloud");
    assert!(RequestProfile::OPENAI.verbosity && !bare.request.verbosity);
    let mut without = RequestProfile::OPENAI;
    without.verbosity = false;
    assert_eq!(bare.request, without);
    assert_eq!(
        (
            bare.request.output_limit,
            bare.request.developer_role,
            bare.request.seed,
            bare.request.end_user,
            bare.request.assistant_prefill
        ),
        (OutputLimit::AsWritten, true, SeedField::Seed, true, true)
    );
    for (name, body) in fixtures("openai_chat", "requests", "json") {
        let Ok(req) = decode(&body) else {
            continue;
        };
        let mut ctx = EgressCtx::new(&req);
        let Ok(openai) = OpenAiChat::encode_request(&req, &mut ctx) else {
            continue;
        };
        let mut ctx = EgressCtx::new(&req).with_chat_profile(bare);
        let compatible = OpenAiChat::encode_request(&req, &mut ctx).unwrap();
        assert_eq!(openai.body, compatible.body, "{name}");
    }
}

#[test]
fn a_max_tokens_profile_sends_max_tokens_whatever_the_app_wrote() {
    let profile = ChatProfile::compatible("Example Cloud").max_tokens();
    for dialect in [DialectId::AnthropicMessages, DialectId::OpenAiResponses] {
        let mut req = foreign(dialect);
        req.sampling.max_output_tokens = Some(300);
        let out = encode_with(&Request::Generate(req), profile).unwrap();
        assert_eq!(out["max_tokens"], 300, "{dialect:?}");
        assert!(out.get("max_completion_tokens").is_none(), "{dialect:?}");
    }
    for body in [
        json!({"model": "m", "messages": [], "max_completion_tokens": 20}),
        json!({"model": "m", "messages": [], "max_tokens": 20}),
        json!({"model": "m", "messages": [], "max_tokens": 20, "max_completion_tokens": 20}),
    ] {
        let out = encode_with(&chat(body.clone()), profile).unwrap();
        assert_eq!(
            out,
            json!({"model": "m", "messages": [], "max_tokens": 20}),
            "{body}"
        );
    }
    let out = encode_with(
        &chat(json!({"model": "m", "messages": [], "max_completion_tokens": null})),
        profile,
    )
    .unwrap();
    assert_eq!(
        out,
        json!({"model": "m", "messages": [], "max_tokens": null})
    );
}

#[test]
fn a_system_role_profile_sends_developer_messages_as_system_messages() {
    let profile = ChatProfile::compatible("Example Cloud").system_role();
    let body = json!({"model": "m", "messages": [
        {"role": "developer", "content": "Be brief."},
        {"role": "user", "content": "Hi"},
        {"role": "assistant", "content": "Hello"},
        {"role": "developer", "content": [{"type": "text", "text": "Now in French."}]},
        {"role": "system", "content": "Stay polite."},
        {"role": "user", "content": "Again"}
    ]});
    let out = encode_with(&chat(body.clone()), profile).unwrap();
    let roles: Vec<&str> = out["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["role"].as_str().unwrap())
        .collect();
    assert_eq!(
        roles,
        ["system", "user", "assistant", "system", "system", "user"]
    );
    assert_eq!(
        out["messages"][3]["content"],
        body["messages"][3]["content"]
    );
    let openai = encode_with(&chat(body.clone()), ChatProfile::OPENAI).unwrap();
    assert_eq!(openai, body);
}

#[test]
fn a_random_seed_profile_renames_the_seed_and_refuses_what_it_cannot_take() {
    let profile = ChatProfile::compatible("Example Cloud").random_seed();
    let out = encode_with(
        &chat(json!({"model": "m", "messages": [], "seed": 42})),
        profile,
    )
    .unwrap();
    assert_eq!(
        out,
        json!({"model": "m", "messages": [], "random_seed": 42})
    );

    let err = encode_with(
        &chat(json!({"model": "m", "messages": [], "seed": -1})),
        profile,
    )
    .unwrap_err();
    assert_eq!(
        refusal(&err),
        (
            Some("seed"),
            Some("seed"),
            "Example Cloud takes a `seed` of 0 or more; send a seed that is not negative."
                .to_owned()
        )
    );

    let err = encode_with(
        &chat(json!({"model": "m", "messages": [], "seed": 1, "random_seed": 2})),
        profile,
    )
    .unwrap_err();
    assert_eq!(
        refusal(&err).2,
        "Example Cloud takes one seed; send `seed` or `random_seed`, not both."
    );

    for both in [
        json!({"model": "m", "messages": [], "seed": 5, "random_seed": null}),
        json!({"model": "m", "messages": [], "seed": null, "random_seed": 7}),
        json!({"model": "m", "messages": [], "seed": null, "random_seed": null}),
    ] {
        let err = encode_with(&chat(both.clone()), profile).unwrap_err();
        assert_eq!(refusal(&err).1, Some("seed"), "{both}");
    }

    let own = encode_with(
        &chat(json!({"model": "m", "messages": [], "random_seed": 7})),
        profile,
    )
    .unwrap();
    assert_eq!(own, json!({"model": "m", "messages": [], "random_seed": 7}));
}

#[test]
fn a_profile_without_an_end_user_field_leaves_the_user_hint_out() {
    let profile = ChatProfile::compatible("Example Cloud").without_end_user();
    for dialect in [DialectId::AnthropicMessages, DialectId::OpenAiResponses] {
        let mut req = foreign(dialect);
        req.user = Some("user-42".into());
        let out = encode_with(&Request::Generate(req.clone()), profile).unwrap();
        assert!(out.get("user").is_none() && out.get("safety_identifier").is_none());
        let openai = encode_with(&Request::Generate(req), ChatProfile::OPENAI).unwrap();
        assert_eq!(openai["safety_identifier"], "user-42");
    }
    for key in ["user", "safety_identifier"] {
        let out = encode_with(
            &chat(json!({"model": "m", "messages": [], key: "user-42"})),
            profile,
        )
        .unwrap();
        assert_eq!(out, json!({"model": "m", "messages": []}), "{key}");
    }
}

#[test]
fn a_profile_that_takes_the_end_user_as_user_never_sends_safety_identifier() {
    let profile = ChatProfile::compatible("Groq").end_user_as_user();
    for dialect in [DialectId::AnthropicMessages, DialectId::OpenAiResponses] {
        let mut req = foreign(dialect);
        req.user = Some("user-42".into());
        let out = encode_with(&Request::Generate(req), profile).unwrap();
        assert_eq!(out["user"], "user-42", "{dialect}");
        assert!(out.get("safety_identifier").is_none(), "{out}");
    }
    for body in [
        json!({"model": "m", "messages": [], "user": "user-42"}),
        json!({"model": "m", "messages": [], "safety_identifier": "user-42"}),
        json!({"model": "m", "messages": [], "user": "a", "safety_identifier": "user-42"}),
    ] {
        let out = encode_with(&chat(body.clone()), profile).unwrap();
        assert_eq!(
            out,
            json!({"model": "m", "messages": [], "user": "user-42"}),
            "{body}"
        );
    }
    let out = encode_with(
        &chat(json!({"model": "m", "messages": [], "safety_identifier": null})),
        profile,
    )
    .unwrap();
    assert_eq!(out, json!({"model": "m", "messages": [], "user": null}));
}

#[test]
fn refused_fields_fail_before_anything_is_sent_and_name_the_field() {
    let err = encode_with(
        &chat(json!({"model": "m", "messages": [], "logit_bias": {"50256": -100}})),
        STRICT,
    )
    .unwrap_err();
    assert_eq!(
        refusal(&err),
        (
            Some("logit_bias"),
            Some("logit_bias"),
            "`logit_bias` is not supported by Example Cloud; remove it from the request."
                .to_owned()
        )
    );

    let err = encode_with(
        &chat(json!({"model": "m", "messages": [
            {"role": "system", "content": "Be brief."},
            {"role": "assistant", "content": null, "refusal": "I can't."},
            {"role": "user", "content": "Hi"}
        ]})),
        STRICT,
    )
    .unwrap_err();
    assert_eq!(
        refusal(&err),
        (
            Some("refusal"),
            Some("messages[1].refusal"),
            "`messages[1].refusal` is not supported by Example Cloud; remove it from the request."
                .to_owned()
        )
    );
    let named = encode_with(
        &chat(json!({"model": "m", "messages": [
            {"role": "system", "content": "Be brief."},
            {"role": "user", "content": "Hi", "name": "alice"}
        ]})),
        STRICT,
    )
    .unwrap();
    assert!(
        named["messages"][1].get("name").is_none(),
        "a participant name is left out instead: {named}"
    );

    let tool_named = json!({"model": "m", "messages": [
        {"role": "user", "content": "Weather?"},
        {"role": "assistant", "content": null, "tool_calls": [
            {"id": "D681PevKs", "type": "function", "function": {"name": "get_weather", "arguments": "{}"}}
        ]},
        {"role": "tool", "tool_call_id": "D681PevKs", "name": "get_weather", "content": "18C"}
    ]});
    let out = encode_with(&chat(tool_named.clone()), STRICT).unwrap();
    assert_eq!(out["messages"][2]["name"], "get_weather");
}

#[test]
fn a_strict_profile_carries_a_foreign_request_without_refusing_it() {
    let mut req = foreign(DialectId::AnthropicMessages);
    req.system = vec![kaeso_kpp::Block::text("Be brief.")];
    req.sampling.max_output_tokens = Some(64);
    req.user = Some("user-42".into());
    req.stream = StreamMode::on(true);
    let out = encode_with(&Request::Generate(req), STRICT).unwrap();
    assert_eq!(
        out,
        json!({
            "model": "example-model",
            "messages": [
                {"role": "system", "content": "Be brief."},
                {"role": "user", "content": "Hi"}
            ],
            "max_tokens": 64,
            "stream": true,
            "stream_options": {"include_usage": true}
        })
    );
}

#[test]
fn rewritten_keys_never_leak_back_through_conflicts_or_explicit_nulls() {
    let err = encode_with(
        &chat(json!({"model": "m", "messages": [], "max_completion_tokens": 20, "max_tokens": 50})),
        STRICT,
    )
    .unwrap_err();
    assert_eq!(
        refusal(&err),
        (
            Some("max_tokens"),
            Some("max_tokens"),
            "Example Cloud takes one output limit; send `max_tokens` or `max_completion_tokens`, not both with different values."
                .to_owned()
        )
    );

    let out = encode_with(
        &chat(json!({"model": "m", "messages": [], "user": "a", "safety_identifier": "b"})),
        STRICT,
    )
    .unwrap();
    assert_eq!(out, json!({"model": "m", "messages": []}));

    let out = encode_with(
        &chat(json!({
            "model": "m", "messages": [],
            "seed": null, "user": null, "safety_identifier": null, "max_completion_tokens": null
        })),
        STRICT,
    )
    .unwrap();
    assert_eq!(
        out,
        json!({"model": "m", "messages": [], "random_seed": null, "max_tokens": null})
    );
}

#[test]
fn a_refused_message_field_from_another_format_is_named_where_the_app_wrote_it() {
    let mut req = foreign(DialectId::OpenAiResponses);
    req.messages = vec![
        Message::user("Tell me a secret."),
        Message::new(
            kaeso_kpp::Role::Assistant,
            vec![kaeso_kpp::Block::Refusal(kaeso_kpp::RefusalBlock::new(
                "I cannot share that.",
            ))],
        ),
        Message::user("Then say hello."),
    ];
    let err = encode_with(&Request::Generate(req.clone()), STRICT).unwrap_err();
    assert_eq!(
        refusal(&err),
        (
            Some("refusal block"),
            Some("messages[1].blocks[0]"),
            "`refusal block` is not supported by Example Cloud; remove the refusal from the conversation history or replace it with text."
                .to_owned()
        )
    );
    let openai = encode_with(&Request::Generate(req), ChatProfile::OPENAI).unwrap();
    assert_eq!(openai["messages"][1]["refusal"], "I cannot share that.");

    let err = encode_with(
        &chat(json!({"model": "m", "messages": [
            {"role": "user", "content": "Tell me a secret."},
            {"role": "assistant", "content": null, "refusal": "I cannot share that."},
            {"role": "user", "content": "Then say hello."}
        ]})),
        STRICT,
    )
    .unwrap_err();
    assert_eq!(refusal(&err).1, Some("messages[1].refusal"));
}

#[test]
fn a_profile_without_prefill_refuses_a_conversation_that_ends_with_the_assistant() {
    let mut req = foreign(DialectId::AnthropicMessages);
    req.messages = vec![
        Message::user("Name a colour."),
        Message::new(
            kaeso_kpp::Role::Assistant,
            vec![kaeso_kpp::Block::text("The colour is")],
        ),
    ];
    let err = encode_with(&Request::Generate(req.clone()), STRICT).unwrap_err();
    assert_eq!(
        refusal(&err),
        (
            Some("assistant prefill"),
            Some("messages[1]"),
            "Example Cloud cannot continue a prefilled assistant message; end the conversation with a user message."
                .to_owned()
        )
    );
    assert!(encode_with(&Request::Generate(req), ChatProfile::OPENAI).is_ok());

    let own_prefix = encode_with(
        &chat(json!({"model": "m", "messages": [
            {"role": "user", "content": "Name a colour."},
            {"role": "assistant", "content": "The colour is", "prefix": true}
        ]})),
        STRICT,
    )
    .unwrap();
    assert_eq!(own_prefix["messages"][1]["prefix"], true);
    let not_a_prefix = encode_with(
        &chat(json!({"model": "m", "messages": [
            {"role": "user", "content": "Name a colour."},
            {"role": "assistant", "content": "The colour is", "prefix": false}
        ]})),
        STRICT,
    )
    .unwrap_err();
    assert_eq!(refusal(&not_a_prefix).1, Some("messages[1]"));

    let after_tool_call = encode_with(
        &chat(json!({"model": "m", "messages": [
            {"role": "user", "content": "Weather?"},
            {"role": "assistant", "content": null, "tool_calls": [
                {"id": "D681PevKs", "type": "function", "function": {"name": "get_weather", "arguments": "{}"}}
            ]}
        ]})),
        STRICT,
    );
    assert!(after_tool_call.is_ok());
}

#[test]
fn a_refused_field_kaeso_models_is_found_as_well_as_one_it_passes_through() {
    let profile = ChatProfile::compatible("Example Cloud").refusing(&["parallel_tool_calls"]);
    let err = encode_with(
        &chat(
            json!({"model": "m", "parallel_tool_calls": false, "messages": [
                {"role": "user", "content": "Hi"}
            ]}),
        ),
        profile,
    )
    .unwrap_err();
    assert_eq!(
        refusal(&err),
        (
            Some("parallel_tool_calls"),
            Some("parallel_tool_calls"),
            "`parallel_tool_calls` is not supported by Example Cloud; remove it from the request."
                .to_owned()
        )
    );
    let every: ChatRequest<Vec<Value>> = serde_json::from_value(json!({
        "model": "m", "messages": [{}], "temperature": 1, "top_p": 1,
        "max_completion_tokens": 1, "max_tokens": 1, "stop": "x", "seed": 1,
        "frequency_penalty": 0, "presence_penalty": 0, "n": 1, "reasoning_effort": "low",
        "reasoning": {"effort": "low"},
        "response_format": {}, "tools": [{}], "tool_choice": "auto",
        "parallel_tool_calls": true, "user": "u", "safety_identifier": "s",
        "stream": true, "stream_options": {}, "modalities": ["text"],
        "audio": {"voice": "marin"}
    }))
    .unwrap();
    for field in crate::wire::struct_fields::<ChatRequest<Vec<Value>>>() {
        assert!(sends_known(&every, field), "{field}");
    }
    assert!(!sends_known(
        &ChatRequest::<Vec<Value>>::default(),
        "parallel_tool_calls"
    ));
}

#[test]
fn a_greedy_top_p_profile_sends_top_p_1_with_temperature_0() {
    let greedy = ChatProfile::compatible("Example Cloud").greedy_top_p();
    let (_, body) = fixtures("openai_chat", "requests", "json")
        .into_iter()
        .find(|(n, _)| n == "providers/mistral/greedy-sampling")
        .unwrap();
    let req = decode(&body).unwrap();
    let out = encode_with(&req, greedy).unwrap();
    assert_eq!(
        (&out["temperature"], &out["top_p"]),
        (&json!(0), &json!(1.0))
    );
    assert!(
        encode_with(&req, ChatProfile::compatible("Example Cloud")).unwrap()["top_p"].is_null()
    );

    let sent = |body: Value| encode_with(&chat(body), greedy);
    let null =
        sent(json!({"model": "m", "messages": [], "temperature": 0, "top_p": null})).unwrap();
    assert_eq!(null["top_p"], json!(1.0));
    for top_p in [json!(1), json!(0.9), json!(0)] {
        let out =
            sent(json!({"model": "m", "messages": [], "temperature": 0, "top_p": top_p})).unwrap();
        assert_eq!(
            out["top_p"].as_f64(),
            Some(1.0),
            "{top_p}: greedy ignores top_p"
        );
    }
    let warm =
        sent(json!({"model": "m", "messages": [], "temperature": 0.2, "top_p": 0.9})).unwrap();
    assert_eq!(warm["top_p"], json!(0.9));
    let unset = sent(json!({"model": "m", "messages": [], "temperature": 0.2})).unwrap();
    assert!(unset.get("top_p").is_none(), "{unset}");

    let mut anthropic = foreign(DialectId::AnthropicMessages);
    anthropic.sampling.temperature = Some(0.0);
    let out = encode_with(&Request::Generate(anthropic), greedy).unwrap();
    assert_eq!(out["top_p"], json!(1.0));
}

#[test]
fn a_stop_list_profile_sends_a_chat_apps_single_stop_string_as_a_list() {
    let fixture = |name: &str| {
        fixtures("openai_chat", "requests", "json")
            .into_iter()
            .find(|(n, _)| n == name)
            .unwrap_or_else(|| panic!("no request fixture {name}"))
            .1
    };
    let refused: Value = serde_json::from_slice(&fixture("providers/cohere/stop-string")).unwrap();
    assert_eq!(refused["stop"], "6");
    let req = decode(&fixture("providers/cohere/stop-string")).unwrap();
    let as_written = encode_with(&req, ChatProfile::compatible("Example Cloud")).unwrap();
    assert_eq!(as_written["stop"], "6");
    let listed = encode_with(&req, ChatProfile::compatible("Example Cloud").stop_list()).unwrap();
    assert_eq!(listed["stop"], json!(["6"]));
    let req = chat(json!({"model": "m", "messages": [], "stop": ["a", "b"]}));
    let listed = encode_with(&req, ChatProfile::compatible("Example Cloud").stop_list()).unwrap();
    assert_eq!(listed["stop"], json!(["a", "b"]));
    let req = chat(json!({"model": "m", "messages": []}));
    let listed = encode_with(&req, ChatProfile::compatible("Example Cloud").stop_list()).unwrap();
    assert!(listed.get("stop").is_none());
    let mut req = foreign(DialectId::AnthropicMessages);
    req.sampling.stop = vec!["END".to_owned()];
    let listed = encode_with(
        &Request::Generate(req),
        ChatProfile::compatible("Example Cloud").stop_list(),
    )
    .unwrap();
    assert_eq!(listed["stop"], json!(["END"]));
}

#[test]
fn a_partial_prefill_profile_marks_another_formats_prefill_and_nothing_else() {
    let partial = ChatProfile::compatible("Example Cloud").partial_prefill();
    let mut prefill = foreign(DialectId::AnthropicMessages);
    prefill.messages.push(Message::new(
        Role::Assistant,
        vec![Block::text("1. Red\n2.")],
    ));
    let req = Request::Generate(prefill);
    let sent = encode_with(&req, partial).unwrap();
    assert_eq!(
        sent["messages"][1],
        json!({"role": "assistant", "content": "1. Red\n2.", "partial": true})
    );
    let plain = encode_with(&req, ChatProfile::compatible("Example Cloud")).unwrap();
    assert!(plain["messages"][1].get("partial").is_none(), "{plain}");

    let ends_with_user = encode_with(
        &Request::Generate(foreign(DialectId::AnthropicMessages)),
        partial,
    )
    .unwrap();
    assert!(
        ends_with_user["messages"][0].get("partial").is_none(),
        "{ends_with_user}"
    );

    let mut calling = foreign(DialectId::OpenAiResponses);
    calling.messages.push(Message::new(
        Role::Assistant,
        vec![Block::tool_call(
            "call_1",
            "get_weather",
            RawJson::from_serialize(&json!({"city": "Paris"})).unwrap(),
        )],
    ));
    let sent = encode_with(&Request::Generate(calling), partial).unwrap();
    assert!(sent["messages"][1].get("partial").is_none(), "{sent}");

    let own = chat(json!({"model": "m", "messages": [
        {"role": "user", "content": "Name three colours."},
        {"role": "assistant", "content": "1. Red"}
    ]}));
    let sent = encode_with(&own, partial).unwrap();
    assert!(sent["messages"][1].get("partial").is_none(), "{sent}");
}

#[test]
fn a_thinking_switch_profile_turns_thinking_on_and_off_and_sends_a_budget_as_written() {
    let switch = ChatProfile::compatible("Example Cloud").thinking_switch();
    let sent = |req: &Request| encode_with(req, switch).unwrap();
    let thinking = |mode, effort, budget| {
        let mut g = foreign(DialectId::AnthropicMessages);
        let mut r = kaeso_kpp::ReasoningConfig::default();
        r.mode = mode;
        r.effort = effort;
        r.budget_tokens = budget;
        g.reasoning = Some(r);
        Request::Generate(g)
    };
    use kaeso_kpp::{ReasoningEffort, ReasoningMode};

    let budget = thinking(Some(ReasoningMode::Enabled), None, Some(2048));
    let out = sent(&budget);
    assert_eq!(
        (&out["enable_thinking"], &out["thinking_budget"]),
        (&json!(true), &json!(2048))
    );
    assert!(out.get("reasoning_effort").is_none(), "{out}");
    let openai = encode_with(&budget, ChatProfile::compatible("Example Cloud")).unwrap();
    assert_eq!(openai["reasoning_effort"], "low");
    assert!(openai.get("enable_thinking").is_none(), "{openai}");

    let off = sent(&thinking(Some(ReasoningMode::Disabled), None, None));
    assert_eq!(off["enable_thinking"], false);
    assert!(off.get("reasoning_effort").is_none(), "{off}");

    let adaptive = sent(&thinking(Some(ReasoningMode::Adaptive), None, None));
    assert_eq!(adaptive["enable_thinking"], true);
    assert!(adaptive.get("thinking_budget").is_none(), "{adaptive}");

    let effort = sent(&thinking(None, Some(ReasoningEffort::Low), None));
    assert_eq!(
        (&effort["enable_thinking"], &effort["reasoning_effort"]),
        (&json!(true), &json!("low"))
    );
    assert!(effort.get("thinking_budget").is_none(), "{effort}");

    for none in ["none", "minimal"] {
        let out = sent(&chat(json!({
            "model": "m", "messages": [{"role": "user", "content": "Hi"}], "reasoning_effort": none
        })));
        assert_eq!(out["enable_thinking"], false, "{none}");
        assert!(out.get("reasoning_effort").is_none(), "{out}");
    }

    let own = sent(&chat(json!({
        "model": "m", "messages": [{"role": "user", "content": "Hi"}],
        "reasoning_effort": "high", "enable_thinking": false, "thinking_budget": 300
    })));
    assert_eq!(
        (
            &own["enable_thinking"],
            &own["thinking_budget"],
            &own["reasoning_effort"]
        ),
        (&json!(false), &json!(300), &json!("high"))
    );

    let plain = sent(&chat(
        json!({"model": "m", "messages": [{"role": "user", "content": "Hi"}]}),
    ));
    assert!(plain.get("enable_thinking").is_none(), "{plain}");
}

#[test]
fn a_separate_reasoning_profile_asks_for_reasoning_in_its_own_field_unless_the_app_decided() {
    let separate = ChatProfile::compatible("Example Cloud").separate_reasoning();
    let plain = chat(json!({"model": "m", "messages": [{"role": "user", "content": "Hi"}]}));
    assert_eq!(
        encode_with(&plain, separate).unwrap()["separate_reasoning"],
        true
    );
    let anthropic = Request::Generate(foreign(DialectId::AnthropicMessages));
    assert_eq!(
        encode_with(&anthropic, separate).unwrap()["separate_reasoning"],
        true
    );
    let inline = chat(json!({
        "model": "m", "messages": [{"role": "user", "content": "Hi"}], "separate_reasoning": false
    }));
    assert_eq!(
        encode_with(&inline, separate).unwrap()["separate_reasoning"],
        false
    );
    let null = chat(json!({
        "model": "m", "messages": [{"role": "user", "content": "Hi"}], "separate_reasoning": null
    }));
    assert_eq!(
        encode_with(&null, separate).unwrap()["separate_reasoning"],
        Value::Null
    );
    let openai = encode_with(&plain, ChatProfile::compatible("Example Cloud")).unwrap();
    assert!(openai.get("separate_reasoning").is_none(), "{openai}");
}

#[test]
fn a_thinking_type_profile_switches_thinking_with_its_object_and_keeps_an_effort_as_written() {
    let switch = ChatProfile::compatible("Example Cloud").thinking_type();
    let sent = |req: &Request| encode_with(req, switch).unwrap();
    let thinking = |mode, effort, budget| {
        let mut g = foreign(DialectId::AnthropicMessages);
        let mut r = kaeso_kpp::ReasoningConfig::default();
        r.mode = mode;
        r.effort = effort;
        r.budget_tokens = budget;
        g.reasoning = Some(r);
        Request::Generate(g)
    };
    use kaeso_kpp::{ReasoningEffort, ReasoningMode};

    let off = sent(&thinking(Some(ReasoningMode::Disabled), None, None));
    assert_eq!(off["thinking"], json!({"type": "disabled"}));
    assert!(off.get("reasoning_effort").is_none(), "{off}");

    let budget = sent(&thinking(Some(ReasoningMode::Enabled), None, Some(2048)));
    assert_eq!(
        (&budget["thinking"], &budget["reasoning_effort"]),
        (&json!({"type": "enabled"}), &json!("low"))
    );
    assert!(budget.get("enable_thinking").is_none(), "{budget}");

    let adaptive = sent(&thinking(Some(ReasoningMode::Adaptive), None, None));
    assert_eq!(adaptive["thinking"], json!({"type": "enabled"}));
    assert!(adaptive.get("reasoning_effort").is_none(), "{adaptive}");

    let effort = sent(&thinking(None, Some(ReasoningEffort::High), None));
    assert_eq!(effort["reasoning_effort"], "high");
    assert!(effort.get("thinking").is_none(), "{effort}");

    for none in ["none", "minimal"] {
        let out = sent(&chat(json!({
            "model": "m", "messages": [{"role": "user", "content": "Hi"}], "reasoning_effort": none
        })));
        assert_eq!(out["thinking"], json!({"type": "disabled"}), "{none}");
        assert!(out.get("reasoning_effort").is_none(), "{out}");
    }

    let own = sent(&chat(json!({
        "model": "m", "messages": [{"role": "user", "content": "Hi"}],
        "reasoning_effort": "low", "thinking": {"type": "enabled"}
    })));
    assert_eq!(
        (&own["thinking"], &own["reasoning_effort"]),
        (&json!({"type": "enabled"}), &json!("low"))
    );

    let plain = sent(&chat(
        json!({"model": "m", "messages": [{"role": "user", "content": "Hi"}]}),
    ));
    assert!(plain.get("thinking").is_none(), "{plain}");
    let openai = encode_with(
        &thinking(Some(ReasoningMode::Disabled), None, None),
        ChatProfile::compatible("Example Cloud"),
    )
    .unwrap();
    assert!(openai.get("thinking").is_none(), "{openai}");
}

#[test]
fn a_profile_refuses_a_key_inside_an_object_field_and_values_it_names() {
    let profile = ChatProfile::compatible("Example Cloud")
        .refusing(&["web_search_options.user_location"])
        .refusing_values(&[("service_tier", &["priority", "scale"])]);
    let body = |extra: Value| {
        let mut b = json!({"model": "m", "messages": [{"role": "user", "content": "Hi"}]});
        b.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        chat(b)
    };
    let located = body(json!({"web_search_options": {
        "user_location": {"type": "approximate", "approximate": {"country": "CN"}}
    }}));
    let e = encode_with(&located, profile).unwrap_err();
    assert!(matches!(e.kind, ErrorKind::Unsupported { .. }), "{e:?}");
    assert_eq!(e.param.as_deref(), Some("web_search_options.user_location"));
    assert!(e.message.contains("Example Cloud"), "{}", e.message);
    let sent = encode_with(&body(json!({"web_search_options": {}})), profile).unwrap();
    assert_eq!(sent["web_search_options"], json!({}));

    let e = encode_with(&body(json!({"service_tier": "priority"})), profile).unwrap_err();
    assert_eq!(e.param.as_deref(), Some("service_tier"));
    assert!(
        e.message.contains(r#"`service_tier: "priority"`"#),
        "{}",
        e.message
    );
    for tier in ["flex", "fast", "default", "auto"] {
        let sent = encode_with(&body(json!({"service_tier": tier})), profile).unwrap();
        assert_eq!(sent["service_tier"], tier);
    }
}

#[test]
fn a_function_without_parameters_reaches_mistral_with_an_empty_object_schema() {
    let req = chat(json!({
        "model": "m",
        "messages": [{"role": "user", "content": "What time is it?"}],
        "tools": [{"type": "function", "function": {"name": "now"}}]
    }));
    let function =
        |profile: ChatProfile| encode_with(&req, profile).unwrap()["tools"][0]["function"].clone();
    assert_eq!(
        function(ChatProfile::compatible("Mistral").with_tool_parameters())["parameters"],
        json!({"type": "object", "properties": {}})
    );
    assert!(function(ChatProfile::OPENAI).get("parameters").is_none());
}

#[test]
fn a_leading_system_only_profile_moves_another_formats_later_system_text_into_the_next_user_turn() {
    let leading = ChatProfile::compatible("Example Cloud").leading_system_only();
    let mut g = foreign(DialectId::AnthropicMessages);
    g.system = vec![Block::text("Answer in one short sentence.")];
    g.messages = vec![
        Message::user("Pick a colour."),
        Message::new(Role::Assistant, vec![Block::text("Blue.")]),
        Message::new(
            Role::System,
            vec![Block::text("From now on, answer in French.")],
        ),
        Message::user("Pick another one."),
    ];
    let req = Request::Generate(g);
    let roles = |sent: &Value| -> Vec<String> {
        sent["messages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m["role"].as_str().unwrap().to_owned())
            .collect()
    };
    let sent = encode_with(&req, leading).unwrap();
    assert_eq!(roles(&sent), ["system", "user", "assistant", "user"]);
    assert_eq!(
        sent["messages"][0]["content"],
        "Answer in one short sentence."
    );
    assert_eq!(
        sent["messages"][3]["content"],
        json!([
            {"type": "text", "text": "From now on, answer in French."},
            {"type": "text", "text": "Pick another one."}
        ])
    );
    let placed = encode_with(&req, ChatProfile::compatible("Example Cloud")).unwrap();
    assert_eq!(
        roles(&placed),
        ["system", "user", "assistant", "system", "user"]
    );

    let own = chat(json!({"model": "m", "messages": [
        {"role": "user", "content": "Pick a colour."},
        {"role": "assistant", "content": "Blue."},
        {"role": "system", "content": "From now on, answer in French."},
        {"role": "user", "content": "Pick another one."}
    ]}));
    let sent = encode_with(&own, leading).unwrap();
    assert_eq!(roles(&sent), ["user", "assistant", "system", "user"]);

    let (_, body) = fixtures("anthropic_messages", "requests", "json")
        .into_iter()
        .find(|(n, _)| n == "claude-code-mid-conversation-system")
        .unwrap();
    let claude_code = crate::dispatch::decode_request(
        DialectId::AnthropicMessages,
        kaeso_kpp::RequestKind::Generate,
        &body,
        &crate::codec::HeaderList::new(),
    )
    .unwrap();
    let sent = encode_with(&claude_code, leading.system_role()).unwrap();
    assert_eq!(roles(&sent), ["system", "user"]);
    let user = sent["messages"][1]["content"].to_string();
    assert!(
        user.contains("say hi") && user.contains("# Environment"),
        "{user}"
    );
}

#[test]
fn a_profile_that_replays_reasoning_as_read_sends_grok_clis_reasoning_content_in_its_own_key() {
    let (_, body) = fixtures("openai_chat", "requests", "json")
        .into_iter()
        .find(|(n, _)| n == "grok-cli-reasoning-content")
        .unwrap();
    let req = decode(&body).unwrap();
    let reads = ChatProfile::compatible("Example Cloud").reasoning_fields(&["reasoning"]);
    let assistants = |profile: ChatProfile| -> Vec<Value> {
        encode_with(&req, profile).unwrap()["messages"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|m| m["role"] == "assistant")
            .cloned()
            .collect()
    };
    let renamed = assistants(reads.replay_reasoning_as_read());
    assert_eq!(renamed[0]["reasoning"], "The user wants echo ok.");
    assert_eq!(renamed[1]["reasoning"], "Answer briefly.");
    assert!(renamed.iter().all(|m| m.get("reasoning_content").is_none()));
    let as_sent = assistants(reads);
    assert_eq!(as_sent[0]["reasoning_content"], "The user wants echo ok.");
    let both_read = ChatProfile::compatible("Example Cloud")
        .reasoning_fields(&["reasoning_content", "reasoning"])
        .replay_reasoning_as_read();
    assert_eq!(
        assistants(both_read)[0]["reasoning_content"],
        "The user wants echo ok."
    );

    let both = chat(json!({"model": "m", "messages": [
        {"role": "user", "content": "Pick a number."},
        {"role": "assistant", "content": "7", "reasoning_content": "One number.", "reasoning": "Seven."},
        {"role": "user", "content": "Why?"}
    ]}));
    let sent = encode_with(&both, reads.replay_reasoning_as_read()).unwrap();
    assert_eq!(sent["messages"][1]["reasoning_content"], "One number.");
    assert_eq!(sent["messages"][1]["reasoning"], "Seven.");
}

#[test]
fn fireworks_takes_video_url_parts_and_the_end_user_as_user() {
    let fireworks = ChatProfile::compatible("Fireworks AI")
        .end_user_as_user()
        .with_video_url()
        .reasoning_fields(&["reasoning_content"]);
    let (_, body) = fixtures("openai_chat", "requests", "json")
        .into_iter()
        .find(|(n, _)| n == "providers/fireworks-ai/video-url")
        .unwrap();
    let sent = encode_with(&decode(&body).unwrap(), fireworks).unwrap();
    assert_eq!(sent, serde_json::from_slice::<Value>(&body).unwrap());

    let mut req = foreign(DialectId::AnthropicMessages);
    req.user = Some("user-0001".to_owned());
    let sent = encode_with(&Request::Generate(req), fireworks).unwrap();
    assert_eq!(
        (&sent["user"], sent.get("safety_identifier")),
        (&json!("user-0001"), None)
    );
}

#[test]
fn nebius_gets_developer_messages_as_system_the_end_user_as_user_and_video_url_parts() {
    let nebius = ChatProfile::compatible("Nebius Token Factory")
        .system_role()
        .end_user_as_user()
        .with_video_url()
        .reasoning_fields(&["reasoning_content", "reasoning"]);
    let (_, body) = fixtures("openai_chat", "requests", "json")
        .into_iter()
        .find(|(n, _)| n == "providers/nebius/video-url")
        .unwrap();
    let sent = encode_with(&decode(&body).unwrap(), nebius).unwrap();
    assert_eq!(sent, serde_json::from_slice::<Value>(&body).unwrap());

    let sent = encode_with(
        &chat(json!({
            "model": "zai-org/GLM-5.3",
            "messages": [
                {"role": "developer", "content": "Answer briefly."},
                {"role": "user", "content": "Hi"}
            ],
            "safety_identifier": "user-0001"
        })),
        nebius,
    )
    .unwrap();
    assert_eq!(
        (
            &sent["messages"][0]["role"],
            &sent["user"],
            sent.get("safety_identifier")
        ),
        (&json!("system"), &json!("user-0001"), None)
    );
}

#[test]
fn sambanova_refuses_the_penalties_it_ignores_and_leaves_out_the_end_user_and_cache_key() {
    let sambanova = ChatProfile::compatible("SambaNova")
        .without_end_user()
        .without_cache_key()
        .with_video_url()
        .reasoning_fields(&["reasoning"])
        .refusing(&["frequency_penalty", "presence_penalty"]);
    for field in ["frequency_penalty", "presence_penalty"] {
        let err = encode_with(
            &chat(json!({
                "model": "gpt-oss-120b",
                "messages": [{"role": "user", "content": "Hi"}],
                field: 0.5
            })),
            sambanova,
        )
        .unwrap_err();
        assert_eq!(
            refusal(&err),
            (
                Some(field),
                Some(field),
                format!("`{field}` is not supported by SambaNova; remove it from the request.")
            )
        );
    }
    let sent = encode_with(
        &chat(json!({
            "model": "gpt-oss-120b",
            "messages": [{"role": "developer", "content": "Be brief."}, {"role": "user", "content": "Hi"}],
            "safety_identifier": "user-0001"
        })),
        sambanova,
    )
    .unwrap();
    assert_eq!(sent["messages"][0]["role"], "developer");
    assert!(
        sent.get("safety_identifier").is_none() && sent.get("user").is_none(),
        "{sent}"
    );
}

#[test]
fn hugging_face_gets_max_tokens_developer_messages_as_system_and_no_end_user() {
    let hugging_face = ChatProfile::compatible("Hugging Face")
        .max_tokens()
        .system_role()
        .without_end_user()
        .reasoning_fields(&["reasoning_content", "reasoning"]);
    let sent = encode_with(
        &chat(json!({
            "model": "openai/gpt-oss-120b:groq",
            "messages": [
                {"role": "developer", "content": "Answer briefly."},
                {"role": "user", "content": "Hi"}
            ],
            "max_completion_tokens": 256,
            "safety_identifier": "user-0001"
        })),
        hugging_face,
    )
    .unwrap();
    assert_eq!(sent["model"], "openai/gpt-oss-120b:groq");
    assert_eq!(sent["messages"][0]["role"], "system");
    assert_eq!(
        (&sent["max_tokens"], sent.get("max_completion_tokens")),
        (&json!(256), None)
    );
    assert!(
        sent.get("safety_identifier").is_none() && sent.get("user").is_none(),
        "{sent}"
    );
}

#[test]
fn nvidia_gets_max_tokens_developer_messages_as_system_no_end_user_and_its_thinking_switch() {
    let nvidia = ChatProfile::compatible("NVIDIA")
        .max_tokens()
        .system_role()
        .without_end_user()
        .reasoning_fields(&["reasoning_content"]);
    let (_, body) = fixtures("openai_chat", "requests", "json")
        .into_iter()
        .find(|(n, _)| n == "providers/nvidia/reasoning-stream")
        .unwrap();
    let sent = encode_with(&decode(&body).unwrap(), nvidia).unwrap();
    assert_eq!(sent, serde_json::from_slice::<Value>(&body).unwrap());

    let sent = encode_with(
        &chat(json!({
            "model": "nvidia/nemotron-3-super-120b-a12b",
            "messages": [
                {"role": "developer", "content": "Answer briefly."},
                {"role": "user", "content": "Hi"}
            ],
            "max_completion_tokens": 1024,
            "user": "user-0001"
        })),
        nvidia,
    )
    .unwrap();
    assert_eq!(sent["messages"][0]["role"], "system");
    assert_eq!(
        (&sent["max_tokens"], sent.get("max_completion_tokens")),
        (&json!(1024), None)
    );
    assert!(
        sent.get("safety_identifier").is_none() && sent.get("user").is_none(),
        "{sent}"
    );
}

#[test]
fn baseten_gets_max_tokens_system_messages_the_end_user_as_user_and_its_thinking_back() {
    let baseten = ChatProfile::compatible("Baseten")
        .max_tokens()
        .system_role()
        .end_user_as_user()
        .reasoning_fields(&["reasoning_content"]);
    let sent = encode_with(
        &chat(json!({
            "model": "reflection/Beam-1.0",
            "messages": [
                {"role": "developer", "content": "Answer briefly."},
                {"role": "user", "content": "Is 91 prime?"},
                {"role": "assistant", "content": "No.", "reasoning_content": "91 = 7 × 13."},
                {"role": "user", "content": "And 97?"}
            ],
            "max_completion_tokens": 1024,
            "safety_identifier": "user-0001"
        })),
        baseten,
    )
    .unwrap();
    assert_eq!(sent["messages"][0]["role"], "system");
    assert_eq!(sent["messages"][2]["reasoning_content"], "91 = 7 × 13.");
    assert_eq!(
        (&sent["max_tokens"], sent.get("max_completion_tokens")),
        (&json!(1024), None)
    );
    assert_eq!(
        (&sent["user"], sent.get("safety_identifier")),
        (&json!("user-0001"), None)
    );
}

#[test]
fn siliconflow_gets_an_anthropic_apps_thinking_as_enable_thinking_and_its_budget() {
    let siliconflow = ChatProfile::compatible("SiliconFlow")
        .max_tokens()
        .system_role()
        .without_end_user()
        .thinking_switch()
        .reasoning_fields(&["reasoning_content"]);
    let (_, body) = fixtures("openai_chat", "requests", "json")
        .into_iter()
        .find(|(n, _)| n == "providers/siliconflow/thinking-off")
        .unwrap();
    let sent = encode_with(&decode(&body).unwrap(), siliconflow).unwrap();
    assert_eq!(sent, serde_json::from_slice::<Value>(&body).unwrap());

    let mut req = foreign(DialectId::AnthropicMessages);
    req.user = Some("user-0001".to_owned());
    req.sampling.max_output_tokens = Some(4096);
    let mut thinking = kaeso_kpp::ReasoningConfig::default();
    thinking.mode = Some(kaeso_kpp::ReasoningMode::Enabled);
    thinking.budget_tokens = Some(1024);
    req.reasoning = Some(thinking);
    let sent = encode_with(&Request::Generate(req), siliconflow).unwrap();
    assert_eq!(
        (
            &sent["enable_thinking"],
            &sent["thinking_budget"],
            &sent["max_tokens"]
        ),
        (&json!(true), &json!(1024), &json!(4096))
    );
    assert!(
        sent.get("safety_identifier").is_none() && sent.get("user").is_none(),
        "{sent}"
    );
}

const PERPLEXITY: ChatProfile = ChatProfile::compatible("Perplexity")
    .at_path("/v1/sonar")
    .max_tokens()
    .system_role()
    .without_end_user()
    .without_cache_key()
    .without_stream_options()
    .refusing(&["frequency_penalty", "logprobs", "stream_mode", "tools"]);

fn sent_to_perplexity(req: &Request) -> (String, Value) {
    let mut ctx = EgressCtx::new(req).with_chat_profile(PERPLEXITY);
    let out = OpenAiChat::encode_request(req, &mut ctx).unwrap();
    (out.path, serde_json::from_slice(&out.body).unwrap())
}

#[test]
fn perplexity_gets_its_search_fields_as_written_at_its_own_path() {
    let requests: Vec<_> = fixtures("openai_chat", "requests", "json")
        .into_iter()
        .filter(|(n, _)| n.starts_with("providers/perplexity/"))
        .collect();
    assert_eq!(requests.len(), 3);
    for (name, body) in requests {
        let (path, sent) = sent_to_perplexity(&decode(&body).unwrap());
        assert_eq!(path, "/v1/sonar", "{name}");
        assert_eq!(
            sent,
            serde_json::from_slice::<Value>(&body).unwrap(),
            "{name}"
        );
    }
}

#[test]
fn perplexity_gets_no_stream_options_and_refuses_options_other_than_usage() {
    let (_, sent) = sent_to_perplexity(&chat(json!({
        "model": "sonar",
        "messages": [{"role": "developer", "content": "Be brief."}, {"role": "user", "content": "Hi"}],
        "stream": true,
        "stream_options": {"include_usage": true},
        "max_completion_tokens": 128,
        "safety_identifier": "user-0001"
    })));
    assert_eq!(sent["stream"], true);
    assert_eq!(sent["messages"][0]["role"], "system");
    assert_eq!(sent["max_tokens"], 128);
    for key in [
        "stream_options",
        "max_completion_tokens",
        "safety_identifier",
        "user",
    ] {
        assert!(sent.get(key).is_none(), "{key}: {sent}");
    }

    let mut req = foreign(DialectId::AnthropicMessages);
    req.stream = StreamMode::on(true);
    let (_, sent) = sent_to_perplexity(&Request::Generate(req));
    assert_eq!(sent["stream"], true);
    assert!(sent.get("stream_options").is_none(), "{sent}");

    let err = encode_with(
        &chat(json!({
            "model": "sonar",
            "messages": [{"role": "user", "content": "Hi"}],
            "stream": true,
            "stream_options": {"include_usage": true, "include_obfuscation": false}
        })),
        PERPLEXITY,
    )
    .unwrap_err();
    assert_eq!(
        refusal(&err),
        (
            Some("stream_options.include_obfuscation"),
            Some("stream_options.include_obfuscation"),
            "`stream_options.include_obfuscation` is not supported by Perplexity; remove it from the request."
                .to_owned()
        )
    );
}

#[test]
fn perplexity_refuses_tools_and_the_fields_its_api_reference_leaves_out() {
    for (field, value) in [
        (
            "tools",
            json!([{"type": "function", "function": {"name": "f", "parameters": {"type": "object"}}}]),
        ),
        ("frequency_penalty", json!(0.5)),
        ("logprobs", json!(true)),
        ("stream_mode", json!("concise")),
    ] {
        let err = encode_with(
            &chat(json!({
                "model": "sonar",
                "messages": [{"role": "user", "content": "Hi"}],
                field: value
            })),
            PERPLEXITY,
        )
        .unwrap_err();
        assert_eq!(
            refusal(&err),
            (
                Some(field),
                Some(field),
                format!("`{field}` is not supported by Perplexity; remove it from the request.")
            )
        );
    }
}

#[test]
fn a_profile_built_at_runtime_sends_its_own_path_and_no_stream_options() {
    let profile = ChatProfile::compatible("Example Cloud")
        .at_path("/v1/answers")
        .without_stream_options();
    let req = chat(json!({
        "model": "m",
        "messages": [{"role": "user", "content": "Hi"}],
        "stream": true,
        "stream_options": {"include_usage": true}
    }));
    let mut ctx = EgressCtx::new(&req).with_chat_profile(profile);
    let out = OpenAiChat::encode_request(&req, &mut ctx).unwrap();
    assert_eq!(out.path, "/v1/answers");
    let sent: Value = serde_json::from_slice(&out.body).unwrap();
    assert_eq!(sent["stream"], true);
    assert!(sent.get("stream_options").is_none(), "{sent}");
}

#[test]
fn a_profile_refusing_only_message_names_lets_another_format_s_refusal_through() {
    let profile = ChatProfile::compatible("Example Cloud")
        .without_prefill()
        .refusing_in_messages(&["name"]);
    let mut req = foreign(DialectId::OpenAiResponses);
    req.messages = vec![
        Message::user("Tell me a secret."),
        Message::new(
            Role::Assistant,
            vec![Block::Refusal(kaeso_kpp::RefusalBlock::new(
                "I cannot share that.",
            ))],
        ),
        Message::user("Then say hello."),
    ];
    let sent = encode_with(&Request::Generate(req.clone()), profile).unwrap();
    assert_eq!(sent["messages"][1]["refusal"], "I cannot share that.");

    req.messages.pop();
    let err = encode_with(&Request::Generate(req), profile).unwrap_err();
    assert_eq!(
        refusal(&err),
        (
            Some("assistant prefill"),
            Some("messages[1]"),
            "Example Cloud cannot continue a prefilled assistant message; end the conversation with a user message."
                .to_owned()
        )
    );

    let sent = encode_with(
        &chat(json!({"model": "m", "messages": [
            {"role": "user", "content": "Hi", "name": "ada"}
        ]})),
        profile,
    )
    .unwrap();
    assert!(
        sent["messages"][0].get("name").is_none(),
        "a participant name is left out: {sent}"
    );
}

#[test]
fn a_profile_that_compiles_tool_patterns_sends_hex_escapes_for_nul() {
    let profile = ChatProfile::compatible("Example Cloud").tool_patterns(ToolPatterns::Compiled);
    let req = chat(json!({
        "model": "m",
        "messages": [{"role": "user", "content": "Save it."}],
        "tools": [{"type": "function", "function": {"name": "save", "parameters": {
            "type": "object",
            "properties": {"path": {"type": "string", "pattern": r"^[^\0]*$"}}
        }}}]
    }));
    let mut ctx = EgressCtx::new(&req).with_chat_profile(profile);
    let out = dispatch::encode_request(DialectId::OpenAiChat, &req, &mut ctx).unwrap();
    let sent: Value = serde_json::from_slice(&out.body).unwrap();
    assert_eq!(
        sent["tools"][0]["function"]["parameters"]["properties"]["path"]["pattern"],
        r"^[^\x00]*$"
    );
    assert_eq!(ctx.adapted, ["tools[0]"]);
}

#[test]
fn a_profile_reading_thinking_parts_and_an_error_detail_shows_both_to_the_app() {
    let profile = ChatProfile::compatible("Example Cloud")
        .thinking_parts()
        .error_detail(&["error", "metadata", "raw"]);
    let ctx =
        EgressCtx::for_kind(RequestKind::Generate, StreamMode::Off).with_chat_profile(profile);
    let body = json!({
        "id": "x", "object": "chat.completion", "created": 1, "model": "m",
        "choices": [{"index": 0, "finish_reason": "stop", "message": {"role": "assistant", "content": [
            {"type": "thinking", "thinking": [{"type": "text", "text": "Plan."}]},
            {"type": "text", "text": "Hello."}
        ]}}]
    });
    let reply =
        OpenAiChat::decode_response(200, &HeaderList::new(), body.to_string().as_bytes(), &ctx)
            .unwrap();
    let Reply::Generate(reply) = reply else {
        panic!("not a reply: {reply:?}")
    };
    assert!(
        matches!(&reply.blocks[..], [Block::Reasoning(_), Block::Text(t)] if t.text == "Hello."),
        "{:?}",
        reply.blocks
    );

    let error = json!({"error": {"message": "Provider returned error", "code": 503,
        "metadata": {"raw": "the upstream model is overloaded"}}});
    let err =
        OpenAiChat::decode_response(503, &HeaderList::new(), error.to_string().as_bytes(), &ctx)
            .unwrap_err();
    assert_eq!(
        err.message,
        "Provider returned error: the upstream model is overloaded"
    );
}

const STEPFUN: ChatProfile = ChatProfile::compatible("StepFun")
    .max_tokens()
    .system_role()
    .without_end_user()
    .without_cache_key()
    .without_stream_options()
    .with_video_url()
    .reasoning_fields(&["reasoning", "reasoning_content"])
    .refusing(&[
        "audio",
        "function_call",
        "functions",
        "logit_bias",
        "logprobs",
        "metadata",
        "modalities",
        "parallel_tool_calls",
        "prediction",
        "presence_penalty",
        "prompt_cache_key",
        "prompt_cache_retention",
        "seed",
        "service_tier",
        "store",
        "top_logprobs",
        "web_search_options",
    ])
    .refusing_in_messages(&["name"]);

#[test]
fn stepfun_takes_its_documented_requests_as_written_and_video_url_parts() {
    for (name, body) in fixtures("openai_chat", "requests", "json") {
        if !name.starts_with("providers/stepfun-ai/") {
            continue;
        }
        let sent = encode_with(&decode(&body).unwrap(), STEPFUN).unwrap();
        assert_eq!(
            sent,
            serde_json::from_slice::<Value>(&body).unwrap(),
            "{name}"
        );
    }
}

#[test]
fn stepfun_gets_max_tokens_system_messages_and_no_end_user_cache_key_or_stream_options() {
    let sent = encode_with(
        &chat(json!({
            "model": "step-5-preview",
            "messages": [
                {"role": "developer", "content": "Answer briefly."},
                {"role": "user", "content": "Hi"}
            ],
            "max_completion_tokens": 256,
            "safety_identifier": "user-0001",
            "stream": true,
            "stream_options": {"include_usage": true}
        })),
        STEPFUN,
    )
    .unwrap();
    assert_eq!(sent["messages"][0]["role"], "system");
    assert_eq!(
        (&sent["max_tokens"], sent.get("max_completion_tokens")),
        (&json!(256), None)
    );
    for field in ["safety_identifier", "user", "stream_options"] {
        assert!(sent.get(field).is_none(), "{field}: {sent}");
    }
}

#[test]
fn stepfun_refuses_the_fields_its_chat_reference_leaves_out() {
    for (field, value) in [
        ("presence_penalty", json!(0.5)),
        ("prompt_cache_key", json!("chat-0001")),
        ("seed", json!(7)),
        ("logprobs", json!(true)),
        ("parallel_tool_calls", json!(false)),
        ("store", json!(true)),
    ] {
        let err = encode_with(
            &chat(json!({
                "model": "step-3.7-flash",
                "messages": [{"role": "user", "content": "Hi"}],
                field: value
            })),
            STEPFUN,
        )
        .unwrap_err();
        assert_eq!(
            refusal(&err),
            (
                Some(field),
                Some(field),
                format!("`{field}` is not supported by StepFun; remove it from the request.")
            )
        );
    }
    let named = encode_with(
        &chat(json!({
            "model": "step-3.7-flash",
            "messages": [{"role": "user", "name": "ada", "content": "Hi"}]
        })),
        STEPFUN,
    )
    .unwrap();
    assert!(named["messages"][0].get("name").is_none(), "{named}");
}

#[test]
fn an_option_default_is_written_unless_the_app_set_the_key_or_sent_something_else_than_an_object() {
    const DEFAULTS: &[OptionDefault] = &[OptionDefault::new(
        "venice_parameters",
        "include_venice_system_prompt",
        "false",
    )];
    let venice = ChatProfile::compatible("Venice").with_option_defaults(DEFAULTS);
    assert!(RequestProfile::OPENAI.option_defaults.is_empty());
    assert_eq!(venice.request.option_defaults, DEFAULTS);

    let sent = encode_with(
        &Request::Generate(foreign(DialectId::AnthropicMessages)),
        venice,
    )
    .unwrap();
    assert_eq!(
        sent["venice_parameters"],
        json!({"include_venice_system_prompt": false})
    );

    let sent = encode_with(
        &chat(json!({"model": "m", "messages": [{"role": "user", "content": "Hi"}]})),
        venice,
    )
    .unwrap();
    assert_eq!(
        sent["venice_parameters"],
        json!({"include_venice_system_prompt": false})
    );

    let req = decode(
        br#"{"model":"m","messages":[{"role":"user","content":"Hi"}],"venice_parameters":{"enable_web_search":"auto","character_slug":"alan-watts"}}"#,
    )
    .unwrap();
    let mut ctx = EgressCtx::new(&req).with_chat_profile(venice);
    let body = OpenAiChat::encode_request(&req, &mut ctx).unwrap().body;
    assert!(
        String::from_utf8_lossy(&body).contains(
            r#""venice_parameters":{"enable_web_search":"auto","character_slug":"alan-watts","include_venice_system_prompt":false}"#
        ),
        "{}",
        String::from_utf8_lossy(&body)
    );

    let sent = encode_with(
        &chat(json!({
            "model": "m",
            "messages": [{"role": "user", "content": "Hi"}],
            "venice_parameters": {"include_venice_system_prompt": true}
        })),
        venice,
    )
    .unwrap();
    assert_eq!(
        sent["venice_parameters"],
        json!({"include_venice_system_prompt": true})
    );

    for written in [json!(null), json!("off")] {
        let sent = encode_with(
            &chat(json!({
                "model": "m",
                "messages": [{"role": "user", "content": "Hi"}],
                "venice_parameters": written
            })),
            venice,
        )
        .unwrap();
        assert_eq!(sent["venice_parameters"], written);
    }

    let sent = encode_with(
        &chat(json!({"model": "m", "messages": [{"role": "user", "content": "Hi"}]})),
        ChatProfile::compatible("Example Cloud"),
    )
    .unwrap();
    assert!(sent.get("venice_parameters").is_none(), "{sent}");
}

#[test]
fn reasoning_object_fixtures_round_trip_under_a_profile_that_takes_them_and_translate_for_openai() {
    let openrouter = ChatProfile::compatible("OpenRouter").with_reasoning_object();
    let names = [
        "openrouter-reasoning",
        "providers/ollama-cloud/reasoning-object",
        "providers/openrouter/free-reasoning",
        "providers/openrouter/free-reasoning-stream",
        "providers/openrouter/free-stream",
        "providers/vercel/reasoning",
        "providers/vercel/reasoning-stream",
    ];
    for name in names {
        let (_, body) = fixtures("openai_chat", "requests", "json")
            .into_iter()
            .find(|(n, _)| n == name)
            .unwrap_or_else(|| panic!("missing fixture {name}"));
        let req = decode(&body).unwrap();
        let original: Value = serde_json::from_slice(&body).unwrap();
        let round = encode_with(&req, openrouter).unwrap();
        assert_eq!(round, original, "{name}");

        let openai = encode_with(&req, ChatProfile::OPENAI).unwrap();
        assert!(openai.get("reasoning").is_none(), "{name}: {openai}");
        if let Some(effort) = original["reasoning"]["effort"].as_str() {
            assert_eq!(openai["reasoning_effort"], effort, "{name}");
        } else {
            assert!(openai.get("reasoning_effort").is_none(), "{name}: {openai}");
        }
    }

    for body in [
        json!({"model": "m", "messages": [{"role": "user", "content": "hi"}], "reasoning": {}}),
        json!({"model": "m", "messages": [{"role": "user", "content": "hi"}], "reasoning": null}),
        json!({"model": "m", "messages": [{"role": "user", "content": "hi"}], "reasoning": {"enabled": true}}),
        json!({"model": "m", "messages": [{"role": "user", "content": "hi"}], "reasoning": {"enabled": false}}),
        json!({"model": "m", "messages": [{"role": "user", "content": "hi"}], "reasoning": {"max_tokens": 2048}}),
        json!({"model": "m", "messages": [{"role": "user", "content": "hi"}], "reasoning": {"max_tokens": 2048, "enabled": true, "exclude": false}}),
        json!({"model": "m", "messages": [{"role": "user", "content": "hi"}], "reasoning": {"effort": "high", "enabled": true, "exclude": true}}),
        json!({"model": "m", "messages": [{"role": "user", "content": "hi"}], "reasoning_effort": "high", "reasoning": {"exclude": true}}),
        json!({"model": "m", "messages": [{"role": "user", "content": "hi"}], "reasoning_effort": "high", "reasoning": {"effort": "high"}}),
        json!({"model": "m", "messages": [{"role": "user", "content": "hi"}], "reasoning": {"effort": "low", "future_flag": true}}),
    ] {
        let req = chat(body.clone());
        assert_eq!(encode_with(&req, openrouter).unwrap(), body);
    }

    let unknown_sub = chat(json!({
        "model": "m",
        "messages": [{"role": "user", "content": "hi"}],
        "reasoning": {"effort": "low", "future_flag": true}
    }));
    let err = encode_with(&unknown_sub, ChatProfile::OPENAI).unwrap_err();
    assert_eq!(
        refusal(&err).0,
        Some("reasoning.future_flag"),
        "unknown reasoning subfield is refused on providers without reasoning object"
    );

    let qwen = ChatProfile::compatible("QwenCloud").thinking_switch();
    let qwen_budget = encode_with(
        &chat(json!({
            "model": "qwen",
            "messages": [{"role": "user", "content": "hi"}],
            "reasoning": {"max_tokens": 2048}
        })),
        qwen,
    )
    .unwrap();
    assert_eq!(qwen_budget["enable_thinking"], true);
    assert_eq!(qwen_budget["thinking_budget"], 2048);
    assert!(qwen_budget.get("reasoning_effort").is_none());

    let ark = ChatProfile::compatible("Volcengine Ark").thinking_type();
    let ark_off = encode_with(
        &chat(json!({
            "model": "seed",
            "messages": [{"role": "user", "content": "hi"}],
            "reasoning": {"enabled": false}
        })),
        ark,
    )
    .unwrap();
    assert_eq!(ark_off["thinking"], json!({"type": "disabled"}));
    assert!(ark_off.get("reasoning_effort").is_none());
}
