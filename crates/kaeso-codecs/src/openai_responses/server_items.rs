use kaeso_kpp::{AudioBlock, Block, KppError, Message, RawItem, Role};
use serde::Deserialize;

use super::DIALECT;
use super::history::{Converted, Note, looks_encrypted};
use super::parts::parse_data_url;
use super::profile::{InputItems, ResponsesProfile};
use crate::adapt::Draft;
use crate::cross::openai_encrypted;
use crate::wire::type_tag;

const COMPACTION: &str = "compaction";
/// The items with a summary that stands for the turns it replaced.
pub(super) const SUMMARIES: &[&str] = &[COMPACTION, "compaction_summary", "context_compaction"];
const IMAGE_CALL: &str = "image_generation_call";

/// Which of the items OpenAI makes itself a provider reads.
#[derive(Clone, Copy)]
pub(crate) enum Reads {
    Nothing,
    /// A Responses provider that takes only these types. A summary OpenAI encrypted is none of
    /// its own.
    Only(&'static [&'static str]),
    /// The provider may be OpenAI at an address of its own.
    Everything,
}

impl Reads {
    pub(crate) fn of(profile: &ResponsesProfile) -> Reads {
        match profile.input_items {
            _ if profile.openai_items => Reads::Everything,
            InputItems::Only(allowed) => Reads::Only(allowed),
            _ => Reads::Nothing,
        }
    }

    fn takes(self, ty: &str) -> bool {
        match self {
            Reads::Nothing => false,
            Reads::Only(allowed) => allowed.contains(&ty),
            Reads::Everything => true,
        }
    }
}

#[derive(Deserialize)]
struct Compaction {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    encrypted_content: Option<String>,
}

#[derive(Deserialize)]
struct GeneratedImage {
    #[serde(default)]
    revised_prompt: Option<String>,
}

const LOST_SUMMARY: &str = "[An earlier part of this conversation was replaced by a summary that is encrypted, and only OpenAI's models can read it, so you don't have what was said there. If you need it, look at the files again or ask the user.]";

fn unreadable(ty: &str, e: &serde_json::Error) -> KppError {
    KppError::invalid_request(format!("This `{ty}` input item can't be read: {e}."))
        .with_param("input")
}

fn compaction(
    item: &RawItem,
    ty: &str,
    at: usize,
    reads: Reads,
) -> Result<Option<Converted>, KppError> {
    let read = item
        .raw
        .parse::<Compaction>()
        .map_err(|e| unreadable(ty, &e))?;
    let summary = read.encrypted_content.as_deref().unwrap_or_default();
    // SpaceX compacts conversations too, and reads its own summaries.
    if reads.takes(ty) && !summary.is_empty() && !openai_encrypted(summary) {
        return Ok(None);
    }
    let left_out = || Note::LeftOut(ty.to_owned());
    // Without a summary the item only marks where one was made.
    let (text, note) = if summary.is_empty() {
        (None, left_out())
    } else if looks_encrypted(summary) {
        (Some(LOST_SUMMARY.to_owned()), left_out())
    } else {
        let id = read.id.unwrap_or_else(|| format!("at {at}"));
        (
            Some(format!("Summary of the conversation so far:\n\n{summary}")),
            Note::Adapted(format!("compaction {id}")),
        )
    };
    Ok(Some(Converted {
        at,
        message: text.map(|t| Message::new(Role::User, vec![Block::text(t)])),
        note,
    }))
}

fn generated_image(item: &RawItem, at: usize) -> Result<Converted, KppError> {
    let read = item
        .raw
        .parse::<GeneratedImage>()
        .map_err(|e| unreadable(IMAGE_CALL, &e))?;
    let text = match read.revised_prompt.as_deref().map(str::trim) {
        Some(prompt) if !prompt.is_empty() => format!("[Generated an image: {prompt}]"),
        _ => "[Generated an image.]".to_owned(),
    };
    Ok(Converted {
        at,
        message: Some(Message::new(Role::Assistant, vec![Block::text(text)])),
        note: Note::LeftOut(IMAGE_CALL.to_owned()),
    })
}

/// What stands for the items OpenAI makes itself, for a provider that doesn't read them: a
/// readable summary of a compacted conversation as a message, a note where the summary is
/// encrypted, and a line of text for a generated image.
pub(super) fn converted(
    messages: &[Message],
    provider: &str,
    reads: Reads,
) -> Result<Vec<Converted>, KppError> {
    let mut out = Vec::new();
    if matches!(reads, Reads::Everything) {
        return Ok(out);
    }
    for (at, m) in messages.iter().enumerate() {
        let [Block::Unknown(item)] = m.blocks.as_slice() else {
            continue;
        };
        if !item.origin.is(DIALECT) {
            continue;
        }
        match type_tag(item.raw.as_raw()).ok().flatten().as_deref() {
            Some(ty) if SUMMARIES.contains(&ty) => {
                out.extend(compaction(item, ty, at, reads)?);
            }
            Some("compaction_trigger") => {
                return Err(KppError::unsupported(
                    "compaction_trigger input items",
                    format!(
                        "The app asked OpenAI to compact this conversation, and {provider} can't. In Codex, set `remote_compaction = \"unsupported\"` under `[model_providers.<your provider>.capabilities]` in `config.toml`, so that the model itself writes the summary, or compact the conversation on an OpenAI model."
                    ),
                )
                .with_param("input"));
            }
            Some(IMAGE_CALL) if !reads.takes(IMAGE_CALL) => out.push(generated_image(item, at)?),
            _ => {}
        }
    }
    Ok(out)
}

#[derive(Deserialize)]
struct AudioPart {
    #[serde(default)]
    audio_url: Option<String>,
}

fn raw_part<'a>(b: &'a Block, ty: &str) -> Option<&'a RawItem> {
    match b {
        Block::Unknown(item)
            if item.origin.is(DIALECT)
                && type_tag(item.raw.as_raw()).ok().flatten().as_deref() == Some(ty) =>
        {
            Some(item)
        }
        _ => None,
    }
}

fn is_audio(b: &Block) -> Option<&RawItem> {
    raw_part(b, "input_audio")
}

const LOST_OUTPUT: &str = "[This output is encrypted, and only OpenAI's models can read it, so you don't have it. Go on without it, and say so if you need it.]";

/// Puts a note in the place of each part of a tool's output that is encrypted, as those of MCP
/// servers and hooks that write for OpenAI's models are. Says whether there was one.
pub(super) fn without_encrypted_parts(parts: &mut [Block]) -> bool {
    let mut lost = false;
    for part in parts {
        if raw_part(part, "encrypted_content").is_some() {
            *part = Block::text(LOST_OUTPUT);
            lost = true;
        }
    }
    lost
}

/// The same for the results of the conversation's calls, for a provider other than OpenAI.
pub(crate) fn encrypted_results(d: &mut Draft<'_>) {
    let encrypted = |b: &Block| match b {
        Block::ToolResult(r) => r
            .content
            .iter()
            .any(|c| raw_part(c, "encrypted_content").is_some()),
        _ => false,
    };
    if !d
        .get()
        .messages
        .iter()
        .any(|m| m.blocks.iter().any(encrypted))
    {
        return;
    }
    let mut calls = Vec::new();
    for block in d.edit().messages.iter_mut().flat_map(|m| &mut m.blocks) {
        if let Block::ToolResult(r) = block
            && without_encrypted_parts(&mut r.content)
        {
            calls.push(r.call_id.clone());
        }
    }
    for call in calls {
        d.leave_out(format!("tool output {call}"));
    }
}

fn audio(item: &RawItem, provider: &str) -> Result<Block, KppError> {
    let url = item
        .raw
        .parse::<AudioPart>()
        .map_err(|e| unreadable("input_audio", &e))?
        .audio_url;
    match url.as_deref().and_then(parse_data_url) {
        Some(Ok(source)) => Ok(Block::Audio(AudioBlock::new(source))),
        _ => Err(KppError::unsupported(
            "uploaded audio",
            format!(
                "This conversation holds a recording that {provider} can't load, because it was uploaded to OpenAI or is only a link. Send the recording as a base64 data URL, or continue the conversation on an OpenAI model."
            ),
        )
        .with_param("input")),
    }
}

/// Sends OpenAI's `input_audio` parts as audio for a provider in another format, which takes it
/// or says that it takes none.
pub(crate) fn audio_parts(d: &mut Draft<'_>, provider: &str) -> Result<(), KppError> {
    let holds = |b: &Block| match b {
        Block::ToolResult(r) => r.content.iter().any(|c| is_audio(c).is_some()),
        other => is_audio(other).is_some(),
    };
    if !d.get().messages.iter().any(|m| m.blocks.iter().any(holds)) {
        return Ok(());
    }
    for block in d.edit().messages.iter_mut().flat_map(|m| &mut m.blocks) {
        let parts = match block {
            Block::ToolResult(r) => r.content.as_mut_slice(),
            other => std::slice::from_mut(other),
        };
        for part in parts {
            if let Some(item) = is_audio(part) {
                *part = audio(item, provider)?;
            }
        }
    }
    Ok(())
}
