use serde_json::json;

use super::*;

fn without_model() -> Vec<u8> {
    fixture("requests/prompts", "without-model", "json")
}

fn decoded(body: &[u8]) -> GenerateRequest {
    match decode_req(RequestKind::Generate, body) {
        Request::Generate(r) => r,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_request_that_names_only_a_prompt_decodes_without_a_model_and_round_trips() {
    let body = without_model();
    let req = decoded(&body);
    assert_eq!(req.model, "");
    assert_eq!(
        prompt_reference(&req).unwrap(),
        Some(PromptReference {
            id: "pmpt_abc123".into(),
            version: Some("2".into()),
            variables: Some(json!({"customer_name": "Jane Doe", "product": "40oz juice box"})),
        })
    );
    let (enc, _) = encode_req(&Request::Generate(req));
    assert_json_eq("without-model", &body, &enc.body);
}

#[test]
fn a_filled_in_prompt_leaves_prompt_out_and_sends_its_model() {
    let mut req = decoded(&without_model());
    without_prompt(&mut req);
    req.model = "gpt-5.5".into();
    req.messages.push(Message::user("Hi"));
    assert_eq!(prompt_reference(&req).unwrap(), None);
    let body = body_of(req);
    assert_eq!(body["model"], "gpt-5.5");
    assert!(body.get("prompt").is_none(), "{body}");
    assert_eq!(body["input"], json!([{"role": "user", "content": "Hi"}]));
}

#[test]
fn without_prompt_also_forgets_a_null_prompt_and_keeps_other_fields() {
    let mut req = decoded(br#"{"model":"m","input":"x","prompt":null,"store":false}"#);
    assert_eq!(prompt_reference(&req).unwrap(), None);
    without_prompt(&mut req);
    let body = body_of(req);
    assert!(body.get("prompt").is_none(), "{body}");
    assert_eq!(body["store"], false);
}

#[test]
fn a_request_needs_a_model_unless_it_names_a_prompt() {
    for body in [&br#"{"input":"x"}"#[..], br#"{"input":"x","prompt":null}"#] {
        let err = OpenAiResponses::decode_request(RequestKind::Generate, body, &HeaderList::new())
            .unwrap_err();
        assert_eq!(err.param.as_deref(), Some("model"));
    }
    let req = decoded(br#"{"model":"","prompt":{"id":"p"}}"#);
    assert_eq!(req.model, "");
    let mut filled = req.clone();
    filled.model = "m".into();
    assert_eq!(body_of(filled)["model"], "m");
}

#[test]
fn a_version_may_be_a_number_and_variables_may_be_left_out() {
    let req = decoded(br#"{"model":"m","prompt":{"id":"p","version":3,"variables":null}}"#);
    let p = prompt_reference(&req).unwrap().unwrap();
    assert_eq!((p.version.as_deref(), p.variables), (Some("3"), None));
}

#[test]
fn a_malformed_prompt_names_the_field() {
    for (prompt, param) in [
        (r#""pmpt_1""#, "prompt"),
        (r#"{}"#, "prompt.id"),
        (r#"{"id":""}"#, "prompt.id"),
        (r#"{"id":"p","version":true}"#, "prompt.version"),
        (r#"{"id":"p","version":-1}"#, "prompt.version"),
        (r#"{"id":"p","variables":[]}"#, "prompt.variables"),
        (r#"{"id":"p","x":1}"#, "prompt.x"),
    ] {
        let body = format!(r#"{{"model":"m","prompt":{prompt}}}"#);
        let err = prompt_reference(&decoded(body.as_bytes())).unwrap_err();
        assert_eq!(err.param.as_deref(), Some(param), "{prompt}");
    }
}

#[test]
fn another_format_has_no_prompt_reference() {
    let mut req = GenerateRequest::new("m");
    req.extras
        .fields
        .insert("prompt".into(), raw(r#"{"id":"p"}"#));
    assert_eq!(prompt_reference(&req).unwrap(), None);
}
