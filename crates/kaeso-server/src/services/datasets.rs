use kaeso_codecs::EgressCtx;
use kaeso_codecs::HeaderList;
use kaeso_codecs::gemini::GeminiAction;
use kaeso_kpp::{
    Block, DialectId, GenerateRequest, KppError, Request, RequestKind, Response, StreamMode,
};
use serde_json::{Map, Value};

pub const DATASETS_MAX: i64 = 100;
pub const ITEMS_MAX: i32 = 10_000;
pub const ITEM_BYTES_MAX: usize = 256 * 1024;
pub const UPLOAD_BYTES_MAX: usize = 32 * 1024 * 1024;
pub const FROM_LOGS_MAX: usize = 1_000;
pub const METADATA_KEYS_MAX: usize = 32;
pub const VARIABLES_MAX: usize = 64;

/// The model an item's request carries while Kaeso reads it; items are stored without one, and
/// each candidate of an eval names its own.
const READING_MODEL: &str = "dataset-item";

/// Why an item's `input` can't be kept, with the field inside `input` it concerns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BadInput {
    NotAnObject,
    HasModel,
    NoMessages,
    /// Kaeso can't read it as a Chat Completions request; the codec's `param`, if any.
    Unreadable(Option<String>),
}

fn chat_body(input: &Map<String, Value>) -> Result<Vec<u8>, BadInput> {
    let mut body = input.clone();
    body.insert("model".into(), Value::String(READING_MODEL.into()));
    serde_json::to_vec(&body).map_err(|_| BadInput::NotAnObject)
}

fn unreadable(e: &KppError) -> BadInput {
    BadInput::Unreadable(e.param.clone())
}

/// Writes a request as an item's `input`: a Chat Completions body without `model` or `stream`,
/// as Kaeso's own encoder writes it, so every item reads the same way however it was made.
fn written(mut req: GenerateRequest) -> Result<Map<String, Value>, BadInput> {
    req.model = READING_MODEL.into();
    req.stream = StreamMode::Off;
    let req = Request::Generate(req);
    let mut ctx = EgressCtx::new(&req);
    let encoded = kaeso_codecs::dispatch::encode_request(DialectId::OpenAiChat, &req, &mut ctx)
        .map_err(|e| unreadable(&e))?;
    let Ok(Value::Object(mut body)) = serde_json::from_slice::<Value>(&encoded.body) else {
        return Err(BadInput::Unreadable(None));
    };
    body.remove("model");
    Ok(body)
}

/// Checks an item's `input` and writes it in Kaeso's form.
pub fn input(input: &Value) -> Result<Map<String, Value>, BadInput> {
    let Value::Object(map) = input else {
        return Err(BadInput::NotAnObject);
    };
    if map.contains_key("model") {
        return Err(BadInput::HasModel);
    }
    let body = chat_body(map)?;
    let req = kaeso_codecs::dispatch::decode_request(
        DialectId::OpenAiChat,
        RequestKind::Generate,
        &body,
        &HeaderList::new(),
    )
    .map_err(|e| unreadable(&e))?;
    req.validate().map_err(|e| unreadable(&e))?;
    let Request::Generate(g) = req else {
        return Err(BadInput::Unreadable(None));
    };
    if g.messages.is_empty() {
        return Err(BadInput::NoMessages);
    }
    written(g)
}

/// An item's request with the model a candidate calls, as a Chat Completions body.
pub fn request_body(input: &Map<String, Value>, model: &str) -> Vec<u8> {
    let mut body = input.clone();
    body.insert("model".into(), Value::String(model.into()));
    serde_json::to_vec(&body).unwrap_or_default()
}

/// Why a logged request can't become an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skip {
    /// Its content wasn't logged, or has expired.
    NoContent,
    /// It isn't a request that generates text, such as an embedding.
    NotText,
    /// Chat Completions can't hold what it sent, or Kaeso can't read it again.
    Unwritable,
    /// Its item would be larger than an item may be.
    TooLarge,
}

/// What a logged request gives an item.
#[derive(Clone, Debug, PartialEq)]
pub struct FromLog {
    pub input: Map<String, Value>,
    pub expected: Option<Value>,
    pub variables: Map<String, Value>,
}

/// The request and reply of a logged request as an item: the request as the app wrote it, in
/// Chat Completions form, and the reply's text as what a good reply holds.
pub fn from_log(
    ingress: &str,
    endpoint: &str,
    requested_model: &str,
    request_body: &str,
    reply: &str,
    prompt_variables: &str,
) -> Result<FromLog, Skip> {
    if request_body.is_empty() {
        return Err(Skip::NoContent);
    }
    let dialect: DialectId = ingress.parse().map_err(|_| Skip::NotText)?;
    let body = request_body.as_bytes();
    let headers = HeaderList::new();
    let decoded = match (dialect, endpoint) {
        (DialectId::OpenAiChat, "chat/completions")
        | (DialectId::OpenAiResponses, "responses")
        | (DialectId::AnthropicMessages, "messages") => {
            kaeso_codecs::dispatch::decode_request(dialect, RequestKind::Generate, body, &headers)
        }
        (DialectId::Gemini, "models:generateContent" | "models:streamGenerateContent") => {
            let model = if requested_model.is_empty() {
                READING_MODEL
            } else {
                requested_model
            };
            kaeso_codecs::dispatch::decode_gemini_request(
                model,
                GeminiAction::GenerateContent,
                body,
                &headers,
            )
        }
        _ => return Err(Skip::NotText),
    };
    let Ok(Request::Generate(mut g)) = decoded else {
        return Err(Skip::Unwritable);
    };
    let mut variables = Map::new();
    if let Ok(Some(reference)) = kaeso_codecs::openai_responses::prompt_reference(&g)
        && (kaeso_core::prompts::valid_name(&reference.id) || reference.id.starts_with("prompt_"))
    {
        if let Some(Value::Object(v)) = reference.variables {
            variables = v;
        }
        kaeso_codecs::openai_responses::without_prompt(&mut g);
    }
    if let Ok(Value::Object(v)) = serde_json::from_str::<Value>(prompt_variables) {
        variables = v;
    }
    let input = written(g).map_err(|_| Skip::Unwritable)?;
    Ok(FromLog {
        input,
        expected: reply_text(reply).map(Value::String),
        variables,
    })
}

/// The text of a logged chat reply; `None` for one without text or of another kind.
pub fn reply_text(reply: &str) -> Option<String> {
    let response: Response = serde_json::from_str(reply).ok()?;
    let text: Vec<&str> = response
        .blocks
        .iter()
        .filter_map(|b| match b {
            Block::Text(t) => Some(t.text.as_str()),
            _ => None,
        })
        .collect();
    (!text.is_empty()).then(|| text.concat())
}

fn json_len<T: serde::Serialize + ?Sized>(v: &T) -> usize {
    serde_json::to_vec(v).map_or(0, |v| v.len())
}

/// The size an item takes: its parts as JSON.
pub fn bytes(
    input: &Map<String, Value>,
    expected: Option<&Value>,
    variables: &Map<String, Value>,
    metadata: &Map<String, Value>,
) -> usize {
    json_len(input) + expected.map_or(0, json_len) + json_len(variables) + json_len(metadata)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use serde_json::json;

    fn obj(v: Value) -> Map<String, Value> {
        match v {
            Value::Object(m) => m,
            _ => panic!(),
        }
    }

    #[test]
    fn an_input_is_a_chat_request_without_model_written_the_same_way_every_time() {
        let written = input(&json!({
            "messages": [{"role": "system", "content": "Be brief."}, {"role": "user", "content": "Hi"}],
            "stream": true,
            "temperature": 0.2
        }))
        .unwrap();
        assert!(!written.contains_key("model") && !written.contains_key("stream"));
        assert_eq!(written["temperature"], 0.2);
        assert_eq!(input(&Value::Object(written.clone())).unwrap(), written);
    }

    #[test]
    fn an_input_that_isnt_a_chat_request_is_refused_with_its_field() {
        assert_eq!(input(&json!("hi")), Err(BadInput::NotAnObject));
        assert_eq!(
            input(&json!({"model": "gpt-4o", "messages": []})),
            Err(BadInput::HasModel)
        );
        match input(&json!({"messages": [{"role": "robot", "content": "x"}]})) {
            Err(BadInput::Unreadable(_)) => {}
            other => panic!("{other:?}"),
        }
        assert_eq!(input(&json!({"messages": []})), Err(BadInput::NoMessages));
        assert_eq!(
            input(&json!({"messages": [{"role": "system", "content": "Be brief."}]})),
            Err(BadInput::NoMessages)
        );
    }

    #[test]
    fn a_logged_request_becomes_a_chat_item_with_its_reply_as_expected() {
        let reply = serde_json::to_string(&Response::new("r", "m", vec![Block::text("Tomorrow.")]))
            .unwrap();
        let item = from_log(
            "anthropic_messages",
            "messages",
            "claude-haiku-4-5",
            r#"{"model":"claude-haiku-4-5","max_tokens":100,"system":"Be brief.","messages":[{"role":"user","content":"When?"}],"stream":true}"#,
            &reply,
            r#"{"company":"Acme"}"#,
        )
        .unwrap();
        assert_eq!(item.expected, Some(json!("Tomorrow.")));
        assert_eq!(item.variables, obj(json!({"company": "Acme"})));
        assert_eq!(item.input["max_completion_tokens"], 100);
        assert_eq!(
            item.input["messages"],
            json!([{"role": "system", "content": "Be brief."}, {"role": "user", "content": "When?"}])
        );
        assert!(!item.input.contains_key("stream"));
    }

    #[test]
    fn a_responses_request_that_named_a_library_prompt_keeps_its_variables_and_drops_the_prompt() {
        let item = from_log(
            "openai_responses",
            "responses",
            "",
            r#"{"prompt":{"id":"support-reply","variables":{"company":"Acme"}},"input":"Hi"}"#,
            "",
            "",
        )
        .unwrap();
        assert_eq!(item.variables, obj(json!({"company": "Acme"})));
        assert_eq!(item.expected, None);
        assert!(!item.input.contains_key("prompt"));
    }

    #[test]
    fn requests_that_cant_become_items_say_why() {
        assert_eq!(
            from_log("openai_chat", "chat/completions", "", "", "", ""),
            Err(Skip::NoContent)
        );
        assert_eq!(
            from_log("openai_embeddings", "embeddings", "", "{}", "", ""),
            Err(Skip::NotText)
        );
        assert_eq!(
            from_log("openai_chat", "chat/completions", "", "not json", "", ""),
            Err(Skip::Unwritable)
        );
        let gemini = from_log(
            "gemini",
            "models:generateContent",
            "gemini-3.5-flash",
            r#"{"contents":[{"role":"user","parts":[{"text":"Hi"}]}]}"#,
            "",
            "",
        )
        .unwrap();
        assert_eq!(
            gemini.input["messages"],
            json!([{"role": "user", "content": "Hi"}])
        );
    }

    #[test]
    fn the_size_counts_every_part() {
        let m = obj(json!({"a": 1}));
        assert_eq!(
            bytes(&m, Some(&json!("xy")), &Map::new(), &Map::new()),
            7 + 4 + 2 + 2
        );
    }
}
