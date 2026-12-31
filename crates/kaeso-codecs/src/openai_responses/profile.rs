use super::history::looks_encrypted;
use crate::ToolSchemaRoot;
use crate::cross::openai_encrypted;

/// How a provider's OpenAI Responses API differs from OpenAI's own.
///
/// [`ResponsesProfile::OPENAI`] sends a request as the app wrote it. Other providers
/// start from [`ResponsesProfile::compatible`] and switch off what they refuse.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct ResponsesProfile {
    /// The provider's name, used in error messages.
    pub provider: &'static str,
    /// Whether `namespace` tools reach the provider; otherwise they become function tools.
    pub tool_namespaces: bool,
    /// Whether freeform `custom` tools, such as Codex's `apply_patch`, reach the provider;
    /// otherwise they become function tools with one string argument, `input`.
    pub custom_tools: bool,
    /// The shape of the hosted `web_search` tool the provider takes.
    pub web_search: WebSearchTool,
    /// How reasoning items the app sends back are written.
    pub reasoning_replay: ReasoningReplay,
    /// Whether reasoning items with OpenAI's `encrypted_content` reach the provider;
    /// otherwise they are left out.
    pub openai_encrypted_reasoning: bool,
    /// Whether reasoning items with any `encrypted_content` reach the provider, its own too.
    pub encrypted_reasoning: bool,
    /// Whether a reasoning item whose `encrypted_content` can't be sent still goes with its text
    /// or summary; otherwise the whole item is left out.
    pub readable_reasoning: bool,
    /// Whether the provider refuses a reasoning item without text in its `content`. Such an item
    /// goes with its summary there, and is left out if it has none.
    pub reasoning_needs_text: bool,
    /// What the provider takes at the root of a function tool's parameter schema.
    pub tool_schema_root: ToolSchemaRoot,
    /// Which input item types reach the provider.
    pub input_items: InputItems,
    /// Whether the provider takes `tool_choice` in a request without tools; otherwise `auto`
    /// and `none` are left out of such a request and a choice that forces a tool is refused.
    pub tool_choice_without_tools: bool,
    /// Whether the provider keeps responses an API key asks it to store, and continues them
    /// from `previous_response_id`; `store` is on unless the request turns it off.
    pub stores_responses: bool,
    /// Whether the provider runs OpenAI's hosted tools, such as `web_search` or `file_search`.
    /// Otherwise a web search is left out, as for Chat Completions, and any other hosted tool is
    /// refused.
    pub hosted_tools: bool,
    /// Whether the provider may read what OpenAI makes itself in a conversation: the summary of a
    /// compacted one and generated images. Otherwise a message says what stood there.
    pub openai_items: bool,
    /// The starts of the ids of models that refuse function tools with `strict: true`; their
    /// tools go without it.
    pub loose_tools: &'static [&'static str],
}

/// Which input item types a Responses provider takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum InputItems {
    /// Every type, as the app wrote it.
    AsSent,
    /// Every type but what only OpenAI reads, Codex's `agent_message` and a
    /// `function_call_output` without a `call_id`: each becomes a message.
    WithoutAgentMessages,
    /// Only these types. What only OpenAI reads becomes a message, as for
    /// [`InputItems::WithoutAgentMessages`], Codex's `local_shell_call` and
    /// `local_shell_call_output` become a function call and its output, and any other type
    /// is refused before the request is sent.
    Only(&'static [&'static str]),
}

/// The input item types xAI's Responses API takes: the types its 422 lists for any other
/// type (from a production refusal on 2026-10-29), and `custom_tool_call_output`, which
/// that list leaves out but xAI answered in
/// `providers/xai/responses/recorded-codex-gpt-history.json`.
pub const XAI_INPUT_ITEMS: &[&str] = &[
    "message",
    "reasoning",
    "function_call",
    "function_call_output",
    "shell_call",
    "shell_call_output",
    "web_search_call",
    "file_search_call",
    "code_interpreter_call",
    "mcp_call",
    "custom_tool_call",
    "custom_tool_call_output",
    "image_generation_call",
    "compaction",
];

/// The hosted `web_search` tool a Responses provider takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum WebSearchTool {
    /// OpenAI's tool, sent as the app wrote it.
    AsSent,
    /// xAI's tool: `filters`, `enable_image_understanding` and `enable_image_search`, and
    /// no `external_web_access`.
    Xai,
}

/// How reasoning items the app sends back reach a Responses provider.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ReasoningReplay {
    /// As the app wrote them.
    AsSent,
    /// Without an explicit `content: null`.
    WithoutNullContent,
}

impl ResponsesProfile {
    /// OpenAI's Responses API.
    pub const OPENAI: ResponsesProfile = ResponsesProfile {
        provider: "OpenAI",
        tool_namespaces: true,
        custom_tools: true,
        web_search: WebSearchTool::AsSent,
        reasoning_replay: ReasoningReplay::AsSent,
        openai_encrypted_reasoning: true,
        encrypted_reasoning: true,
        readable_reasoning: false,
        reasoning_needs_text: false,
        tool_schema_root: ToolSchemaRoot::AsSent,
        input_items: InputItems::AsSent,
        tool_choice_without_tools: true,
        stores_responses: true,
        hosted_tools: true,
        openai_items: true,
        loose_tools: &[],
    };

    /// Another provider's Responses API: as OpenAI's, but without tool namespaces, freeform
    /// tools, tool search, Codex's agent messages, function outputs without a call, compacted
    /// conversations, generated images and `tool_choice` in a request without tools, which only
    /// OpenAI takes.
    pub const fn compatible(provider: &'static str) -> Self {
        ResponsesProfile {
            provider,
            tool_namespaces: false,
            custom_tools: false,
            input_items: InputItems::WithoutAgentMessages,
            tool_choice_without_tools: false,
            stores_responses: false,
            openai_items: false,
            ..ResponsesProfile::OPENAI
        }
    }

    /// Whether the provider isn't OpenAI but writes `encrypted_content` that can't be told from
    /// OpenAI's, as a gateway's GPT models and Grok do.
    pub(crate) const fn may_encrypt_like_openai(&self) -> bool {
        self.openai_encrypted_reasoning && !self.openai_items
    }

    /// The provider takes only xAI's input item types, [`XAI_INPUT_ITEMS`].
    #[must_use]
    pub const fn xai_input_items(mut self) -> Self {
        self.input_items = InputItems::Only(XAI_INPUT_ITEMS);
        self
    }

    /// The provider may be OpenAI at an address of its own, such as a proxy's
    /// ([`ResponsesProfile::openai_items`]).
    #[must_use]
    pub const fn openai_items(mut self) -> Self {
        self.openai_items = true;
        self
    }

    /// The provider takes xAI's hosted `web_search` tool.
    #[must_use]
    pub const fn xai_web_search(mut self) -> Self {
        self.web_search = WebSearchTool::Xai;
        self
    }

    /// The provider refuses reasoning items with `content: null`.
    #[must_use]
    pub const fn without_null_reasoning_content(mut self) -> Self {
        self.reasoning_replay = ReasoningReplay::WithoutNullContent;
        self
    }

    /// Whether the provider takes this `encrypted_content` of a reasoning item. OpenAI's is one
    /// unbroken run of base64, unlike the plain text Ollama writes there.
    pub(crate) fn takes_encrypted(&self, data: &str) -> bool {
        let openais = openai_encrypted(data);
        self.encrypted_reasoning
            && match self.input_items {
                InputItems::AsSent => openais || looks_encrypted(data),
                _ => self.openai_encrypted_reasoning || !openais,
            }
    }

    /// The provider refuses reasoning items with any `encrypted_content`, and writes none.
    #[must_use]
    pub const fn without_encrypted_reasoning(mut self) -> Self {
        self.encrypted_reasoning = false;
        self.without_openai_encrypted_reasoning()
    }

    /// The provider reads the text of reasoning items without `encrypted_content`.
    #[must_use]
    pub const fn with_readable_reasoning(mut self) -> Self {
        self.readable_reasoning = true;
        self
    }

    /// The provider refuses reasoning items without text in their `content`
    /// ([`ResponsesProfile::reasoning_needs_text`]).
    #[must_use]
    pub const fn reasoning_needs_text(mut self) -> Self {
        self.reasoning_needs_text = true;
        self
    }

    /// The provider refuses OpenAI's encrypted reasoning, so reasoning items the app sends
    /// back with it are left out, and writes nothing that could be taken for it, so its own
    /// reaches apps unsealed.
    #[must_use]
    pub const fn without_openai_encrypted_reasoning(mut self) -> Self {
        self.openai_encrypted_reasoning = false;
        self
    }

    /// The provider ignores OpenAI's hosted tools ([`ResponsesProfile::hosted_tools`]).
    #[must_use]
    pub const fn without_hosted_tools(mut self) -> Self {
        self.hosted_tools = false;
        self
    }

    /// Models whose ids start with one of `prefixes` refuse strict tools
    /// ([`ResponsesProfile::loose_tools`]).
    #[must_use]
    pub const fn loose_tools(mut self, prefixes: &'static [&'static str]) -> Self {
        self.loose_tools = prefixes;
        self
    }

    /// What the provider takes at the root of a function tool's parameter schema; Kaeso
    /// merges other roots into one object schema.
    #[must_use]
    pub const fn tool_schema_root(mut self, root: ToolSchemaRoot) -> Self {
        self.tool_schema_root = root;
        self
    }
}
