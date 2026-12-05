use std::collections::HashMap;
use std::sync::Mutex;

use kaeso_kpp::Usage;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use crate::model_api::hooks::Outcome;

// Providers keep a prompt in their cache for at least five minutes after its last use:
// Anthropic's default cache lifetime is five minutes
// (https://platform.claude.com/docs/en/build-with-claude/prompt-caching), and OpenAI's automatic
// cache keeps a prefix for five to ten minutes of inactivity
// (https://platform.openai.com/docs/guides/prompt-caching).
const KEPT: Duration = Duration::minutes(5);
const SHARDS: usize = 16;
const MOST: usize = 1_000;

type Who = (Uuid, &'static str, String);
type Shard = Mutex<HashMap<Who, (OffsetDateTime, u64)>>;

/// The input each caller last sent each model, as its provider reported it, so a request the app
/// leaves before its provider reports usage is estimated with the provider's prompt cache in mind.
#[derive(Debug)]
pub struct RecentInput(Box<[Shard]>);

impl Default for RecentInput {
    fn default() -> Self {
        RecentInput((0..SHARDS).map(|_| Shard::default()).collect())
    }
}

fn who(o: &Outcome) -> Option<Who> {
    let caller = o.caller.as_ref()?;
    let id = caller
        .key_id
        .or(caller.service_account_id)
        .or(caller.user_id)?;
    Some((id, o.provider?, o.model_id.clone()?))
}

impl RecentInput {
    // Every request that ends notes its input, so callers spread over shards.
    fn shard(
        &self,
        who: &Who,
    ) -> Option<std::sync::MutexGuard<'_, HashMap<Who, (OffsetDateTime, u64)>>> {
        let byte = who.0.as_bytes().last().copied().unwrap_or_default();
        let shard = self.0.get(usize::from(byte) % SHARDS)?;
        Some(
            shard
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        )
    }

    /// Remembers the input of a request its provider answered and reported usage for.
    pub fn note(&self, o: &Outcome, now: OffsetDateTime) {
        if o.usage_estimated || o.cancelled || !(200..300).contains(&o.status) {
            return;
        }
        let Some(total) = o.usage.as_ref().map(Usage::total_input_tokens) else {
            return;
        };
        let Some(who) = who(o).filter(|_| total > 0) else {
            return;
        };
        let Some(mut seen) = self.shard(&who) else {
            return;
        };
        if seen.len() >= MOST && !seen.contains_key(&who) {
            seen.retain(|_, entry| now - entry.0 < KEPT);
            if seen.len() >= MOST {
                seen.clear();
            }
        }
        seen.insert(who, (now, total));
    }

    /// Moves the part of an estimated input that the caller's last request to the model sent
    /// within the cache's lifetime from `input_tokens` to `cache_read_tokens`: an agent's next
    /// request repeats its last one and adds to it, and the provider reads that part from its
    /// cache.
    pub fn price_as_cached(&self, o: &Outcome, usage: &mut Usage, now: OffsetDateTime) {
        let Some(who) = who(o) else {
            return;
        };
        let Some(seen) = self.shard(&who) else {
            return;
        };
        let Some((at, earlier)) = seen.get(&who).copied() else {
            return;
        };
        if now - at >= KEPT {
            return;
        }
        let cached = usage.input_tokens.min(earlier);
        usage.input_tokens -= cached;
        usage.cache_read_tokens += cached;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model_api::hooks::Caller;
    use crate::model_api::pipeline::blank_outcome;

    fn answered(key: Uuid, input: u64) -> Outcome {
        let mut o = blank_outcome(kaeso_core::id::RequestId::new());
        o.caller = Some(Caller {
            org_id: Uuid::nil(),
            project_id: Uuid::nil(),
            key_id: Some(key),
            user_id: None,
            service_account_id: None,
        });
        o.provider = Some("anthropic");
        o.model_id = Some("claude-haiku-5-5".into());
        o.status = 200;
        let mut usage = Usage::new(2, 10);
        usage.cache_read_tokens = input.saturating_sub(2);
        o.usage = Some(usage);
        o
    }

    fn cached(recent: &RecentInput, o: &Outcome, estimate: u64, now: OffsetDateTime) -> (u64, u64) {
        let mut usage = Usage::new(estimate, 0);
        recent.price_as_cached(o, &mut usage, now);
        (usage.input_tokens, usage.cache_read_tokens)
    }

    #[test]
    fn only_the_same_callers_answered_input_to_the_same_model_counts_as_cached() {
        let recent = RecentInput::default();
        let now = OffsetDateTime::UNIX_EPOCH + Duration::days(20_000);
        let key = Uuid::now_v7();
        recent.note(&answered(key, 1_000), now);
        let next = answered(key, 0);
        assert_eq!(cached(&recent, &next, 1_200, now), (200, 1_000));
        assert_eq!(
            cached(&recent, &next, 600, now),
            (0, 600),
            "never more than the estimate"
        );

        let mut other_model = answered(key, 0);
        other_model.model_id = Some("claude-sonnet-5-5".into());
        assert_eq!(cached(&recent, &other_model, 1_200, now), (1_200, 0));
        assert_eq!(
            cached(&recent, &answered(Uuid::now_v7(), 0), 1_200, now),
            (1_200, 0)
        );
        assert_eq!(
            cached(&recent, &next, 1_200, now + Duration::minutes(5)),
            (1_200, 0)
        );

        for skipped in [
            |o: &mut Outcome| o.usage_estimated = true,
            |o: &mut Outcome| o.cancelled = true,
            |o: &mut Outcome| o.status = 429,
        ] {
            let recent = RecentInput::default();
            let mut o = answered(key, 1_000);
            skipped(&mut o);
            recent.note(&o, now);
            assert_eq!(cached(&recent, &next, 1_200, now), (1_200, 0));
        }
    }
}
