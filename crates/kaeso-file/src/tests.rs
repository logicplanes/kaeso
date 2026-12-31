use std::collections::HashMap;
use std::io::{Error, ErrorKind};

use kaeso_core::catalogue::resolve::Resolved;
use kaeso_core::catalogue::route::{Failure, Step};
use kaeso_core::limits::{Kind, Period, Subject};
use kaeso_kpp::DialectId;
use proptest::prelude::*;
use secrecy::ExposeSecret;
use serde_json::json;
use time::macros::datetime;

use super::*;

const EXAMPLE: &str = include_str!("../tests/example.toml");

const NOW: OffsetDateTime = datetime!(2026-12-31 9:00 UTC);

const ANTHROPIC: &str = "sk-ant-api03-0123456789abcdef";

struct Machine {
    vars: HashMap<&'static str, String>,
    files: HashMap<&'static str, Result<String, ErrorKind>>,
}

impl Secrets for Machine {
    fn var(&self, name: &str) -> Option<String> {
        self.vars.get(name).cloned()
    }

    fn read_file(&self, path: &Path) -> std::io::Result<String> {
        let found = path.to_str().and_then(|p| self.files.get(p));
        match found {
            Some(Ok(text)) => Ok(text.clone()),
            Some(Err(kind)) => Err(Error::from(*kind)),
            None => Err(Error::from(ErrorKind::NotFound)),
        }
    }
}

fn machine() -> Machine {
    Machine {
        vars: HashMap::from([
            ("ANTHROPIC_API_KEY", ANTHROPIC.to_owned()),
            ("OPENAI_API_KEY_2", "sk-proj-second-0123456789".to_owned()),
            ("EMPTY_KEY", "  ".to_owned()),
            ("SHORT_KEY", "sk-short".to_owned()),
            ("SPACED_KEY", "sk-two words-0123456789".to_owned()),
            (
                "AWS_ROLE",
                json!({ "role_arm": "arn:aws:iam::123456789012:role/kaeso" }).to_string(),
            ),
            (
                "AWS_KEY",
                json!({ "access_key_id": "AKIAEXAMPLEEXAMPLE" }).to_string(),
            ),
        ]),
        files: HashMap::from([
            (
                "/run/secrets/openai",
                Ok("sk-proj-first-0123456789\n".to_owned()),
            ),
            ("/run/secrets/closed", Err(ErrorKind::PermissionDenied)),
        ]),
    }
}

fn snapshot() -> kpmr::Catalogue {
    serde_json::from_value(json!({
        "providers": {
            "anthropic": {
                "id": "anthropic",
                "models": { "claude-haiku-4-5": {
                    "id": "claude-haiku-4-5",
                    "modalities": { "input": ["text", "image"], "output": ["text"] },
                    "pricing": { "input": "1", "output": "5" }
                } },
                "lines": { "claude-haiku-latest": { "model": "claude-haiku-4-5" } }
            },
            "openai": {
                "id": "openai",
                "models": { "gpt-5.4-mini": { "id": "gpt-5.4-mini" } }
            },
            "typesafe": {
                "id": "typesafe",
                "models": { "jev-latest": {
                    "id": "jev-latest",
                    "kind": "decision",
                    "decisions": { "question_types": ["choice"] }
                } }
            }
        }
    }))
    .unwrap()
}

fn load(text: &str) -> Result<File, Problems> {
    read(text, &snapshot(), NOW, &machine())
}

fn loaded(text: &str) -> File {
    load(text).unwrap_or_else(|p| panic!("{p}"))
}

/// The text without its `»` marks, and where each one stood.
fn marked(text: &str) -> (String, Vec<(usize, usize)>) {
    let mut plain = String::with_capacity(text.len());
    let mut places = Vec::new();
    let (mut line, mut column) = (1, 1);
    for c in text.chars() {
        match c {
            '»' => {
                places.push((line, column));
                continue;
            }
            '\n' => {
                line += 1;
                column = 1;
            }
            _ => column += 1,
        }
        plain.push(c);
    }
    (plain, places)
}

fn said(problems: &[Problem]) -> Vec<(usize, usize, &str)> {
    problems
        .iter()
        .map(|p| (p.line, p.column, p.message.as_str()))
        .collect()
}

fn at<'m>(places: &[(usize, usize)], messages: &[&'m str]) -> Vec<(usize, usize, &'m str)> {
    assert_eq!(places.len(), messages.len(), "a mark for each message");
    places
        .iter()
        .zip(messages)
        .map(|((line, column), message)| (*line, *column, *message))
        .collect()
}

/// Every error of `text`, one for each `»` in it and at its place.
#[track_caller]
fn refuses(text: &str, messages: &[&str]) {
    let (plain, places) = marked(text);
    let problems = load(&plain).expect_err("the file is refused");
    assert_eq!(said(&problems.errors), at(&places, messages), "{plain}");
}

/// The section under test in a file that is fine otherwise.
fn with(section: &str) -> String {
    format!(
        r#"store = "file"
[gateway.provider_keys.anthropic]
provider = "anthropic"
secret = {{ env = "ANTHROPIC_API_KEY" }}
[gateway.models.haiku]
provider = "anthropic"
model_id = "claude-haiku-4-5"
[gateway.keys.shop]
hash = "sha256:{}"
{section}"#,
        "ab".repeat(32)
    )
}

#[test]
fn the_example_loads_whole() {
    let file = loaded(EXAMPLE);
    assert!(file.warnings.is_empty(), "{:?}", file.warnings);
    assert_eq!(file.retries, 1);
    assert!(!file.serve_replacement);

    let keys: Vec<_> = file
        .provider_keys
        .iter()
        .map(|k| {
            (
                k.name.as_str(),
                k.provider.as_str(),
                k.secret.expose_secret(),
                k.priority,
                k.weight,
            )
        })
        .collect();
    assert_eq!(
        keys,
        [
            ("anthropic", "anthropic", ANTHROPIC, 1, 1),
            ("openai", "openai", "sk-proj-first-0123456789", 1, 1),
            ("openai-second", "openai", "sk-proj-second-0123456789", 2, 1),
        ]
    );
    assert_eq!(
        file.provider_keys[1].from,
        Some(SecretFrom::File("/run/secrets/openai".into()))
    );

    let house = file.custom_providers.get("house-llm").unwrap();
    assert_eq!(house.name(), "House LLM");
    let Ok(Resolved::Model(llama, _)) = file.catalogue.resolve("house-llm/llama") else {
        panic!("the custom provider's model is in the catalogue");
    };
    assert!(llama.custom);
    assert_eq!(llama.overrides.egress_dialect, Some(DialectId::OpenAiChat));
    assert_eq!(llama.overrides.context_limit, Some(128_000));
    assert!(
        !llama.overrides.sets_a_price(),
        "prices are in its schedule"
    );
    let prices = llama.prices.as_ref().unwrap().at(NOW).model.unwrap();
    assert!(prices.prices.as_ref().unwrap().is_free());

    let Ok(Resolved::Alias(fast)) = file.catalogue.resolve("fast") else {
        panic!("the alias is in the catalogue");
    };
    let Step::Model(first) = &fast.route else {
        panic!("a model step");
    };
    assert_eq!(
        file.catalogue.model(first.model).unwrap().model_id,
        "claude-haiku-4-5"
    );
    assert_eq!(
        first.fall_back_on,
        BTreeSet::from([Failure::Unavailable, Failure::Limited])
    );
    let Some(Step::Model(second)) = first.fallback.as_deref() else {
        panic!("a fallback");
    };
    assert_eq!(
        file.catalogue.model(second.model).unwrap().model_id,
        "gpt-5.4-mini"
    );

    let [night, shop] = {
        let mut keys = file.keys.clone();
        keys.sort_by(|a, b| a.name.cmp(&b.name));
        <[ApiKey; 2]>::try_from(keys).unwrap()
    };
    assert_eq!(night.expires_at, Some(datetime!(2027-06-30 0:00 UTC)));
    assert_eq!(night.models, None);
    assert_eq!(shop.models.as_ref().map(BTreeSet::len), Some(3));
    assert_eq!(
        shop.allowed_networks,
        ["10.0.0.0/8".parse::<IpNet>().unwrap()]
    );
    assert_eq!(shop.hash[..3], [0x5f, 0x1c, 0x0a]);

    let limits: Vec<_> = file
        .limits
        .iter()
        .map(|l| (l.subject, l.kind, l.period, l.amount.to_string(), l.hard))
        .collect();
    assert_eq!(
        limits,
        [
            (
                Subject::Project(file.project_id),
                Kind::SpendBudget,
                Period::Month,
                "200".to_owned(),
                true
            ),
            (
                Subject::Key(shop.id.uuid()),
                Kind::RequestRate,
                Period::Minute,
                "600".to_owned(),
                true
            ),
            (
                Subject::Key(night.id.uuid()),
                Kind::TokenBudget,
                Period::Day,
                "2000000".to_owned(),
                true
            ),
        ]
    );
    assert_eq!(file.limits[0].thresholds, [50, 80, 100]);
    assert_eq!(file.limits[0].currency.as_deref(), Some("USD"));
    assert_eq!(file.limits[0].zone.as_deref(), Some("Europe/Berlin"));
    assert_eq!(file.limits_time_zone.as_deref(), Some("Europe/Berlin"));
    assert_eq!(
        file.request_log,
        Some(RequestLog {
            to: LogTarget::File("/var/log/kaeso/requests.jsonl".into()),
            metadata_retention_days: Some(14),
        })
    );
}

#[test]
fn settings_outside_the_gateway_are_handed_on_with_their_places() {
    let file = loaded(EXAMPLE);
    let settings: Vec<_> = file
        .settings
        .iter()
        .map(|s| (s.key.as_str(), s.line, s.column))
        .collect();
    assert_eq!(
        settings,
        [
            ("listen", 2, 1),
            ("metrics_listen", 3, 1),
            ("log.level", 6, 1),
            ("custom_providers.allowed_networks", 9, 1),
        ]
    );
}

#[test]
fn ids_come_from_names_and_what_a_limit_counts() {
    let before = loaded(EXAMPLE);
    let edited = EXAMPLE
        .replace("amount = \"200\"", "amount = \"300\"\nhard = false")
        .replace("[gateway.keys.night-job]", "[gateway.keys.day-job]")
        .replace("key = \"night-job\"", "key = \"day-job\"");
    let after = loaded(&edited);
    assert_eq!(before.project_id, after.project_id);
    assert_ne!(before.project_id, before.org_id);
    assert_eq!(before.limits[0].id, after.limits[0].id, "a new amount");
    assert_eq!(before.limits[1].id, after.limits[1].id);
    assert_ne!(before.limits[2].id, after.limits[2].id, "a renamed key");
    let models = |f: &File| {
        f.catalogue
            .entries()
            .iter()
            .map(|e| e.id)
            .collect::<Vec<_>>()
    };
    assert_eq!(models(&before), models(&after));
}

#[test]
fn a_file_says_that_it_is_one() {
    refuses(
        "»»",
        &[
            "`store = \"file\"` is missing: it says that Kaeso runs from this file, without a database.",
            "There is no `[gateway]`, which holds the provider keys, the models and the API keys.",
        ],
    );
    refuses(
        "store = »\"postgres\"\n[gateway]",
        &["`store` can't be `postgres` here; only `file` goes with `[gateway]`."],
    );
    refuses("store = »1\n[gateway]", &["`store` takes `\"file\"`."]);
    refuses(
        "store = \"file\"\n»master_keys = \"k1:AAAA\"\n[gateway]\n[»postgres]\nurl = \"postgres://kaeso:pw@db/kaeso\"",
        &[
            "`master_keys` belongs to a Kaeso with a database; leave it out with `store = \"file\"`.",
            "`postgres` belongs to a Kaeso with a database; leave it out with `store = \"file\"`.",
        ],
    );
    refuses(
        "gateway = »3\nstore = \"file\"",
        &["This must be a table with the settings of `[gateway]`, not a whole number."],
    );
}

#[test]
fn text_that_is_not_toml_is_named_at_its_place_without_its_values() {
    refuses(
        &with("»retries = 1\n»retries = 2").replacen('»', "", 1),
        &["This name is in the file twice; keep one of the two."],
    );
    let problems = load("store = \"file\"\n[gateway.keys.a]\nhash = sk-kso-Secret\n").unwrap_err();
    assert!(!problems.errors.is_empty());
    for e in &problems.errors {
        assert_eq!(e.line, 3, "{e}");
        assert!(e.message.starts_with("This isn't valid TOML: "), "{e}");
        assert!(!e.message.contains("Secret"), "{e}");
    }
}

#[test]
fn every_mistake_of_a_file_is_named_at_once() {
    refuses(
        &with(
            r#"[gateway.provider_keys.openai]
»key = "sk-proj-0123456789"
provider = »"opnai"
priority = »0
[gateway.aliases.fast]
route = { type = "model", model = »"haiko" }
[[gateway.limits]]
key = »"shopp"
kind = »"spend"
period = "month"
amount = »12.5
[gateway.»limit]"#,
        ),
        &[
            "Say in `secret` where the key is: `{ env = \"…\" }` names a variable that holds it, `{ file = \"…\" }` a file.",
            "`opnai` isn't a provider Kaeso knows; did you mean `openai`?",
            "`priority` is 1 to 100.",
            "`haiko` isn't a model under `[gateway.models]`; did you mean `haiku`?",
            "`shopp` isn't a key under `[gateway.keys]`; did you mean `shop`?",
            "`kind` can't be `spend`; it takes `request_rate`, `token_rate`, `token_budget`, `spend_budget`, `tool_call_rate`, `request_budget`, `tool_call_budget` or `duration`.",
            "Write a fraction in quotes, such as `\"0.25\"`, so that it stays exact.",
            "`limit` isn't a setting of `[gateway]`; did you mean `limits`?",
        ],
    );
}

#[test]
fn a_provider_key_says_where_its_secret_is_and_never_holds_it() {
    let key = |secret: &str| {
        with(&format!(
            "[gateway.provider_keys.openai]\nprovider = \"openai\"\nsecret = {secret}"
        ))
    };
    const HOW: &str =
        "`{ env = \"…\" }` names a variable that holds it, `{ file = \"…\" }` a file.";
    for (secret, message) in [
        (
            "»\"sk-proj-0123456789\"",
            &*format!("A key never stands in this file; {HOW}"),
        ),
        (
            "»true",
            &*format!("`secret` can't be `true` or `false`; {HOW}"),
        ),
        ("»{}", &*format!("Say where the secret is: {HOW}")),
        (
            "»{ env = \"A\", file = \"/b\" }",
            "Give `env` or `file`, not both.",
        ),
        (
            "{ env = »\"sk-proj-0123456789\" }",
            "`env` takes the name of a variable, such as `OPENAI_API_KEY`, never the key itself.",
        ),
        (
            "{ env = »\"OPENAI_KEY\" }",
            "The variable `OPENAI_KEY` isn't set.",
        ),
        (
            "{ env = »\"gsk_0123456789abcdef\" }",
            "The variable named here isn't set.",
        ),
        (
            "{ env = »\"EMPTY_KEY\" }",
            "The variable `EMPTY_KEY` is empty.",
        ),
        (
            "{ env = »\"SHORT_KEY\" }",
            "The secret must be 12 to 4096 characters.",
        ),
        (
            "{ env = »\"SPACED_KEY\" }",
            "The secret must not contain spaces or control characters.",
        ),
        (
            "{ file = »\"/run/secrets/none\" }",
            "Kaeso finds no secret at `/run/secrets/none`.",
        ),
        (
            "{ file = »\"/run/secrets/closed\" }",
            "Kaeso may not read `/run/secrets/closed`; let the user it runs as read the file.",
        ),
        (
            "{ file = »\"0123456789abcdef0123456789abcdef\" }",
            "Kaeso finds no secret at the file named here.",
        ),
        (
            "{ file = »\" \" }",
            "`file` takes the path of a file, such as `/run/secrets/openai`.",
        ),
        (
            "{ »vault = \"openai\" }",
            "`vault` isn't a setting of a secret; it has `env`, `file`.",
        ),
    ] {
        refuses(&key(secret), &[message]);
    }
}

#[test]
fn a_provider_key_has_what_its_provider_asks_for_and_nothing_else() {
    let key = |provider: &str, rest: &str| {
        with(&format!(
            "[gateway.provider_keys.other]\nprovider = \"{provider}\"\nsecret = {{ env = \"OPENAI_API_KEY_2\" }}\n{rest}"
        ))
    };
    let missing = |provider: &str| {
        key(provider, "").replace(
            "[gateway.provider_keys.other]",
            "»[gateway.provider_keys.other]",
        )
    };
    refuses(
        &key(
            "openai",
            "location = »\"eu\"\naccount_id = »\"a\"\ngateway_id = »\"b\"\nendpoint = »\"c\"",
        ),
        &[
            "A key of OpenAI takes no `location`; leave it out.",
            "A key of OpenAI takes no `account_id`; leave it out.",
            "A key of OpenAI takes no `gateway_id`; leave it out.",
            "A key of OpenAI takes no `endpoint`; leave it out.",
        ],
    );
    let bedrock = provider_name("amazon-bedrock");
    refuses(
        &missing("amazon-bedrock"),
        &[&format!(
            "`location` is missing from a provider key: {bedrock} keys call one region."
        )],
    );
    refuses(
        &key("amazon-bedrock", "location = »\"mars-1\""),
        &[&format!("Kaeso doesn't call `mars-1` for {bedrock}.")],
    );
    let cloudflare = provider_name("cloudflare-ai-gateway");
    refuses(
        &missing("cloudflare-ai-gateway"),
        &[&format!(
            "`account_id` is missing from a provider key: {cloudflare} calls an account."
        )],
    );
    refuses(
        &key(
            "cloudflare-ai-gateway",
            "account_id = »\"abc\"\ngateway_id = »\"a b\"",
        ),
        &[
            "The account id is 32 hexadecimal characters, as the dashboard shows it.",
            "The gateway id is 1 to 64 letters, digits, hyphens and underscores.",
        ],
    );
    let azure = provider_name("azure");
    refuses(
        &missing("azure"),
        &[&format!(
            "`endpoint` is missing from a provider key: {azure} keys belong to a resource."
        )],
    );
    for (endpoint, message) in [
        (
            "http://example.openai.azure.com",
            "The endpoint must be an https URL without a user name, query or fragment.",
        ),
        (
            "https://example.com",
            "The endpoint must be a resource's address, such as `https://example.openai.azure.com`.",
        ),
        (
            "https://example.openai.azure.com/other",
            "The endpoint has a path Kaeso doesn't call; give the resource's address only.",
        ),
    ] {
        refuses(
            &key("azure", &format!("endpoint = »\"{endpoint}\"")),
            &[message],
        );
    }
    let file = loaded(&key(
        "azure",
        "endpoint = \"https://example.openai.azure.com/openai/v1\"\nweight = 3",
    ));
    let read = file
        .provider_keys
        .iter()
        .find(|k| k.name == "other")
        .unwrap();
    assert_eq!(
        read.endpoint.as_deref(),
        Some("https://example.openai.azure.com")
    );
    assert_eq!(read.weight, 3);
}

fn provider_name(id: &str) -> &'static str {
    kaeso_core::provider::provider(id).unwrap().name
}

#[test]
fn other_ways_to_sign_in_are_checked_as_the_console_checks_them() {
    let key = |provider: &str, method: &str, secret: &str, rest: &str| {
        with(&format!(
            "[gateway.provider_keys.other]\nprovider = \"{provider}\"\nauth_method = {method}\nsecret = {{ env = {secret} }}\n{rest}"
        ))
    };
    refuses(
        &key("openai", "»\"chatgpt\"", "\"OPENAI_API_KEY_2\"", ""),
        &[
            "`auth_method` can't be `chatgpt`; it takes `api_key`, `google_service_account`, `aws_access_key`, `aws_role` or `azure_service_principal`.",
        ],
    );
    refuses(
        &key(
            "openai",
            "»\"google_service_account\"",
            "»\"OPENAI_API_KEY_2\"",
            "",
        ),
        &[
            "OpenAI takes no `google_service_account`; give an API key.",
            "The secret must be the service account's whole JSON key file.",
        ],
    );
    refuses(
        &key(
            "azure",
            "\"azure_service_principal\"",
            "»\"OPENAI_API_KEY_2\"",
            "endpoint = \"https://example.openai.azure.com\"",
        ),
        &["The service principal must be a JSON object."],
    );
    let region = kaeso_core::provider::provider("amazon-bedrock")
        .and_then(|p| p.regional)
        .unwrap()
        .regions[0];
    refuses(
        &key(
            "amazon-bedrock",
            "\"aws_access_key\"",
            "»\"AWS_KEY\"",
            &format!("location = \"{region}\""),
        ),
        &["The AWS key has no `secret_access_key`."],
    );
    refuses(
        &key(
            "amazon-bedrock",
            "\"aws_role\"",
            "»\"AWS_ROLE\"",
            &format!("location = \"{region}\""),
        ),
        &["The AWS key takes only `role_arn` or `external_id`, each as text."],
    );
    let role = loaded(&with(&format!(
        "[gateway.provider_keys.role]\nprovider = \"amazon-bedrock\"\nauth_method = \"aws_role\"\nlocation = \"{region}\""
    )));
    let role = role
        .provider_keys
        .iter()
        .find(|k| k.name == "role")
        .unwrap();
    assert_eq!(role.secret.expose_secret(), "{}");
    assert_eq!(role.from, None);
    assert_eq!(role.location.as_deref(), Some(region));
}

#[test]
fn a_custom_provider_is_described_in_the_platform_apis_words() {
    let provider =
        |name: &str, rest: &str| with(&format!("[gateway.custom_providers.{name}]\n{rest}"));
    refuses(
        &provider("house", "").replace(
            "[gateway.custom_providers.house]",
            "»»»[gateway.custom_providers.house]",
        ),
        &[
            "`base_url` is missing from a custom provider: give the server's address, such as `https://llm.example.com`.",
            "`auth` is missing from a custom provider: say how Kaeso sends the key, `bearer` or `x_api_key`, or `none` for a server without one.",
            "`generation` is missing from a custom provider: name the format the server speaks, such as `openai_chat`.",
        ],
    );
    refuses(
        &provider(
            "»House_LLM",
            "base_url = \"https://llm.example.com\"\nauth = \"bearer\"\ngeneration = \"openai_chat\"",
        ),
        &[
            "A custom provider's name is its id: lowercase letters and digits with single hyphens between them.",
        ],
    );
    refuses(
        &provider(
            "house",
            "base_url = »\"https://me:pw-0123456789@llm.example.com\"\nauth = \"bearer\"\ngeneration = \"openai_chat\"",
        ),
        &["`base_url` can't hold a user name or password; add a provider key instead."],
    );
    refuses(
        &provider(
            "house",
            "base_url = \"https://llm.example.com\"\nauth = \"bearer\"\ngeneration = »\"gemini\"\nmore_formats = [{ format = \"openai_chat\", »tokens = true }]\ndecisions = { format = »\"other\" }",
        ),
        &[
            "`generation` can't be `gemini`; it takes `openai_chat`, `openai_responses` or `anthropic_messages`.",
            "`tokens` isn't a setting of a further format; did you mean `count_tokens`?",
            "`format` can't be `other`; it takes `system_one` or `openai_decisions`.",
        ],
    );
    let file = loaded(&provider(
        "house",
        "base_url = \"https://llm.example.com\"\nauth = \"bearer\"\ngeneration = \"openai_responses\"\ncount_tokens = \"openai_responses\"\nmore_formats = [{ format = \"openai_chat\" }]\nembeddings = \"openai_embeddings\"\nmedia = [\"images\", \"decisions\"]\ndecisions = { format = \"system_one\", path = \"/v2/systemone\", media = \"state\" }",
    ));
    let house = file.custom_providers.get("house").unwrap();
    let house = house.custom().unwrap();
    assert_eq!(house.name(), "house");
    assert_eq!(house.count_tokens(), Some(DialectId::OpenAiResponses));
    assert_eq!(house.more_formats().len(), 1);
    assert_eq!(house.decisions().unwrap().path, "/v2/systemone");
}

#[test]
fn a_custom_provider_without_a_key_takes_none() {
    refuses(
        &with(
            r#"[gateway.custom_providers.house]
base_url = "https://llm.example.com"
auth = "none"
generation = "openai_chat"
[gateway.provider_keys.house]
provider = »"house"
secret = { env = "OPENAI_API_KEY_2" }"#,
        ),
        &["The custom provider `house` takes no key; Kaeso calls it without one."],
    );
}

#[test]
fn a_models_overrides_are_the_platform_apis() {
    let model = |rest: &str| {
        with(&format!(
            "[gateway.models.other]\nprovider = \"anthropic\"\nmodel_id = \"claude-haiku-latest\"\n{rest}"
        ))
    };
    refuses(
        &model(
            r#"[gateway.models.other.overrides]
»context = 5
»input = "1"
output_price = »2.5
output_limit = »0
input_modalities = »["text", "smell"]
timeout_seconds = »"long"
price_tiers = [{ context_above = 200000, input_price = "2" }, »{ above = 1 }]"#,
        )
        .replace("output_limit = »0", "output_limit = 0")
        .replace("input_modalities = »", "input_modalities = "),
        &[
            "`context` isn't a setting of a model's overrides; did you mean `context_limit`?",
            "`input` isn't a setting of a model's overrides; did you mean `input_modalities`?",
            "Write a fraction in quotes, such as `\"0.25\"`, so that it stays exact.",
            "`timeout_seconds` has a value of the wrong type or form.",
            "An item of `price_tiers` can't be read: unknown field `above`, expected one of `context_above`, `input_price`, `output_price`, `cache_read_price`, `cache_write_price`, `cache_write_1h_price`.",
        ],
    );
    refuses(
        &model(
            r#"overrides = { output_limit = »0, input_modalities = »["text", "smell"], currency = »"EUR", input_price = "1" }"#,
        ),
        &[
            "`output_limit` must be positive.",
            "`smell` is not one of text, image, pdf, audio, video.",
            "Prices in a file are in US dollars; convert them and leave `currency` out.",
        ],
    );
    let file = loaded(&model("overrides = { input_price = \"0.8\" }"));
    let line = file
        .catalogue
        .entries()
        .iter()
        .find(|e| e.is_line())
        .unwrap();
    assert_eq!(line.called(), "claude-haiku-4-5");
    let prices = line.prices.as_ref().unwrap().at(NOW).model.unwrap();
    assert_eq!(
        prices
            .prices
            .as_ref()
            .unwrap()
            .input_price
            .unwrap()
            .to_string(),
        "0.8"
    );
}

#[test]
fn a_custom_model_describes_itself() {
    refuses(
        &with(
            r#"[gateway.custom_providers.house]
base_url = "https://llm.example.com"
auth = "none"
generation = "openai_chat"
[gateway.models.llama]
provider = "house"
model_id = "llama"
custom = »false
overrides = »{ context_limit = 128000 }"#,
        ),
        &[
            "A custom provider's models are always custom; leave `custom` out.",
            "A custom model needs input_modalities, output_modalities, output_limit, input_price, output_price.",
        ],
    );
    refuses(
        &with(
            r#"[gateway.models.again]
provider = "anthropic"
model_id = "claude-haiku-4-5"
[gateway.models.spaced]
provider = "anthropic"
model_id = »"claude haiku""#,
        )
        .replace("[gateway.models.again]", "[gateway.models.»again]"),
        &[
            "This provider's model is in the file already; keep one of the two.",
            "A model id has 1 to 200 characters and no spaces.",
        ],
    );
}

#[test]
fn what_may_change_without_the_file_is_only_a_warning() {
    let (text, places) = marked(
        &with(
            r#"[gateway.models.new]
provider = "anthropic"
model_id = »"claude-haiku-9"
[gateway.models.mini]
provider = »"openai"
model_id = "gpt-5.4-mini"
[gateway.keys.old]
hash = "sha256:HASH"
expires_on = »"2026-12-31""#,
        )
        .replace("HASH", &"Cd".repeat(32)),
    );
    let file = loaded(&text);
    assert_eq!(
        said(&file.warnings),
        at(
            &places,
            &[
                "The model data doesn't list `claude-haiku-9` for Anthropic, so its price and abilities are unknown; check the id, or describe the model with `custom = true` and `overrides`.",
                "No provider key is for `openai`, so requests to this model fail.",
                "This key has expired; every request with it is refused.",
            ]
        )
    );
    assert_eq!(file.catalogue.entries().len(), 3);
    assert_eq!(file.keys.len(), 2);

    let bare = loaded("store = \"file\"\n[gateway]");
    assert_eq!(
        said(&bare.warnings),
        [(
            2,
            1,
            "There is no key under `[gateway.keys]`, so every request is refused."
        )]
    );
}

#[test]
fn an_api_key_stands_as_its_hash() {
    let secret = format!("sk-kso-{}", "A1b2".repeat(12));
    let hash: String = kaeso_core::secret::hash(&secret)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let file = loaded(&with(&format!(
        "[gateway.keys.own]\nhash = \"sha256:{hash}\""
    )));
    let own = file.keys.iter().find(|k| k.name == "own").unwrap();
    assert_eq!(own.hash, kaeso_core::secret::hash(&secret));

    refuses(
        &with(&format!("[gateway.keys.own]\nhash = »\"{secret}\"")),
        &[
            "This is a key itself, which never stands in this file; put its hash here, and a new key into use.",
        ],
    );
    for wrong in [
        "",
        "sha256:",
        "sha256:+f",
        "md5:00",
        hash.as_str(),
        &format!("sha256:{hash}0"),
    ] {
        refuses(
            &with(&format!("[gateway.keys.own]\nhash = »\"{wrong}\"")),
            &["`hash` is `sha256:` and the 64 hexadecimal digits of the key's SHA-256."],
        );
    }
    refuses(
        &with(&format!(
            "[gateway.keys.»\"{secret}\"]\nhash = \"sha256:{hash}\""
        )),
        &["This name looks like a key; give the entry a name of its own, such as `shop`."],
    );
    refuses(
        &with(&format!(
            "[gateway.keys.own]\nhash = »\"sha256:{}\"",
            "AB".repeat(32)
        )),
        &["Another key in the file has this hash; give each app a key of its own."],
    );
}

#[test]
fn a_key_names_models_networks_and_a_day() {
    let key = |rest: &str| {
        with(&format!(
            "[gateway.aliases.fast]\nroute = {{ type = \"model\", model = \"haiku\" }}\n[gateway.keys.own]\nhash = \"sha256:{}\"\n{rest}",
            "cd".repeat(32)
        ))
    };
    refuses(
        &key(
            "models = [»\"fast\", »\"anthropic/claude-haiku-4-5\", »3]\nallowed_networks = [»\"example.com\", »\"::ffff:0:0/90\"]\nexpires_on = »\"soon\"\n»platform = true",
        ),
        &[
            "`fast` is an alias; name the models its route calls instead.",
            "Name the model as this file does, `haiku`.",
            "`models` lists text in quotes, not a whole number.",
            "Every entry of `allowed_networks` must be a network such as `203.0.113.0/24`.",
            "Every entry of `allowed_networks` must be a network such as `203.0.113.0/24`.",
            "`expires_on` is a date, such as `2027-06-30`; the key stops when that day begins in UTC.",
            "`platform` isn't a setting of an API key; it has `hash`, `models`, `allowed_networks`, `expires_on`.",
        ],
    );
    refuses(
        &key("models = »[]\nallowed_networks = »[]"),
        &[
            "Name at least one model, or leave `models` out for every model.",
            "Name at least one network, or leave `allowed_networks` out for every network.",
        ],
    );
    let file = loaded(&key(
        "allowed_networks = [\"203.0.113.9\", \"::ffff:203.0.113.9\", \"2001:db8::1/32\"]",
    ));
    let own = file.keys.iter().find(|k| k.name == "own").unwrap();
    let nets: Vec<String> = own
        .allowed_networks
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(nets, ["203.0.113.9/32", "2001:db8::/32"]);
}

#[test]
fn a_route_takes_every_kind_of_step() {
    let file = loaded(&with(
        r#"[gateway.provider_keys.typesafe]
provider = "typesafe"
secret = { env = "OPENAI_API_KEY_2" }
[gateway.models.judge]
provider = "typesafe"
model_id = "jev-latest"
[gateway.aliases.smart.route]
type = "classify"
model = "judge"
reads = "all_messages"
timeout_ms = 500
branches = [
  { label = "simple", description = "Small talk.", min_probability = 60, step = { type = "model", model = "haiku", retries = 2, timeout_seconds = 30 } },
  { label = "hard", description = "Long work.", step = { type = "best", by = "cost", branches = [
    { step = { type = "model", model = "haiku" } },
    { step = { type = "model", model = "haiku" } },
  ], fallback = { type = "model", model = "haiku" } } },
]
[gateway.aliases.smart.route.else]
type = "condition"
match = "any"
rules = [
  { field = "header", name = "x-plan", op = "equals", value = "paid" },
  { field = "header", name = "x-trial", op = "present" },
  { field = "format", op = "in", value = ["openai_chat"] },
  { field = "feature", op = "not_used", value = "tools" },
  { field = "input_tokens", op = "at_least", value = 1000 },
  { field = "key", op = "not_in", value = ["shop"] },
]
[gateway.aliases.smart.route.else.then]
type = "model"
model = "haiku"
[gateway.aliases.smart.route.else.else]
type = "split"
by = "header"
header = "x-user-id"
branches = [
  { weight = 10, step = { type = "model", model = "haiku" } },
  { weight = 90, step = { type = "model", model = "haiku" } },
]"#,
    ));
    let [smart] = file.catalogue.aliases() else {
        panic!("one alias");
    };
    let shop = file.keys[0].id;
    let id_of = |name: &str| {
        let entry = file.catalogue.entries().iter().find(|e| e.model_id == name);
        kaeso_core::id::CatalogueModelId::from_uuid(entry.unwrap().id).to_string()
    };
    let haiku = json!({ "type": "model", "model": id_of("claude-haiku-4-5") });
    let mut first = haiku.clone();
    first["retries"] = json!(2);
    first["timeout_seconds"] = json!(30);
    let expected: Step = serde_json::from_value(json!({
        "type": "classify", "model": id_of("jev-latest"), "reads": "all_messages", "timeout_ms": 500,
        "branches": [
            { "label": "simple", "description": "Small talk.", "min_probability": 60, "step": first },
            { "label": "hard", "description": "Long work.", "step": {
                "type": "best", "by": "cost", "branches": [{ "step": haiku }, { "step": haiku }],
                "fallback": haiku
            } },
        ],
        "else": {
            "type": "condition", "match": "any",
            "rules": [
                { "field": "header", "name": "x-plan", "op": "equals", "value": "paid" },
                { "field": "header", "name": "x-trial", "op": "present" },
                { "field": "format", "op": "in", "value": ["openai_chat"] },
                { "field": "feature", "op": "not_used", "value": "tools" },
                { "field": "input_tokens", "op": "at_least", "value": 1000 },
                { "field": "key", "op": "not_in", "value": [shop.to_string()] },
            ],
            "then": haiku,
            "else": { "type": "split", "by": "header", "header": "x-user-id", "branches": [
                { "weight": 10, "step": haiku }, { "weight": 90, "step": haiku },
            ] },
        },
    }))
    .unwrap();
    assert_eq!(smart.route, expected, "the same as over the Platform API");
}

#[test]
fn a_route_is_checked_as_the_console_checks_it() {
    let alias = |route: &str| with(&format!("[gateway.aliases.fast]\nroute = {route}"));
    refuses(
        &alias(
            r#"{ type = "split", by = "request", header = »"x-plan", branches = [
  { weight = 50, step = { type = "model", model = "haiku", fall_back_on = »[], fallback = { type = "model", model = »"mini" } } },
  { weight = 50, step = { type = "classify", model = "haiku", branches = »[], else = { type = "model", model = "haiku" } } },
] }"#,
        ),
        &[
            "Only a split by header reads a header; remove `header`.",
            "Choose when this step falls back, or remove its fallback.",
            "`mini` isn't a model under `[gateway.models]`.",
            "A classify step has 2 to 8 labels.",
        ],
    );
    refuses(
        &alias(
            r#"{ type = "condition", match = "all", rules = [
  { field = "header", name = »"authorization", op = "present" },
], then = { type = »"modle", model = "haiku" }, else = { type = "model", model = "haiku" } }"#,
        ),
        &[
            "Routes can\'t read this header, since it carries credentials.",
            "`type` can't be `modle`; it takes `model`, `condition`, `split`, `best` or `classify`.",
        ],
    );
    refuses(
        &alias(
            r#"{ type = "condition", match = "all", rules = [
  { field = "header", name = »"authorization", op = "present" },
], then = { type = "model", model = "haiku" }, else = { type = "model", model = "haiku" } }"#,
        ),
        &["Routes can't read this header, since it carries credentials."],
    );
    refuses(
        &alias(
            r#"{ type = "condition", match = »"some", rules = [
  { field = »"member", op = "in", value = ["ada"] },
  { field = "key", op = "in", value = [»"shopp"] },
  »{ field = "feature", op = "used" },
], then = { type = "model", model = "haiku" }, else = »3 }"#,
        ),
        &[
            "`match` can't be `some`; it takes `all` or `any`.",
            "A Kaeso that runs from a file has no members or service accounts; use a `key` rule.",
            "`shopp` isn't a key under `[gateway.keys]`; did you mean `shop`?",
            "`value` is missing from a rule: give what it compares with.",
            "This must be a table with the settings of a step, not a whole number.",
        ],
    );
    let mut deep = "{ type = \"model\", model = \"haiku\" }".to_owned();
    for _ in 0..12 {
        deep = format!("{{ type = \"model\", model = \"haiku\", fallback = {deep} }}");
    }
    let problems = load(&alias(&deep)).unwrap_err();
    assert_eq!(
        problems
            .errors
            .iter()
            .map(|p| p.message.as_str())
            .collect::<Vec<_>>(),
        ["A route is at most 12 steps deep."]
    );
}

#[test]
fn alias_names_follow_the_consoles_rules() {
    refuses(
        &with(
            r#"[gateway.aliases.»"a/b"]
route = { type = "model", model = "haiku" }
[gateway.aliases.opus-5]
route = { type = "model", model = "haiku" }
[gateway.aliases.»Opus_5]
route = { type = "model", model = "haiku" }
[gateway.aliases.empty]"#,
        )
        .replace("[gateway.aliases.empty]", "»[gateway.aliases.empty]"),
        &[
            "An alias must not contain spaces, control characters or `/`.",
            "Another alias differs from this name only in case, `_` or `-`; choose another name.",
            "`route` is missing from an alias: say what a request does, such as `{ type = \"model\", model = \"…\" }`.",
        ],
    );
}

#[test]
fn a_limit_is_checked_as_the_console_checks_it() {
    let limits = |rest: &str| with(&format!("[[gateway.limits]]\n{rest}"));
    refuses(
        &limits(
            "kind = \"token_rate\"\nperiod = »\"month\"\namount = 5\nhard = »false\n[[gateway.limits]]\nkind = »\"tool_call_rate\"\nperiod = \"minute\"\namount = 5\n[[gateway.limits]]\nkind = \"spend_budget\"\nperiod = \"day\"\namount = »\"a lot\"\n»currency = \"EUR\"\nalert_thresholds = »[50, 500]\nmodels = »[]\nproviders = [»\"opnai\"]\n[[gateway.limits]]\nkind = \"spend_budget\"\nperiod = \"week\"\namount = »true\nreset_hour = »24",
        ),
        &[
            "Rates are per `minute`.",
            "Rates are always hard; leave `hard` out.",
            "A Kaeso that runs from a file has no MCP portal, whose tool calls `tool_call_rate` counts.",
            "`amount` takes a positive number, such as `200` or `\"12.50\"`.",
            "Spend budgets in a file are in US dollars; leave `currency` out.",
            "Alert thresholds are up to 10 ascending percentages from 1 to 100.",
            "Name at least one, or leave `models` out to count every request.",
            "`opnai` isn't a provider Kaeso knows; did you mean `openai`?",
            "`amount` takes a number, not `true` or `false`.",
            "`reset_hour` is 0 to 23.",
        ],
    );
    refuses(
        &limits(
            "kind = \"spend_budget\"\nperiod = \"month\"\namount = 5\n»[[gateway.limits]]\nkind = \"spend_budget\"\nperiod = \"month\"\namount = 9\n[[gateway.limits]]\nkey = \"shop\"\nkind = \"spend_budget\"\nperiod = \"month\"\namount = »6",
        ),
        &[
            "Another limit in the file counts the same; keep one of the two.",
            "This limit is higher than the file's monthly spend budget of 5 USD.",
        ],
    );
    let file = loaded(&limits(
        "kind = \"token_budget\"\nperiod = \"day\"\nrolling = 7\nmeasure = \"output\"\namount = 1000\nhard = false\nalert_thresholds = [90]\nmodels = [\"haiku\"]\nproviders = [\"openai\"]\n[[gateway.limits]]\nkind = \"spend_budget\"\nperiod = \"week\"\nweek_starts_on = \"sunday\"\nreset_hour = 6\namount = \"12.50\"",
    ));
    let [tokens, spend] = &file.limits[..] else {
        panic!("two limits");
    };
    assert_eq!(tokens.rolling, Some(7));
    assert!(!tokens.hard);
    assert_eq!(tokens.thresholds, [90]);
    assert_eq!(tokens.scope.models[0].called, "claude-haiku-4-5");
    assert_eq!(tokens.scope.providers, ["openai"]);
    assert_eq!(spend.describe(), "weekly spend budget of 12.5 USD");
    assert_eq!(spend.resets.hour, 6);
    assert_eq!(spend.zone, None);
}

#[test]
fn a_file_that_names_what_isnt_there_is_refused() {
    refuses(
        &with(
            r#"[gateway.»guardrails.pii]
[gateway.request_log]
to = "stdout"
metadata_retention_days = »7
»content_logging = true"#,
        ),
        &[
            "A Kaeso that runs from a file has no guardrails; leave `guardrails` out.",
            "Kaeso keeps nothing it writes to `stdout`; leave this out, or log to a file.",
            "The request log of a file never holds what requests and replies say; leave this out.",
        ],
    );
    refuses(
        &with("[gateway]\nlimits_time_zone = »\"Berlin\""),
        &["`limits_time_zone` isn't a known time zone; choose one such as `Europe/Berlin`."],
    );
    let file = loaded(&with("[gateway.request_log]\nto = \"stdout\""));
    assert_eq!(
        file.request_log,
        Some(RequestLog {
            to: LogTarget::Stdout,
            metadata_retention_days: None,
        })
    );
}

#[test]
fn a_check_leaves_the_secrets_alone() {
    assert_eq!(check(EXAMPLE, &snapshot(), NOW), Problems::default());
    let missing = EXAMPLE.replace("ANTHROPIC_API_KEY", "NOT_SET_HERE");
    assert_eq!(check(&missing, &snapshot(), NOW), Problems::default());
    assert_eq!(
        load(&missing).unwrap_err().to_string(),
        "line 17, column 18: The variable `NOT_SET_HERE` isn't set."
    );
}

#[test]
fn the_debug_form_of_a_file_holds_no_secret() {
    let shown = format!("{:?}", loaded(EXAMPLE));
    assert!(shown.contains("ANTHROPIC_API_KEY"));
    for secret in [ANTHROPIC, "sk-proj-first", "sk-proj-second"] {
        assert!(!shown.contains(secret));
    }
}

#[test]
fn one_mistake_is_named_once() {
    refuses(
        &with("[gateway.limits]\nkind = \"spend_budget\"")
            .replace("[gateway.limits]", "»[gateway.limits]"),
        &["Each limit stands under `[[gateway.limits]]`, with two brackets on each side."],
    );
    refuses(
        &with(
            r#"[gateway.custom_providers.house]
base_url = "https://llm.example.com"
auth = "none"
generation = "openai_chat"
media = [»"decisons"]
decisions = { format = "system_one" }
[gateway.models.other]
provider = "anthropic"
model_id = "claude-haiku-latest"
»context_limit = 5
overrides = { currency = »"eur" }
[gateway.aliases.fast]
route = { type = "model", model = "haiku", fall_back_on = [»"limted"], fallback = { type = "model", model = "other" } }
[gateway.aliases.» spaced]
route = { type = "model", model = "haiku" }
[gateway.request_log]
to = »"Stdout""#,
        )
        .replace("» spaced", "»\" spaced\""),
        &[
            "`media` can't be `decisons`; it takes `images`, `speech`, `transcriptions`, `videos` or `decisions`.",
            "`context_limit` goes under the model's `overrides`.",
            "Prices in a file are in US dollars; convert them and leave `currency` out.",
            "`fall_back_on` can't be `limted`; it takes `unavailable`, `limited`, `unsupported` or `rejected`.",
            "An alias must not contain spaces, control characters or `/`.",
            "`to` takes `stdout` or the path of a file, such as `/var/log/kaeso/requests.jsonl`.",
        ],
    );
    refuses(
        &with(
            "[gateway.models]\nlong = »\"x\"\n[gateway.aliases.fast]\nroute = { type = \"model\", model = \"long\" }",
        ),
        &["This must be a table with the settings of a model, not text."],
    );
}

#[test]
fn a_file_goes_on_loading_when_kaeso_or_its_data_learns_something() {
    let (text, places) = marked(&with(
        r#"[gateway.custom_providers.»openai]
base_url = "https://llm.example.com"
auth = "bearer"
generation = "openai_chat"
[gateway.aliases.smart.route]
type = "classify"
model = »"haiku"
branches = [
  { label = "a", description = "One.", step = { type = "model", model = "haiku" } },
  { label = "b", description = "Two.", step = { type = "model", model = "haiku" } },
]
else = { type = "model", model = "haiku" }"#,
    ));
    let file = loaded(&text);
    assert_eq!(
        said(&file.warnings),
        at(
            &places,
            &[
                "`openai` is also a built-in provider; the one this file describes is used.",
                "The model data says this model answers no decision questions, so every request takes `else`.",
            ]
        )
    );
    let openai = file.custom_providers.get("openai").unwrap();
    assert!(openai.custom().is_some());
}

const KEYS: [&str; 7] = [
    "sk-ant-api03-Zx81Qw92Er73Ty64Ui55",
    "gsk_Zx81Qw92Er73Ty64Ui55Op46As37",
    "7f3a9c0e5b1d48f2a6c0e9b3d7f1a5c8",
    "AIzaSyZx81Qw92Er73Ty64Ui55Op46As37Df",
    "0d5b7a5e-1c2f-4a59-9a8e-3f1d2c4b5a6e",
    "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
    "A1B2C3D4E5F6A7B8C9D0E1F2A3B4C5D6",
];

// Someone who pastes a key into the wrong place finds the place, not the key, in the log.
#[test]
fn a_key_in_any_place_never_shows_in_a_message() {
    let quoted: Vec<(usize, usize)> = {
        let quotes: Vec<usize> = EXAMPLE.match_indices('"').map(|(i, _)| i).collect();
        quotes.chunks(2).map(|q| (q[0] + 1, q[1])).collect()
    };
    let snapshot = snapshot();
    for (start, end) in quoted {
        for key in KEYS {
            let text = format!("{}{key}{}", &EXAMPLE[..start], &EXAMPLE[end..]);
            let problems = match read(&text, &snapshot, NOW, &machine()) {
                Ok(file) => file.warnings,
                Err(p) => [p.errors, p.warnings].concat(),
            };
            for p in problems {
                assert!(!p.message.contains(key), "{p}\n{text}");
            }
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn no_text_makes_it_panic(text in "\\PC{0,200}") {
        check(&text, &snapshot(), NOW);
    }

    // Lines of the example cut, doubled, mixed and with a piece replaced: mostly readable, and
    // wrong somewhere.
    #[test]
    fn no_edit_of_a_file_makes_it_panic(
        picked in proptest::collection::vec(0usize..EXAMPLE.lines().count(), 1..80),
        piece in prop_oneof![
            Just("true"), Just("-1"), Just("0x7fffffffffffffff"), Just("1e999"), Just("[]"),
            Just("[[{}]]"), Just("{ a.b.c = 1 }"), Just("\"\""), Just("\"\u{202e}\""),
            Just("1979-05-27T07:32:00Z"), Just("99999999999999999999"),
        ],
        nth in 0usize..40,
    ) {
        let lines: Vec<&str> = EXAMPLE.lines().collect();
        let mut text = String::from("store = \"file\"\n");
        for (i, line) in picked.iter().enumerate() {
            match line_value(lines[*line]).filter(|_| i == nth) {
                Some(name) => text.push_str(&format!("{name}= {piece}\n")),
                None => text.push_str(&format!("{}\n", lines[*line])),
            }
        }
        let problems = check(&text, &snapshot(), NOW);
        let last = text.lines().count() + 1;
        for p in problems.errors.iter().chain(&problems.warnings) {
            prop_assert!(p.line >= 1 && p.line <= last && p.column >= 1);
            prop_assert!(p.message.ends_with(['.', '?']), "{}", p.message);
        }
    }

    // Each line of the example with another value, so every field meets every type.
    #[test]
    fn a_field_with_a_value_of_another_type_is_refused_at_its_line(
        at in 0usize..EXAMPLE.lines().count(),
        piece in prop_oneof![Just("-1.5"), Just("[[1]]"), Just("{ x = { y = 1 } }")],
    ) {
        let mut lines: Vec<String> = EXAMPLE.lines().map(str::to_owned).collect();
        let in_gateway = lines[..=at].iter().any(|l| l == "[gateway]");
        let Some(name) = line_value(&lines[at]).filter(|_| in_gateway) else {
            return Ok(());
        };
        lines[at] = format!("{name}= {piece}");
        let problems = check(&lines.join("\n"), &snapshot(), NOW);
        prop_assert!(problems.errors.iter().any(|p| p.line == at + 1), "{}", lines[at]);
    }
}

fn line_value(line: &str) -> Option<&str> {
    line.split_once('=')
        .map(|(name, _)| name)
        .filter(|name| !name.starts_with('['))
}
