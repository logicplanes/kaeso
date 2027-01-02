use std::borrow::Cow;
use std::sync::Arc;

use kaeso_kpp::{
    Block, Capabilities, DialectId, GenerateRequest, Modality, ModelFeature, ModelInfo,
    ModelPrices, OutputSpec, ReasoningEffort, ReasoningMode, Request, ToolChoice,
};

use kaeso_codecs::cross::reasoning_map;
use kaeso_codecs::openai_responses::{
    PERSISTENT_EFFORT, apply_effort_changes, changes_effort, changes_to_persistent_effort,
    settle_persistent_effort,
};
use sha2::{Digest, Sha256};

use super::Effective;
use crate::estimate::OutputCap;

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct Unsupported {
    pub capability: &'static str,
    pub param: Option<&'static str>,
    pub message: String,
}

fn refuse(capability: &'static str, param: Option<&'static str>, message: String) -> Unsupported {
    Unsupported {
        capability,
        param,
        message,
    }
}

// A custom provider serves a media API only once its admin turns it on.
fn no_media_api(eff: &Effective, api: &str, fallback: String) -> String {
    match eff.provider.custom() {
        Some(c) => format!(
            "The custom provider `{}` has no {api} turned on; an org admin turns it on under Providers.",
            c.id()
        ),
        None => fallback,
    }
}

fn app_param(ingress: DialectId, field: &'static str) -> &'static str {
    use DialectId::{AnthropicMessages as A, Gemini as G, OpenAiResponses as R};
    match (field, ingress) {
        ("budget", G) => "generationConfig.thinkingConfig.thinkingBudget",
        ("budget", _) => "thinking.budget_tokens",
        ("effort", A) => "output_config.effort",
        ("effort", R) => "reasoning.effort",
        ("effort", G) => "generationConfig.thinkingConfig.thinkingLevel",
        ("effort", _) => "reasoning_effort",
        ("format", A) => "output_config.format",
        ("format", R) => "text.format",
        ("format", G) => "generationConfig.responseJsonSchema",
        ("format", _) => "response_format",
        ("messages", R) => "input",
        ("messages", G) => "contents",
        ("modalities", G) => "generationConfig.responseModalities",
        ("temperature", G) => "generationConfig.temperature",
        ("top_p", G) => "generationConfig.topP",
        ("top_k", G) => "generationConfig.topK",
        ("reasoning", A) => "thinking",
        ("user", A) => "metadata.user_id",
        ("reasoning", R) => "reasoning",
        ("reasoning", G) => "generationConfig.thinkingConfig",
        ("reasoning", _) => "reasoning_effort",
        ("stop", A) => "stop_sequences",
        ("stop", G) => "generationConfig.stopSequences",
        ("seed", G) => "generationConfig.seed",
        (other, _) => other,
    }
}

fn reasoning_param(g: &GenerateRequest, ingress: DialectId, field: &'static str) -> &'static str {
    match (field, ingress) {
        ("budget", DialectId::OpenAiChat | DialectId::OpenAiResponses) => "reasoning.max_tokens",
        ("effort", DialectId::OpenAiChat)
            if kaeso_codecs::openai_chat::uses_reasoning_object(g) =>
        {
            "reasoning.effort"
        }
        ("reasoning", DialectId::OpenAiChat)
            if kaeso_codecs::openai_chat::uses_reasoning_object(g) =>
        {
            "reasoning"
        }
        _ => app_param(ingress, field),
    }
}

fn forced_choice(choice: Option<&ToolChoice>, ingress: DialectId) -> Option<&'static str> {
    let anthropic = ingress == DialectId::AnthropicMessages;
    match choice? {
        ToolChoice::Required if anthropic => Some("`tool_choice` `any`"),
        ToolChoice::Tool(_) if anthropic => Some("`tool_choice` `tool`"),
        ToolChoice::Required => Some("`tool_choice` `required`"),
        ToolChoice::Tool(_) => Some("a named function in `tool_choice`"),
        _ => None,
    }
}

pub const COUNT_ESTIMATED: &str = "count_estimated";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub dialect: DialectId,
    pub adaptive_thinking: Option<bool>,
    pub thinking_binding: Option<bool>,
    pub reasoning: Option<bool>,
    pub xhigh_effort: bool,
    pub left_out: Vec<String>,
    pub adapted: Vec<String>,
    pub estimates_count: bool,
}

impl Plan {
    /// Makes the effort Codex changed in the conversation the request's, fitted to the model, for
    /// the route of a ChatGPT plan. Whether a request goes there is known only once its key is, so
    /// [`prepare`] left the change to OpenAI's API and fitted the thread's first effort.
    ///
    /// # Errors
    ///
    /// When the model has effort levels and nothing is near the one asked for.
    pub fn apply_effort_changes(
        &mut self,
        g: &mut GenerateRequest,
        ingress: DialectId,
        eff: &Effective,
    ) -> Result<(), Unsupported> {
        if !apply_effort_changes(g) {
            return Ok(());
        }
        in_place(g, |g| {
            let field = reasoning_param(g, ingress, "effort");
            self.left_out.retain(|name| name != field);
            self.adapted.retain(|name| name != field);
            self.left_out.extend(leave_out_reasoning(g, ingress, eff));
            self.adapted.extend(nearest_effort(g, ingress, eff));
            self.adapted.extend(lowest_effort_for_off(g, ingress, eff));
            match g.reasoning.as_ref().and_then(|r| r.effort.as_ref()) {
                Some(effort) => check_effort(g, effort, ingress, eff),
                None => Ok(()),
            }
        })
    }
}

/// A generation on its way to a provider: the app's own, copied by the first step that changes it.
pub type Sent<'a> = Cow<'a, GenerateRequest>;

fn in_place<T>(g: &mut GenerateRequest, fit: impl FnOnce(&mut Sent<'_>) -> T) -> T {
    let mut sent = Cow::Owned(std::mem::take(g));
    let done = fit(&mut sent);
    *g = sent.into_owned();
    done
}

/// Runs `fit` over the generation or token count in `req`, which others may hold too: what `fit`
/// changes is changed in a copy that takes its place, and nothing is copied when it changes
/// nothing. `None` for a request of another kind.
pub fn fit_shared<T>(req: &mut Arc<Request>, fit: impl FnOnce(&mut Sent<'_>) -> T) -> Option<T> {
    if let Some(own) = Arc::get_mut(req) {
        return match own {
            Request::Generate(g) | Request::CountTokens(g) => Some(in_place(g, fit)),
            _ => None,
        };
    }
    let (g, kind): (_, fn(GenerateRequest) -> Request) = match &**req {
        Request::Generate(g) => (g, Request::Generate),
        Request::CountTokens(g) => (g, Request::CountTokens),
        _ => return None,
    };
    let mut sent = Cow::Borrowed(g);
    let done = fit(&mut sent);
    if let Cow::Owned(changed) = sent {
        *req = Arc::new(kind(changed));
    }
    Some(done)
}

// OpenAI's API reads the items that change the effort in the conversation, and a custom provider
// may be OpenAI at an address of its own.
fn reads_effort_changes(eff: &Effective) -> bool {
    eff.dialect == DialectId::OpenAiResponses && eff.provider.responses().openai_items
}

// Codex's persistent mode, which isn't a level of any model and doesn't mean `none` either. A custom
// provider may know it, and in other formats the value is a mistake.
fn persistent_mode(effort: &ReasoningEffort, ingress: DialectId, eff: &Effective) -> bool {
    ingress == DialectId::OpenAiResponses
        && eff.provider.custom().is_none()
        && effort.as_wire() == PERSISTENT_EFFORT
}

/// What becomes of an effort an app asks for at a model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffortAt {
    /// The model takes it, or the nearest level it has.
    Taken,
    /// The model has effort levels, but Kaeso can't write one for it yet: a step of a route refuses
    /// it for a later model that takes one ([`refuse_effort`]).
    Unwritten,
    /// The model lists no levels, so it answers without one.
    LeftOut,
}

pub fn effort_at(eff: &Effective, ingress: DialectId) -> EffortAt {
    if eff.fields.reasoning != Some(true) {
        return EffortAt::LeftOut;
    }
    if !effort_levels(eff, ingress).is_empty() {
        return EffortAt::Taken;
    }
    if eff.fields.efforts.as_ref().is_some_and(|e| !e.is_empty()) {
        EffortAt::Unwritten
    } else {
        EffortAt::LeftOut
    }
}

/// Refuses an effort that is [`EffortAt::Unwritten`] at this model, for a step of a route from which
/// a request reaches a model that takes it ([`super::route::effort_taken_later`]). The effort changes
/// the answer, so such a route falls back; elsewhere [`prepare`] leaves the effort out.
///
/// # Errors
///
/// When the request asks for such an effort, one other than `none` and Codex's persistent mode, which
/// every model answers without.
pub fn refuse_effort(
    req: &mut Request,
    ingress: DialectId,
    eff: &Effective,
) -> Result<(), Unsupported> {
    let (Request::Generate(g) | Request::CountTokens(g)) = req else {
        return Ok(());
    };
    if effort_at(eff, ingress) != EffortAt::Unwritten {
        return Ok(());
    }
    apply_effort_changes(g);
    match g.reasoning.as_ref().and_then(|r| r.effort.as_ref()) {
        None | Some(ReasoningEffort::None) => Ok(()),
        Some(effort) if persistent_mode(effort, ingress, eff) => Ok(()),
        Some(effort) => Err(refuse(
            "effort",
            Some(reasoning_param(g, ingress, "effort")),
            format!(
                "Kaeso can't ask `{}` for the effort `{}` through {} yet.",
                eff.model_id,
                effort.as_wire(),
                eff.dialect.display_name()
            ),
        )),
    }
}

pub fn cannot_estimate(eff: &Effective) -> Unsupported {
    refuse(
        "token counting",
        Some("model"),
        format!(
            "The model `{}` cannot count tokens, and Kaeso can't estimate audio or video.",
            eff.model_id
        ),
    )
}

/// Fits `req` to a model and says how it is sent.
///
/// # Errors
///
/// When the model can't do what the request asks for.
pub fn prepare(
    req: &mut Request,
    ingress: DialectId,
    eff: &Effective,
) -> Result<Plan, Unsupported> {
    match req {
        Request::Generate(g) => in_place(g, |g| fit_generation(g, ingress, eff)),
        Request::CountTokens(g) => in_place(g, |g| fit_count(g, ingress, eff)),
        other => plan_other(other, ingress, eff),
    }
}

/// [`prepare`] for a request others hold too, as [`fit_shared`] does it.
///
/// # Errors
///
/// As [`prepare`].
pub fn prepare_shared(
    req: &mut Arc<Request>,
    ingress: DialectId,
    eff: &Effective,
) -> Result<Plan, Unsupported> {
    let counts = matches!(**req, Request::CountTokens(_));
    let fitted = fit_shared(req, |g| {
        if counts {
            fit_count(g, ingress, eff)
        } else {
            fit_generation(g, ingress, eff)
        }
    });
    fitted.unwrap_or_else(|| plan_other(req, ingress, eff))
}

fn effort_of_the_conversation(g: &mut Sent<'_>, eff: &Effective) {
    if eff.provider.custom().is_none() && changes_to_persistent_effort(g) {
        settle_persistent_effort(g.to_mut());
    }
    if !reads_effort_changes(eff) && changes_effort(g) {
        apply_effort_changes(g.to_mut());
    }
}

struct Claude {
    adaptive_thinking: Option<bool>,
    thinking_binding: Option<bool>,
}

impl Claude {
    fn of(eff: &Effective) -> Claude {
        let speaks_it = eff
            .provider
            .dialects()
            .contains(&DialectId::AnthropicMessages);
        Claude {
            adaptive_thinking: eff.fields.adaptive_thinking.filter(|_| speaks_it),
            thinking_binding: eff.fields.thinking_binding.filter(|_| speaks_it),
        }
    }
}

fn takes_xhigh(eff: &Effective) -> bool {
    eff.fields.efforts.iter().flatten().any(|e| e == "xhigh")
}

fn fit_generation(
    g: &mut Sent<'_>,
    ingress: DialectId,
    eff: &Effective,
) -> Result<Plan, Unsupported> {
    effort_of_the_conversation(g, eff);
    refuse_decision_only(eff)?;
    let Claude {
        adaptive_thinking,
        thinking_binding,
    } = Claude::of(eff);
    let mut adapted = adaptive_to_budget(g, ingress, eff);
    adapted.extend(budget_to_adaptive(g, ingress, eff));
    let mut left_out = leave_out_reasoning(g, ingress, eff);
    left_out.extend(leave_out_sampling(g, ingress, eff));
    adapted.extend(nearest_effort(g, ingress, eff));
    adapted.extend(lowest_effort_for_off(g, ingress, eff));
    adapted.extend(fit_end_user(g, ingress, eff));
    adapted.extend(fit_output_limit(g, ingress, eff));
    adapted.extend(schema_by_instruction(g, ingress, eff));
    check_generation(g, ingress, eff)?;
    let dialect = eff.dialect;
    if dialect == DialectId::AnthropicMessages
        && g.sampling.max_output_tokens.is_none()
        && let Some(limit) = eff.fields.output_limit
    {
        g.to_mut().sampling.max_output_tokens = Some(u32::try_from(limit).unwrap_or(u32::MAX));
    }
    Ok(Plan {
        dialect,
        adaptive_thinking,
        thinking_binding,
        reasoning: eff.fields.reasoning,
        xhigh_effort: takes_xhigh(eff),
        left_out,
        adapted,
        estimates_count: false,
    })
}

fn fit_count(g: &mut Sent<'_>, ingress: DialectId, eff: &Effective) -> Result<Plan, Unsupported> {
    effort_of_the_conversation(g, eff);
    refuse_decision_only(eff)?;
    refuse_transcriber(eff, None)?;
    let counts = eff.provider.count_tokens_for(eff.dialect);
    let Claude {
        adaptive_thinking,
        thinking_binding,
    } = Claude::of(eff);
    let mut adapted = adaptive_to_budget(g, ingress, eff);
    adapted.extend(budget_to_adaptive(g, ingress, eff));
    let left_out = leave_out_reasoning(g, ingress, eff);
    adapted.extend(nearest_effort(g, ingress, eff));
    adapted.extend(lowest_effort_for_off(g, ingress, eff));
    adapted.extend(fit_end_user(g, ingress, eff));
    check_generation(g, ingress, eff)?;
    let estimates_count = counts.is_none();
    if estimates_count {
        if !crate::estimate::estimable(g) {
            return Err(cannot_estimate(eff));
        }
        adapted.push(COUNT_ESTIMATED.to_owned());
    }
    Ok(Plan {
        dialect: counts.unwrap_or(eff.dialect),
        adaptive_thinking,
        thinking_binding,
        reasoning: eff.fields.reasoning,
        xhigh_effort: takes_xhigh(eff),
        left_out,
        adapted,
        estimates_count,
    })
}

fn plan_other(req: &Request, ingress: DialectId, eff: &Effective) -> Result<Plan, Unsupported> {
    let name = eff.model_id.as_str();
    match req {
        Request::Embed(_) => {
            refuse_decision_only(eff)?;
            refuse_reranker(eff)?;
            if !eff.is_embeddings() {
                return Err(refuse(
                    "embeddings",
                    Some("model"),
                    format!(
                        "The model `{name}` is a generation model; it cannot create embeddings."
                    ),
                ));
            }
            if !eff.provider.dialects().contains(&eff.dialect) {
                return Err(refuse(
                    "embeddings",
                    Some("model"),
                    format!(
                        "Kaeso calls no embeddings models on {}, so `{name}` can't create embeddings.",
                        eff.provider.name()
                    ),
                ));
            }
            Ok(Plan {
                dialect: eff.dialect,
                adaptive_thinking: None,
                thinking_binding: None,
                reasoning: None,
                xhigh_effort: false,
                left_out: Vec::new(),
                adapted: Vec::new(),
                estimates_count: false,
            })
        }
        Request::Image(r) => {
            let Some(images) = eff.provider.images(name) else {
                return Err(refuse(
                    "images",
                    Some("model"),
                    no_media_api(
                        eff,
                        "Images API",
                        format!(
                            "{} offers no image API Kaeso can call, so `{name}` can't make images.",
                            eff.provider.name()
                        ),
                    ),
                ));
            };
            let produces = eff
                .fields
                .output_modalities
                .as_ref()
                .is_none_or(|o| o.iter().any(|x| x == "image"));
            if !produces {
                return Err(refuse(
                    "image output",
                    Some("model"),
                    format!("The model `{name}` does not produce images."),
                ));
            }
            let accepts = eff
                .fields
                .input_modalities
                .as_ref()
                .is_none_or(|i| i.iter().any(|x| x == "image"));
            if r.required_capabilities().images && !accepts {
                return Err(refuse(
                    "image input",
                    Some("image"),
                    format!("The model `{name}` does not accept images."),
                ));
            }
            Ok(Plan {
                dialect: images.dialect,
                adaptive_thinking: None,
                thinking_binding: None,
                reasoning: None,
                xhigh_effort: false,
                left_out: Vec::new(),
                adapted: Vec::new(),
                estimates_count: false,
            })
        }
        Request::Speech(r) => {
            let Some(speech) = eff.provider.speech(name) else {
                return Err(refuse(
                    "speech",
                    Some("model"),
                    no_media_api(
                        eff,
                        "Speech API",
                        format!(
                            "{} offers no speech API Kaeso can call, so `{name}` can't speak.",
                            eff.provider.name()
                        ),
                    ),
                ));
            };
            if !produces(eff, "audio") {
                return Err(refuse(
                    "audio output",
                    Some("model"),
                    format!("The model `{name}` does not produce audio."),
                ));
            }
            if r.required_capabilities().audio_input && !eff.accepts("audio") {
                return Err(refuse(
                    "audio input",
                    Some("audio"),
                    format!("The model `{name}` does not accept audio."),
                ));
            }
            Ok(media_plan(speech.dialect))
        }
        Request::Transcription(_) => {
            let Some(transcriptions) = eff.provider.transcriptions(name) else {
                return Err(refuse(
                    "transcription",
                    Some("model"),
                    no_media_api(
                        eff,
                        "Transcriptions API",
                        format!(
                            "{} offers no transcription API Kaeso can call, so `{name}` can't transcribe.",
                            eff.provider.name()
                        ),
                    ),
                ));
            };
            if !eff.accepts("audio") {
                return Err(refuse(
                    "audio input",
                    Some("file"),
                    format!("The model `{name}` does not accept audio."),
                ));
            }
            if !produces(eff, "text") {
                return Err(refuse(
                    "text output",
                    Some("model"),
                    format!("The model `{name}` does not produce text."),
                ));
            }
            Ok(media_plan(transcriptions.dialect))
        }
        Request::Video(r) => {
            let Some(videos) = eff.provider.videos(name) else {
                let message = if eff.provider.has_videos() {
                    format!("The model `{name}` does not make videos.")
                } else {
                    no_media_api(
                        eff,
                        "Videos API",
                        format!(
                            "{} offers no video API Kaeso can call, so `{name}` can't make videos.",
                            eff.provider.name()
                        ),
                    )
                };
                return Err(refuse("videos", Some("model"), message));
            };
            if !produces(eff, "video") {
                return Err(refuse(
                    "video output",
                    Some("model"),
                    format!("The model `{name}` does not make videos."),
                ));
            }
            if r.required_capabilities().images && !eff.accepts("image") {
                return Err(refuse(
                    "image input",
                    Some("input_reference"),
                    format!("The model `{name}` does not accept images."),
                ));
            }
            Ok(media_plan(videos.dialect))
        }
        Request::Rerank(_) => {
            refuse_decision_only(eff)?;
            if !eff.is_rerank() {
                let kind = if eff.is_embeddings() {
                    "an embeddings model"
                } else {
                    "a generation model"
                };
                return Err(refuse(
                    "rerank",
                    Some("model"),
                    format!("The model `{name}` is {kind}; it cannot rerank documents."),
                ));
            }
            let Some(rerank) = eff.provider.rerank().filter(|r| r.dialect == eff.dialect) else {
                return Err(refuse(
                    "rerank",
                    Some("model"),
                    format!(
                        "Kaeso calls no rerank models on {}, so `{name}` can't rerank documents.",
                        eff.provider.name()
                    ),
                ));
            };
            Ok(media_plan(rerank.dialect))
        }
        Request::Decide(d) => {
            let Some(decisions) = eff.provider.decisions(name) else {
                let message = if eff.provider.has_decisions() && !eff.decides() {
                    generation_only(name)
                } else {
                    no_media_api(
                        eff,
                        "Decisions API",
                        format!(
                            "{} offers no decisions API Kaeso can call, so `{name}` can't make decisions.",
                            eff.provider.name()
                        ),
                    )
                };
                return Err(refuse("decisions", Some("model"), message));
            };
            check_decision(d, ingress, eff)?;
            Ok(media_plan(decisions.dialect))
        }
        _ => Err(refuse(
            "endpoint",
            None,
            format!("The model `{name}` cannot serve this endpoint."),
        )),
    }
}

fn generation_only(name: &str) -> String {
    format!("The model `{name}` is a generation model; it can't answer decision questions.")
}

// The app's own name for what a decision request is about.
fn decision_input_param(ingress: DialectId) -> &'static str {
    match ingress {
        DialectId::SystemOne => "state",
        _ => "input",
    }
}

fn check_decision(
    d: &kaeso_kpp::DecideRequest,
    ingress: DialectId,
    eff: &Effective,
) -> Result<(), Unsupported> {
    use kaeso_kpp::{Block, DecisionInput, Instructions, QuestionKind};
    let name = eff.model_id.as_str();
    let Some(fields) = eff.fields.decisions.as_ref() else {
        return Err(refuse("decisions", Some("model"), generation_only(name)));
    };
    let input = Some(decision_input_param(ingress));
    let caps = d.required_capabilities();
    for (needed, modality, words) in [
        (caps.images, "image", "images"),
        (caps.pdf, "pdf", "PDF documents"),
        (caps.audio_input, "audio", "audio"),
        (caps.video_input, "video", "video"),
    ] {
        if needed && !eff.accepts(modality) {
            return Err(refuse(
                "decision input",
                input,
                format!("The model `{name}` does not accept {words}."),
            ));
        }
    }
    if let Some(q) = d.questions.iter().find(|q| !fields.answers(q.type_name())) {
        return Err(refuse(
            "question type",
            Some("questions"),
            format!(
                "The model `{name}` does not answer {} questions.",
                q.type_name()
            ),
        ));
    }
    let over = |limit: Option<u32>, n: usize| limit.is_some_and(|l| n > l as usize);
    if over(fields.max_questions, d.questions.len()) {
        return Err(refuse(
            "questions",
            Some("questions"),
            format!(
                "The model `{name}` answers at most {} questions per request.",
                fields.max_questions.unwrap_or_default()
            ),
        ));
    }
    for q in &d.questions {
        let (count, limit, words) = match &q.kind {
            QuestionKind::Choice(c) => (c.options.len(), fields.max_options, "options per choice"),
            QuestionKind::Score(s) => (s.levels.len(), fields.max_levels, "levels per score"),
            _ => continue,
        };
        if over(limit, count) {
            return Err(refuse(
                "questions",
                Some("questions"),
                format!(
                    "The model `{name}` takes at most {} {words} question.",
                    limit.unwrap_or_default()
                ),
            ));
        }
    }
    let is_image = |b: &&Block| matches!(b, Block::Image(_));
    let mut images = d.assets.len();
    if let DecisionInput::Messages(messages) = &d.input {
        images += messages
            .iter()
            .flat_map(|m| &m.blocks)
            .filter(is_image)
            .count();
    }
    for q in &d.questions {
        if let Some(Instructions::Blocks(blocks)) = &q.instructions {
            images += blocks.iter().filter(is_image).count();
        }
    }
    if over(fields.max_images, images) {
        return Err(refuse(
            "images",
            input,
            format!(
                "The model `{name}` takes at most {} images per request.",
                fields.max_images.unwrap_or_default()
            ),
        ));
    }
    Ok(())
}

// A decision-only model answers typed questions and generates nothing, so chat, token counts
// and embeddings are refused before its provider is asked.
fn refuse_decision_only(eff: &Effective) -> Result<(), Unsupported> {
    if !eff.decides_only() {
        return Ok(());
    }
    Err(refuse(
        "decisions",
        Some("model"),
        format!(
            "The model `{}` is a decision model; send it to `/v1/decisions` or `/v1/systemone`.",
            eff.model_id
        ),
    ))
}

// Providers answer a generation for a transcription model with a 404, apart from those serving one
// in a format that carries audio: Gemini at `generateContent`, QwenCloud and Mistral at chat.
fn refuse_transcriber(
    eff: &Effective,
    generation: Option<&GenerateRequest>,
) -> Result<(), Unsupported> {
    if !eff.transcribes_only {
        return Ok(());
    }
    let hears = matches!(eff.dialect, DialectId::OpenAiChat | DialectId::Gemini);
    if hears && generation.is_some_and(may_hold_audio) {
        return Ok(());
    }
    let name = eff.model_id.as_str();
    let message = match (eff.provider.transcriptions(name), generation) {
        (Some(t), Some(_)) if hears && t.dialect == eff.dialect => {
            format!("The model `{name}` only transcribes; send it audio.")
        }
        (None, Some(_)) => format!("The model `{name}` only transcribes; send it audio."),
        (Some(_), _) => format!(
            "The model `{name}` is a transcription model; send it to `/v1/audio/transcriptions`."
        ),
        (None, None) => format!("The model `{name}` cannot count tokens."),
    };
    Err(refuse("generation", Some("model"), message))
}

// A user's part the decoder doesn't know, such as QwenCloud's `input_audio` without `format`, may
// be audio; the provider judges it.
fn may_hold_audio(g: &GenerateRequest) -> bool {
    g.required_capabilities().audio_input
        || g.messages
            .iter()
            .filter(|m| m.role == kaeso_kpp::Role::User)
            .flat_map(|m| &m.blocks)
            .any(|b| matches!(b, kaeso_kpp::Block::Unknown(_)))
}

fn refuse_reranker(eff: &Effective) -> Result<(), Unsupported> {
    if !eff.is_rerank() {
        return Ok(());
    }
    Err(refuse(
        "rerank",
        Some("model"),
        format!(
            "The model `{}` is a rerank model; send it to `/v1/rerank`.",
            eff.model_id
        ),
    ))
}

fn produces(eff: &Effective, modality: &str) -> bool {
    eff.fields
        .output_modalities
        .as_ref()
        .is_none_or(|o| o.iter().any(|x| x == modality))
}

fn media_plan(dialect: DialectId) -> Plan {
    Plan {
        dialect,
        adaptive_thinking: None,
        thinking_binding: None,
        reasoning: None,
        xhigh_effort: false,
        left_out: Vec::new(),
        adapted: Vec::new(),
        estimates_count: false,
    }
}

// Claude Code and Codex send an effort, and Claude Code adaptive thinking, to every model with
// no switch per model; refusing them would make every model without effort levels unusable.
fn leave_out_reasoning(g: &mut Sent<'_>, ingress: DialectId, eff: &Effective) -> Vec<String> {
    let mut left_out = Vec::new();
    let Some(asked) = g.reasoning.as_ref() else {
        return left_out;
    };
    let reasons = eff.fields.reasoning == Some(true);
    let effort_gone = asked.effort.as_ref().is_some_and(|e| {
        *e != ReasoningEffort::None
            && (!reasons
                || persistent_mode(e, ingress, eff)
                || effort_levels(eff, ingress).is_empty())
    });
    let mode_gone = !reasons && asked.mode == Some(ReasoningMode::Adaptive);
    if !effort_gone && !mode_gone {
        return left_out;
    }
    let effort_field = reasoning_param(g, ingress, "effort");
    let reasoning_field = reasoning_param(g, ingress, "reasoning");
    let g = g.to_mut();
    let Some(r) = g.reasoning.as_mut() else {
        return left_out;
    };
    if effort_gone {
        r.effort = None;
        left_out.push(effort_field.to_owned());
    }
    if mode_gone {
        r.mode = None;
        r.extras.fields.shift_remove("display");
        left_out.push(reasoning_field.to_owned());
    }
    let nothing_left = r.mode.is_none()
        && r.effort.is_none()
        && r.budget_tokens.is_none()
        && r.summary.is_none()
        && !r.include_encrypted
        && !r.exclude
        && r.extras.fields.is_empty();
    if nothing_left {
        g.reasoning = None;
    }
    if effort_gone {
        left_out.extend(message_efforts(g, None, None));
    }
    left_out
}

const OUTPUT_CONFIG: &str = "output_config";

// Claude Code repeats the request's effort in `output_config` on its mid-conversation system
// messages; what the request's effort becomes, theirs becomes too, or they would be refused
// as a setting other formats can't carry.
fn message_efforts(g: &mut GenerateRequest, from: Option<&str>, to: Option<&str>) -> Vec<String> {
    let mut named = Vec::new();
    for (i, m) in g.messages.iter_mut().enumerate() {
        if m.role != kaeso_kpp::Role::System || !m.extras.is_from(DialectId::AnthropicMessages) {
            continue;
        }
        let Some(raw) = m.extras.fields.get(OUTPUT_CONFIG) else {
            continue;
        };
        let Ok(serde_json::Value::Object(mut config)) = raw.to_value() else {
            continue;
        };
        let Some(serde_json::Value::String(effort)) = config.get("effort") else {
            continue;
        };
        if from.is_some_and(|f| f != effort) {
            continue;
        }
        match to {
            Some(level) => {
                config.insert("effort".to_owned(), level.into());
            }
            None => {
                config.remove("effort");
            }
        }
        let Ok(written) = kaeso_kpp::RawJson::from_serialize(&config) else {
            continue;
        };
        if config.is_empty() {
            m.extras.fields.shift_remove(OUTPUT_CONFIG);
        } else {
            m.extras.fields.insert(OUTPUT_CONFIG.to_owned(), written);
        }
        named.push(format!("messages[{i}].{OUTPUT_CONFIG}.effort"));
    }
    named
}

fn rank(level: &str) -> usize {
    EFFORT_ORDER
        .iter()
        .position(|o| *o == level)
        .unwrap_or(usize::MAX)
}

// Claude Code and Codex send one effort to every model; a model that lists levels but not that
// one gets the nearest level it lists, the lower one on a tie, never `none`. A model that lists
// only `none` and `default` reasons at its provider's default level, nearer to any effort than
// thinking off.
fn nearest_effort(g: &mut Sent<'_>, ingress: DialectId, eff: &Effective) -> Vec<String> {
    let Some(effort) = g.reasoning.as_ref().and_then(|r| r.effort.as_ref()) else {
        return Vec::new();
    };
    let wire = effort.as_wire().to_owned();
    let levels = effort_levels(eff, ingress);
    if *effort == ReasoningEffort::None
        || rank(&wire) == usize::MAX
        || levels.is_empty()
        || levels.contains(&wire)
    {
        return Vec::new();
    }
    let distance = |l: &String| rank(l).abs_diff(rank(&wire));
    let best = levels
        .iter()
        .filter(|l| rank(l) != usize::MAX)
        .map(distance)
        .min();
    let mut nearest: Vec<&String> = levels
        .iter()
        .filter(|l| rank(l) != usize::MAX && Some(distance(l)) == best)
        .collect();
    nearest.sort_by_key(|l| rank(l));
    let default = levels.iter().find(|l| l.as_str() == super::DEFAULT_EFFORT);
    let Some(level) = nearest
        .iter()
        .find(|l| l.as_str() != "none")
        .copied()
        .or(default)
        .or(nearest.first().copied())
    else {
        return Vec::new();
    };
    let field = reasoning_param(g, ingress, "effort").to_owned();
    let g = g.to_mut();
    if let Some(r) = g.reasoning.as_mut() {
        r.effort = Some(ReasoningEffort::from_wire(level));
    }
    message_efforts(g, Some(&wire), Some(level));
    vec![field]
}

// Claude Code sends adaptive thinking to every model; a Claude model without it takes
// `enabled` thinking with a budget, which the effort sets as it does for requests from other
// formats ([reasoning_map]).
fn adaptive_to_budget(g: &mut Sent<'_>, ingress: DialectId, eff: &Effective) -> Vec<String> {
    let asked = g.reasoning.as_ref().and_then(|r| r.mode.as_ref());
    if eff.dialect != DialectId::AnthropicMessages
        || eff.fields.adaptive_thinking != Some(false)
        || eff.fields.reasoning != Some(true)
        || asked != Some(&ReasoningMode::Adaptive)
    {
        return Vec::new();
    }
    let field = reasoning_param(g, ingress, "reasoning");
    let Some(r) = g.to_mut().reasoning.as_mut() else {
        return Vec::new();
    };
    let budget = match r.effort.as_ref() {
        None => reasoning_map::budget_for_effort(&ReasoningEffort::Medium),
        Some(effort) => reasoning_map::budget_for_effort(effort),
    };
    match budget {
        Some(budget) => {
            r.mode = Some(ReasoningMode::Enabled);
            r.budget_tokens = Some(budget);
        }
        None => {
            r.mode = Some(ReasoningMode::Disabled);
        }
    }
    r.extras.fields.shift_remove("display");
    vec![field.to_owned()]
}

// Claude Opus 4.7 and later refuse `enabled` thinking, so a budget, such as a Gemini app's
// `thinkingBudget` or an older Anthropic app's `budget_tokens`, would fail on every current
// Claude model; it becomes adaptive thinking with the effort the budget stands for. Anthropic
// took budgets away in the same models as sampling settings, which the catalogue marks as
// taking only the default temperature; Claude 4.6 still takes budgets.
fn budget_to_adaptive(g: &mut Sent<'_>, ingress: DialectId, eff: &Effective) -> Vec<String> {
    let Some(asked) = g.reasoning.as_ref() else {
        return Vec::new();
    };
    let refuses_budgets = eff.dialect == DialectId::AnthropicMessages
        && is_claude(eff)
        && eff.fields.reasoning == Some(true)
        && eff.fields.temperature == Some(false)
        && eff.fields.adaptive_thinking != Some(false);
    if !refuses_budgets
        || asked.budget_tokens.is_none()
        || !matches!(asked.mode, Some(ReasoningMode::Enabled) | None)
    {
        return Vec::new();
    }
    let field = reasoning_param(g, ingress, "reasoning");
    let Some(r) = g.to_mut().reasoning.as_mut() else {
        return Vec::new();
    };
    let Some(budget) = r.budget_tokens.take() else {
        return Vec::new();
    };
    match r.effort {
        Some(ReasoningEffort::None) => r.mode = Some(ReasoningMode::Disabled),
        Some(_) => r.mode = Some(ReasoningMode::Adaptive),
        None => {
            r.mode = Some(ReasoningMode::Adaptive);
            r.effort = Some(reasoning_map::effort_for_budget(budget));
        }
    }
    vec![field.to_owned()]
}

// Apps send a temperature and `top_p` with no switch per model; Claude 5 models take only their
// defaults, so the model answers at its defaults instead of refusing every such app.
fn leave_out_sampling(g: &mut Sent<'_>, ingress: DialectId, eff: &Effective) -> Vec<String> {
    if eff.fields.temperature != Some(false) || kpp_turns_thinking_on(g, ingress, eff) {
        return Vec::new();
    }
    let claude = is_claude(eff);
    let mut left_out = Vec::new();
    let temperature = g.sampling.temperature;
    if temperature.is_some_and(|t| (t - 1.0).abs() > f64::EPSILON) {
        g.to_mut().sampling.temperature = None;
        left_out.push(app_param(ingress, "temperature").to_owned());
    }
    if claude && g.sampling.top_p.is_some() {
        g.to_mut().sampling.top_p = None;
        left_out.push(app_param(ingress, "top_p").to_owned());
    }
    if claude && g.sampling.top_k.is_some() {
        g.to_mut().sampling.top_k = None;
        left_out.push(app_param(ingress, "top_k").to_owned());
    }
    left_out
}

// Claude models that take only their default temperature also refuse `top_p` and `top_k`.
// Other models the catalogue marks that way, such as Gemini 4 on some platforms, take them.
fn is_claude(eff: &Effective) -> bool {
    matches!(
        eff.dialect,
        DialectId::AnthropicMessages | DialectId::BedrockConverse
    ) && eff.model_id.contains("claude")
}

const EFFORT_ORDER: [&str; 7] = ["none", "minimal", "low", "medium", "high", "xhigh", "max"];

// A model that always reasons, such as GPT-OSS, refuses `none` when its effort levels don't list
// it; its lowest level is the least it thinks, so that stands in for thinking off (#643).
fn lowest_effort_for_off(g: &mut Sent<'_>, ingress: DialectId, eff: &Effective) -> Vec<String> {
    let Some(r) = g.reasoning.as_ref() else {
        return Vec::new();
    };
    let effort_off = r.effort == Some(ReasoningEffort::None);
    let mode_off = r.effort.is_none() && r.mode == Some(ReasoningMode::Disabled);
    if eff.dialect == DialectId::AnthropicMessages
        || eff.fields.reasoning != Some(true)
        || !(effort_off || mode_off)
    {
        return Vec::new();
    }
    let levels = effort_levels(eff, ingress);
    if levels.iter().any(|l| l == "none") {
        return Vec::new();
    }
    let Some(lowest) = levels.iter().min_by_key(|l| {
        EFFORT_ORDER
            .iter()
            .position(|o| o == l)
            .unwrap_or(usize::MAX)
    }) else {
        return Vec::new();
    };
    let said = if effort_off { "effort" } else { "reasoning" };
    let field = reasoning_param(g, ingress, said).to_owned();
    if let Some(r) = g.to_mut().reasoning.as_mut() {
        r.effort = Some(ReasoningEffort::from_wire(lowest));
        if mode_off {
            r.mode = None;
        }
    }
    vec![field]
}

// Anthropic's `metadata.user_id` may be longer than a provider takes, such as Claude Code's
// 150 characters; OpenAI's spec asks for a hash of the user's id there anyway.
fn fit_end_user(g: &mut Sent<'_>, ingress: DialectId, eff: &Effective) -> Vec<String> {
    let Some(limit) = eff.provider.end_user_limit() else {
        return Vec::new();
    };
    match g.user.as_ref() {
        Some(user) if ingress == DialectId::AnthropicMessages && user.chars().count() > limit => {
            let hash = Sha256::digest(user.as_bytes())
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
            g.to_mut().user = Some(hash);
            vec![app_param(ingress, "user").to_owned()]
        }
        _ => Vec::new(),
    }
}

// An app in another format can't know the model's output limit, and Claude Code asks every
// model it doesn't know for 32,000 tokens; Cohere and Anthropic refuse more than their maximum.
fn fit_output_limit(g: &mut Sent<'_>, ingress: DialectId, eff: &Effective) -> Vec<String> {
    let limit = eff.fields.output_limit.and_then(|l| u32::try_from(l).ok());
    match (g.sampling.max_output_tokens, limit) {
        (Some(asked), Some(limit)) if ingress != eff.dialect && asked > limit => {
            g.to_mut().sampling.max_output_tokens = Some(limit);
            vec![output_param(g, ingress).to_owned()]
        }
        _ => Vec::new(),
    }
}

// The least `max_output_tokens` OpenAI Responses takes, as the codec's check refuses less.
const RESPONSES_MIN_OUTPUT: u32 = 16;

pub struct ResponsesFit {
    pub cap: Option<OutputCap>,
    pub adapted: Vec<String>,
    pub left_out: Vec<String>,
}

// OpenAI Responses has no `stop` and no `seed` and refuses an output limit under 16 tokens,
// while apps in other formats send all three. Kaeso ends the reply itself at the first stop
// sequence or at the app's limit, as it does for a ChatGPT plan, and leaves out `seed`, which
// OpenAI only ever honoured on a best-effort basis.
// A model without structured output can't enforce a schema, but where its provider has a JSON
// mode (DeepSeek's: https://api-docs.deepseek.com/guides/json_mode) the reply is at least one
// JSON object, and the schema is followed as instructed. No reply is checked against it.
fn schema_by_instruction(g: &mut Sent<'_>, ingress: DialectId, eff: &Effective) -> Option<String> {
    let OutputSpec::JsonSchema(spec) = &g.output else {
        return None;
    };
    if eff.fields.structured_output != Some(false)
        || eff.dialect != DialectId::OpenAiChat
        || !eff.provider.chat().request.json_mode
    {
        return None;
    }
    let schema = kaeso_codecs::cross::output_json_schema(g)?;
    // JSON mode answers with an object, so only a schema whose root is one can be followed.
    let root = schema.to_value().ok()?;
    let mut left = OBJECT_CHECK_NODES;
    if !is_object_schema(&root, &root, &mut left) {
        return None;
    }
    let purpose = spec
        .description
        .as_deref()
        .map(|d| format!(" It is for: {d}"))
        .unwrap_or_default();
    let sentence = format!(
        "Answer with one JSON object that matches this JSON schema, and nothing else: {}{purpose}",
        schema.get()
    );
    let field = format_field(g, ingress);
    let g = g.to_mut();
    g.output = OutputSpec::JsonObject;
    g.system.push(Block::text(sentence));
    Some(field.to_owned())
}

// A local `$ref` and every branch of an `anyOf` or `oneOf` count by what they describe. Shared
// definitions could make the walk exponential, so it stops, refusing, after a fixed number of nodes.
const OBJECT_CHECK_NODES: u16 = 256;

fn is_object_schema(schema: &serde_json::Value, root: &serde_json::Value, left: &mut u16) -> bool {
    use serde_json::Value;
    let Some(rest) = left.checked_sub(1) else {
        return false;
    };
    *left = rest;
    if let Some(target) = schema.get("$ref").and_then(Value::as_str) {
        return target
            .strip_prefix('#')
            .and_then(|pointer| root.pointer(pointer))
            .is_some_and(|s| is_object_schema(s, root, left));
    }
    for key in ["anyOf", "oneOf"] {
        if let Some(Value::Array(branches)) = schema.get(key) {
            return !branches.is_empty()
                && branches.iter().all(|b| is_object_schema(b, root, left));
        }
    }
    match schema.get("type") {
        Some(Value::String(t)) => t == "object",
        Some(Value::Array(types)) => types.iter().any(|t| t == "object"),
        None => schema.get("properties").is_some(),
        Some(_) => false,
    }
}

fn format_field(g: &GenerateRequest, ingress: DialectId) -> &'static str {
    match g.extras.form_str(DialectId::Gemini, "schema") {
        Some("responseSchema") if ingress == DialectId::Gemini => "generationConfig.responseSchema",
        _ => app_param(ingress, "format"),
    }
}

pub fn fit_responses(
    g: &mut Sent<'_>,
    ingress: DialectId,
    eff: &Effective,
    cap: Option<OutputCap>,
) -> ResponsesFit {
    let mut fit = ResponsesFit {
        cap,
        adapted: Vec::new(),
        left_out: Vec::new(),
    };
    if g.sampling.seed.is_some() {
        g.to_mut().sampling.seed = None;
        fit.left_out.push(app_param(ingress, "seed").to_owned());
    }
    if ingress != DialectId::OpenAiResponses
        && let Some(asked) = g
            .sampling
            .max_output_tokens
            .filter(|m| *m < RESPONSES_MIN_OUTPUT)
    {
        g.to_mut().sampling.max_output_tokens = Some(RESPONSES_MIN_OUTPUT);
        let cap = OutputCap::new(u64::from(asked));
        let visible_only = eff.provider.reasoning_beyond_output_limit()
            && !eff.provider.reasoning_within_output_limit(eff.sent_model());
        fit.cap = Some(if visible_only {
            cap.of_visible_output()
        } else {
            cap
        });
        fit.adapted.push(output_param(g, ingress).to_owned());
    }
    if !g.sampling.stop.is_empty() {
        let stop = std::mem::take(&mut g.to_mut().sampling.stop);
        fit.cap = Some(match fit.cap.take() {
            Some(cap) => cap.with_stop_sequences(stop),
            None => OutputCap::at_stop_sequences(stop),
        });
        fit.adapted.push(app_param(ingress, "stop").to_owned());
    }
    fit
}

/// What the request asks of a model, tools that its conversation brings along included.
pub(super) fn needs(g: &GenerateRequest) -> Capabilities {
    let mut caps = g.required_capabilities();
    caps.tools |= kaeso_codecs::openai_responses::offers_carried_tools(g);
    caps
}

pub fn output_param(g: &GenerateRequest, ingress: DialectId) -> &'static str {
    match ingress {
        DialectId::AnthropicMessages => "max_tokens",
        DialectId::OpenAiResponses => "max_output_tokens",
        DialectId::Gemini => "generationConfig.maxOutputTokens",
        _ if g.extras.form_str(DialectId::OpenAiChat, "max_tokens") == Some("max_tokens") => {
            "max_tokens"
        }
        _ => "max_completion_tokens",
    }
}

fn check_generation(
    g: &GenerateRequest,
    ingress: DialectId,
    eff: &Effective,
) -> Result<(), Unsupported> {
    let name = eff.model_id.as_str();
    refuse_reranker(eff)?;
    refuse_transcriber(eff, Some(g))?;
    if eff.is_embeddings() {
        return Err(refuse(
            "generation",
            Some("model"),
            format!("The model `{name}` is an embeddings model; it cannot generate text."),
        ));
    }
    let caps = needs(g);
    let produces = |m: &str| {
        eff.fields
            .output_modalities
            .as_ref()
            .is_none_or(|o| o.iter().any(|x| x == m))
    };
    // Chat Completions asks for audio as `["text", "audio"]`, its text being the transcript, which
    // a speech model writes without producing text of its own.
    let wants_text = g.output_modalities.is_empty()
        || (g.output_modalities.contains(&Modality::Text) && !caps.audio_output);
    if wants_text && !produces("text") {
        return Err(refuse(
            "text output",
            Some("model"),
            format!("The model `{name}` does not produce text."),
        ));
    }
    let modalities = Some(app_param(ingress, "modalities"));
    if caps.audio_output && !produces("audio") {
        return Err(refuse(
            "audio output",
            modalities,
            format!("The model `{name}` does not produce audio."),
        ));
    }
    if caps.image_output && !produces("image") {
        return Err(refuse(
            "image output",
            modalities,
            format!("The model `{name}` does not produce images."),
        ));
    }
    let messages = Some(app_param(ingress, "messages"));
    if caps.images && !eff.accepts("image") {
        return Err(refuse(
            "image input",
            messages,
            format!("The model `{name}` does not accept images."),
        ));
    }
    if caps.pdf && !eff.accepts("pdf") {
        return Err(refuse(
            "pdf input",
            messages,
            format!("The model `{name}` does not accept PDF documents."),
        ));
    }
    if caps.audio_input && !eff.accepts("audio") {
        return Err(refuse(
            "audio input",
            messages,
            format!("The model `{name}` does not accept audio."),
        ));
    }
    if caps.video_input && !eff.accepts("video") {
        return Err(refuse(
            "video input",
            messages,
            format!("The model `{name}` does not accept video."),
        ));
    }
    if caps.tools && eff.fields.tool_call == Some(false) {
        return Err(refuse(
            "tools",
            Some("tools"),
            format!("The model `{name}` does not support tool calling."),
        ));
    }
    if eff.fields.forced_tool_choice == Some(false)
        && let Some(words) = forced_choice(g.tool_choice.as_ref(), ingress)
    {
        return Err(refuse(
            "forced tool choice",
            Some("tool_choice"),
            format!(
                "The model `{name}` does not accept {words}; send `auto` and name the tool in the prompt."
            ),
        ));
    }
    if caps.json_schema && eff.fields.structured_output == Some(false) {
        return Err(refuse(
            "structured output",
            Some(format_field(g, ingress)),
            format!("The model `{name}` does not support structured output (a JSON schema)."),
        ));
    }
    if caps.reasoning && eff.fields.reasoning == Some(false) {
        return Err(refuse(
            "reasoning",
            Some(reasoning_param(g, ingress, "reasoning")),
            format!("The model `{name}` does not support reasoning."),
        ));
    }
    if let Some(effort) = g.reasoning.as_ref().and_then(|r| r.effort.as_ref()) {
        check_effort(g, effort, ingress, eff)?;
    } else if let Some(budget) = budget_sent_as_effort(g, eff) {
        check_budget(g, budget, ingress, eff)?;
    }
    Ok(())
}

fn budget_sent_as_effort(g: &GenerateRequest, eff: &Effective) -> Option<u32> {
    let r = g.reasoning.as_ref()?;
    let openai = matches!(
        eff.dialect,
        DialectId::OpenAiChat | DialectId::OpenAiResponses
    );
    (openai && r.mode != Some(ReasoningMode::Disabled))
        .then_some(r.budget_tokens)
        .flatten()
}

fn check_budget(
    g: &GenerateRequest,
    budget: u32,
    ingress: DialectId,
    eff: &Effective,
) -> Result<(), Unsupported> {
    let levels = effort_levels(eff, ingress);
    let effort = reasoning_map::effort_for_budget(budget);
    if levels.is_empty() || levels.iter().any(|l| l == effort.as_wire()) {
        return Ok(());
    }
    let bands = [
        ("low", 0),
        ("medium", reasoning_map::MEDIUM_FROM),
        ("high", reasoning_map::HIGH_FROM),
    ];
    let supported = |band: &&(&str, u32)| levels.iter().any(|l| l == band.0);
    let at = bands
        .iter()
        .position(|(level, _)| *level == effort.as_wire())
        .unwrap_or(0);
    let above = bands.iter().skip(at + 1).find(supported);
    let below = bands
        .iter()
        .take(at)
        .rposition(|band| supported(&band))
        .and_then(|i| bands.get(i + 1));
    let model = &eff.model_id;
    let effort = effort.as_wire();
    let message = match (above, below) {
        (Some((_, min)), _) => format!(
            "A `budget_tokens` of {budget} means `{effort}`; `{model}` needs at least {min}."
        ),
        (None, Some((_, max))) => format!(
            "A `budget_tokens` of {budget} means `{effort}`; `{model}` needs less than {max}."
        ),
        (None, None) => format!(
            "A `budget_tokens` of {budget} means `{effort}`; `{model}` needs `thinking` off."
        ),
    };
    Err(refuse(
        "effort",
        Some(reasoning_param(g, ingress, "budget")),
        message,
    ))
}

fn kpp_turns_thinking_on(g: &GenerateRequest, ingress: DialectId, eff: &Effective) -> bool {
    let Some(r) = &g.reasoning else {
        return false;
    };
    ingress != DialectId::AnthropicMessages
        && eff.dialect == DialectId::AnthropicMessages
        && (r
            .effort
            .as_ref()
            .is_some_and(|e| !matches!(e, ReasoningEffort::None | ReasoningEffort::Minimal))
            || matches!(
                r.mode,
                Some(ReasoningMode::Enabled | ReasoningMode::Adaptive)
            )
            || r.budget_tokens.is_some()
            || (r.summary.is_some() && r.effort.is_none() && eff.fields.reasoning == Some(true)))
}

/// The effort levels a request can ask the model for. Through Converse there are none, whatever the
/// catalogue lists: each model family takes its effort in a field of its own there, which Kaeso
/// doesn't write yet. The models that list levels think only when they are asked to, so they answer
/// without thinking. Claude's effort also governs how much it writes and how many tools it calls, with
/// or without thinking (<https://platform.claude.com/docs/en/build-with-claude/effort>): without one,
/// Claude Opus 4.5 and 4.6 and Claude Sonnet 4.6 answer at `high`, and a lower one saves nothing.
pub fn effort_levels(eff: &Effective, ingress: DialectId) -> Vec<String> {
    if eff.dialect == DialectId::BedrockConverse {
        return Vec::new();
    }
    let mut levels = eff.fields.efforts.clone().unwrap_or_default();
    if eff.dialect == DialectId::AnthropicMessages
        && eff.fields.adaptive_thinking == Some(false)
        && ingress != DialectId::AnthropicMessages
        && eff.fields.reasoning == Some(true)
    {
        for e in ["low", "medium", "high", "xhigh", "max"] {
            if !levels.iter().any(|l| l == e) {
                levels.push(e.to_owned());
            }
        }
    }
    levels
}

fn check_effort(
    g: &GenerateRequest,
    effort: &ReasoningEffort,
    ingress: DialectId,
    eff: &Effective,
) -> Result<(), Unsupported> {
    let name = eff.model_id.as_str();
    let wire = effort.as_wire();
    let levels = effort_levels(eff, ingress);
    if *effort == ReasoningEffort::None
        && (eff.dialect == DialectId::AnthropicMessages
            || levels.is_empty()
            || levels.iter().any(|l| l == "none"))
    {
        return Ok(());
    }
    if levels.iter().any(|l| l == wire) {
        return Ok(());
    }
    let message = format!(
        "The model `{name}` supports the effort levels {}; `{wire}` is not one of them.",
        levels
            .iter()
            .map(|l| format!("`{l}`"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    Err(refuse(
        "effort",
        Some(reasoning_param(g, ingress, "effort")),
        message,
    ))
}

pub fn model_info(id: &str, eff: &Effective) -> ModelInfo {
    let mut info = ModelInfo::new(id);
    info.display_name = Some(eff.display_name().to_owned());
    info.created_at = eff.fields.release_date.as_deref().and_then(release_seconds);
    info.owned_by = Some(eff.provider.id().to_owned());
    info.context_window = eff.fields.context_limit;
    info.max_output_tokens = eff.fields.output_limit;
    info.input_modalities
        .clone_from(&eff.fields.input_modalities);
    // A model that makes no content says what it makes instead, in OpenRouter's words, as its
    // list with `?output_modalities=all` writes them.
    let makes = if eff.is_embeddings() {
        Some("embeddings")
    } else if eff.is_rerank() {
        Some("rerank")
    } else if eff.decides_only() {
        Some("decisions")
    } else {
        None
    };
    info.output_modalities = match makes {
        Some(m) => Some(vec![m.to_owned()]),
        None => eff.fields.output_modalities.clone(),
    };
    let f = &eff.fields;
    let efforts = !effort_levels(eff, DialectId::OpenAiChat).is_empty();
    let features: Vec<ModelFeature> = [
        (f.tool_call, ModelFeature::Tools),
        (f.reasoning, ModelFeature::Reasoning),
        (
            f.reasoning.filter(|_| efforts),
            ModelFeature::ReasoningEffort,
        ),
        (f.structured_output, ModelFeature::StructuredOutput),
        (f.temperature, ModelFeature::Temperature),
    ]
    .into_iter()
    .filter_map(|(known, feature)| (known == Some(true)).then_some(feature))
    .collect();
    let told = [f.tool_call, f.reasoning, f.structured_output, f.temperature]
        .iter()
        .any(Option::is_some);
    info.features = told.then_some(features);
    // The base prices requests are costed at, in USD; long-prompt tiers and prices per image,
    // second or character are not listed.
    let usd = |p: Option<rust_decimal::Decimal>| p.map(|d| d.normalize().to_string());
    let mut prices = ModelPrices::default();
    prices.input = usd(f.input_price);
    prices.output = usd(f.output_price);
    prices.cache_read = usd(f.cache_read_price);
    prices.cache_write = usd(f.cache_write_price);
    prices.reasoning = usd(f.reasoning_price);
    info.prices = (!prices.is_empty()).then_some(prices);
    info
}

// KPMR gives a release date as `YYYY-MM` where the provider names only the month.
fn release_seconds(date: &str) -> Option<u64> {
    let day = time::macros::format_description!("[year]-[month]-[day]");
    let d = time::Date::parse(date, &day)
        .or_else(|_| time::Date::parse(&format!("{date}-01"), &day))
        .ok()?;
    u64::try_from(d.midnight().assume_utc().unix_timestamp()).ok()
}
