use std::borrow::Cow;
use std::sync::LazyLock;

use kaeso_core::provider::{self, ID_RULE, PROVIDERS, Provider, ProviderId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Text,
    Bool,
    Integer,
}

impl Kind {
    pub fn doc_name(self) -> &'static str {
        match self {
            Kind::Text => "text",
            Kind::Bool => "bool",
            Kind::Integer => "integer",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Setting {
    pub key: Cow<'static, str>,
    pub env: Cow<'static, str>,
    pub kind: Kind,
    pub default: Option<&'static str>,
    pub secret: bool,
    pub description: Cow<'static, str>,
}

#[derive(Clone, Copy, Debug)]
pub struct ProviderField {
    pub name: &'static str,
    pub kind: Kind,
    pub default: fn(&Provider) -> Option<&'static str>,
    pub description: fn(&Provider) -> String,
}

enum Row {
    One(Setting),
    PerProvider,
}

const fn s(
    key: &'static str,
    env: &'static str,
    kind: Kind,
    default: Option<&'static str>,
    secret: bool,
    description: &'static str,
) -> Row {
    Row::One(Setting {
        key: Cow::Borrowed(key),
        env: Cow::Borrowed(env),
        kind,
        default,
        secret,
        description: Cow::Borrowed(description),
    })
}

use Kind::{Bool, Integer, Text};

pub const PROVIDER_ENV_PREFIX: &str = "KAESO_PROVIDERS_";

// A provider whose keys each carry their resource's endpoint is called there; its base URL only
// sends every request elsewhere once an install sets it.
fn base_url_description(p: &kaeso_core::provider::Provider) -> String {
    if p.key_endpoint.is_some() {
        format!(
            "Where Kaeso sends every {name} request instead of each key's resource endpoint, such as an API gateway in front of {name}; unused while it is the default.",
            name = p.name
        )
    } else {
        format!("Base URL of the {} API.", p.name)
    }
}

#[rustfmt::skip]
pub const PROVIDER_FIELDS: &[ProviderField] = &[
    ProviderField { name: "base_url", kind: Text, default: |p| Some(p.default_base_url), description: base_url_description },
];

#[rustfmt::skip]
const ROWS: &[Row] = &[
    s("listen", "KAESO_LISTEN", Text, Some("0.0.0.0:8080"), false, "Address of the model API, the Platform API and the health checks."),
    s("metrics_listen", "KAESO_METRICS_LISTEN", Text, Some("127.0.0.1:9100"), false, "Address of the Prometheus metrics listener, loopback only unless set. Never route it publicly."),
    s("public_url", "KAESO_PUBLIC_URL", Text, None, false, "The URL people and apps use to reach this install, e.g. `https://kaeso.example.com`. Required. Must be `https`, except `http://localhost` for development."),
    s("api_url", "KAESO_API_URL", Text, None, false, "The URL apps use to reach the model API when it has a hostname of its own, e.g. `https://llm.example.com`; that hostname then serves only `/v1`, `/v1beta` and `/v2`. Unset, it is `public_url`. The same rules as for `public_url`, with another hostname."),
    s("public_url_serves_api", "KAESO_PUBLIC_URL_SERVES_API", Bool, Some("true"), false, "Whether `public_url` keeps serving the model API beside `api_url`; turn it off once every app uses `api_url`. Off, it needs an `api_url`."),
    s("trusted_proxies", "KAESO_TRUSTED_PROXIES", Text, Some("127.0.0.0/8,::1/128"), false, "Comma-separated networks of reverse proxies whose `X-Forwarded-For` is believed, for client addresses in logs, sign-in throttling and the API key throttle. `trusted_proxies = \"\"` in the TOML file trusts no proxy; an empty variable keeps the default."),
    s("shutdown_grace", "KAESO_SHUTDOWN_GRACE", Text, Some("30s"), false, "How long in-flight requests and streams may run after a shutdown signal."),
    s("server.header_read_timeout", "KAESO_SERVER_HEADER_READ_TIMEOUT", Text, Some("30s"), false, "How long a client may take to send the headers of its first request, and how long a connection may sit idle between two requests while fewer than half of `server.max_connections` are free; 1s to 10m."),
    s("server.idle_timeout", "KAESO_SERVER_IDLE_TIMEOUT", Text, Some("620s"), false, "How long a connection may sit idle between two requests before the gateway closes it, while at least half of `server.max_connections` are free; otherwise, and at the least, `server.header_read_timeout`. Unset, it follows a `server.header_read_timeout` you set, so behind a load balancer set both. 1s to 24h."),
    s("server.body_read_timeout", "KAESO_SERVER_BODY_READ_TIMEOUT", Text, Some("30s"), false, "How long the gateway waits for the next part of a request body before it refuses the request; 1s to 10m."),
    s("server.body_read_deadline", "KAESO_SERVER_BODY_READ_DEADLINE", Text, Some("60s"), false, "How long the gateway waits for a whole request body, however steadily it arrives, before it refuses the request; 1s to 1h."),
    s("server.max_connections", "KAESO_SERVER_MAX_CONNECTIONS", Integer, Some("4096"), false, "Connections the gateway serves at once; further ones wait to be accepted until one closes."),
    s("cors.allowed_origins", "KAESO_CORS_ALLOWED_ORIGINS", Text, None, false, "Comma-separated origins of the web apps that may call the model API from a browser, such as `https://app.example.com`, never `*`; only these get CORS headers, and only on `/v1`, `/v1beta` and `/v2`."),
    s("cors.allowed_headers", "KAESO_CORS_ALLOWED_HEADERS", Text, None, false, "Comma-separated header names that browser apps on the listed origins may send beyond the SDKs' own, such as one an alias route splits on (`x-plan`); never `*`, `cookie`, `forwarded` or `x-forwarded-…`."),
    s("postgres.url", "KAESO_POSTGRES_URL", Text, None, true, "PostgreSQL connection URL. Required."),
    s("postgres.pool_size", "KAESO_POSTGRES_POOL_SIZE", Integer, Some("20"), false, "Size of each gateway instance's PostgreSQL connection pool; background jobs open up to 11 connections of their own outside it while they run, and each release check an instance admin starts one more."),
    s("postgres.tcp_keepalive", "KAESO_POSTGRES_TCP_KEEPALIVE", Text, Some("0"), false, "How long a PostgreSQL connection may be silent before the gateway sends TCP keepalive probes, at that interval, so it notices a server that vanished while a statement waits; 1s to 1h, or 0 to connect without them."),
    s("postgres.tcp_user_timeout", "KAESO_POSTGRES_TCP_USER_TIMEOUT", Text, Some("0"), false, "How long data or keepalive probes the gateway sent to PostgreSQL may go unanswered before it closes the connection and the statement on it fails; 1s to 1h, or 0 for the system's limit."),
    s("clickhouse.url", "KAESO_CLICKHOUSE_URL", Text, None, true, "ClickHouse HTTP URL, with user and password, e.g. `http://kaeso:secret@clickhouse:8123`. Unset or empty turns request logs off."),
    s("clickhouse.database", "KAESO_CLICKHOUSE_DATABASE", Text, Some("kaeso"), false, "ClickHouse database for request logs; created when missing."),
    s("clickhouse.read_timeout", "KAESO_CLICKHOUSE_READ_TIMEOUT", Text, Some("120s"), false, "How long a read of the request logs or their analytics waits for ClickHouse before it fails, so a ClickHouse that stops answering never holds a request for good; 1s to 1h."),
    s("valkey.url", "KAESO_VALKEY_URL", Text, None, true, "Valkey (or Redis) URL, e.g. `redis://valkey:6379`. Required."),
    s("valkey.key_prefix", "KAESO_VALKEY_KEY_PREFIX", Text, Some("kaeso:"), false, "Prefix of every Valkey key and channel, for sharing one Valkey between installs that trust each other."),
    s("valkey.ca", "KAESO_VALKEY_CA", Text, None, false, "PEM of the authority that signed the Valkey server's certificate, for a `rediss://` URL whose authority is private, as a managed database's often is."),
    s("master_keys", "KAESO_MASTER_KEYS", Text, None, true, "Master keys as `id:base64,...`, active key first. Required. Generate one with `kaeso-instance master-key generate`."),
    s("setup.email", "KAESO_SETUP_EMAIL", Text, None, false, "While no user exists, email the one-time setup link to this address at every start, for installs with no shell to run `kaeso-instance setup-link` in; every link emailed works until set-up is done or `kaeso-instance setup-link` prints a new one. Needs `mail.transport` `smtp`."),
    s("smtp.host", "KAESO_SMTP_HOST", Text, None, false, "SMTP server. Required unless `mail.transport` is `log`."),
    s("smtp.port", "KAESO_SMTP_PORT", Integer, Some("587"), false, "SMTP port."),
    s("smtp.tls", "KAESO_SMTP_TLS", Text, Some("starttls"), false, "`starttls`, `tls` (implicit TLS, usually port 465) or `none` (only for a local mail catcher)."),
    s("smtp.user", "KAESO_SMTP_USER", Text, None, false, "SMTP user name, if the server needs one."),
    s("smtp.password", "KAESO_SMTP_PASSWORD", Text, None, true, "SMTP password."),
    s("smtp.from", "KAESO_SMTP_FROM", Text, Some("Kaeso <kaeso@localhost>"), false, "Sender of every email Kaeso sends."),
    s("mail.transport", "KAESO_MAIL_TRANSPORT", Text, Some("smtp"), false, "`smtp`, or `log` to only log that an email would have been sent, with its kind, never its recipient or content. For trying Kaeso and for development."),
    s("auth.password", "KAESO_AUTH_PASSWORD", Bool, Some("true"), false, "Allow sign-in with email and password."),
    s("auth.magic_link", "KAESO_AUTH_MAGIC_LINK", Bool, Some("true"), false, "Allow sign-in with a sign-in link sent by email."),
    s("auth.demo_user", "KAESO_AUTH_DEMO_USER", Text, None, false, "Turns the install into a public, read-only demo: the email of an existing user that every visitor is signed in as; each visitor sees only their own session, nothing can be changed, and the model API and MCP are off."),
    s("auth.oidc_allow_private_networks", "KAESO_AUTH_OIDC_ALLOW_PRIVATE_NETWORKS", Bool, Some("false"), false, "Allow OIDC discovery and token requests, and reading SAML metadata, from private and loopback addresses, for an identity provider on your own network; link-local and cloud metadata addresses stay refused."),
    s("legal.imprint_url", "KAESO_LEGAL_IMPRINT_URL", Text, None, false, "The `https` address of the operator's legal notice (imprint); the console links it on its sign-in pages and in the menu at the foot of its sidebar."),
    s("legal.privacy_url", "KAESO_LEGAL_PRIVACY_URL", Text, None, false, "The `https` address of the operator's privacy policy; the console links it on its sign-in pages and in the menu at the foot of its sidebar."),
    s("search_engines", "KAESO_SEARCH_ENGINES", Bool, Some("false"), false, "Let search engines and AI crawlers index the console's sign-in page and nothing else; off, `robots.txt` and an `X-Robots-Tag` on every response ask them to keep the whole install out (the console's server reads this variable too)."),
    s("key_failures.per_address", "KAESO_KEY_FAILURES_PER_ADDRESS", Integer, Some("100"), false, "Failed lookups of API keys and agents' access tokens (well-formed ones that match none) allowed per client address and window, on the model API, the Platform API and the MCP server together; beyond it, keys that are not cached and access tokens are refused with 429 until the window ends. IPv6 addresses count per /64. Valid keys never count. `0` turns the throttle off."),
    s("key_failures.window", "KAESO_KEY_FAILURES_WINDOW", Text, Some("1m"), false, "The window of `key_failures.per_address`: 1s to 1h."),
    s("kpmr.sync", "KAESO_KPMR_SYNC", Bool, Some("true"), false, "Fetch the model data from KPMR, the Kaeso Provider & Model Registry. Off for installs without internet; the built-in snapshot is used."),
    s("kpmr.url", "KAESO_KPMR_URL", Text, Some("https://kpmr.kaeso.app/v1/catalogue"), false, "Where the KPMR catalogue is fetched from, KPMR or a mirror: `https`, or `http` on localhost; redirects must stay on its host and `https`, at most 3."),
    s("kpmr.interval", "KAESO_KPMR_INTERVAL", Text, Some("auto"), false, "How often KPMR is asked for changes: `auto` follows the catalogue's `refresh_seconds` within 1 minute to 24 hours, or a duration of at least 5 minutes, such as `6h`."),
    s("kpmr.public_keys", "KAESO_KPMR_PUBLIC_KEYS", Text, None, false, "Comma-separated keys to trust besides KPMR's built-in ones, each `<key id>:<base64 Ed25519 public key>` or `<key id>:ml-dsa-87:<base64 ML-DSA-87 public key>`; a catalogue needs a valid signature of every algorithm listed under its key id, so KPMR's ML-DSA-87 key added as `kpmr-2026-10:ml-dsa-87:…` makes that signature required."),
    s("exchange_rates.url", "KAESO_EXCHANGE_RATES_URL", Text, Some("https://www.ecb.europa.eu/stats/eurofxref/"), false, "The folder the European Central Bank's euro reference rates are fetched from, the ECB's own or a mirror holding `eurofxref-daily.xml` and `eurofxref-hist-90d.xml`: `https`, or `http` on localhost, ending in `/`. Instance admins turn the daily fetch off in the console."),
    s("updates.check", "KAESO_UPDATES_CHECK", Bool, Some("true"), false, "Look for new Kaeso releases every 5 minutes; turn it off for installs without internet."),
    s("updates.channel", "KAESO_UPDATES_CHANNEL", Text, Some("stable"), false, "The releases a new install is offered: `stable`, or `prerelease` for pre-releases too; instance admins change it later in the console."),
    s("updates.mode", "KAESO_UPDATES_MODE", Text, Some("automatic"), false, "How a new install takes updates through the updater: `automatic` (Kaeso installs them in the update window) or `manual` (nothing installs until an instance admin presses Update now in the console); instance admins change it later in the console."),
    s("updates.installed_with", "KAESO_UPDATES_INSTALLED_WITH", Text, Some("compose"), false, "How Kaeso was installed: `compose` (the installer or Docker Compose) or `helm` (the Helm chart, which sets it); the console's Updates page shows the commands that update this install."),
    s("updates.releases_url", "KAESO_UPDATES_RELEASES_URL", Text, Some("https://update.kaeso.app/v1/releases.json"), false, "Where the list of Kaeso releases is fetched from: update.kaeso.app, or a mirror that answers in the form of GitHub's releases API."),
    s("usage_report", "KAESO_USAGE_REPORT", Bool, None, false, "Send an anonymous report once a day, after a release check, to the server the release list comes from (update.kaeso.app by default), without any id: the version and update channel, how Kaeso runs, the CPU architecture, the replica count and the previous day's model requests as a range, never names, addresses or content. Unset, nothing is sent until an instance admin agrees in the console; `on` sends it without asking, for installs nobody signs in to; `off` never sends it and doesn't ask. With update checks off, it isn't sent either."),
    s("feedback", "KAESO_FEEDBACK", Bool, Some("true"), false, "Let signed-in people send feedback about Kaeso from the console's account menu; the gateway forwards each message, signed with its own key, to the server the release list comes from (update.kaeso.app by default). Off hides it, and so do update checks being off; instance admins also turn it off in the console."),
    s("announcements", "KAESO_ANNOUNCEMENTS", Bool, Some("true"), false, "Show each person once, when they open the console, what Kaeso's maintainers announce. The gateway fetches announcements with the release check from the server the release list comes from (update.kaeso.app by default), checks their signature and serves their pictures itself; nothing is sent back. Off fetches none, and so do update checks being off; instance admins also turn them off in the console."),
    s("updater.url", "KAESO_UPDATER_URL", Text, Some("http://updater:8081"), false, "Address of the updater, the optional service that applies updates."),
    s("updater.token", "KAESO_UPDATER_TOKEN", Text, None, true, "The secret the gateway and the updater share, at least 32 characters; without it the gateway never calls the updater."),
    Row::PerProvider,
    s("custom_providers.enabled", "KAESO_CUSTOM_PROVIDERS_ENABLED", Bool, Some("true"), false, "Let organization admins add their own providers, such as a self-hosted vLLM or an internal proxy, on an API format Kaeso speaks. Off refuses requests to the ones they added."),
    s("custom_providers.allowed_networks", "KAESO_CUSTOM_PROVIDERS_ALLOWED_NETWORKS", Text, None, false, "Comma-separated private, loopback or other non-public networks custom providers may reach, such as `10.0.0.0/8` or `127.0.0.1/32`; plain `http` reaches only these. Kaeso checks every connection after DNS resolution; link-local and cloud metadata addresses stay refused."),
    s("mcp_servers.allowed_networks", "KAESO_MCP_SERVERS_ALLOWED_NETWORKS", Text, None, false, "Comma-separated private, loopback or other non-public networks MCP servers may be reached on, such as `10.0.0.0/8`; plain `http` reaches only these. Kaeso checks every connection after DNS resolution, sign-in and metadata requests included; link-local and cloud metadata addresses stay refused."),
    s("mcp_servers.sync_interval", "KAESO_MCP_SERVERS_SYNC_INTERVAL", Text, Some("15m"), false, "How often Kaeso asks each MCP server for its tools, to find new, changed and removed ones; at least a minute."),
    s("webhooks.allowed_networks", "KAESO_WEBHOOKS_ALLOWED_NETWORKS", Text, None, false, "Comma-separated private, loopback or other non-public networks webhooks may deliver to, such as `10.20.0.0/16`, over `http` or `https`; others need a public `https` address. Link-local and cloud metadata addresses stay refused."),
    s("mcp_portal.response_limit", "KAESO_MCP_PORTAL_RESPONSE_LIMIT", Text, Some("4MiB"), false, "Largest answer to one tool call a project's MCP portal passes on; a larger one ends the call with an error."),
    s("mcp_portal.call_timeout", "KAESO_MCP_PORTAL_CALL_TIMEOUT", Text, Some("60s"), false, "How long a project's MCP portal waits for an MCP server to finish a tool call; 1s to 1h."),
    s("guardrails.allowed_networks", "KAESO_GUARDRAILS_ALLOWED_NETWORKS", Text, None, false, "Comma-separated private, loopback or other non-public networks guardrails may be reached on, such as `10.0.0.0/8`; plain `http` reaches only these. Kaeso checks every connection after DNS resolution and never follows a redirect; link-local and cloud metadata addresses stay refused."),
    s("aws.ambient_credentials", "KAESO_AWS_AMBIENT_CREDENTIALS", Bool, Some("false"), false, "Let instance admins add Amazon Bedrock keys that sign in as the gateway's own AWS identity: its `AWS_*` environment, web identity token, ECS or EKS container role or EC2 instance role, optionally assuming another role. Off by default, since such a key lets an organization use the gateway's role."),
    s("upstream.connect_timeout", "KAESO_UPSTREAM_CONNECT_TIMEOUT", Text, Some("10s"), false, "Connect timeout to providers, TCP and TLS; at most 24h."),
    s("upstream.request_timeout", "KAESO_UPSTREAM_REQUEST_TIMEOUT", Text, Some("600s"), false, "Total timeout of a non-streaming provider request; at most 24h."),
    s("upstream.first_byte_timeout", "KAESO_UPSTREAM_FIRST_BYTE_TIMEOUT", Text, Some("60s"), false, "Streaming: time to the first byte from the provider; at most 24h."),
    s("upstream.stream_idle_timeout", "KAESO_UPSTREAM_STREAM_IDLE_TIMEOUT", Text, Some("300s"), false, "Streaming: longest silence between two chunks; at most 24h."),
    s("streams.keepalive_interval", "KAESO_STREAMS_KEEPALIVE_INTERVAL", Text, Some("15s"), false, "While a streamed reply is open and nothing was written to the app for this long, write a keepalive the app's SDK ignores (an SSE comment for OpenAI formats, a `ping` event for Anthropic), so proxies with idle timeouts keep the connection. `0s` turns these off; keepalives in place of content the app's format can't show still come. Otherwise 1s to 300s."),
    s("streams.max_duration", "KAESO_STREAMS_MAX_DURATION", Text, Some("0s"), false, "Longest time a streamed reply may run before the gateway ends it with an error event; `0s` sets no limit."),
    s("streams.max_bytes", "KAESO_STREAMS_MAX_BYTES", Text, Some("0"), false, "Most bytes a streamed reply may write to the app before the gateway ends it with an error event; `0` sets no limit."),
    s("continuity.reasoning_ttl", "KAESO_CONTINUITY_REASONING_TTL", Text, Some("1h"), false, "How long the gateway keeps the reasoning that came before a tool call for an OpenAI Chat Completions or Gemini app served by another provider (their formats have no field for it), and the reasoning (with the text, where the project allows responses stored at the provider) that came before a tool call for an OpenAI Responses app that doesn't send `store: false` (it may point to them with `item_reference`), so the app's next turn carries them back. Held in Valkey, encrypted under the master key and given back only to requests with the API key that made the request; never logged. `0s` turns it off (Claude then answers tool results without its earlier thinking); otherwise 1m to 24h."),
    s("routes.classify_cache_ttl", "KAESO_ROUTES_CLASSIFY_CACHE_TTL", Text, Some("1h"), false, "How long the label a decision model gave an alias route's `classify` step is reused for a request with the same text, so a coding agent's tool calls don't ask again for the same message. Held in Valkey under a hash of the text, with no text; `0s` asks every time; otherwise 1m to 24h."),
    s("response_cache.enabled", "KAESO_RESPONSE_CACHE_ENABLED", Bool, Some("true"), false, "Let projects turn on the response cache, which answers a repeated identical request from Valkey instead of the provider. Off, no project can use it and nothing is cached."),
    s("response_cache.max_entry_size", "KAESO_RESPONSE_CACHE_MAX_ENTRY_SIZE", Text, Some("1MiB"), false, "Largest reply the response cache keeps; a larger one is still served but not cached."),
    s("response_cache.memory_share", "KAESO_RESPONSE_CACHE_MEMORY_SHARE", Integer, Some("50"), false, "Percent of Valkey's `maxmemory` above which the response cache stops adding entries, so limit counters always have room; 1 to 90. Ignored when Valkey sets no `maxmemory`."),
    s("body_limits.model_api", "KAESO_BODY_LIMITS_MODEL_API", Text, Some("32MiB"), false, "Largest request body of the model API and of the Playground's chat requests."),
    s("body_limits.images", "KAESO_BODY_LIMITS_IMAGES", Text, Some("64MiB"), false, "Largest request body of the image endpoints and the Playground's image requests, uploads included."),
    s("body_limits.audio", "KAESO_BODY_LIMITS_AUDIO", Text, Some("26MiB"), false, "Largest request body of the transcription and translation endpoints, the Playground's transcriptions and every upload to the ElevenLabs endpoints, the upload included."),
    s("body_limits.decisions", "KAESO_BODY_LIMITS_DECISIONS", Text, Some("64MiB"), false, "Largest request body of the decision endpoints, images included."),
    s("body_limits.in_flight", "KAESO_BODY_LIMITS_IN_FLIGHT", Text, Some("512MiB"), false, "Memory the model API and the Playground may use at once to translate requests, estimated from each body as received and its messages, blocks and tools, and as much again for providers' answers while they are read and decoded; a request waits up to 10s for room."),
    s("body_limits.platform_api", "KAESO_BODY_LIMITS_PLATFORM_API", Text, Some("1MiB"), false, "Largest request body of the Platform API, the Playground's speech, sound, music and video prompts included; its chats, images and transcripts take the model API's limits."),
    s("body_limits.provider_response", "KAESO_BODY_LIMITS_PROVIDER_RESPONSE", Text, Some("128MiB"), false, "Largest non-streaming response body Kaeso reads from a provider; a larger one fails the request with 502."),
    s("logs.buffer_size", "KAESO_LOGS_BUFFER_SIZE", Text, Some("256MiB"), false, "Memory for request log rows waiting for ClickHouse; the oldest rows are dropped beyond it."),
    s("logs.flush_interval", "KAESO_LOGS_FLUSH_INTERVAL", Text, Some("1s"), false, "How often buffered log rows are written to ClickHouse."),
    s("logs.flush_rows", "KAESO_LOGS_FLUSH_ROWS", Integer, Some("5000"), false, "Write buffered log rows as soon as this many are waiting."),
    s("usage.spool_dir", "KAESO_USAGE_SPOOL_DIR", Text, Some("/var/lib/kaeso/spool"), false, "Folder where the gateway journals the usage it hasn't written to PostgreSQL yet, for the next gateway that starts after it stopped or was killed, on a volume that outlives the container; `off` turns it off."),
    s("otel.endpoint", "KAESO_OTEL_ENDPOINT", Text, None, false, "The OTLP/HTTP address of a trace collector, such as `http://otel-collector:4318`: Kaeso sends a trace of each model request and tool call to its `/v1/traces`. Unset sends none."),
    s("otel.headers", "KAESO_OTEL_HEADERS", Text, None, true, "Headers for the collector, as `name=value` pairs separated by commas, such as `authorization=Bearer <token>`."),
    s("otel.service_name", "KAESO_OTEL_SERVICE_NAME", Text, Some("kaeso-gateway"), false, "The `service.name` of the exported traces."),
    s("otel.content", "KAESO_OTEL_CONTENT", Bool, Some("false"), false, "Add the prompt and the reply to a request's trace, as the GenAI semantic conventions' content attributes, only when the request log keeps the request's content; media is never exported."),
    s("otel.sample_ratio", "KAESO_OTEL_SAMPLE_RATIO", Text, Some("1.0"), false, "The share of requests without a `traceparent` whose traces are exported, from `0` to `1`; a request with one follows the app's sampling."),
    s("otel.buffer_size", "KAESO_OTEL_BUFFER_SIZE", Integer, Some("20000"), false, "Spans waiting for the collector, at most; the oldest are dropped beyond it."),
    s("otel.flush_interval", "KAESO_OTEL_FLUSH_INTERVAL", Text, Some("5s"), false, "How often buffered spans are sent to the collector."),
    s("instance.org_creation", "KAESO_INSTANCE_ORG_CREATION", Text, Some("instance_admins"), false, "Who may create organizations on a new install: `instance_admins` or `everyone`. Instance admins change it later in the instance settings, where they can also allow users on some email domains."),
    s("instance.account_creation", "KAESO_INSTANCE_ACCOUNT_CREATION", Text, Some("invitation_only"), false, "Who may create an account without an invitation on a new install: `invitation_only` or `everyone`. Instance admins change it later in the instance settings, where they can also allow only some email domains."),
    s("instance.metadata_retention_days", "KAESO_INSTANCE_METADATA_RETENTION_DAYS", Integer, Some("90"), false, "Default log metadata retention of new organizations, in days."),
    s("instance.content_retention_days", "KAESO_INSTANCE_CONTENT_RETENTION_DAYS", Integer, Some("30"), false, "Default log content retention of new organizations, in days."),
    s("instance.max_metadata_retention_days", "KAESO_INSTANCE_MAX_METADATA_RETENTION_DAYS", Integer, Some("3650"), false, "Longest metadata retention an organization may choose, in days; at most 36500."),
    s("instance.max_content_retention_days", "KAESO_INSTANCE_MAX_CONTENT_RETENTION_DAYS", Integer, Some("3650"), false, "Longest content retention an organization may choose, in days; at most 36500."),
    s("instance.org_deletion", "KAESO_INSTANCE_ORG_DELETION", Bool, Some("true"), false, "Whether organizations can be deleted on a new install. Instance admins change it later in the instance settings."),
    s("instance.org_deletion_grace_days", "KAESO_INSTANCE_ORG_DELETION_GRACE_DAYS", Integer, Some("7"), false, "Days a deleted organization stays restorable and read-only before it is removed for good, 1 to 90."),
    s("instance.timezone", "KAESO_INSTANCE_TIMEZONE", Text, Some("UTC"), false, "The IANA time zone of a new install, such as `Europe/Berlin`: the console shows every time in it and the update window follows it. The setup page sets it to the first user's time zone; instance admins change it later in the instance settings."),
    s("log.level", "KAESO_LOG_LEVEL", Text, Some("info,sqlx=warn"), false, "Log level or filter, e.g. `info` or `info,kaeso_server=debug`."),
    s("log.format", "KAESO_LOG_FORMAT", Text, Some("json"), false, "`json` for structured logs, `text` for development."),
];

static SETTINGS: LazyLock<Vec<Setting>> = LazyLock::new(|| {
    ROWS.iter()
        .flat_map(|row| match row {
            Row::One(setting) => vec![setting.clone()],
            Row::PerProvider => PROVIDERS
                .iter()
                .flat_map(|p| PROVIDER_FIELDS.iter().map(move |f| provider_setting(p, f)))
                .collect(),
        })
        .collect()
});

pub fn settings() -> &'static [Setting] {
    &SETTINGS
}

pub fn setting(key: &str) -> Option<&'static Setting> {
    settings().iter().find(|s| s.key == key)
}

fn provider_setting(provider: &Provider, field: &ProviderField) -> Setting {
    let id = provider.provider_id();
    Setting {
        key: Cow::Owned(provider_key(&id, field)),
        env: Cow::Owned(provider_env(&id, field)),
        kind: field.kind,
        default: (field.default)(provider),
        secret: false,
        description: Cow::Owned((field.description)(provider)),
    }
}

pub fn provider_key(id: &ProviderId, field: &ProviderField) -> String {
    format!("providers.{id}.{}", field.name)
}

pub fn provider_env(id: &ProviderId, field: &ProviderField) -> String {
    format!(
        "{PROVIDER_ENV_PREFIX}{}_{}",
        id.env_segment(),
        field.name.to_ascii_uppercase()
    )
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ProviderVarError {
    #[error(
        "is not a provider setting; provider variables end in {}",
        field_suffixes()
    )]
    NoField,
    #[error(
        "names `{0}`, which is not a provider id: the id in upper case with `_` for `-`, made of {ID_RULE}"
    )]
    Malformed(String),
    #[error("names the provider `{0}`, which Kaeso does not know; the providers are {known}", known = provider::ids())]
    Unknown(String),
}

fn field_suffixes() -> String {
    PROVIDER_FIELDS
        .iter()
        .map(|f| format!("`_{}`", f.name.to_ascii_uppercase()))
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn parse_provider_env(
    name: &str,
) -> Result<(&'static Provider, &'static ProviderField), ProviderVarError> {
    let rest = name
        .strip_prefix(PROVIDER_ENV_PREFIX)
        .ok_or(ProviderVarError::NoField)?;
    let (segment, field) = PROVIDER_FIELDS
        .iter()
        .find_map(|f| {
            rest.strip_suffix(&f.name.to_ascii_uppercase())
                .and_then(|r| r.strip_suffix('_'))
                .map(|segment| (segment, f))
        })
        .ok_or(ProviderVarError::NoField)?;
    let id = ProviderId::from_env_segment(segment)
        .map_err(|_| ProviderVarError::Malformed(segment.to_owned()))?;
    let provider = id
        .provider()
        .ok_or_else(|| ProviderVarError::Unknown(id.to_string()))?;
    Ok((provider, field))
}

pub const REQUIRED: &[&str] = &["public_url", "postgres.url", "valkey.url", "master_keys"];
