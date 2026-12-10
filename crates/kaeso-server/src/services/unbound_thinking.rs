//! Conversations of Anthropic Messages apps whose signed thinking Claude refused because something
//! before it changed, such as an earlier tool result the app shortened. Their requests ask Claude
//! to drop such blocks, so only the first one after the change meets Claude's 400.

use std::sync::LazyLock;
use std::time::Duration;

use kaeso_codecs::anthropic_messages::{refuses_unbound_thinking, unbound_thinking_id};
use kaeso_kpp::{DialectId, KppError, Request};
use moka::future::Cache;
use sha2::{Digest, Sha256};
use uuid::Uuid;

// Long enough for an agent left alone for an afternoon; after that, the next request meets the
// 400 once more and is sent again.
const KEPT: Duration = Duration::from_secs(12 * 3600);

static UNBOUND: LazyLock<Cache<Conversation, ()>> = LazyLock::new(|| {
    Cache::builder()
        .max_capacity(100_000)
        .time_to_idle(KEPT)
        .build()
});

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Conversation([u8; 16]);

/// The conversation of a request that goes to Claude in an Anthropic Messages app's own format and
/// replays signed thinking without a `block_binding` of the app's.
pub fn of(project: Uuid, egress: DialectId, req: &Request) -> Option<Conversation> {
    if egress != DialectId::AnthropicMessages {
        return None;
    }
    let (Request::Generate(g) | Request::CountTokens(g)) = req else {
        return None;
    };
    let signature = unbound_thinking_id(g)?;
    let digest = Sha256::new()
        .chain_update(project.as_bytes())
        .chain_update(signature.as_bytes())
        .finalize();
    let mut id = [0u8; 16];
    id.copy_from_slice(digest.get(..16)?);
    Some(Conversation(id))
}

pub async fn is_unbound(conversation: Conversation) -> bool {
    UNBOUND.get(&conversation).await.is_some()
}

/// Keeps the conversation when Claude refused its thinking for a change before it.
pub async fn note_refusal(conversation: Conversation, err: &KppError) -> bool {
    if !refuses_unbound_thinking(err) {
        return false;
    }
    UNBOUND.insert(conversation, ()).await;
    true
}

/// Whether a request Claude refused can go again with its changed thinking dropped: the refusal
/// was the prefix check's, and the attempt kept its conversation.
pub async fn resends(project: Uuid, req: &Request, err: &KppError) -> bool {
    if !refuses_unbound_thinking(err) {
        return false;
    }
    match of(project, DialectId::AnthropicMessages, req) {
        Some(conversation) => is_unbound(conversation).await,
        None => false,
    }
}
