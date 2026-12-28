use kaeso_kpp::{
    Block, DecideRequest, DecisionInput, Description, DialectId, EmbedInput, EmbedRequest,
    ImageRequest, Instructions, QuestionKind, RawJson, Request, RerankRequest, SpeechOperation,
    SpeechRequest, VideoRequest,
};
use serde::{Deserialize, Serialize};

use super::contract::{self, Misshapen, Part, Said};
use super::passed_on;

/// What a checked request asks a model for, as a guardrail is told.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
#[schema(as = GuardrailEndpoint, description = "What a checked request asks a model for.")]
pub enum Endpoint {
    #[doc = "A conversation: Chat Completions, Responses, Messages, Gemini and the Playground."]
    #[default]
    Chat,
    #[doc = "A count of a conversation's tokens."]
    TokenCount,
    #[doc = "Texts to embed."]
    Embedding,
    #[doc = "A query and the documents to order by it."]
    Rerank,
    #[doc = "An input and the questions to answer about it."]
    Decision,
    #[doc = "A prompt for an image."]
    Image,
    #[doc = "A prompt for a video."]
    Video,
    #[doc = "Text to speak, in one voice or as a dialogue."]
    Speech,
    #[doc = "A description of a sound effect."]
    SoundEffect,
    #[doc = "A description of music."]
    Music,
}

impl Endpoint {
    pub const ALL: [Endpoint; 10] = [
        Endpoint::Chat,
        Endpoint::TokenCount,
        Endpoint::Embedding,
        Endpoint::Rerank,
        Endpoint::Decision,
        Endpoint::Image,
        Endpoint::Video,
        Endpoint::Speech,
        Endpoint::SoundEffect,
        Endpoint::Music,
    ];

    /// The format a test of this endpoint names: the one most apps send it in.
    pub const fn sample_format(self) -> DialectId {
        match self {
            Endpoint::Chat => DialectId::OpenAiChat,
            Endpoint::TokenCount => DialectId::AnthropicMessages,
            Endpoint::Embedding => DialectId::OpenAiEmbeddings,
            Endpoint::Rerank => DialectId::CohereRerank,
            Endpoint::Decision => DialectId::OpenAiDecisions,
            Endpoint::Image => DialectId::OpenAiImages,
            Endpoint::Video => DialectId::OpenAiVideos,
            Endpoint::Speech => DialectId::OpenAiSpeech,
            Endpoint::SoundEffect | Endpoint::Music => DialectId::ElevenLabs,
        }
    }

    /// The endpoint of a request whose text guardrails check. A transcription and a voice
    /// change carry audio, which they don't; a request other than a conversation that holds no
    /// text, such as an image variation or embeddings of token ids, has nothing to check.
    pub fn of(req: &Request) -> Option<Endpoint> {
        if !matches!(req, Request::Generate(_) | Request::CountTokens(_)) && !carries_text(req) {
            return None;
        }
        Some(match req {
            Request::Generate(_) => Endpoint::Chat,
            Request::CountTokens(_) => Endpoint::TokenCount,
            Request::Embed(_) => Endpoint::Embedding,
            Request::Rerank(_) => Endpoint::Rerank,
            Request::Decide(_) => Endpoint::Decision,
            Request::Image(_) => Endpoint::Image,
            Request::Video(_) => Endpoint::Video,
            Request::Speech(s) => match s.operation {
                SpeechOperation::Speech | SpeechOperation::Dialogue => Endpoint::Speech,
                SpeechOperation::SoundEffect => Endpoint::SoundEffect,
                SpeechOperation::Music => Endpoint::Music,
                _ => return None,
            },
            _ => return None,
        })
    }
}

fn carries_text(req: &Request) -> bool {
    if !passed_on::beside_texts(req).is_empty() {
        return true;
    }
    match req {
        Request::Embed(r) => r.input.iter().any(|i| matches!(i, EmbedInput::Text(_))),
        Request::Image(r) => r.prompt.is_some() || r.negative_prompt.is_some(),
        Request::Video(r) => r.prompt.is_some() || r.negative_prompt.is_some(),
        Request::Speech(r) => {
            r.instructions.is_some() || r.input.is_some() || !r.dialogue.is_empty()
        }
        _ => conversation(req)
            .iter()
            .flat_map(|m| &m.content)
            .any(holds_text),
    }
}

fn holds_text(p: &Part) -> bool {
    match p {
        Part::Text { .. } | Part::Refusal { .. } | Part::Json { .. } | Part::ToolCall { .. } => {
            true
        }
        Part::ToolResult { content, .. } => content.iter().any(holds_text),
        _ => false,
    }
}

fn text(t: &str) -> Part {
    Part::Text { text: t.to_owned() }
}

fn json(raw: &RawJson) -> Part {
    Part::Json {
        text: raw.get().to_owned(),
    }
}

fn said(role: &str, content: Vec<Part>) -> Said {
    Said {
        role: role.to_owned(),
        content,
    }
}

// One place a request holds text a guardrail may read and rewrite.
pub(super) enum Slot<'a> {
    Text(&'a mut String),
    Json(&'a mut RawJson),
    Blocks(&'a mut Vec<Block>),
    Fixed,
}

pub(super) struct Group<'a> {
    role: &'static str,
    pub(super) slots: Vec<Slot<'a>>,
}

fn group<'a>(role: &'static str, slots: Vec<Slot<'a>>) -> Group<'a> {
    Group { role, slots }
}

/// The texts of an embeddings request: one `user` message with a part per input; an input of
/// token ids is `other`.
pub fn embedding(r: &EmbedRequest) -> Vec<Said> {
    let parts = r
        .input
        .iter()
        .map(|i| match i {
            EmbedInput::Text(t) => text(t),
            _ => Part::Other {},
        })
        .collect();
    vec![said("user", parts)]
}

fn embedding_slots(r: &mut EmbedRequest) -> Vec<Group<'_>> {
    let slots = r
        .input
        .iter_mut()
        .map(|i| match i {
            EmbedInput::Text(t) => Slot::Text(t),
            _ => Slot::Fixed,
        })
        .collect();
    vec![group("user", slots)]
}

pub fn replace_embedding(r: &mut EmbedRequest, with: &[Said]) -> Result<(), Misshapen> {
    write(embedding_slots(r), with)
}

/// The texts of a rerank request: a `user` message with the query, then one with a part per
/// document.
pub fn rerank(r: &RerankRequest) -> Vec<Said> {
    vec![
        said("user", vec![text(&r.query)]),
        said("user", r.documents.iter().map(|d| text(&d.text)).collect()),
    ]
}

fn rerank_slots(r: &mut RerankRequest) -> Vec<Group<'_>> {
    vec![
        group("user", vec![Slot::Text(&mut r.query)]),
        group(
            "user",
            r.documents
                .iter_mut()
                .map(|d| Slot::Text(&mut d.text))
                .collect(),
        ),
    ]
}

pub fn replace_rerank(r: &mut RerankRequest, with: &[Said]) -> Result<(), Misshapen> {
    write(rerank_slots(r), with)
}

fn role(r: kaeso_kpp::Role) -> &'static str {
    match r {
        kaeso_kpp::Role::User => "user",
        kaeso_kpp::Role::Assistant => "assistant",
        _ => "system",
    }
}

fn description(d: Option<&Description>, out: &mut Vec<Part>) {
    match d {
        Some(Description::Text(t)) => out.push(text(t)),
        Some(Description::Json(raw)) => out.push(json(raw)),
        _ => {}
    }
}

fn description_slot<'a>(d: Option<&'a mut Description>, out: &mut Vec<Slot<'a>>) {
    match d {
        Some(Description::Text(t)) => out.push(Slot::Text(t)),
        Some(Description::Json(raw)) => out.push(Slot::Json(raw)),
        _ => {}
    }
}

/// The texts of a decision request: its input as a `user` message, or its own messages, then a
/// `system` message per question with the instructions and the descriptions of what it chooses
/// from, in order.
pub fn decision(r: &DecideRequest) -> Vec<Said> {
    let mut out = match &r.input {
        DecisionInput::Text(t) => vec![said("user", vec![text(t)])],
        DecisionInput::Json(raw) => vec![said("user", vec![json(raw)])],
        DecisionInput::Messages(messages) => messages
            .iter()
            .map(|m| said(role(m.role), contract::parts(&m.blocks)))
            .collect(),
        _ => vec![said("user", vec![Part::Other {}])],
    };
    for q in &r.questions {
        let mut parts = Vec::new();
        match &q.instructions {
            Some(Instructions::Text(t)) => parts.push(text(t)),
            Some(Instructions::Json(raw)) => parts.push(json(raw)),
            Some(Instructions::Blocks(blocks)) => parts.extend(contract::parts(blocks)),
            _ => {}
        }
        match &q.kind {
            QuestionKind::Predicate(p) => {
                description(p.when_true.as_ref(), &mut parts);
                description(p.when_false.as_ref(), &mut parts);
            }
            QuestionKind::Choice(c) => c
                .options
                .iter()
                .for_each(|o| description(o.description.as_ref(), &mut parts)),
            QuestionKind::Score(s) => s
                .levels
                .iter()
                .for_each(|l| description(l.description.as_ref(), &mut parts)),
            _ => {}
        }
        out.push(said("system", parts));
    }
    out
}

fn decision_slots(r: &mut DecideRequest) -> Vec<Group<'_>> {
    let mut out = match &mut r.input {
        DecisionInput::Text(t) => vec![group("user", vec![Slot::Text(t)])],
        DecisionInput::Json(raw) => vec![group("user", vec![Slot::Json(raw)])],
        DecisionInput::Messages(messages) => messages
            .iter_mut()
            .map(|m| group(role(m.role), vec![Slot::Blocks(&mut m.blocks)]))
            .collect(),
        _ => vec![group("user", vec![Slot::Fixed])],
    };
    for q in &mut r.questions {
        let mut slots = Vec::new();
        match &mut q.instructions {
            Some(Instructions::Text(t)) => slots.push(Slot::Text(t)),
            Some(Instructions::Json(raw)) => slots.push(Slot::Json(raw)),
            Some(Instructions::Blocks(blocks)) => slots.push(Slot::Blocks(blocks)),
            _ => {}
        }
        match &mut q.kind {
            QuestionKind::Predicate(p) => {
                description_slot(p.when_true.as_mut(), &mut slots);
                description_slot(p.when_false.as_mut(), &mut slots);
            }
            QuestionKind::Choice(c) => c
                .options
                .iter_mut()
                .for_each(|o| description_slot(o.description.as_mut(), &mut slots)),
            QuestionKind::Score(s) => s
                .levels
                .iter_mut()
                .for_each(|l| description_slot(l.description.as_mut(), &mut slots)),
            _ => {}
        }
        out.push(group("system", slots));
    }
    out
}

pub fn replace_decision(r: &mut DecideRequest, with: &[Said]) -> Result<(), Misshapen> {
    write(decision_slots(r), with)
}

fn prompts(prompt: Option<&String>, negative: Option<&String>) -> Vec<Said> {
    vec![said(
        "user",
        prompt
            .into_iter()
            .chain(negative)
            .map(|t| text(t))
            .collect(),
    )]
}

fn prompt_slots<'a>(
    prompt: Option<&'a mut String>,
    negative: Option<&'a mut String>,
) -> Vec<Group<'a>> {
    vec![group(
        "user",
        prompt.into_iter().chain(negative).map(Slot::Text).collect(),
    )]
}

/// The texts of an image request: one `user` message with the prompt and then the negative
/// prompt, each when the request has it.
pub fn image(r: &ImageRequest) -> Vec<Said> {
    prompts(r.prompt.as_ref(), r.negative_prompt.as_ref())
}

pub fn replace_image(r: &mut ImageRequest, with: &[Said]) -> Result<(), Misshapen> {
    write(
        prompt_slots(r.prompt.as_mut(), r.negative_prompt.as_mut()),
        with,
    )
}

/// The texts of a video request: one `user` message with the prompt and then the negative
/// prompt, each when the request has it.
pub fn video(r: &VideoRequest) -> Vec<Said> {
    prompts(r.prompt.as_ref(), r.negative_prompt.as_ref())
}

pub fn replace_video(r: &mut VideoRequest, with: &[Said]) -> Result<(), Misshapen> {
    write(
        prompt_slots(r.prompt.as_mut(), r.negative_prompt.as_mut()),
        with,
    )
}

/// The texts of a request for speech, a sound effect or music: the instructions as a `system`
/// message when it has them, then a `user` message with the text or description and the lines
/// of a dialogue.
pub fn speech(r: &SpeechRequest) -> Vec<Said> {
    let system = r
        .instructions
        .as_ref()
        .map(|i| said("system", vec![text(i)]));
    let parts = r
        .input
        .iter()
        .map(|t| text(t))
        .chain(r.dialogue.iter().map(|l| text(&l.text)))
        .collect();
    system.into_iter().chain([said("user", parts)]).collect()
}

fn speech_slots(r: &mut SpeechRequest) -> Vec<Group<'_>> {
    let system = r
        .instructions
        .as_mut()
        .map(|i| group("system", vec![Slot::Text(i)]));
    let slots = r
        .input
        .iter_mut()
        .map(Slot::Text)
        .chain(r.dialogue.iter_mut().map(|l| Slot::Text(&mut l.text)))
        .collect();
    system.into_iter().chain([group("user", slots)]).collect()
}

pub fn replace_speech(r: &mut SpeechRequest, with: &[Said]) -> Result<(), Misshapen> {
    write(speech_slots(r), with)
}

/// The text parts of any request guardrails check; the text in fields Kaeso doesn't know comes as
/// a last `user` message.
pub fn conversation(req: &Request) -> Vec<Said> {
    let mut out = match req {
        Request::Generate(g) | Request::CountTokens(g) => return contract::conversation(g),
        Request::Embed(r) => embedding(r),
        Request::Rerank(r) => rerank(r),
        Request::Decide(r) => decision(r),
        Request::Image(r) => image(r),
        Request::Video(r) => video(r),
        Request::Speech(r) => speech(r),
        _ => return Vec::new(),
    };
    let texts = passed_on::beside_texts(req);
    if !texts.is_empty() {
        out.push(said("user", texts.iter().map(|t| text(t)).collect()));
    }
    out
}

/// Applies a `replace` to any request guardrails check: the messages must match what Kaeso
/// sent, message by message and part by part.
pub fn replace_request(req: &mut Request, with: &[Said]) -> Result<(), Misshapen> {
    if let Request::Generate(g) | Request::CountTokens(g) = req {
        let mut rewritten = g.clone();
        contract::replace_request(&mut rewritten, with)?;
        *g = rewritten;
        return Ok(());
    }
    let mut rewritten = req.clone();
    let mut with = with;
    if !passed_on::beside_texts(req).is_empty() {
        let (last, typed) = with.split_last().ok_or(Misshapen)?;
        if last.role != "user" {
            return Err(Misshapen);
        }
        contract::write_texts(&last.content, |visit| {
            passed_on::rewrite_beside(&mut rewritten, visit)
        })?;
        with = typed;
    }
    match &mut rewritten {
        Request::Embed(r) => replace_embedding(r, with),
        Request::Rerank(r) => replace_rerank(r, with),
        Request::Decide(r) => replace_decision(r, with),
        Request::Image(r) => replace_image(r, with),
        Request::Video(r) => replace_video(r, with),
        Request::Speech(r) => replace_speech(r, with),
        _ => Err(Misshapen),
    }?;
    *req = rewritten;
    Ok(())
}

// The slots of a request other than a conversation, for the built-in rules.
pub(super) fn slots(req: &mut Request) -> Vec<Group<'_>> {
    match req {
        Request::Embed(r) => embedding_slots(r),
        Request::Rerank(r) => rerank_slots(r),
        Request::Decide(r) => decision_slots(r),
        Request::Image(r) => prompt_slots(r.prompt.as_mut(), r.negative_prompt.as_mut()),
        Request::Video(r) => prompt_slots(r.prompt.as_mut(), r.negative_prompt.as_mut()),
        Request::Speech(r) => speech_slots(r),
        _ => Vec::new(),
    }
}

// Checks the whole replacement against the request before writing any of it, so a misshapen one
// leaves the request as it was.
fn write(mut groups: Vec<Group<'_>>, with: &[Said]) -> Result<(), Misshapen> {
    if groups.len() != with.len() {
        return Err(Misshapen);
    }
    for pass in [false, true] {
        for (g, said) in groups.iter_mut().zip(with) {
            if g.role != said.role {
                return Err(Misshapen);
            }
            let mut parts = said.content.iter();
            for slot in &mut g.slots {
                match slot {
                    Slot::Blocks(blocks) => {
                        let count = blocks.iter().map(contract::part_count).sum();
                        let own: Vec<Part> = parts.by_ref().take(count).cloned().collect();
                        if pass {
                            contract::write_all(blocks, &own)?;
                        } else {
                            contract::write_all(&mut blocks.clone(), &own)?;
                        }
                    }
                    Slot::Text(t) => match parts.next() {
                        Some(Part::Text { text }) => {
                            if pass {
                                t.clone_from(text);
                            }
                        }
                        _ => return Err(Misshapen),
                    },
                    Slot::Json(raw) => match parts.next() {
                        Some(Part::Json { text }) => {
                            let parsed =
                                RawJson::from_string(text.clone()).map_err(|_| Misshapen)?;
                            if pass {
                                **raw = parsed;
                            }
                        }
                        _ => return Err(Misshapen),
                    },
                    Slot::Fixed => match parts.next() {
                        Some(Part::Other {}) => {}
                        _ => return Err(Misshapen),
                    },
                }
            }
            if parts.next().is_some() {
                return Err(Misshapen);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

    use super::*;
    use kaeso_kpp::{
        Choice, ChoiceOption, ChoiceValue, DialogueLine, Level, Message, Predicate, Question,
        RerankDocument, Role, Score,
    };

    fn raw(s: &str) -> RawJson {
        RawJson::from_string(s.to_owned()).unwrap()
    }

    fn question(instructions: Option<Instructions>, kind: QuestionKind) -> Question {
        let mut q = Question::new(None, kind);
        q.instructions = instructions;
        q
    }

    fn requests() -> Vec<Request> {
        let mut speech = SpeechRequest::new("m", SpeechOperation::Dialogue);
        speech.instructions = Some("Calmly".to_owned());
        speech.dialogue = vec![
            DialogueLine::new("Hello", None),
            DialogueLine::new("Hi", None),
        ];
        let mut effect = SpeechRequest::new("m", SpeechOperation::SoundEffect);
        effect.input = Some("A click".to_owned());
        let mut image = ImageRequest::new("m", kaeso_kpp::ImageOperation::default());
        image.prompt = Some("A fox".to_owned());
        image.negative_prompt = Some("No dogs".to_owned());
        let mut video = VideoRequest::new("m", kaeso_kpp::VideoOperation::default());
        video.prompt = Some("A lake".to_owned());
        let decide = DecideRequest::new("m", DecisionInput::Json(raw(r#"{"text":"Hi"}"#)))
            .with_question(question(
                Some(Instructions::Text("Polite?".to_owned())),
                QuestionKind::Predicate(Predicate::new(
                    Some(Description::Text("It is".to_owned())),
                    Some(Description::Json(raw(r#"{"no":"It is not"}"#))),
                )),
            ))
            .with_question(Question::new(
                None,
                QuestionKind::Choice(Choice::new(vec![ChoiceOption::new(
                    ChoiceValue::Text("a".to_owned()),
                    Some(Description::Text("First".to_owned())),
                )])),
            ))
            .with_question(question(
                Some(Instructions::Blocks(vec![Block::text("Rate it")])),
                QuestionKind::Score(Score::new(vec![Level::new(
                    None,
                    Some(Description::Text("Low".to_owned())),
                )])),
            ));
        let chat = DecideRequest::new(
            "m",
            DecisionInput::Messages(vec![Message::new(
                Role::User,
                vec![Block::text("One"), Block::text("Two")],
            )]),
        );
        vec![
            Request::Embed(EmbedRequest::new(
                "m",
                vec![
                    EmbedInput::Text("One".to_owned()),
                    EmbedInput::Tokens(vec![1, 2]),
                ],
            )),
            Request::Rerank(RerankRequest::new(
                "m",
                "Which?",
                vec![RerankDocument::new("One"), RerankDocument::new("Two")],
            )),
            Request::Decide(decide),
            Request::Decide(chat),
            Request::Image(image),
            Request::Video(video),
            Request::Speech(speech),
            Request::Speech(effect),
        ]
    }

    fn upper(messages: &mut [Said]) {
        for part in messages.iter_mut().flat_map(|m| &mut m.content) {
            if let Part::Text { text } = part {
                *text = text.to_uppercase();
            }
        }
    }

    #[test]
    fn every_request_takes_its_own_parts_back_and_writes_changed_text() {
        for mut req in requests() {
            let before = req.clone();
            let mut listed = conversation(&req);
            assert!(!listed.is_empty());
            replace_request(&mut req, &listed).unwrap();
            assert_eq!(req, before, "its own parts change nothing");
            upper(&mut listed);
            replace_request(&mut req, &listed).unwrap();
            assert_eq!(conversation(&req), listed, "{:?}", req.kind());
        }
    }

    #[test]
    fn a_replacement_of_another_shape_is_refused_and_writes_nothing() {
        for req in requests() {
            let listed = conversation(&req);
            let mut more = listed.clone();
            upper(&mut more);
            more.last_mut().unwrap().content.push(text("more"));
            let mut fewer = listed.clone();
            fewer.pop();
            let mut role = listed.clone();
            role[0].role = "assistant".to_owned();
            let mut kind = listed.clone();
            kind[0].content[0] = Part::Reasoning {};
            for odd in [more, fewer, role, kind] {
                let mut changed = req.clone();
                assert_eq!(replace_request(&mut changed, &odd), Err(Misshapen));
                assert_eq!(changed, req, "{:?}", req.kind());
            }
        }
    }

    #[test]
    fn each_request_names_its_endpoint_and_audio_requests_none() {
        let kinds: Vec<Option<Endpoint>> = requests().iter().map(Endpoint::of).collect();
        assert_eq!(
            kinds,
            [
                Endpoint::Embedding,
                Endpoint::Rerank,
                Endpoint::Decision,
                Endpoint::Decision,
                Endpoint::Image,
                Endpoint::Video,
                Endpoint::Speech,
                Endpoint::SoundEffect
            ]
            .map(Some)
        );
        let change = SpeechRequest::new("m", SpeechOperation::VoiceChange);
        assert_eq!(Endpoint::of(&Request::Speech(change)), None);
        let variation = ImageRequest::new("m", kaeso_kpp::ImageOperation::Variation);
        assert_eq!(Endpoint::of(&Request::Image(variation)), None);
        let tokens = EmbedRequest::new("m", vec![EmbedInput::Tokens(vec![1, 2])]);
        assert_eq!(Endpoint::of(&Request::Embed(tokens)), None);
        let chat = Request::Generate(kaeso_kpp::GenerateRequest::new("m"));
        assert_eq!(Endpoint::of(&chat), Some(Endpoint::Chat));
        let image = Block::Image(kaeso_kpp::ImageBlock::new(kaeso_kpp::Source::Url(
            "https://example.com/a.png".to_owned(),
        )));
        let pictured = DecideRequest::new(
            "m",
            DecisionInput::Messages(vec![Message::new(Role::User, vec![image])]),
        )
        .with_question(Question::new(
            None,
            QuestionKind::Predicate(Predicate::new(None, None)),
        ));
        assert_eq!(Endpoint::of(&Request::Decide(pictured)), None);
        assert_eq!(
            serde_json::to_value(Endpoint::ALL).unwrap(),
            serde_json::json!([
                "chat",
                "token_count",
                "embedding",
                "rerank",
                "decision",
                "image",
                "video",
                "speech",
                "sound_effect",
                "music"
            ])
        );
    }
}
