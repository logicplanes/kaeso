// What Codex can send to a Responses provider, and what every provider gets of it. `types.json`
// is read from Codex's source by `scripts/codex-wire.mjs`; `cases.json` holds a request for each.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use kaeso_codecs::openai_responses::for_chatgpt_plan;
use kaeso_codecs::{EgressCtx, EncodeCtx, HeaderList, dispatch, passthrough, sse};
use kaeso_core::catalogue::capability::prepare;
use kaeso_core::provider::PROVIDERS;
use kaeso_kpp::{DialectId, Request, RequestKind, StreamMode};
use serde_json::{Value, json};

use crate::check::{
    ANTHROPIC, CHAT, GEMINI, RESPONSES, Target, built_in, context, faults, targets,
};

pub(crate) struct Case {
    pub(crate) name: String,
    pub(crate) body: Value,
    /// The settings the case is about, as they stand in `body`.
    fields: Value,
    /// Words that have to reach the model.
    pub(crate) keep: Vec<String>,
    /// Whether every provider that takes tools has to take it, but for those in `except`: all of an
    /// API, `openai_chat`, or one provider's, `openai_responses/xai`.
    pub(crate) everywhere: bool,
    pub(crate) except: Vec<String>,
    /// Why Kaeso refuses it on purpose instead of leaving it out.
    why: Option<String>,
    /// What Kaeso still lacks for it, or does without anybody having proven that it works.
    gap: Option<String>,
}

pub(crate) fn cases() -> Vec<Case> {
    let doc: Value = serde_json::from_str(include_str!("cases.json")).unwrap();
    let words = |list: &Value| -> Vec<String> {
        list.as_array()
            .into_iter()
            .flatten()
            .map(|w| w.as_str().unwrap().to_owned())
            .collect()
    };
    doc["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|case| {
            let mut body = json!({
                "model": "some-model", "stream": true, "store": false, "tool_choice": "auto",
                "include": ["reasoning.encrypted_content"],
                "input": case["input"],
            });
            if let Some(tools) = case.get("tools") {
                body["tools"] = tools.clone();
            }
            for (field, value) in case["fields"].as_object().into_iter().flatten() {
                body[field] = value.clone();
            }
            Case {
                name: case["name"].as_str().unwrap().to_owned(),
                body,
                fields: case["fields"].clone(),
                keep: words(&case["keep"]),
                everywhere: case["everywhere"] == true,
                except: words(&case["except"]),
                why: case["why"].as_str().map(str::to_owned),
                gap: case["gap"].as_str().map(str::to_owned),
            }
        })
        .collect()
}

fn decode(body: &Value) -> Request {
    dispatch::decode_request(
        RESPONSES,
        RequestKind::Generate,
        &serde_json::to_vec(body).unwrap(),
        &HeaderList::new(),
    )
    .unwrap_or_else(|e| panic!("{e}: {body}"))
}

type Lists = BTreeMap<String, BTreeSet<String>>;

fn listed(what: &str) -> Lists {
    let doc: Value = serde_json::from_str(include_str!("types.json")).unwrap();
    serde_json::from_value(doc[what].clone()).unwrap()
}

fn types() -> Lists {
    listed("types")
}

// Codex has its own names for two efforts. For `ultra` it sends one the model lists, mostly `max`.
const CALLED: [(&str, &str); 2] = [("ultra", "max"), ("persistent", "disabled")];

/// What the cases hold: every type, `item/message`, and for each the fields every one of them has.
#[derive(Default)]
struct Seen(BTreeMap<String, Vec<BTreeSet<String>>>);

impl Seen {
    fn note(&mut self, list: &str, of: &Value) {
        let each = match of {
            Value::Array(all) => all.as_slice(),
            one => std::slice::from_ref(one),
        };
        for one in each {
            if let Some(ty) = one["type"].as_str() {
                self.0
                    .entry(format!("{list}/{ty}"))
                    .or_default()
                    .push(set(one));
            }
        }
    }

    fn note_tools(&mut self, tools: &Value) {
        self.note("tool", tools);
        for tool in tools.as_array().into_iter().flatten() {
            self.note_tools(&tool["tools"]);
        }
    }

    fn note_effort(&mut self, reasoning: &Value) {
        if let Some(effort) = reasoning["effort"].as_str() {
            let level = CALLED.iter().find(|(_, sent)| *sent == effort);
            let level = level.map_or(effort, |(called, _)| called);
            self.0.entry(format!("effort/{level}")).or_default();
            self.0.entry(format!("effort/{effort}")).or_default();
        }
    }

    fn note_request(&mut self, body: &Value) {
        let metadata = |item: &Value| set(&item["internal_chat_message_metadata_passthrough"]);
        for field in set(body) {
            self.0.entry(format!("field/{field}")).or_default();
        }
        self.note_tools(&body["tools"]);
        self.note("item", &body["input"]);
        self.note_effort(&body["reasoning"]);
        for item in body["input"].as_array().unwrap() {
            self.note_effort(&item["reasoning"]);
            for field in metadata(item) {
                self.0.entry(format!("metadata/{field}")).or_default();
            }
            self.note_tools(&item["tools"]);
            self.note("output", &item["output"]);
            self.note("summary", &item["summary"]);
            let (content, action) = match item["type"].as_str() {
                Some("agent_message") => ("agent_message", "search"),
                Some("reasoning") => ("reasoning", "search"),
                Some("local_shell_call") => ("message", "shell"),
                _ => ("message", "search"),
            };
            self.note(content, &item["content"]);
            self.note(action, &item["action"]);
        }
    }

    /// Whether a request has `field` of a type, and one leaves it out if it `may_be_missing`.
    fn covers(&self, ty: &str, field: &str, may_be_missing: bool) -> bool {
        let all = self.0.get(ty).map(Vec::as_slice).unwrap_or_default();
        let has = |one: &BTreeSet<String>| one.contains(field);
        all.iter().any(has) && (!may_be_missing || !all.iter().all(has))
    }
}

fn set(of: &Value) -> BTreeSet<String> {
    let fields = of.as_object().into_iter().flatten();
    fields
        .filter(|(_, v)| !v.is_null())
        .map(|(field, _)| field.clone())
        .collect()
}

// Codex only reads events; `codex_can_read_every_stream_kaeso_writes` has those Kaeso sends.
#[test]
fn everything_codex_can_send_has_a_case() {
    let mut seen = Seen::default();
    for case in cases() {
        seen.note_request(&case.body);
    }
    let mut missing: Vec<String> = types()
        .into_iter()
        .filter(|(list, _)| list != "event")
        .flat_map(|(list, names)| names.into_iter().map(move |n| format!("{list}/{n}")))
        .filter(|ty| !seen.0.contains_key(ty))
        .collect();
    for (ty, fields) in listed("fields") {
        for field in fields {
            let name = field.trim_end_matches('?');
            if !seen.covers(&ty, name, field.ends_with('?')) {
                missing.push(format!("{ty}.{field}"));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "Codex can send these, and cases.json has no request with them, or none without one that may be missing (`?`): {missing:#?}"
    );
}

/// `openai_chat` when the outcome is the same for every provider of the dialect, or those it holds for:
/// `openai_chat only …`, `openai_chat but …`, or for a single one `openai_chat/openai`.
fn holders(names: &BTreeSet<String>, all: &BTreeSet<String>) -> String {
    let dialect = |n: &str| n.split('/').next().unwrap_or_default().to_owned();
    let mut out: Vec<String> = Vec::new();
    for d in all.iter().map(|n| dialect(n)).collect::<BTreeSet<_>>() {
        let of = |set: &BTreeSet<String>| -> Vec<String> {
            set.iter().filter(|n| dialect(n) == d).cloned().collect()
        };
        let (here, whole) = (of(names), of(all));
        if here.is_empty() {
            continue;
        }
        let but: Vec<&str> = whole
            .iter()
            .filter(|n| !here.contains(n))
            .filter_map(|n| n.split('/').nth(1))
            .collect();
        if but.is_empty() {
            out.push(d);
        } else if but.len() < here.len() {
            out.push(format!("{d} but {}", but.join(", ")));
        } else if here.len() == 1 {
            out.extend(here);
        } else {
            let only = here.iter().filter_map(|n| n.split('/').nth(1));
            out.push(format!("{d} only {}", only.collect::<Vec<_>>().join(", ")));
        }
    }
    out.join("; ")
}

// A refusal without its advice and the names of the API and the provider, so that the same one is
// one line.
fn reason(message: &str, target: &Target) -> String {
    let first = message.split_inclusive(". ").next().unwrap_or(message);
    let api = target.dialect.display_name();
    let first = first
        .trim_end()
        .replace(&format!("The model `{}`", target.model), "The model")
        .replace(&format!(" in {api}."), " there.")
        .replace(&format!(" by {api}."), " there.")
        .replace(&format!(" {api} can't"), " the provider can't");
    match target.told_as() {
        Some(name) => first
            .replace(&format!(" {name} can't"), " the provider can't")
            .replace(&format!(" by {name};"), " by the provider;")
            .replace(&format!("; {name} "), "; the provider ")
            .replace(name, "The provider"),
        None => first,
    }
}

// The settings Kaeso drops or changes without naming them, and why nobody misses them.
const SILENT: [(&str, &str); 8] = [
    (
        "client_metadata.x-codex-turn-metadata",
        "Codex's own bookkeeping; no model sees it, at OpenAI neither.",
    ),
    (
        "parallel_tool_calls",
        "`true` only allows what these APIs do anyway.",
    ),
    (
        "prompt_cache_key",
        "It only says which cache to look in, and these APIs find theirs without it.",
    ),
    (
        "prompt_cache_options.ttl",
        "Claude keeps a cache for 5 minutes or an hour, so more than 5 minutes is an hour.",
    ),
    (
        "reasoning.encrypted_content",
        "It asks for reasoning Codex can send back, which Kaeso's replies always have.",
    ),
    (
        "reasoning.summary",
        "It asks for readable reasoning, as each API has it or has no field for it.",
    ),
    ("store", "`false` is what these APIs do anyway."),
    ("stream", "These APIs have it in the address."),
];

/// Each setting of `fields`: its name as Kaeso writes it, its value, and `body` without it.
fn settings(fields: &Value, body: &Value) -> Vec<(String, Value, Value)> {
    let mut all = Vec::new();
    for (field, value) in fields.as_object().into_iter().flatten() {
        let mut add = |name: String, value: &Value, rest: Option<Value>| {
            let mut body = body.clone();
            match rest {
                Some(rest) => body[field] = rest,
                None => drop(body.as_object_mut().unwrap().remove(field)),
            }
            all.push((name, value.clone(), body));
        };
        match value {
            Value::Object(members) => {
                for (member, value) in members {
                    let mut rest = members.clone();
                    rest.remove(member);
                    add(format!("{field}.{member}"), value, Some(rest.into()));
                }
            }
            Value::Array(values) => {
                for (i, value) in values.iter().enumerate() {
                    let mut rest = values.clone();
                    rest.remove(i);
                    add(value.as_str().unwrap().to_owned(), value, Some(rest.into()));
                }
            }
            value => add(field.clone(), value, None),
        }
    }
    all
}

/// Every value in `v` under its name. In `{"auto": {}}` the name is the value.
fn leaves(name: &str, v: &Value, into: &mut Vec<(String, String)>) {
    match v {
        Value::Array(all) => all.iter().for_each(|v| leaves(name, v, into)),
        Value::Object(all) => {
            for (own, v) in all {
                if v.as_object().is_some_and(serde_json::Map::is_empty) {
                    into.push((name.to_owned(), own.to_lowercase()));
                }
                leaves(own, v, into);
            }
        }
        Value::String(s) => into.push((name.to_owned(), s.to_lowercase())),
        v => into.push((name.to_owned(), v.to_string())),
    }
}

/// What goes out for a setting, when it isn't its value.
fn changed(value: &Value, with: &Value, without: &Value) -> Option<String> {
    let [mut came, mut before] = [Vec::new(), Vec::new()];
    leaves("", with, &mut came);
    leaves("", without, &mut before);
    for leaf in before {
        if let Some(i) = came.iter().position(|l| *l == leaf) {
            came.remove(i);
        }
    }
    let arrives = match value.as_str() {
        Some(value) => came.iter().any(|(_, v)| *v == value.to_lowercase()),
        None => with != without,
    };
    let came = came.iter().map(|(name, v)| format!("{name}: {v}"));
    (!arrives).then(|| came.collect::<Vec<_>>().join(", "))
}

/// Whether `names` has a setting or the whole field it belongs to.
fn names(names: &[String], setting: &str) -> bool {
    let field = setting.split('.').next().unwrap_or_default();
    names.iter().any(|n| n == setting || n == field)
}

// Perplexity's Sonar takes no tools, and Codex names a tool choice in every request.
const NEVER: &str = "openai_chat/perplexity";

#[test]
fn what_every_provider_gets_of_what_codex_sends() {
    let mut targets = targets();
    targets.retain(|t| t.name() != NEVER);
    let all: BTreeSet<String> = targets.iter().map(Target::name).collect();
    let mut table = String::new();
    let mut wrong = Vec::new();
    let mut silent = BTreeSet::new();
    for case in cases() {
        let req = decode(&case.body);
        let settings: Vec<(String, Value, Request)> = settings(&case.fields, &case.body)
            .into_iter()
            .map(|(name, value, rest)| (name, value, decode(&rest)))
            .collect();
        let mut outcomes: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut taken: BTreeSet<&String> = BTreeSet::new();
        let mut failed = false;
        for target in &targets {
            let name = target.name();
            let mut bad = Vec::new();
            match target.send(&req) {
                Ok(sent) => {
                    let text = sent.body.to_string();
                    for word in case.keep.iter().filter(|w| !text.contains(*w)) {
                        bad.push(format!("goes out without {word}"));
                    }
                    for fault in faults(target.dialect, &sent.body) {
                        bad.push(format!("goes out with {fault}"));
                    }
                    if !target.may_be_openai() && text.contains("gAAAAA") {
                        bad.push("goes out with what only OpenAI can decrypt".to_owned());
                    }
                    if !target.may_be_openai() && text.contains("\"file-") {
                        bad.push("goes out with a file that lies at OpenAI".to_owned());
                    }
                    if name == "openai_responses/xai" && text.contains("\"input_audio\"") {
                        bad.push("goes out with audio".to_owned());
                    }
                    let mut adapted = sent.adapted.clone();
                    let mut unnamed = Vec::new();
                    for (setting, value, rest) in &settings {
                        if names(&sent.left_out, setting) {
                            continue;
                        }
                        let without = target.send(rest).map_or(Value::Null, |sent| sent.body);
                        let Some(now) = changed(value, &sent.body, &without) else {
                            continue;
                        };
                        let becomes = if now.is_empty() {
                            setting.clone()
                        } else {
                            format!("{setting} to {now}")
                        };
                        if let Some(named) = adapted.iter_mut().find(|n| *n == setting) {
                            *named = becomes;
                        } else if SILENT.iter().any(|(own, _)| own == setting) {
                            silent.insert(setting.clone());
                            unnamed.push(becomes);
                        } else {
                            bad.push(format!("loses {becomes} without a word"));
                        }
                    }
                    if name == "openai_responses/openai" {
                        for (field, sent_as) in case.body.as_object().unwrap() {
                            if field != "model"
                                && sent.body[field] != *sent_as
                                && ![&adapted, &sent.left_out]
                                    .iter()
                                    .any(|all| all.iter().any(|n| n.starts_with(field)))
                            {
                                wrong.push(format!("{}: OpenAI gets another {field}", case.name));
                            }
                        }
                    }
                    for (what, of) in [
                        ("leaves out", sent.left_out.join(", ")),
                        ("adapts", adapted.join(", ")),
                        ("doesn't name", unnamed.join(", ")),
                    ] {
                        if !of.is_empty() {
                            let outcome = format!("{what} {of}");
                            outcomes.entry(outcome).or_default().insert(name.clone());
                        }
                    }
                }
                Err(e) => bad.push(format!("refused: {}", reason(&e, target))),
            }
            let dialect = target.dialect.to_string();
            let mut excepted = case.except.iter().filter(|e| **e == dialect || **e == name);
            if bad.is_empty() {
                taken.extend(excepted);
            } else {
                failed = true;
                if case.everywhere && excepted.next().is_none() {
                    wrong.push(format!("{}: {name}: {}", case.name, bad.join("; ")));
                }
            }
            for what in bad {
                outcomes.entry(what).or_default().insert(name.clone());
            }
        }
        for one in taken {
            wrong.push(format!("{}: not all of `{one}` is an exception", case.name));
        }
        if !failed && !case.everywhere {
            wrong.push(format!("{}: every provider takes it", case.name));
        }
        let _ = writeln!(table, "{}", case.name);
        if outcomes.is_empty() {
            let _ = writeln!(table, "  goes out to every provider");
        }
        for (outcome, names) in &outcomes {
            let _ = writeln!(table, "  {}: {outcome}", holders(names, &all));
        }
        for (what, note) in [("on purpose", &case.why), ("known gap", &case.gap)] {
            if let Some(note) = note {
                assert!(failed, "{}: {what}, but nothing fails", case.name);
                let _ = writeln!(table, "  {what}: {note}");
            }
        }
    }
    for (setting, why) in SILENT {
        let _ = writeln!(table, "{setting}, unnamed: {why}");
        if !silent.contains(setting) {
            wrong.push(format!("SILENT: {setting} always arrives or is named"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    insta::assert_snapshot!(table);
}

// What the route of a ChatGPT plan did with each input item and content part; the mock of that route
// answers by it. Tools, request fields and efforts aren't in it.
fn on_a_plan() -> BTreeMap<String, BTreeMap<String, String>> {
    let table = include_str!("../../../kaeso-testkit/src/chatgpt_plan.json");
    serde_json::from_str(table).unwrap()
}

// The cases the route of a plan `refuses` by a code of its own: Kaeso asks the project's next key or
// the alias's next step, and without one the app gets OpenAI's error.
const NEEDS_AN_API_KEY: [&str; 12] = [
    "audio as data",
    "audio as uploaded file",
    "freeform output with audio",
    "freeform output with encrypted content",
    "generated image",
    "generated image with Codex metadata",
    "generated image with encrypted content",
    "generated image, nothing but the picture",
    "hook output, ciphertext",
    "output with audio",
    "output with encrypted content",
    "output with uploaded audio",
];

// A known gap: what the route calls `invalid` has the code of any bad request, so Kaeso gives the app
// that error and asks no other key of the project, though OpenAI's API may take it.
const ENDS_ON_A_PLAN: [&str; 8] = [
    "context compaction",
    "context compaction with Codex metadata",
    "context compaction, empty",
    "local shell call",
    "local shell call with Codex metadata",
    "local shell call with encrypted content",
    "local shell call with everything it can name",
    "local shell call with only an id",
];

#[test]
fn a_chatgpt_plan_has_an_answer_to_every_type() {
    let (types, plan) = (types(), on_a_plan());
    for list in ["item", "message", "output"] {
        let known: BTreeSet<String> = plan[list].keys().cloned().collect();
        assert_eq!(
            known, types[list],
            "chatgpt_plan.json: ask the plan's route about a new type of `{list}`"
        );
    }
}

#[test]
fn a_chatgpt_plan_gets_what_codex_wrote() {
    let openai = Target {
        provider: built_in("openai"),
        dialect: RESPONSES,
        model: "gpt-6.3-astra",
        family: Some("gpt-astra"),
    };
    let table = on_a_plan();
    let mut answers: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for case in cases() {
        let mut req = decode(&case.body);
        let eff = openai.effective();
        let mut plan = prepare(&mut req, RESPONSES, &eff)
            .unwrap_or_else(|e| panic!("{}: {}", case.name, e.message));
        let Request::Generate(g) = &mut req else {
            unreachable!()
        };
        plan.apply_effort_changes(g, RESPONSES, &eff)
            .unwrap_or_else(|e| panic!("{}: {}", case.name, e.message));
        for_chatgpt_plan(g).unwrap();
        let mut ctx = context(EgressCtx::new(&req), &openai.provider, openai.family);
        let sent = dispatch::check(RESPONSES, &req, &ctx)
            .and_then(|()| dispatch::encode_request(RESPONSES, &req, &mut ctx))
            .unwrap_or_else(|e| panic!("{}: {e}", case.name));
        let body: Value = serde_json::from_slice(&sent.body).unwrap();
        let text = body.to_string();
        for word in &case.keep {
            assert!(text.contains(word), "{}: {word} is lost", case.name);
        }
        let mut ask = |list: &str, v: &Value| {
            let ty = v["type"].as_str().unwrap_or("message");
            let answer = table[list].get(ty).map_or("unknown", String::as_str);
            let of = answers.entry(answer.to_owned()).or_default();
            of.insert(case.name.clone());
        };
        for item in body["input"].as_array().unwrap() {
            ask("item", item);
            for (field, list) in [("content", "message"), ("output", "output")] {
                if item["type"] != "reasoning" {
                    let parts = item[field].as_array().into_iter().flatten();
                    parts.for_each(|part| ask(list, part));
                }
            }
        }
    }
    answers.remove("takes");
    let known = [
        ("refuses", NEEDS_AN_API_KEY.as_slice()),
        ("invalid", &ENDS_ON_A_PLAN),
    ]
    .map(|(answer, of)| {
        (
            answer.to_owned(),
            of.iter().map(|n| (*n).to_owned()).collect(),
        )
    });
    assert_eq!(answers, BTreeMap::from(known));
}

fn streams(dialect: DialectId) -> Vec<(PathBuf, &'static str)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../kaeso-codecs/fixtures")
        .join(dialect.as_str());
    let own = match dialect {
        ANTHROPIC => "anthropic",
        GEMINI => "google",
        _ => "openai",
    };
    let mut folders = vec![(root.join("streams"), own)];
    for p in PROVIDERS {
        folders.push((root.join("providers").join(p.id).join("streams"), p.id));
    }
    let mut out = Vec::new();
    for (folder, provider) in folders.into_iter().filter(|(f, _)| f.is_dir()) {
        for file in std::fs::read_dir(folder).unwrap() {
            let file = file.unwrap().path();
            if file.extension().is_some_and(|e| e == "sse") {
                out.push((file, provider));
            }
        }
    }
    out.sort();
    out
}

// Everything Codex gets of `stream`: read and written anew, or passed on as it came where Kaeso
// changes nothing in it.
fn written_for_codex(
    dialect: DialectId,
    ctx: &EgressCtx,
    stream: &[u8],
    pass_on: bool,
    file: &str,
) -> Option<Vec<Value>> {
    let mode = StreamMode::on(true);
    let enc = EncodeCtx::new(RequestKind::Generate, mode).with_created_at(1);
    let mut out = Vec::new();
    if pass_on {
        let mut pass = passthrough::for_stream(dialect, ctx, &enc)?;
        let mut error = None;
        for chunk in stream.chunks(1000) {
            error = pass.feed(chunk, &mut out).error;
            if error.is_some() {
                break;
            }
        }
        if let Some(e) = error.or_else(|| pass.finish(&mut out).error) {
            out.extend(pass.encode_error(&e));
        }
    } else {
        let mut decoder = dispatch::stream_decoder(dialect, ctx).unwrap();
        let mut events = decoder.feed(stream);
        events.extend(decoder.finish());
        let mut encoder = dispatch::stream_encoder(RESPONSES, &enc).unwrap();
        for event in &events {
            let bytes = encoder.encode(event);
            out.extend(bytes.unwrap_or_else(|e| panic!("{file}: {e}")));
        }
        out.extend(encoder.finish().unwrap_or_else(|e| panic!("{file}: {e}")));
    }
    Some(data_of(&out))
}

fn data_of(stream: &[u8]) -> Vec<Value> {
    sse::parse_all(stream)
        .unwrap()
        .into_iter()
        .filter_map(|item| match item {
            sse::SseItem::Event(e) => serde_json::from_str(&e.data).ok(),
            _ => None,
        })
        .collect()
}

// Whether the provider said itself that its reply is over.
fn has_ended(dialect: DialectId, stream: &[u8]) -> bool {
    let whole = stream.windows(2).rposition(|w| w == b"\n\n");
    let events = data_of(&stream[..whole.map_or(0, |at| at + 2)]);
    let any = |list: &Value, field: &str| {
        let list = list.as_array().into_iter().flatten();
        // StepFun sends an empty reason with every chunk.
        list.into_iter().any(|one| !text(&one[field]).is_empty())
    };
    events.iter().any(|e| match dialect {
        RESPONSES => ["response.completed", "response.incomplete"].contains(&text(&e["type"])),
        CHAT => any(&e["choices"], "finish_reason"),
        ANTHROPIC => e["delta"]["stop_reason"].is_string(),
        _ => any(&e["candidates"], "finishReason"),
    })
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

// Codex passes over an event it doesn't know, OpenAI's `error` too. It needs an end it knows, with
// an id and the counts or a reason, and items it can read, or the turn is lost ("stream closed
// before response.completed"). Whether the stream failed.
fn codex_can_read(written: &[Value], types: &Lists, dialect: DialectId, file: &str) -> bool {
    let last = written
        .last()
        .unwrap_or_else(|| panic!("{file}: no events"));
    let r = &last["response"];
    let failed = match text(&last["type"]) {
        "response.completed" | "response.incomplete" => {
            assert!(r["id"].is_string(), "{file}: {last}");
            for count in ["input_tokens", "output_tokens", "total_tokens"] {
                assert!(
                    r["usage"].is_null() || r["usage"][count].is_i64(),
                    "{file}: {count} in {last}"
                );
            }
            false
        }
        "response.failed" => {
            for field in ["code", "message"] {
                assert!(r["error"][field].is_string(), "{file}: {field} in {last}");
            }
            true
        }
        other => panic!("{file}: ends with {other}"),
    };
    let done = |e: &&Value| e["type"] == "response.output_item.done";
    for item in written.iter().filter(done).map(|e| &e["item"]) {
        let ty = text(&item["type"]);
        if types["item"].contains(ty) {
            let call = matches!(ty, "function_call" | "custom_tool_call");
            assert!(!call || item["call_id"].is_string(), "{file}: {item}");
        } else {
            // Tools only OpenAI and SpaceX run themselves: Codex never asks for them.
            assert_eq!(dialect, RESPONSES, "{file}: Codex can't read {item}");
        }
    }
    failed
}

// The recordings of a reply that failed at the provider.
const FAILED: [&str; 14] = [
    "anthropic_messages/anthropic/error-event-not-json.sse",
    "anthropic_messages/anthropic/error-event-openai-shape.sse",
    "anthropic_messages/anthropic/error-overloaded-at-start.sse",
    "anthropic_messages/anthropic/error-overloaded-mid-stream.sse",
    "anthropic_messages/deepseek/error-timeout-after-start.sse",
    "anthropic_messages/deepseek/error-timeout-before-start.sse",
    "openai_chat/openai/error-in-chunk.sse",
    "openai_chat/openai/error-mid-stream.sse",
    "openai_chat/openrouter/doc-error-mid-stream-string-code.sse",
    "openai_chat/openrouter/doc-error-mid-stream.sse",
    "openai_responses/openai/error-at-start.sse",
    "openai_responses/openai/error-mid-stream.sse",
    "openai_responses/openai/failed-stream.sse",
    "openai_responses/openai/recorded-refusal-stream.sse",
];

/// What the reasoning items in any of the events hold encrypted.
fn encrypted_reasoning(events: &[Value]) -> BTreeSet<String> {
    fn collect(v: &Value, out: &mut BTreeSet<String>) {
        if v["type"] == "reasoning" {
            out.extend(v["encrypted_content"].as_str().map(str::to_owned));
        }
        match v {
            Value::Array(all) => all.iter().for_each(|v| collect(v, out)),
            Value::Object(fields) => fields.values().for_each(|v| collect(v, out)),
            _ => {}
        }
    }
    let mut out = BTreeSet::new();
    events.iter().for_each(|e| collect(e, &mut out));
    out.remove("");
    out
}

// A reply that broke off has to end as failed, or Codex takes half an answer for a whole one.
#[test]
fn codex_can_read_every_stream_kaeso_writes() {
    let types = types();
    let (mut read, mut passed_on, mut sealed) = (0, 0, 0);
    let mut failed_there = BTreeSet::from(FAILED);
    let mut wrong = Vec::new();
    for dialect in [RESPONSES, CHAT, ANTHROPIC, GEMINI] {
        for (path, provider) in streams(dialect) {
            let whole = std::fs::read(&path).unwrap();
            let half = &whole[..whole.len() / 2];
            let file = path.file_name().unwrap().to_string_lossy();
            let file = format!("{dialect}/{provider}/{file}");
            let fails = failed_there.remove(file.as_str());
            let encrypted = encrypted_reasoning(&data_of(&whole));
            sealed += usize::from(provider != "openai" && !encrypted.is_empty());
            for family in [Some("some-family"), None] {
                let mode = StreamMode::on(true);
                let ctx = context(
                    EgressCtx::for_kind(RequestKind::Generate, mode),
                    &built_in(provider),
                    family,
                );
                for (part, stream, ends) in [
                    ("whole", whole.as_slice(), !fails),
                    ("half", half, has_ended(dialect, half)),
                ] {
                    for pass_on in [false, true] {
                        if pass_on && dialect != RESPONSES {
                            continue;
                        }
                        let what = format!("{file}, {part}, {family:?}, passed on: {pass_on}");
                        let Some(written) =
                            written_for_codex(dialect, &ctx, stream, pass_on, &what)
                        else {
                            continue;
                        };
                        // Only its own provider can read it, so the app gets it sealed.
                        if provider != "openai"
                            && !encrypted_reasoning(&written).is_disjoint(&encrypted)
                        {
                            wrong.push(format!("{what}: shows encrypted reasoning as it came"));
                        }
                        let failed = codex_can_read(&written, &types, dialect, &what);
                        if failed == ends {
                            wrong.push(format!("{what}: failed: {failed}"));
                        }
                        read += 1;
                        passed_on += usize::from(pass_on);
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(failed_there.is_empty(), "no recording: {failed_there:?}");
    assert!(
        read > 700 && passed_on > 100 && sealed > 0,
        "{read}, {passed_on} passed on, {sealed} with encrypted reasoning"
    );
}
