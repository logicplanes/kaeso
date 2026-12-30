use std::borrow::Cow;
use std::fmt;

use bytes::Bytes;
use kaeso_kpp::{DialectId, KppError};
use serde::de::{DeserializeSeed, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde_json::value::RawValue;

use crate::openai_chat::PartContext;
use crate::read::Body;
use crate::scan::string_end;

/// The most messages (Anthropic Messages, OpenAI Chat Completions) or input items
/// (OpenAI Responses) one request may hold: Anthropic's documented limit per request.
pub const MAX_MESSAGES: usize = 100_000;

/// The most content blocks one message, input item or system prompt may hold, counting
/// the blocks nested in its tool results.
pub const MAX_BLOCKS_PER_MESSAGE: usize = 10_000;

/// The most tools one request may define: the catalog size Anthropic's tool search takes.
pub const MAX_TOOLS: usize = 10_000;

/// The most inputs one OpenAI Embeddings request may hold: OpenAI's documented limit.
pub const MAX_EMBEDDING_INPUTS: usize = 2_048;

/// The most documents one rerank request may hold: ten times the 1,000 Cohere and Voyage AI
/// recommend or take, so that the provider, not Kaeso, says where its own limit is.
pub const MAX_RERANK_DOCUMENTS: usize = 10_000;

/// The most questions one decision request may ask: Gemini's documented limit, the largest of
/// the decision formats.
pub const MAX_DECISION_QUESTIONS: usize = 1_000;

/// The most options one choice question may have: the largest limit of the decision formats.
pub const MAX_DECISION_OPTIONS: usize = 255;

/// The most levels one score question may have: Gemini's documented limit, the largest of the
/// decision formats.
pub const MAX_DECISION_LEVELS: usize = 255;

/// The most images one decision request may reference in its `assets`.
pub const MAX_DECISION_ASSETS: usize = 64;

/// The deepest one request body may nest objects and arrays, the outermost object
/// counted: the most serde_json parses whole under its recursion limit of 128.
pub const MAX_DEPTH: usize = 127;

/// What a request body holds, counted without decoding it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct RequestShape {
    /// Messages, input items, embedding inputs or rerank documents.
    pub items: usize,
    /// Content blocks in all of them and in the system prompt.
    pub blocks: usize,
    /// Tool definitions.
    pub tools: usize,
    /// The questions of a decision request.
    pub questions: usize,
    /// The images a decision request's `assets` hold.
    pub assets: usize,
    /// Token ids in the inputs of an embeddings request.
    pub tokens: usize,
    /// Bytes of the body without the whitespace that decoding drops: the whitespace
    /// between the tokens of the request object, its messages, items or inputs, their
    /// content blocks and the list of tools. Whitespace inside any other value counts,
    /// and so does all whitespace inside a message, item or block that its decoder keeps
    /// raw, such as a content block that isn't an object or is of a type it doesn't
    /// know, or any input item of an OpenAI Responses request, since a raw value keeps
    /// it byte for byte.
    pub bytes: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Scope {
    Chat(PartContext),
    Anthropic(u8),
}

pub(crate) enum Form {
    Raw,
    Typed,
    Nests(Scope),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Node {
    Top(DialectId),
    Items(DialectId),
    Item(DialectId),
    Content(Option<Scope>),
    Block(Option<Scope>),
    Tools,
    ToolSets,
    ToolSet,
    Inputs,
    Input,
    Documents,
    EmbedRequests,
    EmbedRequest,
    Token,
    DecideQuestions,
    DecideQuestion,
    DecideOptions,
    DecideAssets,
}

impl Node {
    // The form when it doesn't depend on the value, so the walk needs no copy of it to look at.
    fn fixed_form(self) -> Option<Form> {
        match self {
            Node::Item(DialectId::AnthropicMessages) => Some(Form::Nests(Scope::Anthropic(0))),
            _ => None,
        }
    }

    // The form `form` gives, from a leading `type`; a later repeated `type` makes the walk
    // start over the way `form` reads it.
    fn leading_form(self, raw: &RawValue) -> Option<Form> {
        let Node::Block(Some(Scope::Anthropic(depth))) = self else {
            return None;
        };
        crate::anthropic_messages::block_form_of(crate::wire::leading_type(raw)?, depth)
    }

    fn form(self, raw: &RawValue) -> Form {
        match self {
            Node::Item(DialectId::OpenAiChat) => crate::openai_chat::message_form(raw),
            Node::Item(DialectId::AnthropicMessages) => Form::Nests(Scope::Anthropic(0)),
            Node::Block(Some(Scope::Chat(parts))) => crate::openai_chat::part_form(raw, parts),
            Node::Block(Some(Scope::Anthropic(depth))) => {
                crate::anthropic_messages::block_form(raw, depth)
            }
            // The Responses decoder keeps any item or part raw that doesn't parse as its
            // type, which only decoding it can tell.
            _ => Form::Raw,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Over {
    Items,
    Blocks,
    Tools,
    Inputs,
    Documents,
    Questions,
    Options,
    Assets,
}

#[derive(Clone, Default)]
struct Tally {
    shape: RequestShape,
    // No whitespace outside the body's strings, as SDKs write JSON: no value then has any to
    // count back in.
    compact: bool,
    in_message: usize,
    over: Option<Over>,
    second_type: bool,
}

impl Tally {
    fn whitespace_in(&self, raw: &RawValue) -> usize {
        if self.compact {
            0
        } else {
            whitespace_outside_strings(raw.get().as_bytes())
        }
    }

    fn count<E: serde::de::Error>(&mut self, what: Over) -> Result<(), E> {
        let s = &mut self.shape;
        let over = match what {
            Over::Items => {
                s.items += 1;
                s.items > MAX_MESSAGES
            }
            Over::Inputs => {
                s.items += 1;
                s.items > MAX_EMBEDDING_INPUTS
            }
            Over::Documents => {
                s.items += 1;
                s.items > MAX_RERANK_DOCUMENTS
            }
            Over::Tools => {
                s.tools += 1;
                s.tools > MAX_TOOLS
            }
            Over::Blocks => {
                s.blocks += 1;
                self.in_message += 1;
                self.in_message > MAX_BLOCKS_PER_MESSAGE
            }
            Over::Questions => {
                s.questions += 1;
                s.questions > MAX_DECISION_QUESTIONS
            }
            Over::Options => {
                self.in_message += 1;
                self.in_message > MAX_DECISION_OPTIONS.max(MAX_DECISION_LEVELS)
            }
            Over::Assets => {
                s.assets += 1;
                s.assets > MAX_DECISION_ASSETS
            }
        };
        if over {
            self.over = Some(what);
            return Err(E::custom("over a request limit"));
        }
        Ok(())
    }
}

struct Key<'de>(Cow<'de, str>);

impl<'de> serde::Deserialize<'de> for Key<'de> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Key<'de>;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a key")
            }
            fn visit_borrowed_str<E>(self, v: &'de str) -> Result<Self::Value, E> {
                Ok(Key(Cow::Borrowed(v)))
            }
            fn visit_str<E>(self, v: &str) -> Result<Self::Value, E> {
                Ok(Key(Cow::Owned(v.to_owned())))
            }
        }
        d.deserialize_str(V)
    }
}

fn child(node: Node, key: &str) -> Option<Node> {
    use DialectId::{
        AnthropicMessages, CohereRerank, Gemini, GeminiDecisions, GeminiEmbeddings, JinaRerank,
        OpenAiChat, OpenAiDecisions, OpenAiEmbeddings, OpenAiResponses, SystemOne, VoyageRerank,
    };
    Some(match (node, key) {
        (Node::Top(SystemOne), "questions") => Node::DecideQuestions,
        (Node::Top(SystemOne), "assets") => Node::DecideAssets,
        (Node::Top(OpenAiDecisions), "questions") => Node::DecideQuestions,
        (Node::Top(d @ OpenAiDecisions), "input") => Node::Items(d),
        (Node::Top(GeminiDecisions), "questions") => Node::DecideQuestions,
        (Node::Top(GeminiDecisions), "input") => Node::Content(None),
        (Node::DecideQuestions, _) => Node::DecideQuestion,
        (Node::DecideQuestion, "criteria" | "choices" | "levels") => Node::DecideOptions,
        (Node::Top(d @ Gemini), "contents") => Node::Items(d),
        (Node::Top(d @ Gemini), "systemInstruction") => Node::Item(d),
        (Node::Top(d @ Gemini), "generateContentRequest") => Node::Top(d),
        (Node::Top(Gemini), "tools") => Node::ToolSets,
        (Node::ToolSet, "functionDeclarations") => Node::Tools,
        (Node::Item(Gemini | GeminiEmbeddings), "parts") => Node::Content(None),
        (Node::Top(GeminiEmbeddings), "requests") => Node::EmbedRequests,
        (Node::Top(GeminiEmbeddings) | Node::EmbedRequest, "content") => {
            Node::Item(GeminiEmbeddings)
        }
        (Node::Top(d @ OpenAiResponses), "input") => Node::Items(d),
        (Node::Top(OpenAiEmbeddings), "input") => Node::Inputs,
        (Node::Top(CohereRerank | VoyageRerank | JinaRerank), "documents") => Node::Documents,
        (Node::Top(d @ (AnthropicMessages | OpenAiChat)), "messages") => Node::Items(d),
        (Node::Top(AnthropicMessages), "system") => Node::Content(Some(Scope::Anthropic(0))),
        (Node::Top(OpenAiChat), "functions") => Node::Tools,
        (Node::Top(AnthropicMessages | OpenAiChat | OpenAiResponses), "tools") => Node::Tools,
        (Node::Item(_) | Node::Block(_) | Node::Content(_), "content" | "output") => {
            Node::Content(None)
        }
        (Node::Item(OpenAiChat), "tool_calls") => Node::Content(None),
        _ => return None,
    })
}

struct Walk<'t> {
    node: Node,
    tally: &'t mut Tally,
    kept: bool,
    nests: Option<Scope>,
    one_type: bool,
}

impl Walk<'_> {
    fn at(&mut self, node: Node) -> Walk<'_> {
        Walk {
            node,
            tally: &mut *self.tally,
            kept: self.kept,
            nests: None,
            one_type: false,
        }
    }

    fn opaque(&mut self) -> Opaque<'_> {
        Opaque {
            tally: &mut *self.tally,
            kept: self.kept,
        }
    }

    fn token(self) {
        if matches!(self.node, Node::Input | Node::Token) {
            self.tally.shape.tokens += 1;
        }
    }

    fn walk_raw<E: serde::de::Error>(self, raw: &RawValue) -> Result<(), E> {
        let mut de = serde_json::Deserializer::from_str(raw.get());
        self.deserialize(&mut de).map_err(E::custom)
    }
}

impl<'de> DeserializeSeed<'de> for Walk<'_> {
    type Value = ();

    fn deserialize<D: serde::Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
        d.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Walk<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("JSON")
    }

    fn visit_bool<E>(self, _: bool) -> Result<(), E> {
        Ok(())
    }

    fn visit_i64<E>(self, _: i64) -> Result<(), E> {
        self.token();
        Ok(())
    }

    fn visit_u64<E>(self, _: u64) -> Result<(), E> {
        self.token();
        Ok(())
    }

    fn visit_f64<E>(self, _: f64) -> Result<(), E> {
        self.token();
        Ok(())
    }

    fn visit_unit<E>(self) -> Result<(), E> {
        Ok(())
    }

    fn visit_str<E: serde::de::Error>(self, _: &str) -> Result<(), E> {
        match self.node {
            Node::Items(_) => self.tally.count(Over::Items),
            Node::Content(_) => self.tally.count(Over::Blocks),
            Node::Inputs | Node::Input => self.tally.count(Over::Inputs),
            _ => Ok(()),
        }
    }

    fn visit_seq<A: SeqAccess<'de>>(mut self, mut seq: A) -> Result<(), A::Error> {
        let (counted, element) = match self.node {
            Node::Items(d) => (Some(Over::Items), Some(Node::Item(d))),
            Node::Content(scope) => (Some(Over::Blocks), Some(Node::Block(scope))),
            Node::Tools => (Some(Over::Tools), None),
            Node::Inputs => (None, Some(Node::Input)),
            Node::Documents => (Some(Over::Documents), None),
            Node::ToolSets => (None, Some(Node::ToolSet)),
            Node::EmbedRequests => (Some(Over::Inputs), Some(Node::EmbedRequest)),
            Node::Input => {
                self.tally.count(Over::Inputs)?;
                (None, Some(Node::Token))
            }
            Node::DecideOptions => (Some(Over::Options), None),
            Node::DecideQuestions => (Some(Over::Questions), Some(Node::DecideQuestion)),
            Node::Top(_)
            | Node::Item(_)
            | Node::Block(_)
            | Node::Token
            | Node::ToolSet
            | Node::EmbedRequest
            | Node::DecideQuestion
            | Node::DecideAssets => (None, None),
        };
        loop {
            if matches!(self.node, Node::Items(_) | Node::DecideQuestions) {
                self.tally.in_message = 0;
            }
            let more = match element {
                Some(node @ (Node::Item(_) | Node::Block(_))) if !self.kept => seq
                    .next_element_seed(Element {
                        node,
                        tally: &mut *self.tally,
                    })?
                    .is_some(),
                Some(node) => seq.next_element_seed(self.at(node))?.is_some(),
                None => seq.next_element_seed(self.opaque())?.is_some(),
            };
            if !more {
                return Ok(());
            }
            if let Some(what) = counted {
                self.tally.count(what)?;
            }
        }
    }

    fn visit_map<A: MapAccess<'de>>(mut self, mut map: A) -> Result<(), A::Error> {
        if matches!(self.node, Node::Content(_)) {
            self.tally.count(Over::Blocks)?;
        }
        let typed_object = !self.kept && matches!(self.node, Node::Item(_) | Node::Block(_));
        let mut types = 0usize;
        while let Some(Key(key)) = map.next_key::<Key<'de>>()? {
            if self.one_type && key == "type" {
                types += 1;
                if types > 1 {
                    self.tally.second_type = true;
                    return Err(serde::de::Error::custom("a repeated type"));
                }
            }
            if self.node == Node::ToolSet && key != "functionDeclarations" {
                self.tally.count(Over::Tools)?;
            }
            if self.node == Node::Top(DialectId::GeminiEmbeddings) && key == "content" {
                self.tally.count(Over::Inputs)?;
            }
            match self.node {
                Node::DecideQuestions => {
                    self.tally.count(Over::Questions)?;
                    self.tally.in_message = 0;
                }
                Node::DecideOptions => self.tally.count(Over::Options)?,
                Node::DecideAssets => self.tally.count(Over::Assets)?,
                _ => {}
            }
            match child(self.node, &key) {
                Some(_) if typed_object && key == "content" && self.nests.is_some() => {
                    let node = Node::Content(self.nests);
                    map.next_value_seed(self.at(node))?;
                }
                Some(node) if typed_object => map.next_value_seed(Kept {
                    node,
                    tally: &mut *self.tally,
                })?,
                Some(node) => {
                    if matches!(self.node, Node::Top(_)) {
                        self.tally.in_message = 0;
                    }
                    map.next_value_seed(self.at(node))?;
                }
                None => map.next_value_seed(self.opaque())?,
            }
        }
        Ok(())
    }
}

struct Element<'t> {
    node: Node,
    tally: &'t mut Tally,
}

impl<'de> DeserializeSeed<'de> for Element<'_> {
    type Value = ();

    fn deserialize<D: serde::Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
        if let Some(Form::Nests(scope)) = self.node.fixed_form() {
            return Walk {
                node: self.node,
                tally: self.tally,
                kept: false,
                nests: Some(scope),
                one_type: false,
            }
            .deserialize(d);
        }
        let raw = <&'de RawValue as serde::Deserialize<'de>>::deserialize(d)?;
        if let Some(form @ (Form::Typed | Form::Nests(_))) = self.node.leading_form(raw) {
            let before = self.tally.clone();
            let walked = Walk {
                node: self.node,
                tally: &mut *self.tally,
                kept: false,
                nests: match form {
                    Form::Nests(scope) => Some(scope),
                    _ => None,
                },
                one_type: true,
            }
            .walk_raw(raw);
            if !self.tally.second_type {
                return walked;
            }
            *self.tally = before;
        }
        let (kept, nests) = match self.node.form(raw) {
            Form::Raw => {
                self.tally.shape.bytes += self.tally.whitespace_in(raw);
                (true, None)
            }
            Form::Typed => (false, None),
            Form::Nests(scope) => (false, Some(scope)),
        };
        Walk {
            node: self.node,
            tally: self.tally,
            kept,
            nests,
            one_type: false,
        }
        .walk_raw(raw)
    }
}

struct Kept<'t> {
    node: Node,
    tally: &'t mut Tally,
}

impl<'de> DeserializeSeed<'de> for Kept<'_> {
    type Value = ();

    fn deserialize<D: serde::Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
        let raw = <&'de RawValue as serde::Deserialize<'de>>::deserialize(d)?;
        self.tally.shape.bytes += self.tally.whitespace_in(raw);
        Walk {
            node: self.node,
            tally: self.tally,
            kept: true,
            nests: None,
            one_type: false,
        }
        .walk_raw(raw)
    }
}

struct Opaque<'t> {
    tally: &'t mut Tally,
    kept: bool,
}

impl<'de> DeserializeSeed<'de> for Opaque<'_> {
    type Value = ();

    fn deserialize<D: serde::Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
        // Its text is only needed to count whitespace, and serde_json reads a raw value twice. What
        // else a raw value checks, such as its UTF-8, decoding checks and reports.
        if self.kept || self.tally.compact {
            return <IgnoredAny as serde::Deserialize<'de>>::deserialize(d).map(|_| ());
        }
        let raw = <&'de RawValue as serde::Deserialize<'de>>::deserialize(d)?;
        self.tally.shape.bytes += self.tally.whitespace_in(raw);
        Ok(())
    }
}

fn whitespace_outside_strings(json: &[u8]) -> usize {
    // A raw value starts at its first byte: only an object or an array has whitespace outside
    // strings, and a string, the bulk of most requests, needs no scan.
    if !matches!(json.first(), Some(b'{' | b'[')) {
        return 0;
    }
    let mut whitespace = 0usize;
    let mut i = 0usize;
    while let Some(&byte) = json.get(i) {
        if byte == b'"' {
            i = string_end(json, i + 1);
            continue;
        }
        if byte.is_ascii_whitespace() {
            whitespace += 1;
        }
        i += 1;
    }
    whitespace
}

fn refusal(dialect: DialectId, over: Over) -> KppError {
    let responses = matches!(
        dialect,
        DialectId::OpenAiResponses | DialectId::OpenAiDecisions
    );
    let gemini = matches!(dialect, DialectId::Gemini | DialectId::GeminiEmbeddings);
    let (message, param) = match over {
        Over::Items if gemini => (
            format!(
                "`contents` holds more than {MAX_MESSAGES} contents; Kaeso takes at most {MAX_MESSAGES}."
            ),
            "contents",
        ),
        Over::Blocks if gemini => (
            format!(
                "A content holds more than {MAX_BLOCKS_PER_MESSAGE} parts; Kaeso takes at most {MAX_BLOCKS_PER_MESSAGE}."
            ),
            "contents",
        ),
        Over::Inputs if gemini => (
            format!(
                "`requests` holds more than {MAX_EMBEDDING_INPUTS} requests; Kaeso takes at most {MAX_EMBEDDING_INPUTS}."
            ),
            "requests",
        ),
        Over::Blocks if dialect == DialectId::GeminiDecisions => (
            format!(
                "`input` holds more than {MAX_BLOCKS_PER_MESSAGE} content blocks; Kaeso takes at most {MAX_BLOCKS_PER_MESSAGE}."
            ),
            "input",
        ),
        Over::Items if responses => (
            format!(
                "`input` holds more than {MAX_MESSAGES} items; Kaeso takes at most {MAX_MESSAGES}."
            ),
            "input",
        ),
        Over::Items => (
            format!(
                "`messages` holds more than {MAX_MESSAGES} messages; Kaeso takes at most {MAX_MESSAGES}."
            ),
            "messages",
        ),
        Over::Blocks => (
            format!(
                "A message holds more than {MAX_BLOCKS_PER_MESSAGE} content blocks; Kaeso takes at most {MAX_BLOCKS_PER_MESSAGE}."
            ),
            if responses { "input" } else { "messages" },
        ),
        Over::Tools => (
            format!("`tools` holds more than {MAX_TOOLS} tools; Kaeso takes at most {MAX_TOOLS}."),
            "tools",
        ),
        Over::Inputs => (
            format!(
                "`input` holds more than {MAX_EMBEDDING_INPUTS} inputs; Kaeso takes at most {MAX_EMBEDDING_INPUTS}."
            ),
            "input",
        ),
        Over::Documents => (
            format!(
                "`documents` holds more than {MAX_RERANK_DOCUMENTS} documents; Kaeso takes at most {MAX_RERANK_DOCUMENTS}."
            ),
            "documents",
        ),
        Over::Questions => (
            format!(
                "`questions` holds more than {MAX_DECISION_QUESTIONS} questions; Kaeso takes at most {MAX_DECISION_QUESTIONS}."
            ),
            "questions",
        ),
        Over::Options => (
            format!(
                "A question has more than {MAX_DECISION_OPTIONS} options or levels; Kaeso takes at most {MAX_DECISION_OPTIONS}."
            ),
            "questions",
        ),
        Over::Assets => (
            format!(
                "`assets` holds more than {MAX_DECISION_ASSETS} images; Kaeso takes at most {MAX_DECISION_ASSETS}."
            ),
            "assets",
        ),
    };
    KppError::invalid_request(message)
        .with_param(param)
        .with_status(400)
}

/// A request body a decoder reads. A body held as [`Bytes`] lends uploaded files to the decoded
/// request as slices of itself, so a file is never copied; any other body has its files copied
/// out. Implemented for [`Bytes`], `Vec<u8>` and `&[u8]`.
pub trait RequestBody: AsRef<[u8]> + crate::codec::sealed::Sealed {
    #[doc(hidden)]
    fn shared(&self) -> Option<&Bytes> {
        None
    }
}

impl crate::codec::sealed::Sealed for Bytes {}
impl RequestBody for Bytes {
    fn shared(&self) -> Option<&Bytes> {
        Some(self)
    }
}

impl crate::codec::sealed::Sealed for Vec<u8> {}
impl RequestBody for Vec<u8> {}

impl crate::codec::sealed::Sealed for &[u8] {}
impl RequestBody for &[u8] {}

pub(crate) fn upload_of<B: RequestBody>(body: &B) -> crate::multipart::Upload<'_> {
    match body.shared() {
        Some(b) => crate::multipart::Upload::Shared(b),
        None => crate::multipart::Upload::Borrowed(body.as_ref()),
    }
}

/// A request body that passed [`request_shape`]'s checks for one dialect, kept with its
/// shape. [`crate::dispatch::decode_checked_request`] decodes it without counting it again,
/// so a caller that needs the shape before decoding, to budget memory, scans the body once.
///
/// ```
/// use kaeso_codecs::{dispatch, limits::Checked, HeaderList};
/// use kaeso_kpp::{DialectId, RequestKind};
///
/// let body = br#"{"model":"gpt-5.5","messages":[{"role":"user","content":"Hi"}]}"#;
/// let checked = Checked::new(DialectId::OpenAiChat, &body[..]).unwrap();
/// assert_eq!(checked.shape().items, 1);
/// let req = dispatch::decode_checked_request(RequestKind::Generate, &checked, &HeaderList::new());
/// assert!(req.is_ok());
/// ```
#[derive(Clone, Debug)]
pub struct Checked<B> {
    dialect: DialectId,
    body: B,
    shape: RequestShape,
    is_json: bool,
}

impl<B: AsRef<[u8]>> Checked<B> {
    /// Checks `body` as a request in `dialect`, as [`request_shape`] does.
    pub fn new(dialect: DialectId, body: B) -> Result<Checked<B>, KppError> {
        let (shape, read) = checked(dialect, body.as_ref())?;
        let is_json = read.is_json();
        Ok(Checked {
            dialect,
            body,
            shape,
            is_json,
        })
    }

    /// The dialect the body was checked as.
    pub fn dialect(&self) -> DialectId {
        self.dialect
    }

    /// What the body holds.
    pub fn shape(&self) -> &RequestShape {
        &self.shape
    }

    /// The body.
    pub fn body(&self) -> &B {
        &self.body
    }

    pub(crate) fn read(&self) -> Body<'_> {
        Body::new(self.body.as_ref(), self.is_json)
    }

    /// The body, giving up the check.
    pub fn into_body(self) -> B {
        self.body
    }
}

pub(crate) fn check_depth(body: &[u8]) -> Result<(), KppError> {
    if significant_bytes(body, MAX_DEPTH).is_none() {
        return Err(KppError::invalid_request(format!(
            "The body nests more than {MAX_DEPTH} levels deep; Kaeso takes at most {MAX_DEPTH}."
        ))
        .with_status(400));
    }
    Ok(())
}

/// Counts the messages, content blocks and tools of a request body without decoding it,
/// and refuses one over [`MAX_MESSAGES`], [`MAX_BLOCKS_PER_MESSAGE`], [`MAX_TOOLS`],
/// [`MAX_EMBEDDING_INPUTS`], [`MAX_RERANK_DOCUMENTS`], [`MAX_DECISION_QUESTIONS`],
/// [`MAX_DECISION_OPTIONS`] or [`MAX_DECISION_ASSETS`] with an `InvalidRequest` error that names the field, and one
/// that nests deeper than [`MAX_DEPTH`] with an `InvalidRequest` error.
///
/// Every codec's `decode_request` runs this first. A body that is not JSON, or not shaped
/// like the dialect's request, is counted as far as it can be read, and decoding it then
/// reports what is wrong.
pub fn request_shape(dialect: DialectId, body: &[u8]) -> Result<RequestShape, KppError> {
    Ok(checked(dialect, body)?.0)
}

// The shape, and the body for a decoder: what the scan counted is valid JSON.
pub(crate) fn checked(
    dialect: DialectId,
    body: &[u8],
) -> Result<(RequestShape, Body<'_>), KppError> {
    // An image edit or a transcription is a `multipart/form-data` upload, whose bytes are no
    // JSON to walk; its parts are counted and bounded by the multipart reader instead.
    let uploads = matches!(
        dialect,
        DialectId::OpenAiImages
            | DialectId::OpenAiTranscriptions
            | DialectId::ElevenLabs
            | DialectId::OpenAiVideos
            | DialectId::SystemOne
            | DialectId::Deepgram
    );
    if uploads && !looks_like_json(body) {
        let shape = RequestShape {
            bytes: body.len(),
            ..RequestShape::default()
        };
        return Ok((shape, Body::new(body, false)));
    }
    match compact::shape(dialect, body) {
        Some(shape) => Ok((shape, Body::new(body, true))),
        None => Ok((walked(dialect, body)?, Body::new(body, false))),
    }
}

fn walked(dialect: DialectId, body: &[u8]) -> Result<RequestShape, KppError> {
    let Some(Significant { bytes, whitespace }) = significant_bytes(body, MAX_DEPTH) else {
        return Err(KppError::invalid_request(format!(
            "The body nests more than {MAX_DEPTH} levels deep; Kaeso takes at most {MAX_DEPTH}."
        ))
        .with_status(400));
    };
    let mut tally = Tally::default();
    tally.shape.bytes = bytes;
    tally.compact = whitespace == 0;
    let mut de = serde_json::Deserializer::from_slice(body);
    let walked = Walk {
        node: Node::Top(dialect),
        tally: &mut tally,
        kept: false,
        nests: None,
        one_type: false,
    }
    .deserialize(&mut de);
    match (walked, tally.over) {
        (Err(_), Some(over)) => Err(refusal(dialect, over)),
        _ => Ok(tally.shape),
    }
}

// One scan for a conversation without whitespace between its tokens, as SDKs and coding agents write
// it: without whitespace, an item's form changes nothing that is counted. It is as strict as
// serde_json, UTF-8 aside, and `None` leaves whatever it isn't sure of to the walk.
mod compact {
    use kaeso_kpp::DialectId;

    use super::{MAX_DEPTH, Node, Over, RequestShape, Tally, child};
    use crate::scan::plain_length;

    pub(super) fn shape(dialect: DialectId, body: &[u8]) -> Option<RequestShape> {
        if !matches!(
            dialect,
            DialectId::AnthropicMessages
                | DialectId::OpenAiChat
                | DialectId::OpenAiResponses
                | DialectId::Gemini
        ) {
            return None;
        }
        let text = trimmed(body);
        let mut scan = Scan {
            text,
            at: 0,
            tally: Tally::default(),
        };
        scan.value(Some(Node::Top(dialect)), 0)?;
        if scan.at != text.len() {
            return None;
        }
        scan.tally.shape.bytes = text.len();
        Some(scan.tally.shape)
    }

    fn trimmed(body: &[u8]) -> &[u8] {
        let is_space = |b: &u8| matches!(b, b' ' | b'\n' | b'\t' | b'\r');
        let start = body.iter().take_while(|b| is_space(b)).count();
        let end = body.iter().rev().take_while(|b| is_space(b)).count();
        body.get(start..body.len() - end).unwrap_or_default()
    }

    struct Scan<'a> {
        text: &'a [u8],
        at: usize,
        tally: Tally,
    }

    impl<'a> Scan<'a> {
        fn count(&mut self, what: Over) -> Option<()> {
            self.tally.count::<serde::de::value::Error>(what).ok()
        }

        fn next(&mut self) -> Option<u8> {
            let byte = *self.text.get(self.at)?;
            self.at += 1;
            Some(byte)
        }

        fn is_next(&mut self, byte: u8) -> bool {
            let found = self.text.get(self.at) == Some(&byte);
            self.at += usize::from(found);
            found
        }

        // Whether it escapes half of a surrogate pair, which serde_json reads only in pairs.
        fn string(&mut self) -> Option<bool> {
            let mut surrogate = false;
            loop {
                self.at += plain_length(self.text.get(self.at..)?);
                match self.next()? {
                    b'"' => return Some(surrogate),
                    b'\\' => match self.next()? {
                        b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't' => {}
                        b'u' => {
                            let digits = self.text.get(self.at..self.at + 4)?;
                            if !digits.iter().all(u8::is_ascii_hexdigit) {
                                return None;
                            }
                            surrogate |= matches!(digits, [b'd' | b'D', second, ..] if !matches!(second, b'0'..=b'7'));
                            self.at += 4;
                        }
                        _ => return None,
                    },
                    _ => return None,
                }
            }
        }

        // `None` for a value nothing is counted in.
        fn value(&mut self, node: Option<Node>, depth: usize) -> Option<()> {
            match self.next()? {
                b'"' => {
                    let surrogate = self.string()?;
                    match node {
                        Some(_) if surrogate => None,
                        Some(Node::Items(_)) => self.count(Over::Items),
                        Some(Node::Content(_)) => self.count(Over::Blocks),
                        _ => Some(()),
                    }
                }
                b'{' if depth < MAX_DEPTH => self.object(node, depth + 1),
                b'[' if depth < MAX_DEPTH => self.list(node, depth + 1),
                b'n' => self.literal(b"ull"),
                b't' => self.literal(b"rue"),
                b'f' => self.literal(b"alse"),
                first @ (b'-' | b'0'..=b'9') => {
                    let number = self.number(first)?;
                    // Any longer number, or one with an exponent, may be out of range.
                    let sure = number.len() <= 20 && !number.iter().any(u8::is_ascii_alphabetic);
                    (sure || node.is_none()).then_some(())
                }
                _ => None,
            }
        }

        fn literal(&mut self, rest: &[u8]) -> Option<()> {
            let found = self.text.get(self.at..)?.starts_with(rest);
            self.at += rest.len();
            found.then_some(())
        }

        fn number(&mut self, first: u8) -> Option<&'a [u8]> {
            let start = self.at - 1;
            let leading = if first == b'-' { self.next()? } else { first };
            match leading {
                b'0' => {}
                b'1'..=b'9' => {
                    self.digits();
                }
                _ => return None,
            }
            if self.is_next(b'.') && self.digits() == 0 {
                return None;
            }
            if self.is_next(b'e') || self.is_next(b'E') {
                let _ = self.is_next(b'+') || self.is_next(b'-');
                if self.digits() == 0 {
                    return None;
                }
            }
            self.text.get(start..self.at)
        }

        fn digits(&mut self) -> usize {
            let rest = self.text.get(self.at..).unwrap_or_default();
            let digits = rest.iter().take_while(|b| b.is_ascii_digit()).count();
            self.at += digits;
            digits
        }

        fn object(&mut self, node: Option<Node>, depth: usize) -> Option<()> {
            if matches!(node, Some(Node::Content(_))) {
                self.count(Over::Blocks)?;
            }
            if self.is_next(b'}') {
                return Some(());
            }
            loop {
                if self.next()? != b'"' {
                    return None;
                }
                let start = self.at;
                self.string()?;
                let inside = match node {
                    Some(node) => self.member(node, start)?,
                    None => None,
                };
                if self.next()? != b':' {
                    return None;
                }
                self.value(inside, depth)?;
                match self.next()? {
                    b',' => {}
                    b'}' => return Some(()),
                    _ => return None,
                }
            }
        }

        // What is counted in the value of the key that starts at `start` and was just read.
        fn member(&mut self, node: Node, start: usize) -> Option<Option<Node>> {
            let key = std::str::from_utf8(self.text.get(start..self.at - 1)?).ok()?;
            if key.contains('\\') {
                return None;
            }
            if node == Node::ToolSet && key != "functionDeclarations" {
                self.count(Over::Tools)?;
            }
            let inside = child(node, key);
            if inside.is_some() && matches!(node, Node::Top(_)) {
                self.tally.in_message = 0;
            }
            Some(inside)
        }

        fn list(&mut self, node: Option<Node>, depth: usize) -> Option<()> {
            let (counted, element) = match node {
                Some(Node::Items(d)) => (Some(Over::Items), Some(Node::Item(d))),
                Some(Node::Content(scope)) => (Some(Over::Blocks), Some(Node::Block(scope))),
                Some(Node::Tools) => (Some(Over::Tools), None),
                Some(Node::ToolSets) => (None, Some(Node::ToolSet)),
                _ => (None, None),
            };
            if self.is_next(b']') {
                return Some(());
            }
            loop {
                if matches!(node, Some(Node::Items(_))) {
                    self.tally.in_message = 0;
                }
                self.value(element, depth)?;
                if let Some(what) = counted {
                    self.count(what)?;
                }
                match self.next()? {
                    b',' => {}
                    b']' => return Some(()),
                    _ => return None,
                }
            }
        }
    }
}

fn looks_like_json(body: &[u8]) -> bool {
    body.iter()
        .find(|b| !b.is_ascii_whitespace())
        .is_some_and(|b| *b == b'{')
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Significant {
    bytes: usize,
    // Whitespace outside strings, which `bytes` leaves out.
    whitespace: usize,
}

// serde_json skips ignored and raw values without its recursion limit, so the codecs'
// walks over them would follow any depth; this scan keeps no stack to overflow.
fn significant_bytes(body: &[u8], depth_limit: usize) -> Option<Significant> {
    let mut depth = 0usize;
    let mut bytes = 0usize;
    let mut whitespace = 0usize;
    let mut i = 0usize;
    while let Some(&byte) = body.get(i) {
        if byte == b'"' {
            let end = string_end(body, i + 1);
            bytes += end - i;
            i = end;
            continue;
        }
        if byte.is_ascii_whitespace() {
            whitespace += 1;
        } else {
            bytes += 1;
        }
        match byte {
            b'{' | b'[' => {
                depth += 1;
                if depth > depth_limit {
                    return None;
                }
            }
            b'}' | b']' => depth = depth.saturating_sub(1),
            _ => {}
        }
        i += 1;
    }
    Some(Significant { bytes, whitespace })
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn byte_by_byte(body: &[u8], depth_limit: usize) -> Option<usize> {
        let mut depth = 0usize;
        let mut bytes = 0usize;
        let mut in_string = false;
        let mut escaped = false;
        for &byte in body {
            if in_string || !byte.is_ascii_whitespace() {
                bytes += 1;
            }
            if in_string {
                match byte {
                    _ if escaped => escaped = false,
                    b'\\' => escaped = true,
                    b'"' => in_string = false,
                    _ => {}
                }
                continue;
            }
            match byte {
                b'"' => in_string = true,
                b'{' | b'[' => {
                    depth += 1;
                    if depth > depth_limit {
                        return None;
                    }
                }
                b'}' | b']' => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
        Some(bytes)
    }

    fn whitespace_outside_strings_of(json: &[u8]) -> usize {
        whitespace_outside_strings(json)
    }

    fn byte_by_byte_whitespace(json: &[u8]) -> usize {
        if !matches!(json.first(), Some(b'{' | b'[')) {
            return 0;
        }
        let mut whitespace = 0usize;
        let mut in_string = false;
        let mut escaped = false;
        for &byte in json {
            match byte {
                _ if escaped => escaped = false,
                b'\\' if in_string => escaped = true,
                b'"' => in_string = !in_string,
                _ if !in_string && byte.is_ascii_whitespace() => whitespace += 1,
                _ => {}
            }
        }
        whitespace
    }

    fn jsonish() -> impl Strategy<Value = Vec<u8>> {
        let byte = prop_oneof![
            Just(b'"'),
            Just(b'\\'),
            Just(b'{'),
            Just(b'}'),
            Just(b'['),
            Just(b']'),
            Just(b' '),
            Just(b'\n'),
            Just(b'a'),
            any::<u8>(),
        ];
        proptest::collection::vec(byte, 0..200)
    }

    proptest! {
        #[test]
        fn significant_bytes_count_as_a_byte_by_byte_scan_does(body in jsonish(), limit in 0usize..6) {
            prop_assert_eq!(significant_bytes(&body, limit).map(|s| s.bytes), byte_by_byte(&body, limit));
            prop_assert_eq!(whitespace_outside_strings_of(&body), byte_by_byte_whitespace(&body));
            if let Some(found) = significant_bytes(&body, limit) {
                prop_assert_eq!(found.bytes + found.whitespace, body.len());
            }
        }
    }

    const CONVERSATIONS: [DialectId; 4] = [
        DialectId::AnthropicMessages,
        DialectId::OpenAiChat,
        DialectId::OpenAiResponses,
        DialectId::Gemini,
    ];

    fn assert_counted_alike(dialect: DialectId, body: &[u8]) -> bool {
        let shown = || {
            let start = body.get(..body.len().min(400)).unwrap_or_default();
            format!("{dialect:?} {}", String::from_utf8_lossy(start))
        };
        let scanned = compact::shape(dialect, body);
        if let Some(scanned) = scanned {
            assert_eq!(Ok(scanned), walked(dialect, body), "{}", shown());
        }
        assert_eq!(
            request_shape(dialect, body),
            walked(dialect, body),
            "{}",
            shown()
        );
        scanned.is_some()
    }

    // Keys the walk counts in, or reads a form from, beside ones it passes over.
    fn member_key() -> impl Strategy<Value = &'static str> {
        prop_oneof![
            4 => proptest::sample::select(vec![
                "messages", "input", "contents", "system", "systemInstruction", "content", "output",
                "parts", "tools", "functions", "functionDeclarations", "tool_calls", "type", "role",
                "source", "generateContentRequest",
            ]),
            1 => proptest::sample::select(vec![
                "", "text", "x", "\\u0063ontent", "\\u006dessages", "a\\\"b", "ünïcode",
            ]),
        ]
    }

    fn leaf() -> impl Strategy<Value = String> {
        proptest::sample::select(vec![
            "null",
            "true",
            "false",
            "0",
            "-1.5e-7",
            "1E400",
            "123456789012345678901234567890",
            r#""""#,
            r#""text""#,
            r#""tool_use""#,
            r#""tool_result""#,
            r#""image""#,
            r#""message""#,
            r#""function_call""#,
            r#""new\nline \"quoted\" \\""#,
            r#""\ud800""#,
            r#""{[,:]}""#,
            r#""ends in a backslash\\""#,
            r#""漢字 é""#,
        ])
        .prop_map(str::to_owned)
    }

    fn value() -> impl Strategy<Value = String> {
        leaf().prop_recursive(6, 96, 6, |inner| {
            prop_oneof![
                proptest::collection::vec(inner.clone(), 0..6)
                    .prop_map(|v| format!("[{}]", v.join(","))),
                proptest::collection::vec((member_key(), inner), 0..6).prop_map(|members| {
                    let members: Vec<String> = members
                        .iter()
                        .map(|(k, v)| format!("\"{k}\":{v}"))
                        .collect();
                    format!("{{{}}}", members.join(","))
                }),
            ]
        })
    }

    proptest! {
        #[test]
        fn a_scan_counts_what_the_walk_counts(body in value()) {
            for dialect in CONVERSATIONS {
                let scanned = assert_counted_alike(dialect, body.as_bytes());
                let odd = ["\\u", "a\\\"", "1E400", "-1.5e-7", "123456789012345678901"];
                prop_assert!(scanned || odd.iter().any(|o| body.contains(o)), "{}", body);
            }
        }

        // One byte put in, taken out or changed makes most bodies no JSON at all.
        #[test]
        fn a_broken_body_counts_alike_and_only_json_is_scanned(
            body in value(),
            at in any::<proptest::sample::Index>(),
            byte in proptest::sample::select(b" \n\t\x0b\"\\{}[],:-+.0a1eEu\x00\x1f\x7f\xff".to_vec()),
            edit in 0..3u8,
        ) {
            let mut body = body.into_bytes();
            let at = at.index(body.len() + usize::from(edit == 0));
            match edit {
                0 => body.insert(at, byte),
                1 => drop(body.remove(at)),
                _ => body[at] = byte,
            }
            for dialect in CONVERSATIONS {
                if std::str::from_utf8(&body).is_err() {
                    prop_assert_eq!(
                        request_shape(dialect, &body).map(|_| ()),
                        walked(dialect, &body).map(|_| ())
                    );
                } else if assert_counted_alike(dialect, &body) {
                    prop_assert!(serde_json::from_slice::<&RawValue>(&body).is_ok());
                }
            }
        }
    }

    #[test]
    fn every_limit_is_kept_to_the_last_one() {
        let many = |one: &str, n: usize| vec![one; n].join(",");
        let bodies: [(DialectId, &str, &str, usize); 13] = [
            (
                DialectId::AnthropicMessages,
                r#"{"messages":[~]}"#,
                r#"{"role":"user","content":"a"}"#,
                MAX_MESSAGES,
            ),
            (
                DialectId::OpenAiChat,
                r#"{"messages":[~]}"#,
                "{}",
                MAX_MESSAGES,
            ),
            (
                DialectId::OpenAiResponses,
                r#"{"input":[~]}"#,
                r#"{"type":"reasoning"}"#,
                MAX_MESSAGES,
            ),
            (DialectId::Gemini, r#"{"contents":[~]}"#, "{}", MAX_MESSAGES),
            (
                DialectId::AnthropicMessages,
                r#"{"messages":[{"content":[{"type":"tool_result","content":[~]}]}]}"#,
                r#"{"type":"text"}"#,
                MAX_BLOCKS_PER_MESSAGE - 1,
            ),
            (
                DialectId::AnthropicMessages,
                r#"{"system":[~]}"#,
                "1",
                MAX_BLOCKS_PER_MESSAGE,
            ),
            (
                DialectId::OpenAiResponses,
                r#"{"input":[{"output":[~]}]}"#,
                r#""a""#,
                MAX_BLOCKS_PER_MESSAGE,
            ),
            (
                DialectId::OpenAiChat,
                r#"{"messages":[{"content":[~]}]}"#,
                "{}",
                MAX_BLOCKS_PER_MESSAGE,
            ),
            (
                DialectId::OpenAiChat,
                r#"{"messages":[{"tool_calls":[~]}]}"#,
                "{}",
                MAX_BLOCKS_PER_MESSAGE,
            ),
            (
                DialectId::Gemini,
                r#"{"contents":[{"parts":[~]}]}"#,
                "{}",
                MAX_BLOCKS_PER_MESSAGE,
            ),
            (
                DialectId::OpenAiChat,
                r#"{"functions":[~]}"#,
                "{}",
                MAX_TOOLS,
            ),
            (
                DialectId::OpenAiResponses,
                r#"{"tools":[~]}"#,
                "{}",
                MAX_TOOLS,
            ),
            (
                DialectId::Gemini,
                r#"{"tools":[{"functionDeclarations":[~]}]}"#,
                "{}",
                MAX_TOOLS,
            ),
        ];
        for (dialect, around, one, most) in bodies {
            for n in [most - 1, most] {
                let body = around.replace('~', &many(one, n));
                assert!(assert_counted_alike(dialect, body.as_bytes()), "{around}");
            }
            let body = around.replace('~', &many(one, most + 1));
            assert!(!assert_counted_alike(dialect, body.as_bytes()), "{around}");
            assert!(request_shape(dialect, body.as_bytes()).is_err(), "{around}");
            // Broken behind the limit it is refused for the limit, broken before it not at all.
            for (broken, refused) in [
                (format!("{body}x"), true),
                (body[..body.len() - 1].to_owned(), true),
                (body.replacen(':', ":tre,", 1), false),
            ] {
                assert!(
                    !assert_counted_alike(dialect, broken.as_bytes()),
                    "{around}"
                );
                assert_eq!(request_shape(dialect, broken.as_bytes()).is_err(), refused);
            }
        }
    }

    #[test]
    fn a_body_may_nest_as_deep_as_before_and_no_deeper() {
        let nested = |around: &str, open: &str, close: &str, n: usize| {
            around.replace('~', &format!("{}1{}", open.repeat(n), close.repeat(n)))
        };
        for dialect in CONVERSATIONS {
            for (around, outside, open, close) in [
                (r#"{"x":~}"#, 1, "[", "]"),
                (r#"{"x":~,"y":[[]]}"#, 1, r#"{"a":"#, "}"),
                (
                    r#"{"messages":[{"content":~}]}"#,
                    3,
                    r#"[{"content":"#,
                    "}]",
                ),
                (r#"{"input":[{"output":~}]}"#, 3, "[", "]"),
            ] {
                let per = open.matches(['[', '{']).count();
                let most = (MAX_DEPTH - outside) / per;
                for n in [most - 1, most] {
                    let body = nested(around, open, close, n);
                    assert!(assert_counted_alike(dialect, body.as_bytes()), "{body}");
                }
                let body = nested(around, open, close, most + 1);
                assert!(!assert_counted_alike(dialect, body.as_bytes()), "{body}");
                assert!(request_shape(dialect, body.as_bytes()).is_err(), "{body}");
            }
        }
    }

    #[test]
    fn every_fixture_counts_alike_and_only_whitespace_needs_the_walk() {
        let folders = [
            "anthropic_messages",
            "openai_chat",
            "openai_responses",
            "gemini",
        ];
        let mut read = 0;
        for (dialect, folder) in CONVERSATIONS.into_iter().zip(folders) {
            for (name, body) in crate::test_support::fixtures(folder, "requests", "json") {
                assert_counted_alike(dialect, &body);
                let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
                let compact = serde_json::to_vec(&value).unwrap();
                assert!(assert_counted_alike(dialect, &compact), "{name}");
                read += 1;
            }
        }
        assert!(read > 100, "{read}");
    }

    #[test]
    fn strings_longer_than_a_word_and_escapes_at_every_offset_count_alike() {
        for pad in 0..20 {
            let filler = "x".repeat(pad);
            for body in [
                format!(r#"{{"a": "{filler}\"{filler}", "b" : [ 1 ] }}"#),
                format!(r#"["{filler}\\", "{filler}"]"#),
                format!(r#""{filler}\"#),
                format!(r#""{filler}"#),
            ] {
                assert_eq!(
                    significant_bytes(body.as_bytes(), 3).map(|s| s.bytes),
                    byte_by_byte(body.as_bytes(), 3),
                    "{body}"
                );
                assert_eq!(
                    whitespace_outside_strings_of(body.as_bytes()),
                    byte_by_byte_whitespace(body.as_bytes()),
                    "{body}"
                );
            }
        }
    }
}
