//! What a route's `classify` step sends its decision model and how it reads the answer: the text
//! of the user's it reads, the choice question, the answer's branch and the key its label is
//! cached under.

use kaeso_kpp::{
    AnswerValue, Block, Choice, ChoiceOption, ChoiceValue, DecideRequest, DecideResponse,
    DecisionInput, Description, GenerateRequest, Instructions, Message, Question, QuestionKind,
    Request, Role,
};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::route::{ClassifyStep, Reads, Unclassified};

/// The share of a text's budget its start keeps when the text is cut; the rest keeps its end,
/// where people usually write what they ask after pasting what they ask about.
const START_SHARE: usize = 4;
const CUT: &str = "\n…\n";
/// The name the choice question is sent under.
pub const QUESTION_NAME: &str = "label";

/// A decision model's answer, as a label cache keeps it: the option it chose and each option's
/// probability in basis points, none where it gave none.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Answer {
    pub option: usize,
    pub basis_points: Vec<Option<u16>>,
}

impl Answer {
    pub fn probability(&self, option: usize) -> Option<f64> {
        self.basis_points
            .get(option)
            .copied()
            .flatten()
            .map(|bp| f64::from(bp) / 10_000.0)
    }
}

/// The text of the user's a step reads from a request, its system prompt first when the step
/// reads it, cut to the step's tokens at 4 bytes a token. None when there is none: a request
/// that is no conversation, such as embeddings, or one without text a person wrote.
pub fn excerpt(request: &Request, step: &ClassifyStep) -> Option<String> {
    let (Request::Generate(g) | Request::CountTokens(g)) = request else {
        return None;
    };
    let said = said(g, step.reads)?;
    let text = match system_text(g).filter(|_| step.system) {
        Some(system) => format!("System prompt:\n{system}\n\nUser:\n{said}"),
        None => said,
    };
    let budget = usize::try_from(step.max_input_tokens)
        .unwrap_or(usize::MAX)
        .saturating_mul(4);
    Some(cut(&text, budget))
}

fn said(g: &GenerateRequest, reads: Reads) -> Option<String> {
    let mut human = g.messages.iter().filter_map(human_text);
    let text = match reads {
        Reads::LastMessage => human.next_back(),
        Reads::FirstMessage => human.next(),
        Reads::AllMessages => {
            let all: Vec<String> = human.collect();
            (!all.is_empty()).then(|| all.join("\n\n"))
        }
    }?;
    Some(text)
}

// Clients send what they add for the model, such as Claude Code's `<system-reminder>` or Codex's
// `<environment_context>`, as user messages too; it says nothing about what the person asks.
fn human_text(message: &Message) -> Option<String> {
    if message.role != Role::User
        || message
            .blocks
            .iter()
            .any(|b| matches!(b, Block::ToolResult(_)))
    {
        return None;
    }
    let parts: Vec<&str> = message
        .blocks
        .iter()
        .filter_map(|b| match b {
            Block::Text(t) => Some(t.text.trim()),
            _ => None,
        })
        .filter(|t| !t.is_empty() && !wrapped(t))
        .collect();
    (!parts.is_empty()).then(|| parts.join("\n\n"))
}

fn system_text(g: &GenerateRequest) -> Option<String> {
    let parts: Vec<&str> = g
        .system
        .iter()
        .filter_map(|b| match b {
            Block::Text(t) => Some(t.text.trim()),
            _ => None,
        })
        .filter(|t| !t.is_empty())
        .collect();
    (!parts.is_empty()).then(|| parts.join("\n\n"))
}

/// Whether a text is one element a client wrapped in a tag, `<name …>…</name>`.
pub fn wrapped(text: &str) -> bool {
    let Some(rest) = text.strip_prefix('<') else {
        return false;
    };
    let name: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    !name.is_empty()
        && rest
            .get(name.len()..)
            .is_some_and(|after| after.starts_with(['>', ' ', '\n']))
        && text.ends_with(&format!("</{name}>"))
}

/// The text cut to `budget` bytes on character boundaries: its start and, mostly, its end.
pub fn cut(text: &str, budget: usize) -> String {
    if text.len() <= budget {
        return text.to_owned();
    }
    let room = budget.saturating_sub(CUT.len());
    let head_end = floor(text, room / START_SHARE);
    let tail_start = ceil(text, text.len() - room.saturating_sub(head_end));
    let head = text.get(..head_end).unwrap_or_default();
    let tail = text.get(tail_start..).unwrap_or_default();
    format!("{head}{CUT}{tail}")
}

fn floor(text: &str, at: usize) -> usize {
    (0..=at.min(text.len()))
        .rev()
        .find(|i| text.is_char_boundary(*i))
        .unwrap_or(0)
}

fn ceil(text: &str, at: usize) -> usize {
    (at.min(text.len())..=text.len())
        .find(|i| text.is_char_boundary(*i))
        .unwrap_or(text.len())
}

/// The decision request that asks `model` which of the step's labels fits `text`: one choice
/// question, each label an option described by its description.
pub fn question(step: &ClassifyStep, model: &str, text: String) -> DecideRequest {
    let options = step
        .branches
        .iter()
        .map(|b| {
            ChoiceOption::new(
                ChoiceValue::Text(b.label.clone()),
                Some(Description::Text(b.description.clone())),
            )
        })
        .collect();
    let question = Question::new(
        Some(QUESTION_NAME.to_owned()),
        QuestionKind::Choice(Choice::new(options)),
    )
    .with_instructions(Instructions::Text(step.question.clone()));
    DecideRequest::new(model, DecisionInput::Text(text)).with_question(question)
}

/// The option a decision model chose and its probabilities, or why it gave none.
pub fn answer(step: &ClassifyStep, reply: &DecideResponse) -> Result<Answer, Unclassified> {
    match reply.answers.first().map(|a| &a.value) {
        Some(AnswerValue::Choice(c)) if c.option < step.branches.len() => Ok(Answer {
            option: c.option,
            basis_points: (0..step.branches.len())
                .map(|i| c.probabilities.get(i).copied().flatten().map(basis_points))
                .collect(),
        }),
        Some(AnswerValue::Refusal(_)) => Err(Unclassified::Refused),
        _ => Err(Unclassified::Failed),
    }
}

fn basis_points(p: f64) -> u16 {
    if p.is_nan() {
        return 0;
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped to 0..=10,000 first"
    )]
    let bp = (p.clamp(0.0, 1.0) * 10_000.0).round() as u16;
    bp
}

/// The key a label is cached under: the project, the decision model, what it is asked and the
/// text it reads. A changed question, label or description asks again; a changed branch or
/// least probability reuses the answer.
pub fn fingerprint(
    project: Uuid,
    caller: [Option<Uuid>; 3],
    step: &ClassifyStep,
    text: &str,
) -> String {
    let mut hash = Sha256::new();
    for part in [
        b"classify:v1".as_slice(),
        project.as_bytes(),
        step.model.uuid().as_bytes(),
        step.question.as_bytes(),
    ] {
        hash.update((part.len() as u64).to_be_bytes());
        hash.update(part);
    }
    for id in caller {
        let part = id.as_ref().map_or(&[][..], |id| id.as_bytes().as_slice());
        hash.update((part.len() as u64).to_be_bytes());
        hash.update(part);
    }
    for b in &step.branches {
        for part in [b.label.as_bytes(), b.description.as_bytes()] {
            hash.update((part.len() as u64).to_be_bytes());
            hash.update(part);
        }
    }
    hash.update((text.len() as u64).to_be_bytes());
    hash.update(text.as_bytes());
    hash.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
#[path = "classify_tests.rs"]
mod tests;
