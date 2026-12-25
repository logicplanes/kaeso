use kaeso_kpp::{Block, GenerateRequest, Role};
use serde::{Deserialize, Serialize};

/// What Kaeso does when a session trips a rule: nothing, tell the project's admins, slow the
/// session's later requests down, or refuse them until someone resumes it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    #[default]
    Off,
    Alert,
    Slow,
    Stop,
}

impl Action {
    pub const ALL: [Action; 4] = [Action::Off, Action::Alert, Action::Slow, Action::Stop];

    pub fn as_str(self) -> &'static str {
        match self {
            Action::Off => "off",
            Action::Alert => "alert",
            Action::Slow => "slow",
            Action::Stop => "stop",
        }
    }

    pub fn parse(s: &str) -> Option<Action> {
        Action::ALL.into_iter().find(|a| a.as_str() == s)
    }
}

/// The rules a session can trip.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rule {
    /// The same tool calls with the same arguments got the same results, request after request.
    Repeats,
    /// The same error, request after request.
    Errors,
    /// Replies that add nothing: empty, or the same as the one before.
    Stalls,
    /// Far more requests in a minute than the session's own recent minutes.
    Bursts,
}

impl Rule {
    pub const ALL: [Rule; 4] = [Rule::Repeats, Rule::Errors, Rule::Stalls, Rule::Bursts];

    pub fn as_str(self) -> &'static str {
        match self {
            Rule::Repeats => "repeats",
            Rule::Errors => "errors",
            Rule::Stalls => "stalls",
            Rule::Bursts => "bursts",
        }
    }

    pub fn parse(s: &str) -> Option<Rule> {
        Rule::ALL.into_iter().find(|r| r.as_str() == s)
    }
}

/// A rule's action and the run of requests in a row that trips it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InARow {
    pub action: Action,
    pub after: u16,
}

/// The burst rule: at least `per_minute` requests in a minute, and at least `factor` times the
/// session's median busy minute over the half hour before.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Burst {
    pub action: Action,
    pub per_minute: u32,
    pub factor: u16,
}

/// A project's protection of its agent sessions. Every rule is off until someone turns it on.
/// A setting a later release adds reads as off, so settings saved before it still apply.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Protection {
    pub repeats: InARow,
    pub errors: InARow,
    pub stalls: InARow,
    pub bursts: Burst,
    /// How long a slowed session's requests wait before they go on.
    pub slow_seconds: u16,
}

pub const MIN_IN_A_ROW: u16 = 3;
pub const MAX_IN_A_ROW: u16 = 1_000;
pub const MIN_PER_MINUTE: u32 = 10;
pub const MAX_PER_MINUTE: u32 = 100_000;
pub const MIN_FACTOR: u16 = 2;
pub const MAX_FACTOR: u16 = 100;
pub const MAX_SLOW_SECONDS: u16 = 60;
/// Requests further apart than this don't make a stall: an agent waiting on a person or a long
/// tool isn't stuck.
pub const STALL_GAP_SECONDS: i64 = 120;
/// A burst needs this many busy minutes in the half hour before it to compare with.
pub const BURST_HISTORY_MINUTES: u32 = 5;

impl Default for Protection {
    fn default() -> Protection {
        Protection::OFF
    }
}

impl Protection {
    pub const OFF: Protection = Protection {
        repeats: InARow {
            action: Action::Off,
            after: 8,
        },
        errors: InARow {
            action: Action::Off,
            after: 6,
        },
        stalls: InARow {
            action: Action::Off,
            after: 8,
        },
        bursts: Burst {
            action: Action::Off,
            per_minute: 60,
            factor: 5,
        },
        slow_seconds: 10,
    };

    /// What the console recommends. Normal agent work repeats a step a few times at most, hits
    /// the same error a couple of times, sends a few replies without new output in quick
    /// succession and has busy minutes of a few dozen requests; each threshold here is well
    /// above that, so it catches loops, not work.
    pub const RECOMMENDED: Protection = Protection {
        repeats: InARow {
            action: Action::Stop,
            after: 8,
        },
        errors: InARow {
            action: Action::Stop,
            after: 6,
        },
        stalls: InARow {
            action: Action::Alert,
            after: 8,
        },
        bursts: Burst {
            action: Action::Slow,
            per_minute: 60,
            factor: 5,
        },
        slow_seconds: 10,
    };

    pub fn is_on(&self) -> bool {
        self.repeats.action != Action::Off
            || self.errors.action != Action::Off
            || self.stalls.action != Action::Off
            || self.bursts.action != Action::Off
    }

    pub fn action(&self, rule: Rule) -> Action {
        match rule {
            Rule::Repeats => self.repeats.action,
            Rule::Errors => self.errors.action,
            Rule::Stalls => self.stalls.action,
            Rule::Bursts => self.bursts.action,
        }
    }

    /// The first field out of range, with what it takes.
    pub fn problem(&self) -> Option<(&'static str, String)> {
        for (field, rule) in [
            ("repeats.after", self.repeats),
            ("errors.after", self.errors),
            ("stalls.after", self.stalls),
        ] {
            if !(MIN_IN_A_ROW..=MAX_IN_A_ROW).contains(&rule.after) {
                return Some((
                    field,
                    format!("`{field}` is {MIN_IN_A_ROW} to {MAX_IN_A_ROW} requests in a row."),
                ));
            }
        }
        if !(MIN_PER_MINUTE..=MAX_PER_MINUTE).contains(&self.bursts.per_minute) {
            return Some((
                "bursts.per_minute",
                format!("`bursts.per_minute` is {MIN_PER_MINUTE} to {MAX_PER_MINUTE}."),
            ));
        }
        if !(MIN_FACTOR..=MAX_FACTOR).contains(&self.bursts.factor) {
            return Some((
                "bursts.factor",
                format!("`bursts.factor` is {MIN_FACTOR} to {MAX_FACTOR}."),
            ));
        }
        if !(1..=MAX_SLOW_SECONDS).contains(&self.slow_seconds) {
            return Some((
                "slow_seconds",
                format!("`slow_seconds` is 1 to {MAX_SLOW_SECONDS}."),
            ));
        }
        None
    }
}

// FNV-1a, stable across processes and releases; the inputs are short or cut short.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fnv(u64);

impl Default for Fnv {
    fn default() -> Fnv {
        Fnv(0xcbf2_9ce4_8422_2325)
    }
}

impl Fnv {
    pub fn add(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 ^= u64::from(*b);
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }

    /// Adds a value that may be large by its length and its two ends, so a long tool result
    /// costs no more than a short one and two different ones still differ.
    pub fn add_bounded(&mut self, bytes: &[u8]) {
        self.add(&(bytes.len() as u64).to_le_bytes());
        if bytes.len() <= 2 * EDGE {
            self.add(bytes);
        } else {
            self.add(bytes.get(..EDGE).unwrap_or_default());
            self.add(bytes.get(bytes.len() - EDGE..).unwrap_or_default());
        }
        self.add(&[0xff]);
    }

    pub fn finish(self) -> u64 {
        self.0
    }
}

const EDGE: usize = 4096;

/// What a request reports of the agent's last step: the tool calls the model made in its last
/// reply, and the results the client sends back for them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    /// The calls' names and arguments, without their ids, which change every time.
    pub calls: u64,
    /// The calls together with their results.
    pub with_results: u64,
    /// When every result is an error: the errors' content.
    pub error: Option<u64>,
}

/// The agent's last step, from the end of a request's history: the assistant's last message
/// with tool calls and the message after it with their results. `None` when the request ends
/// with anything else, such as a new prompt, which starts a new run.
pub fn step(req: &GenerateRequest) -> Option<Step> {
    let (results, earlier) = req.messages.split_last()?;
    let call_message = earlier.last()?;
    if results.role != Role::User || call_message.role != Role::Assistant {
        return None;
    }
    let mut calls = Fnv::default();
    let mut any = false;
    for b in &call_message.blocks {
        if let Block::ToolCall(c) = b {
            any = true;
            calls.add(c.name.as_bytes());
            calls.add(&[0]);
            calls.add_bounded(c.arguments.get().as_bytes());
        }
    }
    if !any {
        return None;
    }
    let mut with_results = calls;
    let mut errors = Fnv::default();
    let mut all_errors = true;
    let mut any_result = false;
    for b in &results.blocks {
        if let Block::ToolResult(r) = b {
            any_result = true;
            all_errors &= r.is_error;
            with_results.add(&[u8::from(r.is_error)]);
            for part in &r.content {
                let text = part_text(part);
                with_results.add_bounded(text.as_bytes());
                if r.is_error {
                    errors.add_bounded(text.as_bytes());
                }
            }
        }
    }
    if !any_result {
        return None;
    }
    Some(Step {
        calls: calls.finish(),
        with_results: with_results.finish(),
        error: all_errors.then(|| errors.finish()),
    })
}

fn part_text(b: &Block) -> std::borrow::Cow<'_, str> {
    match b {
        Block::Text(t) => std::borrow::Cow::Borrowed(t.text.as_str()),
        Block::Json(j) => std::borrow::Cow::Borrowed(j.data.get()),
        other => std::borrow::Cow::Borrowed(other.kind()),
    }
}

/// What a whole reply said, for telling a reply that adds nothing from one that does: `None`
/// when it has no text and no tool call.
pub fn reply_fingerprint(blocks: &[Block]) -> Option<u64> {
    let mut said = Said::default();
    // Block by block, as the stream assembler works it out from deltas that may interleave.
    for (i, b) in (0u32..).zip(blocks) {
        match b {
            Block::Text(t) => said.text(i, &t.text),
            Block::ToolCall(c) => {
                said.call(i, &c.name);
                // A whole reply keeps arguments that broke off as a JSON string of their text, while
                // a stream brings the text itself.
                match c.arguments.parse::<String>() {
                    Ok(cut) => said.arguments(i, &cut),
                    Err(_) => said.arguments(i, c.arguments.get()),
                }
            }
            _ => {}
        }
    }
    said.finish()
}

/// What a reply says, worked out block by block: each text and tool call is hashed on its own
/// and the reply hashes them in their order, so a stream whose parallel tool calls interleave
/// says the same as the whole reply.
#[derive(Clone, Debug, Default)]
pub struct Said {
    blocks: Vec<(u32, Fnv, bool)>,
    any: bool,
}

impl Said {
    fn block(&mut self, index: u32) -> Option<&mut (u32, Fnv, bool)> {
        if !self.blocks.iter().any(|b| b.0 == index) {
            self.blocks.push((index, Fnv::default(), false));
        }
        self.blocks.iter_mut().find(|b| b.0 == index)
    }

    pub fn text(&mut self, index: u32, text: &str) {
        self.any |= !text.trim().is_empty();
        if let Some(b) = self.block(index) {
            b.1.add(text.as_bytes());
            b.2 |= !text.is_empty();
        }
    }

    pub fn call(&mut self, index: u32, name: &str) {
        self.any = true;
        if let Some(b) = self.block(index) {
            b.1.add(&[1]);
            b.1.add(name.as_bytes());
            b.2 = true;
        }
    }

    /// A call without input streams no arguments, while the whole reply writes `{}`.
    pub fn arguments(&mut self, index: u32, arguments: &str) {
        if arguments != "{}"
            && let Some(b) = self.block(index)
        {
            b.1.add(arguments.as_bytes());
        }
    }

    /// `None` for a reply without text or tool calls.
    pub fn finish(mut self) -> Option<u64> {
        self.blocks.sort_by_key(|b| b.0);
        let mut h = Fnv::default();
        for (_, b, said) in &self.blocks {
            if *said {
                h.add(&b.finish().to_le_bytes());
            }
        }
        self.any.then(|| h.finish())
    }
}

/// An error a client gets again by sending the same request: refused input, a missing model, a
/// refused key. Rate limits, timeouts and provider failures pass with time, and clients retry
/// them by themselves, so they never count.
pub fn lasting_error(status: u16) -> bool {
    (400..500).contains(&status) && !matches!(status, 408 | 409 | 425 | 429 | 499)
}

#[cfg(test)]
mod tests {
    use super::*;
    use kaeso_kpp::{Message, RawJson, ToolCallBlock, ToolResultBlock};

    fn call(id: &str, name: &str, args: &str) -> Block {
        Block::ToolCall(ToolCallBlock::new(
            id,
            name,
            RawJson::from_string(args.to_owned()).unwrap(),
        ))
    }

    fn result(id: &str, text: &str, error: bool) -> Block {
        let mut r = ToolResultBlock::new(id, vec![Block::text(text)]);
        r.is_error = error;
        Block::ToolResult(r)
    }

    fn turn(calls: Vec<Block>, results: Vec<Block>) -> GenerateRequest {
        let mut g = GenerateRequest::default();
        g.messages = vec![
            Message::new(Role::User, vec![Block::text("fix the build")]),
            Message::new(Role::Assistant, calls),
            Message::new(Role::User, results),
        ];
        g
    }

    #[test]
    fn a_step_is_its_calls_and_results_whatever_their_ids() {
        let a = step(&turn(
            vec![call("toolu_1", "bash", r#"{"cmd":"make"}"#)],
            vec![result("toolu_1", "error: x", false)],
        ))
        .unwrap();
        let again = step(&turn(
            vec![call("toolu_2", "bash", r#"{"cmd":"make"}"#)],
            vec![result("toolu_2", "error: x", false)],
        ))
        .unwrap();
        assert_eq!(a, again);
        let other_result = step(&turn(
            vec![call("toolu_3", "bash", r#"{"cmd":"make"}"#)],
            vec![result("toolu_3", "ok", false)],
        ))
        .unwrap();
        assert_eq!(a.calls, other_result.calls);
        assert_ne!(a.with_results, other_result.with_results);
        let other_args = step(&turn(
            vec![call("toolu_4", "bash", r#"{"cmd":"make test"}"#)],
            vec![result("toolu_4", "error: x", false)],
        ))
        .unwrap();
        assert_ne!(a.calls, other_args.calls);
        assert_eq!(a.error, None);
    }

    #[test]
    fn a_step_of_failed_calls_carries_their_error() {
        let a = step(&turn(
            vec![call("1", "read", r#"{"path":"a"}"#)],
            vec![result("1", "permission denied", true)],
        ))
        .unwrap();
        let b = step(&turn(
            vec![call("2", "read", r#"{"path":"b"}"#)],
            vec![result("2", "permission denied", true)],
        ))
        .unwrap();
        assert!(a.error.is_some());
        assert_eq!(a.error, b.error, "the same error from other calls");
        let mixed = step(&turn(
            vec![call("1", "read", "{}"), call("2", "read", "{}")],
            vec![
                result("1", "permission denied", true),
                result("2", "ok", false),
            ],
        ))
        .unwrap();
        assert_eq!(mixed.error, None);
    }

    #[test]
    fn a_new_prompt_or_a_reply_without_calls_is_no_step() {
        let mut g = turn(vec![Block::text("done")], vec![Block::text("thanks")]);
        assert_eq!(step(&g), None);
        g.messages.truncate(1);
        assert_eq!(step(&g), None);
        assert_eq!(step(&GenerateRequest::default()), None);
    }

    #[test]
    fn large_results_are_told_apart_by_their_length_and_ends() {
        let big = "x".repeat(100_000);
        let mut middle = big.clone();
        middle.replace_range(50_000..50_001, "y");
        let longer = format!("{big}x");
        let a = step(&turn(
            vec![call("1", "cat", "{}")],
            vec![result("1", &big, false)],
        ))
        .unwrap();
        let b = step(&turn(
            vec![call("1", "cat", "{}")],
            vec![result("1", &longer, false)],
        ))
        .unwrap();
        let c = step(&turn(
            vec![call("1", "cat", "{}")],
            vec![result("1", &middle, false)],
        ))
        .unwrap();
        assert_ne!(a.with_results, b.with_results);
        // A change in the middle of a large result alone isn't seen: the step counts as the same.
        assert_eq!(a.with_results, c.with_results);
    }

    #[test]
    fn a_reply_without_text_or_calls_has_no_fingerprint() {
        assert_eq!(reply_fingerprint(&[]), None);
        assert_eq!(reply_fingerprint(&[Block::text("  \n")]), None);
        let a = reply_fingerprint(&[Block::text("Done.")]);
        assert!(a.is_some());
        assert_eq!(a, reply_fingerprint(&[Block::text("Done.")]));
        assert_ne!(a, reply_fingerprint(&[Block::text("Done!")]));
        assert_ne!(
            reply_fingerprint(&[call("1", "a", "{}")]),
            reply_fingerprint(&[call("1", "a", r#"{"x":1}"#)])
        );
    }

    #[test]
    fn only_errors_a_retry_cant_fix_count() {
        for s in [400, 401, 403, 404, 413, 422] {
            assert!(lasting_error(s), "{s}");
        }
        for s in [200, 408, 409, 429, 499, 500, 502, 503, 529] {
            assert!(!lasting_error(s), "{s}");
        }
    }

    #[test]
    fn protection_is_off_until_turned_on_and_checks_its_numbers() {
        assert!(!Protection::default().is_on());
        assert!(Protection::RECOMMENDED.is_on());
        assert_eq!(Protection::RECOMMENDED.problem(), None);
        let mut p = Protection::RECOMMENDED;
        p.repeats.after = 2;
        assert_eq!(p.problem().map(|(f, _)| f), Some("repeats.after"));
        p = Protection::RECOMMENDED;
        p.bursts.factor = 1;
        assert_eq!(p.problem().map(|(f, _)| f), Some("bursts.factor"));
        p = Protection::RECOMMENDED;
        p.slow_seconds = 0;
        assert_eq!(p.problem().map(|(f, _)| f), Some("slow_seconds"));
    }
}
