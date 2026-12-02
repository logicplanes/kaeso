use std::collections::{BTreeMap, BTreeSet};

use kaeso_codecs::HeaderList;
use kaeso_kpp::{DialectId, Request};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::id::{ApiKeyId, CatalogueModelId, ServiceAccountId, UserId};

pub const MAX_STEPS: usize = 32;
pub const MAX_DEPTH: usize = 12;
pub const MAX_RULES: usize = 10;
pub const MIN_BRANCHES: usize = 2;
pub const MAX_BRANCHES: usize = 8;
/// The recent samples a branch needs before a `best` step ranks it by its measurements.
pub const MIN_SAMPLES: u32 = 5;
/// The share of requests, in percent, a `best` step sends to a branch it can't rank yet.
pub const EXPLORE_PERCENT: u8 = 5;
pub const MAX_IDS: usize = 100;
pub const MAX_TIMEOUT_SECONDS: u32 = 3600;

/// The most times a step tries its model again after a short-lived failure.
pub const MAX_RETRIES: u8 = 3;
pub const MAX_INPUT_TOKENS: u64 = 10_000_000;
pub const MAX_HEADER_NAME: usize = 100;
pub const MAX_HEADER_VALUE: usize = 200;

// Headers that carry credentials: a route never reads them, so a route can't be used to
// probe a key by trying prefixes.
const SECRET_HEADERS: &[&str] = &[
    "authorization",
    "proxy-authorization",
    "cookie",
    "x-api-key",
    "x-goog-api-key",
    "api-key",
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "type", rename_all = "snake_case")]
#[cfg_attr(
    feature = "openapi",
    schema(
        description = "A step of an alias's route: call a model, branch on a condition,\n\
    split requests by weight, or take the branch that is best by a measurement."
    )
)]
#[cfg_attr(feature = "openapi", schema(as = RouteStep))]
pub enum Step {
    #[doc = "Calls a catalogue model, and on failure its fallback."]
    Model(ModelStep),
    #[doc = "Takes `then` when the rules hold for the request, otherwise `else`."]
    Condition(ConditionStep),
    #[doc = "Sends each request down one branch, chosen by weight."]
    Split(SplitStep),
    #[doc = "Takes the branch that is best right now by latency, throughput, cost or load."]
    Best(BestStep),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "openapi", schema(description = "Calls a catalogue model."))]
#[cfg_attr(feature = "openapi", schema(as = RouteModelStep))]
pub struct ModelStep {
    #[doc = "The catalogue model."]
    pub model: CatalogueModelId,
    #[doc = "The step that takes over when this one fails for a reason in\n\
        `fall_back_on`."]
    #[serde(default)]
    #[cfg_attr(feature = "openapi", schema(no_recursion))]
    pub fallback: Option<Box<Step>>,
    #[doc = "The failures that move on to `fallback`. Defaults to `unavailable`,\n\
        `limited` and `unsupported`."]
    #[serde(default = "default_fall_back_on")]
    pub fall_back_on: BTreeSet<Failure>,
    #[doc = "Seconds to wait for the model's first byte, and for a reply that isn't\n\
        streamed, before the step fails as `unavailable`. Defaults to the model's\n\
        own timeout."]
    #[serde(default)]
    #[cfg_attr(feature = "openapi", schema(minimum = 1, maximum = 3600))]
    pub timeout_seconds: Option<u32>,
    #[doc = "How many times to try the model again when it can't be reached, answers\n\
        5xx or is overloaded, before the step fails or falls back: 0 to 3. Defaults\n\
        to the project's setting, and absent then."]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "openapi", schema(minimum = 0, maximum = 3))]
    pub retries: Option<u8>,
}

pub fn default_fall_back_on() -> BTreeSet<Failure> {
    BTreeSet::from([Failure::Unavailable, Failure::Limited, Failure::Unsupported])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
#[cfg_attr(
    feature = "openapi",
    schema(
        description = "Why a step failed: `unavailable` (the provider can't be reached, times\n\
    out, is overloaded, answers 5xx, refuses the provider key or doesn't serve the\n\
    model), `limited` (a rate limit or quota of the provider, or a Kaeso limit or\n\
    budget for the model), `unsupported` (the model can't take something the\n\
    request uses), `rejected` (the provider refuses the request itself, such as a\n\
    context that is too long)."
    )
)]
#[cfg_attr(feature = "openapi", schema(as = RouteFailure))]
pub enum Failure {
    Unavailable,
    Limited,
    Unsupported,
    Rejected,
}

impl Failure {
    pub const ALL: [Failure; 4] = [
        Failure::Unavailable,
        Failure::Limited,
        Failure::Unsupported,
        Failure::Rejected,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Failure::Unavailable => "unavailable",
            Failure::Limited => "limited",
            Failure::Unsupported => "unsupported",
            Failure::Rejected => "rejected",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
#[cfg_attr(
    feature = "openapi",
    schema(description = "Branches on rules about the request.")
)]
#[cfg_attr(feature = "openapi", schema(as = RouteConditionStep))]
pub struct ConditionStep {
    #[doc = "`all`: every rule must hold; `any`: one is enough."]
    #[serde(rename = "match")]
    pub matches: Match,
    #[doc = "The rules, 1 to 10."]
    pub rules: Vec<Rule>,
    #[doc = "The step for requests the rules hold for."]
    #[cfg_attr(feature = "openapi", schema(no_recursion))]
    pub then: Box<Step>,
    #[doc = "The step for every other request."]
    #[serde(rename = "else")]
    #[cfg_attr(feature = "openapi", schema(no_recursion))]
    pub otherwise: Box<Step>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "openapi", schema(description = "How rules combine."))]
#[cfg_attr(feature = "openapi", schema(as = RouteMatch))]
pub enum Match {
    All,
    Any,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "field", rename_all = "snake_case")]
#[cfg_attr(
    feature = "openapi",
    schema(description = "A rule about the request, named by its `field`.")
)]
#[cfg_attr(feature = "openapi", schema(as = RouteRule))]
pub enum Rule {
    #[doc = "A request header, such as one the app sets to say which plan its user is on."]
    Header(HeaderRule),
    #[doc = "The API format the app sent the request in."]
    Format(FormatRule),
    #[doc = "Something the request uses, such as images or tools."]
    Feature(FeatureRule),
    #[doc = "The request's input tokens, estimated from its size at 4 bytes a token."]
    InputTokens(TokensRule),
    #[doc = "The API key that sent the request."]
    Key(KeyRule),
    #[doc = "The member whose key or Playground sent the request."]
    Member(MemberRule),
    #[doc = "The service account whose key sent the request."]
    ServiceAccount(ServiceAccountRule),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
#[cfg_attr(
    feature = "openapi",
    schema(description = "A rule on a request header.")
)]
#[cfg_attr(feature = "openapi", schema(as = RouteHeaderRule))]
pub struct HeaderRule {
    #[doc = "The header's name in lowercase, such as `x-plan`."]
    #[cfg_attr(feature = "openapi", schema(example = "x-plan"))]
    pub name: String,
    #[doc = "How the header is compared."]
    pub op: HeaderOp,
    #[doc = "The text to compare with, exactly as sent; none for `present` and\n\
        `absent`."]
    #[serde(default)]
    #[cfg_attr(feature = "openapi", schema(example = "paid"))]
    pub value: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
#[cfg_attr(
    feature = "openapi",
    schema(description = "How a header is compared with the rule's value.")
)]
#[cfg_attr(feature = "openapi", schema(as = RouteHeaderOp))]
pub enum HeaderOp {
    Equals,
    NotEquals,
    Contains,
    Present,
    Absent,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
#[cfg_attr(
    feature = "openapi",
    schema(description = "A rule on the app's API format.")
)]
#[cfg_attr(feature = "openapi", schema(as = RouteFormatRule))]
pub struct FormatRule {
    #[doc = "`in` or `not_in` the listed formats."]
    pub op: SetOp,
    #[doc = "The formats."]
    pub value: Vec<AppFormat>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "openapi", schema(description = "An API format apps send."))]
#[cfg_attr(feature = "openapi", schema(as = RouteFormat))]
pub enum AppFormat {
    OpenaiChat,
    OpenaiResponses,
    AnthropicMessages,
    OpenaiEmbeddings,
    Gemini,
    GeminiEmbeddings,
    OpenaiDecisions,
    SystemOne,
    GeminiDecisions,
    CohereRerank,
}

impl AppFormat {
    pub fn of(dialect: DialectId) -> Option<AppFormat> {
        match dialect {
            DialectId::OpenAiChat => Some(AppFormat::OpenaiChat),
            DialectId::OpenAiResponses => Some(AppFormat::OpenaiResponses),
            DialectId::AnthropicMessages => Some(AppFormat::AnthropicMessages),
            DialectId::OpenAiEmbeddings => Some(AppFormat::OpenaiEmbeddings),
            DialectId::Gemini => Some(AppFormat::Gemini),
            DialectId::GeminiEmbeddings => Some(AppFormat::GeminiEmbeddings),
            DialectId::OpenAiDecisions => Some(AppFormat::OpenaiDecisions),
            DialectId::SystemOne => Some(AppFormat::SystemOne),
            DialectId::GeminiDecisions => Some(AppFormat::GeminiDecisions),
            DialectId::CohereRerank => Some(AppFormat::CohereRerank),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
#[cfg_attr(
    feature = "openapi",
    schema(description = "Whether the request's value is in the list or not.")
)]
#[cfg_attr(feature = "openapi", schema(as = RouteSetOp))]
pub enum SetOp {
    In,
    NotIn,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
#[cfg_attr(
    feature = "openapi",
    schema(description = "A rule on what the request uses.")
)]
#[cfg_attr(feature = "openapi", schema(as = RouteFeatureRule))]
pub struct FeatureRule {
    #[doc = "`used` or `not_used`."]
    pub op: UseOp,
    #[doc = "The feature."]
    pub value: Feature,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
#[cfg_attr(
    feature = "openapi",
    schema(description = "Whether the request uses the feature.")
)]
#[cfg_attr(feature = "openapi", schema(as = RouteUseOp))]
pub enum UseOp {
    Used,
    NotUsed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
#[cfg_attr(
    feature = "openapi",
    schema(
        description = "Something a request can use: images, PDFs, tools, reasoning, a JSON\n\
    schema for its output, or a streamed reply."
    )
)]
#[cfg_attr(feature = "openapi", schema(as = RouteFeature))]
pub enum Feature {
    Images,
    Pdfs,
    Tools,
    Reasoning,
    StructuredOutput,
    Streaming,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
#[cfg_attr(
    feature = "openapi",
    schema(description = "A rule on the request's estimated input tokens.")
)]
#[cfg_attr(feature = "openapi", schema(as = RouteTokensRule))]
pub struct TokensRule {
    #[doc = "`at_least` or `below` the value."]
    pub op: CmpOp,
    #[doc = "Tokens, 1 to 10,000,000."]
    #[cfg_attr(feature = "openapi", schema(minimum = 1, maximum = 10_000_000))]
    pub value: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
#[cfg_attr(
    feature = "openapi",
    schema(description = "A comparison with a number.")
)]
#[cfg_attr(feature = "openapi", schema(as = RouteCmpOp))]
pub enum CmpOp {
    AtLeast,
    Below,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "openapi", schema(description = "A rule on the API key."))]
#[cfg_attr(feature = "openapi", schema(as = RouteKeyRule))]
pub struct KeyRule {
    #[doc = "`in` or `not_in` the listed keys."]
    pub op: SetOp,
    #[doc = "The keys, 1 to 100."]
    pub value: Vec<ApiKeyId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "openapi", schema(description = "A rule on the member."))]
#[cfg_attr(feature = "openapi", schema(as = RouteMemberRule))]
pub struct MemberRule {
    #[doc = "`in` or `not_in` the listed members."]
    pub op: SetOp,
    #[doc = "The members' user ids, 1 to 100."]
    pub value: Vec<UserId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
#[cfg_attr(
    feature = "openapi",
    schema(description = "A rule on the service account.")
)]
#[cfg_attr(feature = "openapi", schema(as = RouteServiceAccountRule))]
pub struct ServiceAccountRule {
    #[doc = "`in` or `not_in` the listed service accounts."]
    pub op: SetOp,
    #[doc = "The service accounts, 1 to 100."]
    pub value: Vec<ServiceAccountId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
#[cfg_attr(
    feature = "openapi",
    schema(description = "Sends each request down one of its branches, by weight.")
)]
#[cfg_attr(feature = "openapi", schema(as = RouteSplitStep))]
pub struct SplitStep {
    #[doc = "`request`: each request is drawn anew; `caller`: each key, member or\n\
        service account stays on one branch; `header`: each value of `header`\n\
        stays on one branch."]
    pub by: SplitBy,
    #[doc = "The header a split `by` `header` reads, such as an end user's id.\n\
        Requests without it are drawn anew."]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "openapi", schema(example = "x-user-id"))]
    pub header: Option<String>,
    #[doc = "The branches, 2 to 8, whose weights add up to 100."]
    pub branches: Vec<Branch>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "openapi", schema(description = "What a split draws by."))]
#[cfg_attr(feature = "openapi", schema(as = RouteSplitBy))]
pub enum SplitBy {
    Request,
    Caller,
    Header,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "openapi", schema(description = "A branch of a split."))]
#[cfg_attr(feature = "openapi", schema(as = RouteBranch))]
pub struct Branch {
    #[doc = "The share of requests in percent, 1 to 99."]
    #[cfg_attr(feature = "openapi", schema(minimum = 1, maximum = 99))]
    pub weight: u8,
    #[doc = "The step for these requests."]
    #[cfg_attr(feature = "openapi", schema(no_recursion))]
    pub step: Step,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
#[cfg_attr(
    feature = "openapi",
    schema(
        description = "Takes the branch that is best for the request right now, then the\n\
    next best when it fails, then `fallback`."
    )
)]
#[cfg_attr(feature = "openapi", schema(as = RouteBestStep))]
pub struct BestStep {
    #[doc = "What makes a branch the best: `latency` (the soonest recent answers: the\n\
        first token of streamed requests, the whole reply of others), `throughput`\n\
        (the most recent output tokens per second), `cost` (the cheapest for this\n\
        request at catalogue prices, counting the output the route's models wrote\n\
        lately) or `least_busy` (the fewest requests in flight at the gateway). A\n\
        branch counts with the first model the request reaches in it."]
    pub by: BestBy,
    #[doc = "The branches, 2 to 8. Without measurements they are tried in this order."]
    pub branches: Vec<BestBranch>,
    #[doc = "The step that takes over when every branch failed."]
    #[serde(default)]
    #[cfg_attr(feature = "openapi", schema(no_recursion))]
    pub fallback: Option<Box<Step>>,
    #[doc = "The failures that move on to the next best branch, and after the last\n\
        one to `fallback`. Defaults to `unavailable`, `limited` and `unsupported`."]
    #[serde(default = "default_fall_back_on")]
    pub fall_back_on: BTreeSet<Failure>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
#[cfg_attr(
    feature = "openapi",
    schema(description = "What a `best` step compares its branches by.")
)]
#[cfg_attr(feature = "openapi", schema(as = RouteBestBy))]
pub enum BestBy {
    Latency,
    Throughput,
    Cost,
    LeastBusy,
}

impl BestBy {
    pub fn as_str(self) -> &'static str {
        match self {
            BestBy::Latency => "latency",
            BestBy::Throughput => "throughput",
            BestBy::Cost => "cost",
            BestBy::LeastBusy => "least_busy",
        }
    }

    fn sampled(self) -> bool {
        matches!(self, BestBy::Latency | BestBy::Throughput)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
#[cfg_attr(
    feature = "openapi",
    schema(description = "A branch of a `best` step.")
)]
#[cfg_attr(feature = "openapi", schema(as = RouteBestBranch))]
pub struct BestBranch {
    #[doc = "The step for the requests this branch wins."]
    #[cfg_attr(feature = "openapi", schema(no_recursion))]
    pub step: Step,
}

/// What is known about a model when a `best` step compares its branches.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Numbers {
    /// This request's estimated cost in nano-dollars; none for a model without prices.
    pub cost: Option<u64>,
    /// The recent time to first token in milliseconds.
    pub latency: Option<Sampled>,
    /// The recent output tokens per second, times 1000.
    pub throughput: Option<Sampled>,
    pub in_flight: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sampled {
    pub value: u64,
    /// How many recent samples the value averages, older ones counting less.
    pub samples: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Scores {
    /// Whether the measurements could be read; a branch is only explored when they can.
    pub live: bool,
    pub models: BTreeMap<CatalogueModelId, Numbers>,
    /// Models the caller may not use: their branches carry no number and go last.
    pub unusable: BTreeSet<CatalogueModelId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub branch: usize,
    /// The first model the request reaches in the branch.
    pub model: Option<CatalogueModelId>,
    pub usable: bool,
    /// What the branch is ranked by, in the unit of the step's `by`; none when unknown.
    pub value: Option<u64>,
    pub samples: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ranking {
    /// The branches in the order the request tries them.
    pub order: Vec<usize>,
    /// Every branch in written order.
    pub candidates: Vec<Candidate>,
    /// Whether the first branch goes first to be measured rather than for its numbers.
    pub explored: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct RouteError {
    pub param: String,
    pub message: String,
}

fn refuse(path: &str, field: &str, message: &str) -> RouteError {
    let param = if field.is_empty() {
        path.to_owned()
    } else {
        format!("{path}.{field}")
    };
    RouteError {
        param,
        message: message.to_owned(),
    }
}

pub fn valid_header_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_HEADER_NAME
        && name.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || b"!#$%&'*+-.^_`|~".contains(&b)
        })
}

fn unique<T: Ord>(items: &[T]) -> bool {
    let mut seen = BTreeSet::new();
    items.iter().all(|i| seen.insert(i))
}

impl Step {
    pub fn model(model: CatalogueModelId) -> Step {
        Step::Model(ModelStep {
            model,
            fallback: None,
            fall_back_on: default_fall_back_on(),
            timeout_seconds: None,
            retries: None,
        })
    }

    pub fn validate(&self, known: &dyn Fn(CatalogueModelId) -> bool) -> Result<(), RouteError> {
        let mut steps = 0;
        self.check("route", 1, &mut steps, known)
    }

    fn check(
        &self,
        path: &str,
        depth: usize,
        steps: &mut usize,
        known: &dyn Fn(CatalogueModelId) -> bool,
    ) -> Result<(), RouteError> {
        *steps += 1;
        if *steps > MAX_STEPS {
            return Err(refuse(path, "", "A route has at most 32 steps."));
        }
        if depth > MAX_DEPTH {
            return Err(refuse(path, "", "A route is at most 12 steps deep."));
        }
        match self {
            Step::Model(m) => {
                if !known(m.model) {
                    return Err(refuse(
                        path,
                        "model",
                        "This model is not in the project's catalogue.",
                    ));
                }
                if m.timeout_seconds
                    .is_some_and(|s| s == 0 || s > MAX_TIMEOUT_SECONDS)
                {
                    return Err(refuse(
                        path,
                        "timeout_seconds",
                        "A timeout is 1 to 3600 seconds.",
                    ));
                }
                if m.retries.is_some_and(|r| r > MAX_RETRIES) {
                    return Err(refuse(
                        path,
                        "retries",
                        "A step tries its model again at most 3 times.",
                    ));
                }
                if let Some(f) = &m.fallback {
                    if m.fall_back_on.is_empty() {
                        return Err(refuse(
                            path,
                            "fall_back_on",
                            "Choose when this step falls back, or remove its fallback.",
                        ));
                    }
                    f.check(&format!("{path}.fallback"), depth + 1, steps, known)?;
                }
                Ok(())
            }
            Step::Condition(c) => {
                if c.rules.is_empty() || c.rules.len() > MAX_RULES {
                    return Err(refuse(path, "rules", "A condition has 1 to 10 rules."));
                }
                for (i, r) in c.rules.iter().enumerate() {
                    r.check(&format!("{path}.rules.{i}"))?;
                }
                c.then
                    .check(&format!("{path}.then"), depth + 1, steps, known)?;
                c.otherwise
                    .check(&format!("{path}.else"), depth + 1, steps, known)
            }
            Step::Split(s) => {
                match (s.by, s.header.as_deref()) {
                    (SplitBy::Header, Some(name)) => header_name(path, "header", name)?,
                    (SplitBy::Header, None) => {
                        return Err(refuse(path, "header", "Name the header this split reads."));
                    }
                    (_, Some(_)) => {
                        return Err(refuse(
                            path,
                            "header",
                            "Only a split by header reads a header; remove `header`.",
                        ));
                    }
                    (_, None) => {}
                }
                if s.branches.len() < MIN_BRANCHES || s.branches.len() > MAX_BRANCHES {
                    return Err(refuse(path, "branches", "A split has 2 to 8 branches."));
                }
                for (i, b) in s.branches.iter().enumerate() {
                    if b.weight == 0 || b.weight > 99 {
                        return Err(refuse(
                            &format!("{path}.branches.{i}"),
                            "weight",
                            "A branch's weight is 1 to 99 percent.",
                        ));
                    }
                }
                let total: u32 = s.branches.iter().map(|b| u32::from(b.weight)).sum();
                if total != 100 {
                    return Err(refuse(
                        path,
                        "branches",
                        "A split's weights add up to 100 percent.",
                    ));
                }
                for (i, b) in s.branches.iter().enumerate() {
                    b.step.check(
                        &format!("{path}.branches.{i}.step"),
                        depth + 1,
                        steps,
                        known,
                    )?;
                }
                Ok(())
            }
            Step::Best(b) => {
                if b.branches.len() < MIN_BRANCHES || b.branches.len() > MAX_BRANCHES {
                    return Err(refuse(
                        path,
                        "branches",
                        "A `best` step has 2 to 8 branches.",
                    ));
                }
                if b.fall_back_on.is_empty() {
                    return Err(refuse(
                        path,
                        "fall_back_on",
                        "Choose when this step moves on to its next branch.",
                    ));
                }
                for (i, branch) in b.branches.iter().enumerate() {
                    branch.step.check(
                        &format!("{path}.branches.{i}.step"),
                        depth + 1,
                        steps,
                        known,
                    )?;
                }
                if let Some(f) = &b.fallback {
                    f.check(&format!("{path}.fallback"), depth + 1, steps, known)?;
                }
                Ok(())
            }
        }
    }

    pub fn models(&self) -> BTreeSet<CatalogueModelId> {
        let mut out = BTreeSet::new();
        self.visit(&mut |m| {
            out.insert(m.model);
        });
        out
    }

    pub fn models_in_order(&self) -> Vec<CatalogueModelId> {
        let mut out = Vec::new();
        self.visit(&mut |m| {
            if !out.contains(&m.model) {
                out.push(m.model);
            }
        });
        out
    }

    pub fn uses(&self, model: CatalogueModelId) -> bool {
        let mut found = false;
        self.visit(&mut |m| found |= m.model == model);
        found
    }

    /// The paths of every step that calls `model`, in every branch and fallback, as a trace
    /// names them (`route`, `route.fallback`, `route.then`, `route.branches.0.step`).
    pub fn paths_of(&self, model: CatalogueModelId) -> Vec<String> {
        let mut out = Vec::new();
        self.collect_paths("route", model, &mut out);
        out
    }

    fn collect_paths(&self, path: &str, model: CatalogueModelId, out: &mut Vec<String>) {
        match self {
            Step::Model(m) => {
                if m.model == model {
                    out.push(path.to_owned());
                }
                if let Some(next) = &m.fallback {
                    next.collect_paths(&format!("{path}.fallback"), model, out);
                }
            }
            Step::Condition(c) => {
                c.then.collect_paths(&format!("{path}.then"), model, out);
                c.otherwise
                    .collect_paths(&format!("{path}.else"), model, out);
            }
            Step::Split(s) => {
                for (i, b) in s.branches.iter().enumerate() {
                    b.step
                        .collect_paths(&format!("{path}.branches.{i}.step"), model, out);
                }
            }
            Step::Best(b) => {
                for (i, branch) in b.branches.iter().enumerate() {
                    branch
                        .step
                        .collect_paths(&format!("{path}.branches.{i}.step"), model, out);
                }
                if let Some(next) = &b.fallback {
                    next.collect_paths(&format!("{path}.fallback"), model, out);
                }
            }
        }
    }

    /// Points every step that calls `from` at `to`; how many it changed.
    pub fn replace(&mut self, from: CatalogueModelId, to: CatalogueModelId) -> usize {
        match self {
            Step::Model(m) => {
                let here = usize::from(m.model == from);
                if here == 1 {
                    m.model = to;
                }
                here + m.fallback.as_mut().map_or(0, |f| f.replace(from, to))
            }
            Step::Condition(c) => c.then.replace(from, to) + c.otherwise.replace(from, to),
            Step::Split(s) => s
                .branches
                .iter_mut()
                .map(|b| b.step.replace(from, to))
                .sum(),
            Step::Best(b) => {
                b.branches
                    .iter_mut()
                    .map(|branch| branch.step.replace(from, to))
                    .sum::<usize>()
                    + b.fallback.as_mut().map_or(0, |f| f.replace(from, to))
            }
        }
    }

    fn visit(&self, f: &mut dyn FnMut(&ModelStep)) {
        match self {
            Step::Model(m) => {
                f(m);
                if let Some(next) = &m.fallback {
                    next.visit(f);
                }
            }
            Step::Condition(c) => {
                c.then.visit(f);
                c.otherwise.visit(f);
            }
            Step::Split(s) => {
                for b in &s.branches {
                    b.step.visit(f);
                }
            }
            Step::Best(b) => {
                for branch in &b.branches {
                    branch.step.visit(f);
                }
                if let Some(next) = &b.fallback {
                    next.visit(f);
                }
            }
        }
    }

    pub fn primary(&self) -> Option<CatalogueModelId> {
        match self {
            Step::Model(m) => Some(m.model),
            Step::Condition(c) => c.then.primary(),
            Step::Split(s) => s
                .branches
                .iter()
                .rev()
                .max_by_key(|b| b.weight)
                .and_then(|b| b.step.primary()),
            Step::Best(b) => b.branches.first().and_then(|branch| branch.step.primary()),
        }
    }

    /// The measurements the route's `best` steps compare by.
    pub fn compares_by(&self) -> Vec<BestBy> {
        let mut out = Vec::new();
        self.collect_by(&mut out);
        out
    }

    fn collect_by(&self, out: &mut Vec<BestBy>) {
        match self {
            Step::Model(m) => {
                if let Some(next) = &m.fallback {
                    next.collect_by(out);
                }
            }
            Step::Condition(c) => {
                c.then.collect_by(out);
                c.otherwise.collect_by(out);
            }
            Step::Split(s) => {
                for b in &s.branches {
                    b.step.collect_by(out);
                }
            }
            Step::Best(b) => {
                if !out.contains(&b.by) {
                    out.push(b.by);
                }
                for branch in &b.branches {
                    branch.step.collect_by(out);
                }
                if let Some(next) = &b.fallback {
                    next.collect_by(out);
                }
            }
        }
    }

    pub fn plan<'r>(&'r self, facts: &Facts<'_>) -> Vec<Planned<'r>> {
        let traced = self.trace(facts);
        let mut models_before = Vec::with_capacity(traced.len() + 1);
        let mut models = 0;
        for t in &traced {
            models_before.push(models);
            models += usize::from(matches!(t, Traced::Model { .. }));
        }
        models_before.push(models);
        let mut out = Vec::with_capacity(models);
        let mut passed = Vec::new();
        for t in traced {
            match t {
                Traced::Model { path, step, exits } => out.push(Planned {
                    step,
                    path,
                    exits: exits
                        .into_iter()
                        .filter_map(|e| {
                            let to = *models_before.get(e.to)?;
                            (to < models).then_some(Exit { on: e.on, to })
                        })
                        .collect(),
                    passed: std::mem::take(&mut passed),
                }),
                Traced::Best { path, by, ranking } => passed.push(Ranked { path, by, ranking }),
                Traced::Condition { .. } | Traced::Split { .. } => {}
            }
        }
        out
    }

    pub fn trace<'r>(&'r self, facts: &Facts<'_>) -> Vec<Traced<'r>> {
        let mut out = Vec::new();
        self.walk("route".to_owned(), facts, &[], &mut out);
        out
    }

    /// Every `best` step of the route ranked for the request, also those it doesn't reach.
    pub fn rankings(&self, facts: &Facts<'_>) -> Vec<Ranked> {
        let mut out = Vec::new();
        self.collect_rankings("route", facts, &mut out);
        out
    }

    fn collect_rankings(&self, path: &str, facts: &Facts<'_>, out: &mut Vec<Ranked>) {
        match self {
            Step::Model(m) => {
                if let Some(next) = &m.fallback {
                    next.collect_rankings(&format!("{path}.fallback"), facts, out);
                }
            }
            Step::Condition(c) => {
                c.then.collect_rankings(&format!("{path}.then"), facts, out);
                c.otherwise
                    .collect_rankings(&format!("{path}.else"), facts, out);
            }
            Step::Split(s) => {
                for (i, b) in s.branches.iter().enumerate() {
                    b.step
                        .collect_rankings(&format!("{path}.branches.{i}.step"), facts, out);
                }
            }
            Step::Best(b) => {
                out.push(Ranked {
                    path: path.to_owned(),
                    by: b.by,
                    ranking: b.rank(path, facts),
                });
                for (i, branch) in b.branches.iter().enumerate() {
                    branch
                        .step
                        .collect_rankings(&format!("{path}.branches.{i}.step"), facts, out);
                }
                if let Some(next) = &b.fallback {
                    next.collect_rankings(&format!("{path}.fallback"), facts, out);
                }
            }
        }
    }

    // `exits` are where a failure moves on to once it leaves this step, nearest first: the next
    // branch of each `best` step around it that has one. A model's own fallback comes before
    // them, so a failure its fallback doesn't take can still move to the next branch.
    fn walk<'r>(
        &'r self,
        path: String,
        facts: &Facts<'_>,
        exits: &[Exit<'r>],
        out: &mut Vec<Traced<'r>>,
    ) {
        match self {
            Step::Model(m) => {
                let next = format!("{path}.fallback");
                let mut own = Vec::with_capacity(exits.len() + 1);
                if m.fallback.is_some() {
                    own.push(Exit {
                        on: &m.fall_back_on,
                        to: out.len() + 1,
                    });
                }
                own.extend_from_slice(exits);
                out.push(Traced::Model {
                    path,
                    step: m,
                    exits: own,
                });
                if let Some(fallback) = &m.fallback {
                    fallback.walk(next, facts, exits, out);
                }
            }
            Step::Condition(c) => {
                let rules: Vec<bool> = c.rules.iter().map(|r| r.holds(facts)).collect();
                let holds = match c.matches {
                    Match::All => rules.iter().all(|r| *r),
                    Match::Any => rules.iter().any(|r| *r),
                };
                let (next, step) = if holds {
                    (format!("{path}.then"), &c.then)
                } else {
                    (format!("{path}.else"), &c.otherwise)
                };
                out.push(Traced::Condition { path, rules, holds });
                step.walk(next, facts, exits, out);
            }
            Step::Split(s) => {
                let draw = s.draw(&path, facts);
                let branch = s.branch_for(draw);
                if let Some(b) = s.branches.get(branch) {
                    let next = format!("{path}.branches.{branch}.step");
                    out.push(Traced::Split {
                        path,
                        branch,
                        weight: b.weight,
                        draw,
                    });
                    b.step.walk(next, facts, exits, out);
                }
            }
            Step::Best(b) => {
                let ranking = b.rank(&path, facts);
                let order = ranking.order.clone();
                let fallback = format!("{path}.fallback");
                let branches = path.clone();
                out.push(Traced::Best {
                    path,
                    by: b.by,
                    ranking,
                });
                for (at, i) in order.iter().enumerate() {
                    let Some(branch) = b.branches.get(*i) else {
                        continue;
                    };
                    let path = format!("{branches}.branches.{i}.step");
                    if at + 1 == order.len() && b.fallback.is_none() {
                        branch.step.walk(path, facts, exits, out);
                        continue;
                    }
                    let start = out.len();
                    let mut inner = Vec::with_capacity(exits.len() + 1);
                    inner.push(Exit {
                        on: &b.fall_back_on,
                        to: PENDING,
                    });
                    inner.extend_from_slice(exits);
                    branch.step.walk(path, facts, &inner, out);
                    let next = out.len();
                    for t in out.iter_mut().skip(start) {
                        if let Traced::Model { exits, .. } = t {
                            for e in exits.iter_mut() {
                                if e.to == PENDING && std::ptr::eq(e.on, &b.fall_back_on) {
                                    e.to = next;
                                }
                            }
                        }
                    }
                }
                if let Some(next) = &b.fallback {
                    next.walk(fallback, facts, exits, out);
                }
            }
        }
    }

    // The model a request reaches first in this step, without walking the branches it would
    // only reach after a failure: a `best` step ranks every branch by its first model.
    fn first(&self, path: &str, facts: &Facts<'_>) -> Option<CatalogueModelId> {
        match self {
            Step::Model(m) => Some(m.model),
            Step::Condition(c) if c.holds(facts) => c.then.first(&format!("{path}.then"), facts),
            Step::Condition(c) => c.otherwise.first(&format!("{path}.else"), facts),
            Step::Split(s) => {
                let i = s.pick(path, facts);
                s.branches
                    .get(i)?
                    .step
                    .first(&format!("{path}.branches.{i}.step"), facts)
            }
            Step::Best(b) => {
                let i = *b.rank(path, facts).order.first()?;
                b.branches
                    .get(i)?
                    .step
                    .first(&format!("{path}.branches.{i}.step"), facts)
            }
        }
    }
}

const PENDING: usize = usize::MAX;

impl BestStep {
    pub fn rank(&self, path: &str, facts: &Facts<'_>) -> Ranking {
        let candidates: Vec<Candidate> = self
            .branches
            .iter()
            .enumerate()
            .map(|(branch, b)| {
                let model = b
                    .step
                    .first(&format!("{path}.branches.{branch}.step"), facts);
                let usable = model.is_some_and(|m| !facts.scores.unusable.contains(&m));
                let numbers = model
                    .filter(|_| usable)
                    .and_then(|m| facts.scores.models.get(&m));
                let (value, samples) = match (self.by, numbers) {
                    (BestBy::Cost, Some(n)) => (n.cost, None),
                    (BestBy::LeastBusy, Some(n)) => (n.in_flight, None),
                    (BestBy::Latency, Some(n)) => split(n.latency),
                    (BestBy::Throughput, Some(n)) => split(n.throughput),
                    (_, None) => (None, None),
                };
                Candidate {
                    branch,
                    model,
                    usable,
                    value,
                    samples,
                }
            })
            .collect();
        let ranked = |c: &&Candidate| {
            c.value.is_some() && (!self.by.sampled() || c.samples.unwrap_or(0) >= MIN_SAMPLES)
        };
        let mut known: Vec<&Candidate> = candidates.iter().filter(ranked).collect();
        known.sort_by_key(|c| match self.by {
            BestBy::Throughput => u64::MAX - c.value.unwrap_or(0),
            _ => c.value.unwrap_or(u64::MAX),
        });
        let mut order: Vec<usize> = known.iter().map(|c| c.branch).collect();
        order.extend(
            candidates
                .iter()
                .filter(|c| !ranked(c) && c.usable)
                .map(|c| c.branch),
        );
        // A branch the caller may not use goes last, where the request skips it.
        order.extend(candidates.iter().filter(|c| !c.usable).map(|c| c.branch));
        let mut explored = false;
        if self.by.sampled() && facts.scores.live {
            let first = order.first().copied();
            let unmeasured: Vec<usize> = candidates
                .iter()
                .filter(|c| !ranked(c) && c.usable && Some(c.branch) != first)
                .map(|c| c.branch)
                .collect();
            let draw = self.draw(path, facts);
            if !unmeasured.is_empty() && draw % 100 < u64::from(EXPLORE_PERCENT) {
                let at = usize::try_from(draw / 100).unwrap_or(0) % unmeasured.len();
                if let Some(branch) = unmeasured.get(at).copied() {
                    order.retain(|b| *b != branch);
                    order.insert(0, branch);
                    explored = true;
                }
            }
        }
        Ranking {
            order,
            candidates,
            explored,
        }
    }

    // Drawn from the request, the alias and the step's path, so one request explores the
    // same branch on every gateway and each `best` step of a route draws on its own.
    fn draw(&self, path: &str, facts: &Facts<'_>) -> u64 {
        let mut hash = Sha256::new();
        hash.update(b"best");
        hash.update(facts.alias.as_bytes());
        hash.update(path.as_bytes());
        hash.update(facts.request.as_bytes());
        let digest = hash.finalize();
        let mut first = [0u8; 8];
        first.copy_from_slice(digest.get(..8).unwrap_or(&[0; 8]));
        u64::from_be_bytes(first)
    }
}

fn split(sampled: Option<Sampled>) -> (Option<u64>, Option<u32>) {
    (sampled.map(|s| s.value), sampled.map(|s| s.samples))
}

impl ConditionStep {
    pub fn holds(&self, facts: &Facts<'_>) -> bool {
        match self.matches {
            Match::All => self.rules.iter().all(|r| r.holds(facts)),
            Match::Any => self.rules.iter().any(|r| r.holds(facts)),
        }
    }
}

impl SplitStep {
    pub fn pick(&self, path: &str, facts: &Facts<'_>) -> usize {
        self.branch_for(self.draw(path, facts))
    }

    // The alias and the step's path make each split draw on its own; the subject keeps
    // a caller or a header value on one branch across requests.
    pub fn draw(&self, path: &str, facts: &Facts<'_>) -> u8 {
        let header = match (self.by, self.header.as_deref()) {
            (SplitBy::Header, Some(name)) => facts.headers.get_all(name).next(),
            _ => None,
        };
        let subject: &[u8] = match (self.by, &facts.caller, header) {
            (SplitBy::Caller, Some(caller), _) => caller.as_bytes(),
            (SplitBy::Header, _, Some(value)) => value.as_bytes(),
            _ => facts.request.as_bytes(),
        };
        let mut hash = Sha256::new();
        hash.update(facts.alias.as_bytes());
        hash.update(path.as_bytes());
        hash.update(subject);
        let digest = hash.finalize();
        let mut first = [0u8; 8];
        first.copy_from_slice(digest.get(..8).unwrap_or(&[0; 8]));
        u8::try_from(u64::from_be_bytes(first) % 100).unwrap_or(0)
    }

    pub fn branch_for(&self, draw: u8) -> usize {
        let mut upto = 0u32;
        for (i, b) in self.branches.iter().enumerate() {
            upto += u32::from(b.weight);
            if u32::from(draw) < upto {
                return i;
            }
        }
        self.branches.len().saturating_sub(1)
    }
}

impl Rule {
    fn check(&self, path: &str) -> Result<(), RouteError> {
        match self {
            Rule::Header(h) => {
                header_name(path, "name", &h.name)?;
                match (h.op, &h.value) {
                    (HeaderOp::Present | HeaderOp::Absent, None) => Ok(()),
                    (HeaderOp::Present | HeaderOp::Absent, Some(_)) => Err(refuse(
                        path,
                        "value",
                        "This rule only checks whether the header is sent; remove its value.",
                    )),
                    (_, Some(v))
                        if !v.is_empty()
                            && v.chars().count() <= MAX_HEADER_VALUE
                            && !v.chars().any(char::is_control) =>
                    {
                        Ok(())
                    }
                    _ => Err(refuse(
                        path,
                        "value",
                        "Give the header's value, up to 200 characters.",
                    )),
                }
            }
            Rule::Format(f) => {
                if f.value.is_empty() || !unique(&f.value) {
                    return Err(refuse(
                        path,
                        "value",
                        "Choose each format once, at least one.",
                    ));
                }
                Ok(())
            }
            Rule::Feature(_) => Ok(()),
            Rule::InputTokens(t) => {
                if t.value == 0 || t.value > MAX_INPUT_TOKENS {
                    return Err(refuse(path, "value", "Tokens are 1 to 10,000,000."));
                }
                Ok(())
            }
            Rule::Key(k) => ids(path, &k.value),
            Rule::Member(m) => ids(path, &m.value),
            Rule::ServiceAccount(s) => ids(path, &s.value),
        }
    }

    pub fn holds(&self, facts: &Facts<'_>) -> bool {
        match self {
            Rule::Header(h) => {
                let mut values = facts.headers.get_all(&h.name);
                match (h.op, h.value.as_deref()) {
                    (HeaderOp::Present, _) => values.next().is_some(),
                    (HeaderOp::Absent, _) => values.next().is_none(),
                    (HeaderOp::Equals, Some(v)) => values.any(|x| x == v),
                    (HeaderOp::NotEquals, Some(v)) => values.all(|x| x != v),
                    (HeaderOp::Contains, Some(v)) => values.any(|x| x.contains(v)),
                    (_, None) => false,
                }
            }
            Rule::Format(f) => member(f.op, facts.format.is_some_and(|x| f.value.contains(&x))),
            Rule::Feature(f) => {
                let used = facts.uses.contains(&f.value);
                match f.op {
                    UseOp::Used => used,
                    UseOp::NotUsed => !used,
                }
            }
            Rule::InputTokens(t) => match t.op {
                CmpOp::AtLeast => facts.input_tokens >= t.value,
                CmpOp::Below => facts.input_tokens < t.value,
            },
            Rule::Key(k) => member(k.op, facts.key.is_some_and(|id| k.value.contains(&id))),
            Rule::Member(m) => member(m.op, facts.member.is_some_and(|id| m.value.contains(&id))),
            Rule::ServiceAccount(s) => member(
                s.op,
                facts
                    .service_account
                    .is_some_and(|id| s.value.contains(&id)),
            ),
        }
    }
}

pub const MAX_TEST_HEADERS: usize = 20;

pub fn check_test_headers(at: &str, headers: &[(String, String)]) -> Result<(), RouteError> {
    if headers.len() > MAX_TEST_HEADERS {
        return Err(refuse(at, "", "Send up to 20 headers."));
    }
    for (i, (name, value)) in headers.iter().enumerate() {
        let path = format!("{at}.{i}");
        header_name(&path, "name", name)?;
        if value.chars().count() > MAX_HEADER_VALUE || value.chars().any(char::is_control) {
            return Err(refuse(
                &path,
                "value",
                "A header's value is up to 200 characters.",
            ));
        }
    }
    Ok(())
}

fn header_name(path: &str, field: &str, name: &str) -> Result<(), RouteError> {
    if !valid_header_name(name) {
        return Err(refuse(
            path,
            field,
            "A header name is a lowercase HTTP token of up to 100 characters.",
        ));
    }
    if SECRET_HEADERS.contains(&name) {
        return Err(refuse(
            path,
            field,
            "Routes can't read this header, since it carries credentials.",
        ));
    }
    Ok(())
}

fn ids<T: Ord>(path: &str, list: &[T]) -> Result<(), RouteError> {
    if list.is_empty() || list.len() > MAX_IDS || !unique(list) {
        return Err(refuse(path, "value", "List 1 to 100 entries, each once."));
    }
    Ok(())
}

fn member(op: SetOp, found: bool) -> bool {
    match op {
        SetOp::In => found,
        SetOp::NotIn => !found,
    }
}

/// Where a request moves on to when the model it tried fails for a reason in `on`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Exit<'r> {
    pub on: &'r BTreeSet<Failure>,
    /// In a trace, the index of the entry it moves on to; in a plan, of the model.
    pub to: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Traced<'r> {
    Model {
        path: String,
        step: &'r ModelStep,
        /// Nearest first: the model's own fallback, then the next branch of each `best` step
        /// around it.
        exits: Vec<Exit<'r>>,
    },
    Condition {
        path: String,
        rules: Vec<bool>,
        holds: bool,
    },
    Split {
        path: String,
        branch: usize,
        weight: u8,
        draw: u8,
    },
    Best {
        path: String,
        by: BestBy,
        ranking: Ranking,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Planned<'r> {
    pub step: &'r ModelStep,
    pub path: String,
    pub exits: Vec<Exit<'r>>,
    /// The `best` steps a request passes between the model before this one and this one.
    pub passed: Vec<Ranked>,
}

impl Planned<'_> {
    /// The index of the model a failure for `why` moves on to; none when it ends the route.
    pub fn next(&self, why: Failure) -> Option<usize> {
        self.exits
            .iter()
            .find(|e| e.on.contains(&why))
            .map(|e| e.to)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ranked {
    pub path: String,
    pub by: BestBy,
    pub ranking: Ranking,
}

#[derive(Clone, Copy, Debug)]
pub struct Facts<'a> {
    pub alias: Uuid,
    pub request: Uuid,
    pub caller: Option<Uuid>,
    pub format: Option<AppFormat>,
    pub headers: &'a HeaderList,
    pub uses: &'a BTreeSet<Feature>,
    pub input_tokens: u64,
    pub scores: &'a Scores,
    pub key: Option<ApiKeyId>,
    pub member: Option<UserId>,
    pub service_account: Option<ServiceAccountId>,
}

pub fn features_of(request: &Request) -> BTreeSet<Feature> {
    let mut out = BTreeSet::new();
    if let Request::Generate(g) | Request::CountTokens(g) = request {
        let caps = g.required_capabilities();
        for (on, feature) in [
            (caps.images, Feature::Images),
            (caps.pdf, Feature::Pdfs),
            (caps.tools, Feature::Tools),
            (caps.reasoning, Feature::Reasoning),
            (caps.json_schema, Feature::StructuredOutput),
            (caps.streaming, Feature::Streaming),
        ] {
            if on {
                out.insert(feature);
            }
        }
    }
    out
}

#[cfg(test)]
#[path = "route_tests.rs"]
mod tests;
