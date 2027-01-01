// The tool lists Codex leaves in a thread. For a GPT model it writes its tools into the
// conversation, as an `additional_tools` item. The item stays there when the user chooses a model
// without `use_responses_lite`, and `tools` then holds everything Codex runs for that model
// (`build_responses_request_base`). The remembered list ends with the switch
// (`build_world_state_for_step`), so back on a GPT model Codex writes a whole one again. Its own
// compaction sends an empty `tools`:
// https://github.com/openai/codex/blob/rust-v0.180.0/codex-rs/core/src/client.rs
// https://github.com/openai/codex/blob/rust-v0.180.0/codex-rs/core/src/session/world_state.rs

use kaeso_codecs::{HeaderList, dispatch};
use kaeso_kpp::{Request, RequestKind};
use serde_json::{Value, json};

use crate::check::{RESPONSES, faults, tools_offered};
use crate::switches::{Found, report, takers_of_tools};

fn freeform(name: &str, list: &str) -> Value {
    json!({"type": "custom", "name": name, "description": format!("{list}-list {name}"),
        "format": {"type": "grammar", "syntax": "lark", "definition": "start: /[\\s\\S]+/"}})
}

fn function(name: &str, list: &str) -> Value {
    json!({"type": "function", "name": name, "description": format!("{list}-list {name}"), "strict": false,
        "parameters": {"type": "object", "properties": {"it": {"type": "string"}}, "additionalProperties": false}})
}

fn namespace(name: &str, tools: &[Value]) -> Value {
    json!({"type": "namespace", "name": name, "description": "", "tools": tools})
}

pub(crate) fn list_in_conversation(list: &str) -> Value {
    json!({"type": "additional_tools", "id": format!("at_{list}"), "role": "developer", "tools": [
        namespace("functions", &[
            freeform("exec", list),
            function("wait", list),
            function("request_user_input", list),
        ]),
        namespace("collaboration", &[function("spawn_agent", list)]),
    ]})
}

fn says(role: &str, kind: &str, text: &str) -> Value {
    json!({"type": "message", "role": role, "content": [{"type": kind, "text": text}]})
}

fn asks(text: &str) -> Value {
    says("user", "input_text", text)
}

fn instructs(text: &str) -> Value {
    says("developer", "input_text", text)
}

fn switch() -> Value {
    instructs("<model_switch>\nThe user was previously using a different model.\n</model_switch>")
}

fn call(id: &str, name: &str, group: Option<&str>) -> [Value; 2] {
    let mut call = json!({"type": "function_call", "call_id": id, "name": name,
        "arguments": json!({"it": format!("{id}-asked")}).to_string()});
    if let Some(group) = group {
        call["namespace"] = json!(group);
    }
    let output =
        json!({"type": "function_call_output", "call_id": id, "output": format!("{id}-got")});
    [call, output]
}

fn script(id: &str) -> [Value; 2] {
    [
        json!({"type": "custom_tool_call", "call_id": id, "name": "exec", "status": "completed",
            "input": format!("text({id}-asked)")}),
        json!({"type": "custom_tool_call_output", "call_id": id,
            "output": [{"type": "input_text", "text": format!("{id}-got")}]}),
    ]
}

struct Thread {
    items: Vec<Value>,
    words: Vec<String>,
}

impl Thread {
    fn new() -> Self {
        Self {
            items: Vec::new(),
            words: Vec::new(),
        }
    }

    fn turn(mut self, tag: &str, calls: Vec<[Value; 2]>) -> Self {
        let (question, answer) = (format!("{tag}-question"), format!("{tag}-answer"));
        self.items.push(asks(&question));
        for call in calls {
            let id = call[0]["call_id"].as_str().unwrap();
            self.words
                .extend([format!("{id}-asked"), format!("{id}-got")]);
            self.items.extend(call);
        }
        self.items.push(says("assistant", "output_text", &answer));
        self.words.extend([question, answer]);
        self
    }

    fn on_gpt(mut self, tag: &str) -> Self {
        self.items.push(list_in_conversation(tag));
        self.items.push(instructs("Rules for GPT."));
        let calls = vec![
            script(&format!("{tag}_exec")),
            call(&format!("{tag}_wait"), "wait", None),
            call(
                &format!("{tag}_agent"),
                "spawn_agent",
                Some("collaboration"),
            ),
        ];
        self.turn(tag, calls)
    }

    fn on_another(mut self, tag: &str) -> Self {
        self.items.push(switch());
        let calls = vec![
            script(&format!("{tag}_exec")),
            call(&format!("{tag}_command"), "exec_command", None),
        ];
        self.turn(tag, calls)
    }

    fn asks(mut self) -> Self {
        self.items.push(asks("last-question"));
        self.words.push("last-question".to_owned());
        self
    }

    /// The question goes to another model: Codex's instructions come first now.
    fn asks_another(mut self) -> Self {
        self.items.insert(0, instructs("Rules for another model."));
        self.items.push(switch());
        self.asks()
    }

    fn request(&self, tools: Option<&[Value]>) -> (Value, Request) {
        let mut body = json!({"model": "m", "stream": true, "store": false, "tool_choice": "auto",
            "parallel_tool_calls": true, "include": ["reasoning.encrypted_content"], "input": self.items});
        if let Some(tools) = tools {
            body["tools"] = json!(tools);
        }
        let bytes = serde_json::to_vec(&body).unwrap();
        let headers = HeaderList::new();
        let req =
            dispatch::decode_request(RESPONSES, RequestKind::Generate, &bytes, &headers).unwrap();
        (body, req)
    }
}

struct Offer<'a> {
    list: &'a str,
    names: &'a [&'a str],
}

/// Every provider has to offer exactly these tools, each once, beside a web search, and to get the
/// whole conversation. One that reads the items itself gets the request as Codex sent it.
fn offers(
    found: &mut Found,
    way: &str,
    thread: &Thread,
    tools: Option<&[Value]>,
    offer: &Offer<'_>,
) {
    let Offer { list, names } = *offer;
    let (body, req) = thread.request(tools);
    for target in takers_of_tools() {
        let mut add = |what: String| {
            let way = format!("{way}, {}", target.name());
            found.entry(what).or_default().insert(way);
        };
        let sent = match target.send(&req) {
            Ok(sent) => sent.body,
            Err(e) => {
                add(format!("refused: {e}"));
                continue;
            }
        };
        for fault in faults(target.dialect, &sent) {
            add(fault);
        }
        let text = sent.to_string();
        for word in thread.words.iter().filter(|w| !text.contains(w.as_str())) {
            add(format!("{word} is lost"));
        }
        if target.reads_items() {
            if sent["input"] != body["input"] || sent.get("tools") != body.get("tools") {
                add("not as Codex sent it".to_owned());
            }
            continue;
        }
        let mut offered = tools_offered(target.dialect, &sent);
        offered.retain(|name| name != "web_search");
        offered.sort_unstable();
        let mut wanted: Vec<String> = names.iter().map(|n| (*n).to_owned()).collect();
        wanted.sort_unstable();
        if offered != wanted {
            add(format!("offers {offered:?} and not {wanted:?}"));
        }
        for name in names {
            let own = name.rsplit("__").next().unwrap_or(name);
            if !text.contains(&format!("{list}-list {own}")) {
                add(format!("`{name}` isn't the tool of the `{list}` list"));
            }
        }
        for former in ["first", "third"].into_iter().filter(|l| *l != list) {
            if text.contains(&format!("{former}-list")) || text.contains("additional_tools") {
                add(format!("something of the `{former}` list is left"));
            }
        }
    }
}

type Layout = (&'static str, Vec<Value>, Vec<&'static str>);

/// `tools` for the model that takes over: with code mode as on GPT, without it, as for every model
/// Codex has no entry for, and with names of both.
fn layouts() -> [Layout; 3] {
    let agents = || namespace("collaboration", &[function("spawn_agent", "now")]);
    [
        (
            "the same names",
            vec![freeform("exec", "now"), function("wait", "now"), agents()],
            vec!["exec", "wait", "collaboration__spawn_agent"],
        ),
        (
            "other names",
            vec![
                function("exec_command", "now"),
                function("write_stdin", "now"),
                freeform("apply_patch", "now"),
            ],
            vec!["exec_command", "write_stdin", "apply_patch"],
        ),
        (
            "some of the names",
            vec![
                freeform("exec", "now"),
                function("exec_command", "now"),
                agents(),
            ],
            vec!["exec", "exec_command", "collaboration__spawn_agent"],
        ),
    ]
}

const OF_GPT: [&str; 4] = [
    "exec",
    "wait",
    "request_user_input",
    "collaboration__spawn_agent",
];

fn once() -> Thread {
    Thread::new().on_gpt("first")
}

fn twice() -> Thread {
    once().on_another("second").on_gpt("third")
}

#[test]
fn a_model_that_takes_over_from_gpt_is_offered_the_tools_codex_runs_now() {
    let mut found = Found::new();
    let mut layouts = layouts().to_vec();
    layouts.push(("no tools, to compact", Vec::new(), Vec::new()));
    for (names, tools, wanted) in &layouts {
        let offer = Offer {
            list: "now",
            names: wanted,
        };
        for (way, thread) in [
            ("GPT > another", once()),
            ("GPT > another > GPT > another", twice()),
        ] {
            let way = format!("{way}, {names}");
            offers(
                &mut found,
                &way,
                &thread.asks_another(),
                Some(tools),
                &offer,
            );
        }
    }
    report(&found);
}

// Back on a GPT model `tools` is gone again. A route can still answer from another provider, which
// is offered the later list.
#[test]
fn back_on_gpt_the_later_of_two_lists_counts() {
    let mut found = Found::new();
    let offer = Offer {
        list: "third",
        names: &OF_GPT,
    };
    let way = "GPT > another > GPT";
    offers(&mut found, way, &twice().asks(), None, &offer);
    report(&found);
}

// With its built-in Bedrock and Google providers Codex keeps the list in the conversation for every
// model, and sends `tools` beside it, with a web search at most (`incremental_tools_feature`).
#[test]
fn a_list_beside_no_tools_or_only_a_search_is_the_one_codex_runs_now() {
    let mut found = Found::new();
    let search = json!({"type": "web_search", "external_web_access": true});
    for (what, tools) in [("no tools", vec![]), ("a search", vec![search])] {
        for (list, thread) in [("first", once()), ("third", twice())] {
            let offer = Offer {
                list,
                names: &OF_GPT,
            };
            let way = format!("{list} list beside {what}");
            offers(&mut found, &way, &thread.asks(), Some(&tools), &offer);
        }
    }
    report(&found);
}
