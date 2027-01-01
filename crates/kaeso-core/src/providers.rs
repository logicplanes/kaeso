use std::sync::Arc;

use kaeso_codecs::anthropic_messages::MessagesProfile;
use kaeso_codecs::gemini::GeminiProfile;
use kaeso_codecs::openai_chat::ChatProfile;
use kaeso_codecs::openai_embeddings::EmbeddingsProfile;
use kaeso_codecs::openai_responses::ResponsesProfile;
use kaeso_kpp::DialectId;
use serde::{Deserialize, Serialize};
use url::Url;

use crate::provider::{self, AccountSignIn, AuthStyle, Provider, ProviderId};
use crate::servers::ServerKind;

pub const GENERATION_DIALECTS: [DialectId; 3] = [
    DialectId::OpenAiChat,
    DialectId::OpenAiResponses,
    DialectId::AnthropicMessages,
];

pub const EMBEDDINGS_DIALECTS: [DialectId; 1] = [DialectId::OpenAiEmbeddings];

pub const COUNTING_DIALECTS: [DialectId; 2] =
    [DialectId::OpenAiResponses, DialectId::AnthropicMessages];

pub const MAX_ID_LEN: usize = 40;

pub const MAX_NAME_LEN: usize = 100;

pub const MAX_BASE_URL_LEN: usize = 2048;

pub const METRIC_LABEL: &str = "custom";

pub fn is_reserved(id: &str) -> bool {
    provider::provider(id).is_some() || crate::kpmr::embedded_provider_ids().iter().any(|p| p == id)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CustomAuth {
    Bearer,
    XApiKey,
    None,
}

impl CustomAuth {
    pub const ALL: [CustomAuth; 3] = [CustomAuth::Bearer, CustomAuth::XApiKey, CustomAuth::None];

    pub const fn as_str(self) -> &'static str {
        match self {
            CustomAuth::Bearer => "bearer",
            CustomAuth::XApiKey => "x_api_key",
            CustomAuth::None => "none",
        }
    }

    pub fn parse(s: &str) -> Option<CustomAuth> {
        CustomAuth::ALL.into_iter().find(|a| a.as_str() == s)
    }

    pub const fn style(self) -> Option<AuthStyle> {
        match self {
            CustomAuth::Bearer => Some(AuthStyle::Bearer),
            CustomAuth::XApiKey => Some(AuthStyle::XApiKey),
            CustomAuth::None => None,
        }
    }
}

/// One of OpenAI's media APIs a custom provider's server serves at its base URL.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
#[cfg_attr(
    feature = "openapi",
    schema(description = "One of OpenAI's media APIs a custom provider serves.")
)]
pub enum MediaApi {
    #[doc = "The Images API, `POST /v1/images/generations` and `/v1/images/edits`."]
    Images,
    #[doc = "Speech, `POST /v1/audio/speech`."]
    Speech,
    #[doc = "Transcriptions and translations, `POST /v1/audio/transcriptions` and `/v1/audio/translations`."]
    Transcriptions,
    #[doc = "The Videos API, `/v1/videos`."]
    Videos,
    #[doc = "Decisions, in System One's or OpenAI's format at the path its `decisions`\n\
        settings name."]
    Decisions,
}

impl MediaApi {
    pub const ALL: [MediaApi; 5] = [
        MediaApi::Images,
        MediaApi::Speech,
        MediaApi::Transcriptions,
        MediaApi::Videos,
        MediaApi::Decisions,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            MediaApi::Images => "images",
            MediaApi::Speech => "speech",
            MediaApi::Transcriptions => "transcriptions",
            MediaApi::Videos => "videos",
            MediaApi::Decisions => "decisions",
        }
    }

    pub fn parse(s: &str) -> Option<MediaApi> {
        MediaApi::ALL.into_iter().find(|m| m.as_str() == s)
    }
}

/// The format a custom provider's server makes decisions in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
#[cfg_attr(
    feature = "openapi",
    schema(description = "The format a custom provider makes decisions in.")
)]
pub enum DecisionsFormat {
    #[doc = "TypeSafe's System One format: a `state` and a map of `questions`, as vLLM,\n\
        llama.cpp, Ollama and LM Studio serve it at `/v1/systemone`."]
    SystemOne,
    #[doc = "OpenAI's Decisions format: an `input` and a list of `questions`, at\n\
        `/v1/decisions`."]
    OpenaiDecisions,
}

impl DecisionsFormat {
    pub const fn dialect(self) -> DialectId {
        match self {
            DecisionsFormat::SystemOne => DialectId::SystemOne,
            DecisionsFormat::OpenaiDecisions => DialectId::OpenAiDecisions,
        }
    }

    /// The path the format's own API serves it at.
    pub const fn default_path(self) -> &'static str {
        match self {
            DecisionsFormat::SystemOne => kaeso_codecs::system_one::SYSTEM_ONE_PATH,
            DecisionsFormat::OpenaiDecisions => kaeso_codecs::openai_decisions::DECISIONS_PATH,
        }
    }
}

/// Where a custom provider's System One server takes the images a decision request shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
#[cfg_attr(
    feature = "openapi",
    schema(description = "Where a custom provider's System One server takes images.")
)]
pub enum ImagePlacement {
    #[doc = "In the top-level `assets` map, each image named where it is used, as\n\
        TypeSafe takes them."]
    Assets,
    #[doc = "As `image_url` parts in the `state`, as OpenRouter and Perplexity take them."]
    State,
    #[doc = "In a top-level `images` list of data URLs, as Cloudflare, vLLM and llama.cpp\n\
        take them."]
    Root,
    #[doc = "Nowhere: the server takes text only, and a request with images is refused."]
    None,
}

impl ImagePlacement {
    pub const ALL: [ImagePlacement; 4] = [
        ImagePlacement::Assets,
        ImagePlacement::State,
        ImagePlacement::Root,
        ImagePlacement::None,
    ];

    pub const fn media(self) -> kaeso_codecs::system_one::MediaPlacement {
        use kaeso_codecs::system_one::MediaPlacement;
        match self {
            ImagePlacement::Assets => MediaPlacement::Assets,
            ImagePlacement::State => MediaPlacement::State,
            ImagePlacement::Root => MediaPlacement::Root,
            ImagePlacement::None => MediaPlacement::None,
        }
    }
}

pub const MAX_DECISIONS_PATH_LEN: usize = 200;

/// How a custom provider's server takes decision requests: its format, the path under the base
/// URL, and for System One where images go.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DecisionsApi {
    pub format: DecisionsFormat,
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media: Option<ImagePlacement>,
}

impl DecisionsApi {
    /// The format at its own API's path, with images as `assets` for System One.
    pub fn of(format: DecisionsFormat) -> DecisionsApi {
        DecisionsApi {
            format,
            path: format.default_path().to_owned(),
            media: (format == DecisionsFormat::SystemOne).then_some(ImagePlacement::Assets),
        }
    }

    fn checked(mut self) -> Result<DecisionsApi, Problem> {
        let trimmed = self.path.trim().trim_end_matches('/');
        if !decisions_path(trimmed) {
            return Err(Problem::DecisionsPath);
        }
        self.path = trimmed.to_owned();
        if self.media.is_some() != (self.format == DecisionsFormat::SystemOne) {
            return Err(Problem::DecisionsMedia);
        }
        Ok(self)
    }

    /// Where Kaeso sends the provider's decision requests; the path goes in the context.
    pub fn egress(&self) -> crate::provider::DecisionsEgress {
        use crate::provider::DecisionsEgress;
        use kaeso_codecs::openai_decisions::DecisionsProfile;
        use kaeso_codecs::system_one::SystemOneProfile;
        match (self.format, self.media) {
            (DecisionsFormat::OpenaiDecisions, _) => {
                DecisionsEgress::openai(DecisionsProfile::GENERIC)
            }
            (DecisionsFormat::SystemOne, media) => DecisionsEgress::system_one(
                SystemOneProfile::GENERIC
                    .with_media(media.unwrap_or(ImagePlacement::Assets).media()),
            ),
        }
    }
}

// Segments of URL path characters (RFC 3986 `pchar`), without `.` or `..` segments, so the
// path stays under the base URL; the same rule as the `custom_providers.decisions` CHECK.
fn decisions_path(path: &str) -> bool {
    path.len() <= MAX_DECISIONS_PATH_LEN
        && path.strip_prefix('/').is_some_and(|rest| {
            rest.split('/').all(|segment| {
                !segment.is_empty()
                    && segment != "."
                    && segment != ".."
                    && segment
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || "-._~!$&'()*+,;=:@%".contains(c))
            })
        })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    IdTooLong,
    Name,
    BaseUrlLength,
    BaseUrlScheme,
    BaseUrlHost,
    BaseUrlCredentials,
    BaseUrlQuery,
    Generation,
    Embeddings,
    CountTokens,
    MoreFormats,
    MoreFormatsCount,
    DecisionsPath,
    DecisionsMedia,
    DecisionsOff,
}

/// A format a custom provider generates in besides its `generation` one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoreFormat {
    pub format: DialectId,
    /// Whether the provider counts tokens in it.
    pub count_tokens: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draft {
    pub uuid: uuid::Uuid,
    pub id: ProviderId,
    pub name: String,
    pub base_url: String,
    pub auth: CustomAuth,
    pub generation: DialectId,
    pub embeddings: Option<DialectId>,
    pub count_tokens: Option<DialectId>,
    /// Formats a model can name as its own besides `generation`, which the others are sent in.
    pub more_formats: Vec<MoreFormat>,
    pub server: Option<ServerKind>,
    pub media: Vec<MediaApi>,
    /// How the server takes decision requests, once `media` names [`MediaApi::Decisions`];
    /// `None` there means System One at `/v1/systemone` with images as `assets`.
    pub decisions: Option<DecisionsApi>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Draft", into = "Draft")]
pub struct CustomProvider {
    uuid: uuid::Uuid,
    id: ProviderId,
    name: String,
    base_url: Url,
    auth: CustomAuth,
    generation: DialectId,
    embeddings: Option<DialectId>,
    count_tokens: Option<DialectId>,
    more_formats: Vec<MoreFormat>,
    server: Option<ServerKind>,
    media: Vec<MediaApi>,
    decisions: Option<DecisionsApi>,
    dialects: Vec<DialectId>,
}

impl CustomProvider {
    pub fn new(d: Draft) -> Result<CustomProvider, Problem> {
        if d.id.as_str().len() > MAX_ID_LEN {
            return Err(Problem::IdTooLong);
        }
        let name = d.name.trim();
        if name.is_empty()
            || name.chars().count() > MAX_NAME_LEN
            || name.chars().any(crate::text::hidden)
        {
            return Err(Problem::Name);
        }
        let base_url = base_url(&d.base_url)?;
        if !GENERATION_DIALECTS.contains(&d.generation) {
            return Err(Problem::Generation);
        }
        if d.embeddings
            .is_some_and(|e| !EMBEDDINGS_DIALECTS.contains(&e))
        {
            return Err(Problem::Embeddings);
        }
        if d.count_tokens
            .is_some_and(|c| c != d.generation || !COUNTING_DIALECTS.contains(&c))
        {
            return Err(Problem::CountTokens);
        }
        let more_formats = more_formats(Some(d.generation), d.more_formats)?;
        let dialects = std::iter::once(d.generation)
            .chain(more_formats.iter().map(|m| m.format))
            .chain(d.embeddings)
            .collect();
        let mut media = d.media;
        media.sort_unstable();
        media.dedup();
        let decisions = match (media.contains(&MediaApi::Decisions), d.decisions) {
            (true, given) => Some(
                given
                    .unwrap_or_else(|| DecisionsApi::of(DecisionsFormat::SystemOne))
                    .checked()?,
            ),
            (false, None) => None,
            (false, Some(_)) => return Err(Problem::DecisionsOff),
        };
        Ok(CustomProvider {
            uuid: d.uuid,
            id: d.id,
            name: name.to_owned(),
            base_url,
            auth: d.auth,
            generation: d.generation,
            embeddings: d.embeddings,
            count_tokens: d.count_tokens,
            more_formats,
            server: d.server,
            media,
            decisions,
            dialects,
        })
    }

    pub fn uuid(&self) -> uuid::Uuid {
        self.uuid
    }

    pub fn id(&self) -> &ProviderId {
        &self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn base_url(&self) -> &Url {
        &self.base_url
    }

    pub fn auth(&self) -> CustomAuth {
        self.auth
    }

    pub fn generation(&self) -> DialectId {
        self.generation
    }

    pub fn embeddings(&self) -> Option<DialectId> {
        self.embeddings
    }

    pub fn count_tokens(&self) -> Option<DialectId> {
        self.count_tokens
    }

    /// The formats it generates in besides `generation`, in a fixed order.
    pub fn more_formats(&self) -> &[MoreFormat] {
        &self.more_formats
    }

    /// Every format it generates in, the one models without their own are sent in first.
    pub fn generation_formats(&self) -> impl Iterator<Item = DialectId> + '_ {
        std::iter::once(self.generation).chain(self.more_formats.iter().map(|m| m.format))
    }

    pub fn dialects(&self) -> &[DialectId] {
        &self.dialects
    }

    pub fn server(&self) -> Option<ServerKind> {
        self.server
    }

    /// OpenAI's media APIs the provider serves, in a fixed order.
    pub fn media(&self) -> &[MediaApi] {
        &self.media
    }

    pub fn serves(&self, api: MediaApi) -> bool {
        self.media.contains(&api)
    }

    /// How the server takes decision requests; `None` while its decisions API is off.
    pub fn decisions(&self) -> Option<&DecisionsApi> {
        self.decisions.as_ref()
    }

    pub fn draft(&self) -> Draft {
        Draft {
            uuid: self.uuid,
            id: self.id.clone(),
            name: self.name.clone(),
            base_url: self.base_url.as_str().to_owned(),
            auth: self.auth,
            generation: self.generation,
            embeddings: self.embeddings,
            count_tokens: self.count_tokens,
            more_formats: self.more_formats.clone(),
            server: self.server,
            media: self.media.clone(),
            decisions: self.decisions.clone(),
        }
    }
}

impl TryFrom<Draft> for CustomProvider {
    type Error = String;
    fn try_from(d: Draft) -> Result<Self, Self::Error> {
        let id = d.id.clone();
        CustomProvider::new(d).map_err(|p| format!("custom provider `{id}`: {p:?}"))
    }
}

impl From<CustomProvider> for Draft {
    fn from(p: CustomProvider) -> Draft {
        p.draft()
    }
}

impl Serialize for Draft {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let more = !self.more_formats.is_empty();
        let mut out = s.serialize_struct("CustomProvider", if more { 12 } else { 11 })?;
        out.serialize_field("uuid", &self.uuid)?;
        out.serialize_field("id", &self.id)?;
        out.serialize_field("name", &self.name)?;
        out.serialize_field("base_url", &self.base_url)?;
        out.serialize_field("auth", &self.auth)?;
        out.serialize_field("generation", &self.generation)?;
        out.serialize_field("embeddings", &self.embeddings)?;
        out.serialize_field("count_tokens", &self.count_tokens)?;
        // A release before this field refuses the whole value, so it only sees it where it's used.
        if more {
            out.serialize_field("more_formats", &self.more_formats)?;
        } else {
            out.skip_field("more_formats")?;
        }
        out.serialize_field("server", &self.server)?;
        out.serialize_field("media", &self.media)?;
        out.serialize_field("decisions", &self.decisions)?;
        out.end()
    }
}

impl<'de> Deserialize<'de> for Draft {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Stored {
            uuid: uuid::Uuid,
            id: ProviderId,
            name: String,
            base_url: String,
            auth: CustomAuth,
            generation: DialectId,
            embeddings: Option<DialectId>,
            count_tokens: Option<DialectId>,
            #[serde(default)]
            more_formats: Vec<MoreFormat>,
            #[serde(default)]
            server: Option<ServerKind>,
            #[serde(default)]
            media: Vec<MediaApi>,
            #[serde(default)]
            decisions: Option<DecisionsApi>,
        }
        let s = Stored::deserialize(d)?;
        Ok(Draft {
            uuid: s.uuid,
            id: s.id,
            name: s.name,
            base_url: s.base_url,
            auth: s.auth,
            generation: s.generation,
            embeddings: s.embeddings,
            count_tokens: s.count_tokens,
            more_formats: s.more_formats,
            server: s.server,
            media: s.media,
            decisions: s.decisions,
        })
    }
}

/// The formats besides `generation`, each once and in one order. `generation` drops out instead of
/// being refused, so changing it to one of them is a single change.
pub fn more_formats(
    generation: Option<DialectId>,
    given: Vec<MoreFormat>,
) -> Result<Vec<MoreFormat>, Problem> {
    if given
        .iter()
        .any(|m| !GENERATION_DIALECTS.contains(&m.format))
    {
        return Err(Problem::MoreFormats);
    }
    if given
        .iter()
        .any(|m| m.count_tokens && !COUNTING_DIALECTS.contains(&m.format))
    {
        return Err(Problem::MoreFormatsCount);
    }
    Ok(GENERATION_DIALECTS
        .iter()
        .filter(|d| Some(**d) != generation)
        .filter_map(|d| given.iter().find(|m| m.format == *d).copied())
        .collect())
}

const API_PATHS: [&str; 9] = [
    "/chat/completions",
    "/responses/input_tokens",
    "/responses",
    "/messages/count_tokens",
    "/messages",
    "/embeddings",
    "/models",
    "/systemone",
    "/decisions",
];

// Kaeso appends `/v1/…` to the base URL, so a pasted endpoint or a base URL that already
// ends in `/v1` would otherwise send requests to `/v1/v1/…`.
fn without_api_path(path: &str) -> &str {
    let mut path = path.trim_end_matches('/');
    if let Some(rest) = API_PATHS
        .iter()
        .find_map(|p| path.strip_suffix(p).filter(|rest| rest.ends_with("/v1")))
    {
        path = rest;
    }
    while let Some(rest) = path.strip_suffix("/v1") {
        path = rest.trim_end_matches('/');
    }
    path
}

pub fn has_scheme(text: &str) -> bool {
    text.trim().contains("://")
}

pub fn base_url(text: &str) -> Result<Url, Problem> {
    let text = text.trim();
    if text.is_empty() || text.len() > MAX_BASE_URL_LEN {
        return Err(Problem::BaseUrlLength);
    }
    let mut url = if has_scheme(text) {
        Url::parse(text)
    } else {
        Url::parse(&format!("https://{text}"))
    }
    .map_err(|_| Problem::BaseUrlHost)?;
    let path = without_api_path(url.path()).to_owned();
    url.set_path(&path);
    if !matches!(url.scheme(), "https" | "http") {
        return Err(Problem::BaseUrlScheme);
    }
    if url.host().is_none() {
        return Err(Problem::BaseUrlHost);
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(Problem::BaseUrlCredentials);
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err(Problem::BaseUrlQuery);
    }
    Ok(url)
}

// A built-in provider that a later release adds under an id an organization already uses
// stays hidden inside that organization: its keys were made for the custom endpoint, and
// sending them to the new built-in provider would hand them to a third party.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProviderRef {
    BuiltIn(&'static Provider),
    Custom(Arc<CustomProvider>),
}

impl ProviderRef {
    pub fn id(&self) -> &str {
        match self {
            ProviderRef::BuiltIn(p) => p.id,
            ProviderRef::Custom(c) => c.id.as_str(),
        }
    }

    pub fn name(&self) -> &str {
        match self {
            ProviderRef::BuiltIn(p) => p.name,
            ProviderRef::Custom(c) => &c.name,
        }
    }

    pub fn generation(&self) -> DialectId {
        match self {
            ProviderRef::BuiltIn(p) => p.generation,
            ProviderRef::Custom(c) => c.generation,
        }
    }

    pub fn count_tokens(&self) -> Option<DialectId> {
        match self {
            ProviderRef::BuiltIn(p) => p.count_tokens,
            ProviderRef::Custom(c) => c.count_tokens,
        }
    }

    pub fn embeddings(&self) -> Option<DialectId> {
        match self {
            ProviderRef::BuiltIn(p) => p.embeddings,
            ProviderRef::Custom(c) => c.embeddings,
        }
    }

    pub fn dialects(&self) -> &[DialectId] {
        match self {
            ProviderRef::BuiltIn(p) => p.dialects,
            ProviderRef::Custom(c) => &c.dialects,
        }
    }

    /// Where Kaeso sends rerank requests; custom providers serve none.
    pub fn rerank(&self) -> Option<crate::provider::RerankEgress> {
        match self {
            ProviderRef::BuiltIn(p) => p.rerank,
            ProviderRef::Custom(_) => None,
        }
    }

    /// Where Kaeso sends image requests for `model`; a custom provider, where it serves them.
    pub fn images(&self, model: &str) -> Option<crate::provider::ImagesEgress> {
        match self {
            ProviderRef::BuiltIn(p) => p.images.iter().copied().find(|e| e.serves(model)),
            ProviderRef::Custom(c) => c
                .serves(MediaApi::Images)
                .then_some(crate::provider::ImagesEgress::OPENAI_COMPATIBLE),
        }
    }

    /// Where Kaeso sends speech requests for `model`; a custom provider, where it serves them.
    pub fn speech(&self, model: &str) -> Option<crate::provider::SpeechEgress> {
        match self {
            ProviderRef::BuiltIn(p) => p.speech.iter().copied().find(|e| e.serves(model)),
            ProviderRef::Custom(c) => c
                .serves(MediaApi::Speech)
                .then_some(crate::provider::SpeechEgress::OPENAI_COMPATIBLE),
        }
    }

    /// Where Kaeso sends transcriptions for `model`; a custom provider, where it serves them.
    pub fn transcriptions(&self, model: &str) -> Option<crate::provider::TranscriptionsEgress> {
        match self {
            ProviderRef::BuiltIn(p) => p.transcriptions.iter().copied().find(|e| e.serves(model)),
            ProviderRef::Custom(c) => c
                .serves(MediaApi::Transcriptions)
                .then_some(crate::provider::TranscriptionsEgress::OPENAI_COMPATIBLE),
        }
    }

    /// Where Kaeso sends video jobs for `model`; a custom provider, where it serves them.
    pub fn videos(&self, model: &str) -> Option<crate::provider::VideosEgress> {
        match self {
            ProviderRef::BuiltIn(p) => p.videos.iter().copied().find(|v| v.serves(model)),
            ProviderRef::Custom(c) => c
                .serves(MediaApi::Videos)
                .then_some(crate::provider::VideosEgress::OPENAI_COMPATIBLE),
        }
    }

    /// Whether the provider serves video jobs for any model.
    pub fn has_videos(&self) -> bool {
        match self {
            ProviderRef::BuiltIn(p) => !p.videos.is_empty(),
            ProviderRef::Custom(c) => c.serves(MediaApi::Videos),
        }
    }

    /// Where Kaeso sends decision requests for `model`; a custom provider, where its admin
    /// turned them on, with its path in [`ProviderRef::decisions_path`].
    pub fn decisions(&self, model: &str) -> Option<crate::provider::DecisionsEgress> {
        match self {
            ProviderRef::BuiltIn(p) => p.decisions.iter().copied().find(|e| e.serves(model)),
            ProviderRef::Custom(c) => c.decisions().map(DecisionsApi::egress),
        }
    }

    /// Whether the provider serves decision requests for any model.
    pub fn has_decisions(&self) -> bool {
        match self {
            ProviderRef::BuiltIn(p) => !p.decisions.is_empty(),
            ProviderRef::Custom(c) => c.decisions().is_some(),
        }
    }

    /// The path a custom provider takes decision requests at, under its base URL; a built-in
    /// provider's comes with its profile.
    pub fn decisions_path(&self) -> Option<&str> {
        self.custom()
            .and_then(CustomProvider::decisions)
            .map(|d| d.path.as_str())
    }

    pub fn auth(&self) -> Option<AuthStyle> {
        match self {
            ProviderRef::BuiltIn(p) => Some(p.auth),
            ProviderRef::Custom(c) => c.auth.style(),
        }
    }

    pub fn chat(&self) -> ChatProfile {
        match self {
            ProviderRef::BuiltIn(p) => p.chat,
            ProviderRef::Custom(c) => match c.server {
                Some(s) => s.server().chat,
                None => ChatProfile::OPENAI.without_verbosity(),
            },
        }
    }

    /// What takes the place of `/v1` in the provider's paths ([`Provider::api_root`]); a custom
    /// provider's base URL names its API root itself.
    pub fn api_root(&self) -> Option<&'static str> {
        self.built_in().and_then(|p| p.api_root)
    }

    pub fn embeddings_profile(&self) -> EmbeddingsProfile {
        match self {
            ProviderRef::BuiltIn(p) => p.embeddings_profile,
            ProviderRef::Custom(_) => EmbeddingsProfile::OPENAI,
        }
    }

    pub fn responses(&self) -> ResponsesProfile {
        match self {
            ProviderRef::BuiltIn(p) => p.responses,
            ProviderRef::Custom(c) => match c.server {
                Some(s) => s.server().responses,
                None => ResponsesProfile::compatible("OpenAI").openai_items(),
            },
        }
    }

    pub fn messages(&self) -> MessagesProfile {
        match self {
            ProviderRef::BuiltIn(p) => p.messages,
            ProviderRef::Custom(c) => match c.server {
                Some(s) => s.server().messages,
                None => MessagesProfile::ANTHROPIC,
            },
        }
    }

    pub fn gemini(&self) -> GeminiProfile {
        match self {
            ProviderRef::BuiltIn(p) => p.gemini.clone(),
            ProviderRef::Custom(_) => GeminiProfile::GOOGLE_AI_STUDIO,
        }
    }

    pub fn route(&self, model: &str) -> Option<DialectId> {
        self.built_in().and_then(|p| p.route(model))
    }

    /// The built-in provider's own API for `dialect`, when it serves `model` there besides its
    /// `generation` dialect; a custom provider's model is sent in the format its entry names.
    pub fn native(
        &self,
        dialect: DialectId,
        model: &str,
    ) -> Option<crate::provider::NativeDialect> {
        self.built_in()
            .and_then(|p| p.native(dialect, model))
            .copied()
    }

    /// What takes the place of `/v1` in `dialect`'s paths at the provider.
    pub fn api_root_for(&self, dialect: DialectId) -> Option<&'static str> {
        self.built_in().and_then(|p| p.api_root_for(dialect))
    }

    /// Whether `dialect`'s API root starts at the root of the base URL's host
    /// ([`NativeDialect::from_root`](crate::provider::NativeDialect::from_root)).
    pub fn from_host_root(&self, dialect: DialectId) -> bool {
        self.built_in()
            .is_some_and(|p| p.native.iter().any(|n| n.dialect == dialect && n.from_root))
    }

    /// The auth header `dialect` takes at the provider.
    pub fn auth_for(&self, dialect: DialectId) -> Option<AuthStyle> {
        match self {
            ProviderRef::BuiltIn(p) => Some(p.auth_for(dialect)),
            ProviderRef::Custom(c) => c.auth.style(),
        }
    }

    // A provider with routes counts tokens in a routed format only where its route says so,
    // and in a native dialect only where that dialect counts them; the others count in their
    // one format whatever a model is sent as.
    pub fn count_tokens_for(&self, dialect: DialectId) -> Option<DialectId> {
        if let Some(more) = self
            .custom()
            .and_then(|c| c.more_formats.iter().find(|m| m.format == dialect))
        {
            return more.count_tokens.then_some(dialect);
        }
        let built_in = self.built_in();
        if let Some(native) = built_in.and_then(|p| p.native.iter().find(|n| n.dialect == dialect))
        {
            return native.counts_tokens.then_some(dialect);
        }
        match built_in.and_then(|p| p.routes.iter().find(|r| r.dialect == dialect)) {
            Some(route) => route.counts_tokens.then_some(dialect),
            None => self.count_tokens(),
        }
    }

    pub fn dialect_for(&self, model: &str) -> DialectId {
        self.route(model).unwrap_or_else(|| self.generation())
    }

    pub fn account(&self) -> Option<AccountSignIn> {
        self.built_in().and_then(|p| p.account)
    }

    pub fn refuses_key(&self, message: &str) -> bool {
        self.built_in().is_some_and(|p| p.refuses_key(message))
    }

    pub fn withholds_model(&self, message: &str) -> bool {
        self.built_in().is_some_and(|p| p.withholds_model(message))
    }

    pub fn exceeds_context(&self, message: &str) -> bool {
        match self {
            ProviderRef::BuiltIn(p) => p.exceeds_context(message),
            ProviderRef::Custom(c) => c.server.is_some_and(|s| {
                s.server()
                    .context_window_messages
                    .iter()
                    .any(|overflow| message.contains(overflow))
            }),
        }
    }

    pub fn end_user_limit(&self) -> Option<usize> {
        self.built_in().and_then(|p| p.end_user_limit)
    }

    pub fn reasoning_beyond_output_limit(&self) -> bool {
        self.built_in()
            .is_some_and(|p| p.reasoning_beyond_output_limit)
    }

    pub fn reasoning_within_output_limit(&self, model: &str) -> bool {
        self.built_in()
            .is_some_and(|p| p.reasoning_within_output_limit(model))
    }

    pub fn listing(&self) -> crate::provider::ModelListing {
        self.built_in()
            .map_or(crate::provider::ModelListing::Complete, |p| p.listing)
    }

    pub fn built_in(&self) -> Option<&'static Provider> {
        match self {
            ProviderRef::BuiltIn(p) => Some(p),
            ProviderRef::Custom(_) => None,
        }
    }

    pub fn custom(&self) -> Option<&CustomProvider> {
        match self {
            ProviderRef::BuiltIn(_) => None,
            ProviderRef::Custom(c) => Some(c),
        }
    }

    pub fn metric_label(&self) -> &'static str {
        match self {
            ProviderRef::BuiltIn(p) => p.id,
            ProviderRef::Custom(_) => METRIC_LABEL,
        }
    }
}

impl From<&'static Provider> for ProviderRef {
    fn from(p: &'static Provider) -> ProviderRef {
        ProviderRef::BuiltIn(p)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "Vec<CustomProvider>", into = "Vec<CustomProvider>")]
pub struct OrgProviders {
    custom: Vec<Arc<CustomProvider>>,
}

impl From<Vec<CustomProvider>> for OrgProviders {
    fn from(list: Vec<CustomProvider>) -> OrgProviders {
        OrgProviders::new(list)
    }
}

impl From<OrgProviders> for Vec<CustomProvider> {
    fn from(p: OrgProviders) -> Vec<CustomProvider> {
        p.custom.iter().map(|c| CustomProvider::clone(c)).collect()
    }
}

impl OrgProviders {
    pub fn new(mut list: Vec<CustomProvider>) -> OrgProviders {
        list.sort_by(|a, b| a.id.cmp(&b.id));
        list.dedup_by(|a, b| a.id == b.id);
        OrgProviders {
            custom: list.into_iter().map(Arc::new).collect(),
        }
    }

    pub const fn built_in_only() -> OrgProviders {
        OrgProviders { custom: Vec::new() }
    }

    pub fn get(&self, id: &str) -> Option<ProviderRef> {
        self.custom_by_id(id)
            .map(|c| ProviderRef::Custom(Arc::clone(c)))
            .or_else(|| provider::provider(id).map(ProviderRef::BuiltIn))
    }

    pub fn custom(&self) -> &[Arc<CustomProvider>] {
        &self.custom
    }

    pub fn hidden_built_in(&self, id: &str) -> Option<&'static Provider> {
        self.custom_by_id(id).and(provider::provider(id))
    }

    fn custom_by_id(&self, id: &str) -> Option<&Arc<CustomProvider>> {
        self.custom
            .binary_search_by(|c| c.id.as_str().cmp(id))
            .ok()
            .and_then(|i| self.custom.get(i))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) fn draft(id: &str, base_url: &str) -> Draft {
        Draft {
            uuid: uuid::Uuid::now_v7(),
            id: ProviderId::parse(id).unwrap(),
            name: "Local vLLM".into(),
            base_url: base_url.into(),
            auth: CustomAuth::Bearer,
            generation: DialectId::OpenAiChat,
            embeddings: None,
            count_tokens: None,
            more_formats: Vec::new(),
            server: None,
            media: Vec::new(),
            decisions: None,
        }
    }

    #[test]
    fn a_custom_provider_can_generate_in_more_formats_than_one_and_counts_tokens_in_each_that_does()
    {
        use DialectId::{AnthropicMessages, OpenAiChat, OpenAiEmbeddings, OpenAiResponses};
        let more = |format, count_tokens| MoreFormat {
            format,
            count_tokens,
        };
        let mut d = draft("my-gateway", "https://gateway.example.com");
        d.embeddings = Some(OpenAiEmbeddings);
        d.more_formats = vec![
            more(AnthropicMessages, true),
            more(OpenAiResponses, false),
            more(OpenAiChat, false),
            more(AnthropicMessages, false),
        ];
        let p = CustomProvider::new(d.clone()).unwrap();
        assert_eq!(
            p.more_formats(),
            [more(OpenAiResponses, false), more(AnthropicMessages, true)],
            "each once, in one order, without `generation`"
        );
        assert_eq!(
            p.dialects(),
            [
                OpenAiChat,
                OpenAiResponses,
                AnthropicMessages,
                OpenAiEmbeddings
            ]
        );
        let json = serde_json::to_value(&p).unwrap();
        assert_eq!(serde_json::from_value::<CustomProvider>(json).unwrap(), p);
        let r = ProviderRef::Custom(Arc::new(p));
        assert_eq!(r.dialect_for("any"), OpenAiChat);
        assert_eq!(r.count_tokens_for(OpenAiChat), None);
        assert_eq!(r.count_tokens_for(OpenAiResponses), None);
        assert_eq!(
            r.count_tokens_for(AnthropicMessages),
            Some(AnthropicMessages)
        );

        d.more_formats = vec![more(OpenAiChat, true)];
        assert_eq!(
            CustomProvider::new(d.clone()).unwrap_err(),
            Problem::MoreFormatsCount
        );
        d.more_formats = vec![more(OpenAiEmbeddings, false)];
        assert_eq!(CustomProvider::new(d).unwrap_err(), Problem::MoreFormats);

        let one = CustomProvider::new(draft("my-vllm", "https://vllm.example.com")).unwrap();
        let json = serde_json::to_value(&one).unwrap();
        assert!(
            json.get("more_formats").is_none(),
            "an older release still reads a provider with one format"
        );
        assert_eq!(serde_json::from_value::<CustomProvider>(json).unwrap(), one);
    }

    #[test]
    fn built_in_and_kpmr_ids_are_reserved() {
        for id in ["openai", "anthropic", "groq", "lmstudio", "302ai", "zai"] {
            assert!(is_reserved(id), "{id}");
        }
        for id in ["my-vllm", "internal-proxy", "ollama-local"] {
            assert!(!is_reserved(id), "{id}");
        }
    }

    #[test]
    fn a_custom_provider_names_its_dialects_and_keeps_to_the_ones_it_may_have() {
        let mut d = draft("my-vllm", "https://vllm.example.com/");
        d.embeddings = Some(DialectId::OpenAiEmbeddings);
        let p = CustomProvider::new(d.clone()).unwrap();
        assert_eq!(
            p.dialects(),
            [DialectId::OpenAiChat, DialectId::OpenAiEmbeddings]
        );
        assert_eq!(p.base_url().as_str(), "https://vllm.example.com/");

        let refused = |change: fn(&mut Draft)| {
            let mut d = draft("my-vllm", "https://vllm.example.com");
            change(&mut d);
            CustomProvider::new(d).unwrap_err()
        };
        assert_eq!(
            refused(|d| d.generation = DialectId::OpenAiEmbeddings),
            Problem::Generation
        );
        assert_eq!(
            refused(|d| d.embeddings = Some(DialectId::OpenAiChat)),
            Problem::Embeddings
        );
        assert_eq!(
            refused(|d| d.count_tokens = Some(DialectId::OpenAiChat)),
            Problem::CountTokens
        );
        assert_eq!(
            refused(|d| d.count_tokens = Some(DialectId::AnthropicMessages)),
            Problem::CountTokens
        );
        assert_eq!(refused(|d| d.name = "  ".into()), Problem::Name);
        assert_eq!(refused(|d| d.name = "a\u{7}b".into()), Problem::Name);
        assert_eq!(
            refused(|d| d.name = "vLLM\u{202E}xet".into()),
            Problem::Name
        );
        assert_eq!(
            refused(|d| d.base_url = "ftp://x.example".into()),
            Problem::BaseUrlScheme
        );
        assert_eq!(
            refused(|d| d.base_url = "https://u:p@x.example".into()),
            Problem::BaseUrlCredentials
        );
        assert_eq!(
            refused(|d| d.base_url = "https://x.example/?a=1".into()),
            Problem::BaseUrlQuery
        );
        assert_eq!(
            refused(|d| d.base_url = "https://x.example/#a".into()),
            Problem::BaseUrlQuery
        );
        assert_eq!(
            refused(|d| d.base_url = "not a url".into()),
            Problem::BaseUrlHost
        );
        assert_eq!(
            refused(|d| d.base_url = String::new()),
            Problem::BaseUrlLength
        );
        assert_eq!(
            refused(|d| d.id = ProviderId::parse(&"a".repeat(41)).unwrap()),
            Problem::IdTooLong
        );

        let mut counting = draft("my-proxy", "https://proxy.example.com/anthropic");
        counting.generation = DialectId::AnthropicMessages;
        counting.count_tokens = Some(DialectId::AnthropicMessages);
        counting.auth = CustomAuth::XApiKey;
        let p = CustomProvider::new(counting).unwrap();
        let r = ProviderRef::Custom(Arc::new(p));
        assert_eq!(r.count_tokens(), Some(DialectId::AnthropicMessages));
        assert_eq!(r.auth(), Some(AuthStyle::XApiKey));
        assert_eq!(r.chat(), ChatProfile::OPENAI.without_verbosity());
        assert_eq!(
            r.responses(),
            ResponsesProfile::compatible("OpenAI").openai_items()
        );
        assert!(r.account().is_none() && !r.refuses_key("Incorrect API key provided"));
        assert_eq!(r.metric_label(), "custom");
    }

    #[test]
    fn a_base_url_loses_the_api_path_kaeso_adds_itself_and_gets_https_without_a_scheme() {
        let normalized = |text: &str| base_url(text).unwrap().as_str().to_owned();
        for (given, kept) in [
            ("https://vllm.example.com", "https://vllm.example.com/"),
            ("  https://vllm.example.com/  ", "https://vllm.example.com/"),
            ("https://vllm.example.com/v1", "https://vllm.example.com/"),
            ("https://vllm.example.com/v1/", "https://vllm.example.com/"),
            (
                "https://vllm.example.com/v1/v1",
                "https://vllm.example.com/",
            ),
            (
                "https://vllm.example.com//v1//",
                "https://vllm.example.com/",
            ),
            (
                "https://vllm.example.com/v1/chat/completions",
                "https://vllm.example.com/",
            ),
            (
                "https://proxy.example.com/llm/v1/messages",
                "https://proxy.example.com/llm",
            ),
            (
                "https://proxy.example.com/llm/v1/messages/count_tokens",
                "https://proxy.example.com/llm",
            ),
            (
                "https://proxy.example.com/llm/v1/responses/input_tokens",
                "https://proxy.example.com/llm",
            ),
            (
                "https://proxy.example.com/llm/v1/models",
                "https://proxy.example.com/llm",
            ),
            (
                "https://proxy.example.com/llm/v1/embeddings",
                "https://proxy.example.com/llm",
            ),
            (
                "https://proxy.example.com/llm/",
                "https://proxy.example.com/llm",
            ),
            (
                "https://proxy.example.com/models",
                "https://proxy.example.com/models",
            ),
            (
                "http://localhost:8000/v1/systemone",
                "http://localhost:8000/",
            ),
            (
                "https://api.liquid.example/decisions/v1/systemone",
                "https://api.liquid.example/decisions",
            ),
            (
                "https://api.nace.example/v1/decisions",
                "https://api.nace.example/",
            ),
            (
                "https://proxy.example.com/decisions",
                "https://proxy.example.com/decisions",
            ),
            (
                "https://proxy.example.com/v1-proxy",
                "https://proxy.example.com/v1-proxy",
            ),
            ("vllm.example.com", "https://vllm.example.com/"),
            ("vllm.example.com:8443/v1", "https://vllm.example.com:8443/"),
            ("http://localhost:11434/v1", "http://localhost:11434/"),
        ] {
            assert_eq!(normalized(given), kept, "{given}");
        }
        assert!(has_scheme("http://localhost:8000"));
        assert!(!has_scheme("localhost:8000"));
        let p = CustomProvider::new(draft("my-vllm", "https://vllm.example.com/v1")).unwrap();
        assert_eq!(p.base_url().as_str(), "https://vllm.example.com/");
    }

    #[test]
    fn decisions_go_where_the_admin_turned_them_on_in_the_format_path_and_placement_set() {
        use kaeso_codecs::system_one::MediaPlacement;
        let off = ProviderRef::Custom(Arc::new(
            CustomProvider::new(draft("my-vllm", "http://localhost:8000")).unwrap(),
        ));
        assert!(!off.has_decisions());
        assert_eq!((off.decisions("m"), off.decisions_path()), (None, None));

        let mut d = draft("my-vllm", "http://localhost:8000");
        d.media = vec![MediaApi::Decisions, MediaApi::Speech];
        let p = CustomProvider::new(d).unwrap();
        assert_eq!(p.media(), [MediaApi::Speech, MediaApi::Decisions]);
        assert_eq!(
            p.decisions(),
            Some(&DecisionsApi {
                format: DecisionsFormat::SystemOne,
                path: "/v1/systemone".into(),
                media: Some(ImagePlacement::Assets),
            })
        );
        let r = ProviderRef::Custom(Arc::new(p));
        assert!(r.has_decisions());
        let e = r.decisions("any-model").unwrap();
        assert_eq!(e.dialect, DialectId::SystemOne);
        assert_eq!(e.system_one.media, MediaPlacement::Assets);
        assert_eq!(r.decisions_path(), Some("/v1/systemone"));

        for (placement, media) in [
            (ImagePlacement::Assets, MediaPlacement::Assets),
            (ImagePlacement::State, MediaPlacement::State),
            (ImagePlacement::Root, MediaPlacement::Root),
            (ImagePlacement::None, MediaPlacement::None),
        ] {
            let mut d = draft("liquid", "https://api.liquid.example");
            d.media = vec![MediaApi::Decisions];
            d.decisions = Some(DecisionsApi {
                format: DecisionsFormat::SystemOne,
                path: " /decisions/v1/systemone/ ".into(),
                media: Some(placement),
            });
            let r = ProviderRef::Custom(Arc::new(CustomProvider::new(d).unwrap()));
            assert_eq!(r.decisions("d1").unwrap().system_one.media, media);
            assert_eq!(r.decisions_path(), Some("/decisions/v1/systemone"));
        }
        assert_eq!(ImagePlacement::ALL.len(), 4);

        let mut d = draft("nace", "https://api.nace.example");
        d.media = vec![MediaApi::Decisions];
        d.decisions = Some(DecisionsApi::of(DecisionsFormat::OpenaiDecisions));
        let r = ProviderRef::Custom(Arc::new(CustomProvider::new(d).unwrap()));
        let e = r.decisions("drex").unwrap();
        assert_eq!(e.dialect, DialectId::OpenAiDecisions);
        assert_eq!(e.max_questions(), None);
        assert!(!e.box_questions());
        assert_eq!(r.decisions_path(), Some("/v1/decisions"));
        assert_eq!(
            serde_json::to_value(r.custom().unwrap().decisions()).unwrap(),
            serde_json::json!({"format": "openai_decisions", "path": "/v1/decisions"})
        );
    }

    #[test]
    fn decisions_settings_are_refused_where_kaeso_would_send_them_elsewhere() {
        let refused = |media: Vec<MediaApi>, decisions: DecisionsApi| {
            let mut d = draft("my-vllm", "http://localhost:8000");
            d.media = media;
            d.decisions = Some(decisions);
            CustomProvider::new(d).unwrap_err()
        };
        let on = || vec![MediaApi::Decisions];
        let system_one = |path: &str| DecisionsApi {
            path: path.into(),
            ..DecisionsApi::of(DecisionsFormat::SystemOne)
        };
        for path in [
            "",
            "/",
            "v1/systemone",
            "/v1//systemone",
            "/v1/../admin",
            "/./v1",
            "/v1/systemone?x=1",
            "/v1/systemone#a",
            "/v1/system one",
            "https://other.example/v1/systemone",
            "/v1/systémone",
            &format!("/{}", "a".repeat(MAX_DECISIONS_PATH_LEN)),
        ] {
            assert_eq!(
                refused(on(), system_one(path)),
                Problem::DecisionsPath,
                "{path}"
            );
        }
        for path in [
            "/v1/systemone",
            "/providers/microsoft/v1/systemone",
            "/api/v1/systemone",
            "/v1/decisions;v=2",
            "/~me/%7Edecide",
        ] {
            let mut d = draft("my-vllm", "http://localhost:8000");
            d.media = on();
            d.decisions = Some(system_one(path));
            assert!(CustomProvider::new(d).is_ok(), "{path}");
        }
        assert_eq!(
            refused(
                on(),
                DecisionsApi {
                    media: None,
                    ..DecisionsApi::of(DecisionsFormat::SystemOne)
                }
            ),
            Problem::DecisionsMedia
        );
        assert_eq!(
            refused(
                on(),
                DecisionsApi {
                    media: Some(ImagePlacement::Root),
                    ..DecisionsApi::of(DecisionsFormat::OpenaiDecisions)
                }
            ),
            Problem::DecisionsMedia
        );
        assert_eq!(
            refused(
                vec![MediaApi::Images],
                DecisionsApi::of(DecisionsFormat::SystemOne)
            ),
            Problem::DecisionsOff
        );
        for m in MediaApi::ALL {
            assert_eq!(MediaApi::parse(m.as_str()), Some(m));
        }
    }

    #[test]
    fn a_local_server_without_auth_sends_no_key() {
        let mut d = draft("ollama-local", "http://localhost:11434");
        d.auth = CustomAuth::None;
        let r = ProviderRef::Custom(Arc::new(CustomProvider::new(d).unwrap()));
        assert_eq!(r.auth(), None);
        for a in CustomAuth::ALL {
            assert_eq!(CustomAuth::parse(a.as_str()), Some(a));
        }
        assert_eq!(CustomAuth::parse("basic"), None);
    }

    #[test]
    fn an_organizations_provider_wins_over_a_built_in_one_of_the_same_id_inside_it() {
        let org = OrgProviders::new(vec![
            CustomProvider::new(draft("my-vllm", "https://vllm.example.com")).unwrap(),
            CustomProvider::new(draft("groq", "https://groq-proxy.example.com")).unwrap(),
        ]);
        assert_eq!(org.get("my-vllm").unwrap().name(), "Local vLLM");
        let groq = org.get("groq").unwrap();
        assert!(groq.custom().is_some(), "the organization's own groq wins");
        assert_eq!(org.hidden_built_in("groq").map(|p| p.name), Some("Groq"));
        assert_eq!(org.hidden_built_in("my-vllm"), None);
        assert_eq!(
            org.get("openai").unwrap().built_in(),
            provider::provider("openai")
        );

        let other = OrgProviders::built_in_only();
        assert!(
            other.get("my-vllm").is_none(),
            "another organization never sees it"
        );
        assert_eq!(
            other.get("groq").unwrap().built_in(),
            provider::provider("groq")
        );
    }

    #[test]
    fn org_providers_read_back_from_their_cached_form_and_refuse_a_broken_one() {
        let mut deciding = draft("my-vllm", "https://vllm.example.com/v1-proxy");
        deciding.media = vec![MediaApi::Decisions];
        let org = OrgProviders::new(vec![CustomProvider::new(deciding).unwrap()]);
        let json = serde_json::to_value(&org).unwrap();
        assert_eq!(json[0]["id"], "my-vllm");
        assert_eq!(json[0]["generation"], "openai_chat");
        assert_eq!(json[0]["decisions"]["media"], "assets");
        assert_eq!(
            serde_json::from_value::<OrgProviders>(json.clone()).unwrap(),
            org
        );
        let mut before = json.clone();
        before[0]["media"] = serde_json::json!([]);
        before[0].as_object_mut().unwrap().remove("decisions");
        let read = serde_json::from_value::<OrgProviders>(before).unwrap();
        assert_eq!(read.custom()[0].decisions(), None);
        let mut broken = json;
        broken[0]["base_url"] = "file:///etc/passwd".into();
        assert!(serde_json::from_value::<OrgProviders>(broken).is_err());
    }
}
