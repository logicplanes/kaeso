use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::LazyLock;

use regex::Regex;

/// The client of a request whose user agent names none of [`CLIENTS`].
pub const OTHER_CLIENT: &str = "other";

/// The client of the requests Kaeso sends itself, and of its apps.
const KAESO: &str = "kaeso";

/// Where the requests Kaeso sends itself come from; they carry no user agent.
const OWN_SOURCES: [&str; 2] = ["eval", "route"];

/// A client app, and what its user agent says. A user agent lists products, the most significant
/// first (RFC 9110, section 10.1.5), so an app counts wherever it stands, and an SDK or HTTP
/// library only when nothing stands before it: `MyApp/1.0 ai-sdk/7.0` is MyApp.
///
/// All names are lowercase and compared without case.
struct Client {
    id: &'static str,
    name: &'static str,
    /// What the user agent starts with, whatever follows.
    starts: &'static [&'static str],
    /// Whole products, at any place outside a comment; after the first only with a version, so a
    /// word of another product's name isn't one.
    anywhere: &'static [&'static str],
    /// Whole products, at the first place.
    first: &'static [&'static str],
}

const fn app(id: &'static str, name: &'static str, anywhere: &'static [&'static str]) -> Client {
    Client {
        id,
        name,
        starts: &[],
        anywhere,
        first: &[],
    }
}

const fn library(id: &'static str, name: &'static str, first: &'static [&'static str]) -> Client {
    Client {
        id,
        name,
        starts: &[],
        anywhere: &[],
        first,
    }
}

/// The browsers' names come from [`BROWSERS`] instead: an app built on a web view sends a
/// browser's user agent with its own product in it.
const fn browser(id: &'static str, name: &'static str) -> Client {
    library(id, name, &[])
}

const CLIENTS: &[Client] = &[
    Client {
        starts: &["codex_", "codex "],
        ..app("codex", "Codex", &["codex-tui", "codex"])
    },
    app("claude-code", "Claude Code", &["claude-cli", "claude-code"]),
    app(
        "grok-build",
        "Grok Build",
        &[
            "grok-shell",
            "grok-pager",
            "grok-tui",
            "grok-cli",
            "grok-desktop",
            "grok-code-extension",
            "cursor",
        ],
    ),
    app("github-copilot", "GitHub Copilot", &["githubcopilotchat"]),
    app("opencode", "OpenCode", &["opencode"]),
    Client {
        starts: &["geminicli"],
        ..app("gemini-cli", "Gemini CLI", &["gemini-cli"])
    },
    Client {
        starts: &["antigravity"],
        ..app("antigravity", "Antigravity", &[])
    },
    app("qwen-code", "Qwen Code", &["qwencode"]),
    app("kimi-code", "Kimi Code CLI", &["kimicli"]),
    Client {
        starts: &["mistral-client-python/mistral-vibe"],
        ..app("mistral-vibe", "Mistral Vibe", &["mistral-vibe"])
    },
    app("kilo-code", "Kilo Code", &["kilo-code"]),
    app("roo-code", "Roo Code", &["roocode", "roo-code"]),
    app("cline", "Cline", &["cline"]),
    app("continue", "Continue", &["continue"]),
    app("crush", "Crush", &["charm-crush"]),
    app("goose", "goose", &["goose"]),
    app("zed", "Zed", &["zed"]),
    app("pi", "Pi", &["pi"]),
    app("letta-code", "Letta Code", &["letta-code"]),
    app("gptme", "gptme", &["gptme"]),
    app("openclaw", "OpenClaw", &["openclaw"]),
    app(
        "hermes-agent",
        "Hermes Agent",
        &["hermesagent", "hermes-agent", "hermes-cli"],
    ),
    app("open-webui", "Open WebUI", &["open-webui"]),
    app("lobehub", "LobeHub", &["lobehub", "lobehub desktop"]),
    app("anythingllm", "AnythingLLM", &["anythingllm"]),
    app("jan", "Jan", &["jan-agent", "jan"]),
    app("n8n", "n8n", &["n8n"]),
    Client {
        starts: &["litellm"],
        ..app("litellm", "LiteLLM", &[])
    },
    app("bifrost", "Bifrost", &["bifrost"]),
    app("kaeso-gateway", "Kaeso gateway", &["kaeso-gateway"]),
    app(KAESO, "Kaeso", &["kaeso"]),
    library(
        "openai-agents-python",
        "OpenAI Agents SDK for Python",
        &["agents/python"],
    ),
    library(
        "openai-agents-js",
        "OpenAI Agents SDK for JavaScript",
        &["agents/javascript"],
    ),
    app(
        "google-adk",
        "Agent Development Kit",
        &["google-adk", "google-adk-eval"],
    ),
    library(
        "langchain",
        "LangChain",
        &[
            "langchain",
            "langchain-anthropic",
            "langchain-partner-python-azure-openai",
            "langchain-typesafe",
        ],
    ),
    library(
        "langchain-js",
        "LangChain.js",
        &[
            "langchainjs",
            "langchainjs-openai",
            "langchainjs-azure-openai",
            "langchainjs-google",
        ],
    ),
    library(
        "langchain4j",
        "LangChain4j",
        &["langchain4j-azure-openai", "langchain4j-mistral-ai"],
    ),
    library("pydantic-ai", "Pydantic AI", &["pydantic-ai"]),
    library("dspy", "DSPy", &["dspy"]),
    library("mastra", "Mastra", &["mastra"]),
    library("instructor", "Instructor", &["instructor"]),
    library("autogen", "AutoGen", &["autogen-python"]),
    library(
        "semantic-kernel",
        "Semantic Kernel",
        &["semantic-kernel", "semantic-kernel-python"],
    ),
    library(
        "agent-framework",
        "Microsoft Agent Framework",
        &["agent-framework-python", "agent-framework-dotnet"],
    ),
    library("spring-ai", "Spring AI", &["spring-ai-anthropic-sdk"]),
    library("fantasy", "Fantasy", &["charm-fantasy"]),
    Client {
        starts: &["ai-sdk-"],
        ..library("ai-sdk", "AI SDK", &["ai", "ai-sdk"])
    },
    library(
        "openai-python",
        "OpenAI Python SDK",
        &[
            "openai/python",
            "asyncopenai/python",
            "azureopenai/python",
            "asyncazureopenai/python",
            "openai-python",
        ],
    ),
    library(
        "openai-js",
        "OpenAI Node.js SDK",
        &["openai/js", "azureopenai/js"],
    ),
    library("openai-go", "OpenAI Go SDK", &["openai/go"]),
    library(
        "openai-java",
        "OpenAI Java SDK",
        &["openaiclientimpl/java", "openaiclientasyncimpl/java"],
    ),
    library("openai-ruby", "OpenAI Ruby SDK", &["openai::client/ruby"]),
    library(
        "anthropic-python",
        "Anthropic Python SDK",
        &["anthropic/python", "asyncanthropic/python"],
    ),
    library("anthropic-js", "Anthropic Node.js SDK", &["anthropic/js"]),
    library("anthropic-go", "Anthropic Go SDK", &["anthropic/go"]),
    library(
        "anthropic-java",
        "Anthropic Java SDK",
        &["anthropicclientimpl/java", "anthropicclientasyncimpl/java"],
    ),
    library(
        "anthropic-ruby",
        "Anthropic Ruby SDK",
        &["anthropic::client/ruby"],
    ),
    library("anthropic-php", "Anthropic PHP SDK", &["anthropic/php"]),
    library(
        "anthropic-csharp",
        "Anthropic C# SDK",
        &["anthropicclient/c#"],
    ),
    library("google-genai", "Google Gen AI SDK", &["google-genai-sdk"]),
    library(
        "mistral-python",
        "Mistral Python SDK",
        &["mistral-client-python"],
    ),
    library("cohere-python", "Cohere Python SDK", &["cohere"]),
    library("ollama-python", "Ollama Python", &["ollama-python"]),
    library("ollama-js", "Ollama JavaScript", &["ollama-js"]),
    app("huggingface-hub", "Hugging Face Hub", &["hf_hub"]),
    library(
        "huggingface-inference",
        "Hugging Face Inference",
        &["@huggingface/inference"],
    ),
    library("python-requests", "Requests", &["python-requests"]),
    library("httpx", "HTTPX", &["python-httpx"]),
    library("aiohttp", "aiohttp", &["aiohttp"]),
    library("urllib3", "urllib3", &["python-urllib3"]),
    library("python-urllib", "Python urllib", &["python-urllib"]),
    library("node", "Node.js", &["node"]),
    library("undici", "undici", &["undici"]),
    library("node-fetch", "node-fetch", &["node-fetch"]),
    library("axios", "axios", &["axios"]),
    library("got", "Got", &["got"]),
    library("bun", "Bun", &["bun"]),
    library("deno", "Deno", &["deno"]),
    library("go-http", "Go net/http", &["go-http-client"]),
    library("java-http", "Java HttpClient", &["java-http-client"]),
    library("okhttp", "OkHttp", &["okhttp"]),
    library(
        "apache-httpclient",
        "Apache HttpClient",
        &["apache-httpclient", "apache-httpasyncclient"],
    ),
    library("faraday", "Faraday", &["faraday"]),
    library("guzzle", "Guzzle", &["guzzlehttp"]),
    library("curl", "curl", &["curl"]),
    library("wget", "Wget", &["wget"]),
    library("httpie", "HTTPie", &["httpie"]),
    library("hurl", "Hurl", &["hurl"]),
    library("k6", "Grafana k6", &["grafana k6"]),
    library("postman", "Postman", &["postmanruntime"]),
    library("insomnia", "Insomnia", &["insomnia"]),
    library("bruno", "Bruno", &["bruno-runtime"]),
    browser("chrome", "Chrome"),
    browser("safari", "Safari"),
    browser("firefox", "Firefox"),
    browser("edge", "Edge"),
];

/// The browsers' own products, as [`patterns`] captures them.
const BROWSERS: [(&str, &str); 8] = [
    ("chrome", "chrome"),
    ("crios", "chrome"),
    ("safari", "safari"),
    ("firefox", "firefox"),
    ("fxios", "firefox"),
    ("edg", "edge"),
    ("edga", "edge"),
    ("edgios", "edge"),
];

// Comments say what a client runs on, never which it is; `Mozilla/5.0 (compatible; n8n/1.2; …)`
// is the one form that names the client in one.
const COMMENTS: &str = "(?i)mozilla/5[.]0 [(]compatible; |[(][^()]*[)]";

/// Every client id the filter takes, in the order of the table, then `other`.
pub fn client_names() -> Vec<&'static str> {
    CLIENTS.iter().map(|c| c.id).chain([OTHER_CLIENT]).collect()
}

/// A client's name as its owner writes it; none for `other` and an id that isn't in the table.
pub fn client_label(id: &str) -> Option<&'static str> {
    CLIENTS.iter().find(|c| c.id == id).map(|c| c.name)
}

fn alternatives(lists: &[fn(&Client) -> &'static [&'static str]]) -> String {
    let mut names: Vec<String> = CLIENTS
        .iter()
        .flat_map(|c| lists.iter().flat_map(move |of| of(c)))
        .map(|n| n.replace('.', "[.]"))
        .collect();
    // The first alternative wins, and `lobehub desktop` must not end at `lobehub`.
    names.sort_by_key(|n| std::cmp::Reverse(n.len()));
    names.join("|")
}

/// Patterns from the start of the lowercase user agent without its comments, for Rust and
/// ClickHouse alike: the first that matches names the client with its one group.
fn patterns() -> [String; 5] {
    let starts = alternatives(&[|c| c.starts]);
    let anywhere = alternatives(&[|c| c.anywhere]);
    let first = alternatives(&[|c| c.anywhere, |c| c.first]);
    let web = " *mozilla/[0-9.]+ +(?:applewebkit|gecko)/[0-9.]+ +";
    let part = "(?:chrome|version|mobile|safari)(?:/[0-9a-z.]+)?";
    [
        format!(" *({starts})"),
        format!("(?:.* )??({anywhere})/"),
        format!(" *(?:python/[0-9.]+ +)?({first})(?:[/;,]| *$| +v?[0-9]| +[^ /]+/)"),
        format!(
            "{web}(?:{part} +)*(edg|edga|edgios|crios|fxios|firefox|{KAESO})(?:/[0-9.]+)?(?: +{part})* *$"
        ),
        format!(
            "{web}(?:version/[0-9.]+ +(?:mobile/[0-9a-z]+ +)?)?(chrome|safari)/[0-9.]+(?: +mobile)?(?: +safari/[0-9.]+)? *$"
        ),
    ]
}

/// What [`patterns`] can capture, and the client it stands for.
fn captured() -> impl Iterator<Item = (&'static str, &'static str)> {
    CLIENTS
        .iter()
        .flat_map(|c| {
            [c.starts, c.anywhere, c.first]
                .into_iter()
                .flatten()
                .map(|n| (*n, c.id))
        })
        .chain(BROWSERS)
}

struct Patterns {
    comments: Regex,
    clients: Vec<Regex>,
}

// Every pattern is this file's own text, and the tests build them.
static PATTERNS: LazyLock<Option<Patterns>> = LazyLock::new(|| {
    Some(Patterns {
        comments: Regex::new(COMMENTS).ok()?,
        clients: patterns()
            .iter()
            .map(|p| Regex::new(&format!("(?s)^{p}")).ok())
            .collect::<Option<_>>()?,
    })
});

struct Named<'a> {
    id: &'static str,
    /// The user agent without its comments, and where in it the client's own name ends.
    products: std::borrow::Cow<'a, str>,
    end: usize,
}

fn named(ua: &str) -> Option<Named<'_>> {
    let patterns = PATTERNS.as_ref()?;
    let products = patterns.comments.replace_all(ua, " ");
    // ASCII letters alone change, so a place in one is the same place in the other.
    let lower = products.to_ascii_lowercase();
    let found = patterns
        .clients
        .iter()
        .find_map(|p| p.captures(&lower)?.get(1))?;
    let (name, end) = (found.as_str().to_owned(), found.end());
    let id = captured().find(|(n, _)| *n == name)?.1;
    Some(Named { id, products, end })
}

/// The client app of a request, by its user agent and its source: empty without a user agent,
/// unless Kaeso sent the request itself, and `other` for one not in the table.
pub fn client_of(ua: &str, source: &str) -> &'static str {
    if ua.is_empty() {
        return if OWN_SOURCES.contains(&source) {
            KAESO
        } else {
            ""
        };
    }
    named(ua).map_or(OTHER_CLIENT, |n| n.id)
}

/// The client of a request: its id, and what people read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClientSeen {
    /// As [`client_of`] gives it.
    pub id: &'static str,
    /// A client of the table by its name, any other by its product's; none when the user agent
    /// names no product.
    pub name: Option<String>,
    /// The version beside the product that gave the name, such as `0.59.0`.
    pub version: Option<String>,
}

const MAX_CLIENT_NAME: usize = 48;
const MAX_CLIENT_VERSION: usize = 40;

/// Products every browser and web view names, and the runtime in front of a library.
const NOT_A_CLIENT: [&str; 11] = [
    "mozilla",
    "applewebkit",
    "gecko",
    "version",
    "mobile",
    "chrome",
    "safari",
    "electron",
    "python",
    "unknown",
    "+",
];

const REMEMBERED: usize = 64;
const REMEMBERED_LENGTH: usize = 256;

thread_local! {
    // The rows of a log page or an export repeat a few user agents, and a match costs about as
    // much as writing the rest of the row.
    static SEEN: RefCell<HashMap<String, ClientSeen>> = RefCell::default();
}

/// [`client_of`] with the name and version people read.
pub fn client_seen(ua: &str, source: &str) -> ClientSeen {
    if ua.is_empty() {
        let id = client_of(ua, source);
        return ClientSeen {
            id,
            name: client_label(id).map(str::to_owned),
            version: None,
        };
    }
    if let Some(seen) = SEEN.with_borrow(|seen| seen.get(ua).cloned()) {
        return seen;
    }
    let seen = read(ua);
    if ua.len() <= REMEMBERED_LENGTH {
        SEEN.with_borrow_mut(|all| {
            if all.len() >= REMEMBERED {
                all.clear();
            }
            all.insert(ua.to_owned(), seen.clone());
        });
    }
    seen
}

fn read(ua: &str) -> ClientSeen {
    if let Some(n) = named(ua) {
        // Safari's own number is its engine's; its version stands under a product of that name.
        let version = if n.id == "safari" {
            n.products
                .split_once("Version")
                .and_then(|(_, rest)| version_in(rest))
        } else {
            n.products.get(n.end..).and_then(version_in)
        };
        return ClientSeen {
            id: n.id,
            name: client_label(n.id).map(str::to_owned),
            version: version.and_then(|v| shown(v, MAX_CLIENT_VERSION)),
        };
    }
    let (name, version) = PATTERNS
        .as_ref()
        .map(|p| unlisted(&p.comments.replace_all(ua, " ")))
        .unwrap_or_default();
    ClientSeen {
        id: OTHER_CLIENT,
        name,
        version,
    }
}

/// The first product of a user agent that isn't one every browser names: `Studio Desktop/2.1
/// (…)` is Studio Desktop, version 2.1.
fn unlisted(products: &str) -> (Option<String>, Option<String>) {
    let mut words = products.split([' ', ';', ',']).filter(|w| !w.is_empty());
    let Some(first) = words.by_ref().find(|w| {
        let name = w.split('/').next().unwrap_or_default().to_ascii_lowercase();
        w.contains(char::is_alphanumeric) && !NOT_A_CLIENT.contains(&name.as_str())
    }) else {
        return (None, None);
    };
    let mut name = first.split('/').next().unwrap_or_default().to_owned();
    let mut version = version_in(first.get(name.len()..).unwrap_or_default());
    if !first.contains('/') {
        for word in words {
            if let Some(v) = numbered(word) {
                version = Some(v);
                break;
            }
            let part = word.split('/').next().unwrap_or_default();
            name.push(' ');
            name.push_str(part);
            if word.contains('/') {
                version = version_in(word.get(part.len()..).unwrap_or_default());
                break;
            }
        }
    } else if version.is_none() {
        version = words.next().and_then(numbered);
    }
    (
        shown(&name, MAX_CLIENT_NAME),
        version.and_then(|v| shown(v, MAX_CLIENT_VERSION)),
    )
}

/// A word that is a version, without the `v` some put before it.
fn numbered(word: &str) -> Option<&str> {
    let bare = word.strip_prefix(['v', 'V']).unwrap_or(word);
    bare.starts_with(|c: char| c.is_ascii_digit())
        .then_some(bare)
}

/// The version in what follows a product's name: the first part of the product that starts with
/// a digit, as in `/latest/2.4.6/cli`, or the next word when it is one, as in ` 2.9.0`.
fn version_in(rest: &str) -> Option<&str> {
    let word = rest
        .trim_start_matches(' ')
        .split([' ', ';', ','])
        .next()
        .unwrap_or_default();
    if rest.starts_with(' ') {
        return numbered(word);
    }
    word.split('/').find_map(numbered)
}

/// Text a client wrote about itself, safe beside Kaeso's own: on one line, cut to `max`
/// characters, and without the characters that hide or reorder what stands around them.
fn shown(text: &str, max: usize) -> Option<String> {
    let hidden = |c: char| {
        c.is_control()
            || matches!(c, '\u{ad}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{180e}'
                | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}'
                | '\u{3164}' | '\u{feff}' | '\u{ffa0}' | '\u{fff0}'..='\u{fffb}'
                | '\u{e0000}'..='\u{e0fff}')
    };
    let clean: String = text.chars().filter(|c| !hidden(*c)).collect();
    let clean = clean.trim();
    if !clean.contains(char::is_alphanumeric) {
        return None;
    }
    Some(if clean.chars().count() > max {
        let cut: String = clean.chars().take(max - 1).collect();
        format!("{}…", cut.trim_end())
    } else {
        clean.to_owned()
    })
}

/// [`client_of`] in SQL, over the columns `user_agent` and `source`, so entries logged before a
/// client was added get its name too.
///
/// Each pattern in turn puts the name it captures in place of the whole user agent, behind a
/// capital letter that no later pattern matches, the user agent being in lowercase. As a chain
/// of functions of one column it runs once for each distinct user agent of a block; joined by
/// `multiIf` or `coalesce` it would run for every row. No text of the table holds a quote, and
/// `??` is how the ClickHouse client writes a question mark that isn't a bound value.
pub static CLIENT_SQL: LazyLock<String> = LazyLock::new(|| {
    let products =
        format!("lower(replaceRegexpAll(toLowCardinality(user_agent), '{COMMENTS}', ' '))");
    let found = patterns().iter().fold(products, |ua, p| {
        format!(r"replaceRegexpOne({ua}, '(?s)^{p}.*$', 'N\\1')")
    });
    let own = OWN_SOURCES.map(|s| format!("'{s}'")).join(", ");
    let (names, ids): (Vec<String>, Vec<String>) = captured()
        .map(|(name, id)| (format!("'N{name}'"), format!("'{id}'")))
        .unzip();
    format!(
        "if(user_agent = '', if(source IN ({own}), '{KAESO}', ''), \
         transform({found}, [{}], [{}], '{OTHER_CLIENT}'))",
        names.join(", "),
        ids.join(", "),
    )
    .replace('?', "??")
});

#[cfg(test)]
#[path = "clients_tests.rs"]
mod tests;
