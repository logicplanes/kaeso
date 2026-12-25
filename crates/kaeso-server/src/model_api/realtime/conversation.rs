//! What an OpenAI realtime conversation holds, to count the tokens of a response whose
//! `response.done` never came: OpenAI bills what it made until the session ended.

use std::collections::HashMap;

use kaeso_codecs::openai_realtime::{Added, AudioFormat, Delta, Session};
use kaeso_core::estimate::{MEDIA_TOKENS, text_tokens};
use kaeso_kpp::Usage;

// A second of the app's audio is 10 tokens and a second of the model's 20
// (https://developers.openai.com/api/docs/guides/realtime-costs).
const HEARD_MS_PER_TOKEN: u64 = 100;
const SPOKEN_MS_PER_TOKEN: u64 = 50;

/// What was added to the conversation and no response has counted yet.
#[derive(Clone, Copy, Debug, Default)]
struct Fresh {
    text: u64,
    audio_ms: u64,
    images: u64,
}

impl Fresh {
    fn and(self, more: Fresh) -> Fresh {
        Fresh {
            text: self.text.saturating_add(more.text),
            audio_ms: self.audio_ms.saturating_add(more.audio_ms),
            images: self.images.saturating_add(more.images),
        }
    }
}

/// The app's audio since its last commit: all of it, or only the speech OpenAI heard in it.
#[derive(Debug, Default)]
struct Buffered {
    ms: u64,
    speaks_since: Option<u64>,
    spoken_ms: Option<u64>,
}

#[derive(Debug, Default)]
struct Open {
    read: Fresh,
    spoken_ms: u64,
    text: u64,
}

#[derive(Debug, Default)]
pub(super) struct Conversation {
    /// The instructions and tools, which the first response reads as new.
    standing: u64,
    /// What the last response read and made: the next one reads both, mostly from the cache.
    last: Option<Usage>,
    fresh: Fresh,
    buffered: Buffered,
    /// The app asked for a response OpenAI hasn't named yet.
    asked: bool,
    open: HashMap<String, Open>,
}

impl Conversation {
    pub(super) fn stands(&mut self, session: &Session) {
        self.standing = [&session.instructions, &session.tools]
            .into_iter()
            .flatten()
            .map(|t| text_tokens(t))
            .fold(0, u64::saturating_add);
    }

    pub(super) fn heard(&mut self, ms: u64) {
        self.buffered.ms = self.buffered.ms.saturating_add(ms);
    }

    pub(super) fn cleared(&mut self) {
        self.buffered = Buffered::default();
    }

    pub(super) fn speech_started(&mut self, at_ms: u64) {
        self.buffered.speaks_since = Some(at_ms);
    }

    pub(super) fn speech_stopped(&mut self, at_ms: u64) {
        if let Some(since) = self.buffered.speaks_since.take() {
            let spoken = self.buffered.spoken_ms.unwrap_or(0);
            self.buffered.spoken_ms = Some(spoken.saturating_add(at_ms.saturating_sub(since)));
        }
    }

    pub(super) fn committed(&mut self) {
        let b = std::mem::take(&mut self.buffered);
        let ms = b.spoken_ms.unwrap_or(b.ms);
        self.fresh.audio_ms = self.fresh.audio_ms.saturating_add(ms);
    }

    pub(super) fn added(&mut self, added: &Added, format: AudioFormat) {
        self.fresh = self.fresh.and(Fresh {
            text: added
                .texts
                .iter()
                .map(|t| text_tokens(t))
                .fold(0, u64::saturating_add),
            audio_ms: format.milliseconds(added.audio_bytes),
            images: added.images,
        });
    }

    pub(super) fn asked(&mut self) {
        self.asked = true;
    }

    pub(super) fn refused(&mut self) {
        self.asked = false;
    }

    pub(super) fn began(&mut self, id: String) {
        self.asked = false;
        let read = std::mem::take(&mut self.fresh);
        self.open.insert(
            id,
            Open {
                read,
                ..Open::default()
            },
        );
    }

    pub(super) fn spoke(&mut self, response: &str, ms: u64) {
        if let Some(open) = self.open.get_mut(response) {
            open.spoken_ms = open.spoken_ms.saturating_add(ms);
        }
    }

    pub(super) fn wrote(&mut self, delta: &Delta) {
        if let Some(open) = self.open.get_mut(&delta.response_id) {
            open.text = open.text.saturating_add(text_tokens(&delta.text));
        }
    }

    pub(super) fn ended(&mut self, id: &str, usage: Option<&Usage>) {
        let open = self.open.remove(id);
        self.asked &= open.is_some();
        match (usage, open) {
            (Some(u), _) => self.last = Some(u.clone()),
            // A response that failed uncounted leaves what it read to the next one.
            (None, Some(open)) => self.fresh = self.fresh.and(open.read),
            (None, None) => {}
        }
    }

    /// The responses OpenAI is making, an empty id for one it hasn't named yet.
    pub(super) fn unfinished(&self) -> Vec<&str> {
        let asked = (self.asked && self.open.is_empty()).then_some("");
        self.open.keys().map(String::as_str).chain(asked).collect()
    }

    /// The tokens of the responses OpenAI is making, counted from what they read and made.
    pub(super) fn estimated(&self) -> Vec<Usage> {
        if self.open.is_empty() && self.asked {
            let read = Open {
                read: self.fresh,
                ..Open::default()
            };
            return vec![self.count(&read)];
        }
        self.open.values().map(|o| self.count(o)).collect()
    }

    fn count(&self, open: &Open) -> Usage {
        let read = open.read;
        let images = read.images.saturating_mul(MEDIA_TOKENS);
        let heard = read.audio_ms.div_ceil(HEARD_MS_PER_TOKEN);
        let spoken = open.spoken_ms.div_ceil(SPOKEN_MS_PER_TOKEN);
        let standing = if self.last.is_none() {
            self.standing
        } else {
            0
        };
        let mut u = Usage::new(
            read.text
                .saturating_add(standing)
                .saturating_add(heard)
                .saturating_add(images),
            open.text.saturating_add(spoken),
        );
        u.input_audio_tokens = Some(heard);
        u.input_image_tokens = Some(images);
        u.output_audio_tokens = Some(spoken);
        if let Some(last) = &self.last {
            let sum = |counts: [Option<u64>; 3]| {
                counts.into_iter().flatten().fold(0, u64::saturating_add)
            };
            u.cache_read_tokens = last.total_input_tokens().saturating_add(last.output_tokens);
            u.cache_read_audio_tokens = Some(sum([
                last.cache_read_audio_tokens,
                last.input_audio_tokens,
                last.output_audio_tokens,
            ]));
            u.cache_read_image_tokens = Some(sum([
                last.cache_read_image_tokens,
                last.input_image_tokens,
                None,
            ]));
        }
        u
    }
}

#[cfg(test)]
mod tests {
    use kaeso_codecs::openai_realtime::{ServerEvent, read_server_event};

    use super::*;

    fn delta(event: &str) -> Delta {
        match read_server_event(event) {
            Ok(ServerEvent::TextDelta(d)) => d,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_cut_response_reads_what_came_since_the_last_one_and_the_last_one_from_the_cache() {
        let mut c = Conversation::default();
        assert!(c.unfinished().is_empty() && c.estimated().is_empty());
        // 5 s were sent and 2 s of them were speech.
        c.heard(5_000);
        c.speech_started(1_000);
        c.speech_stopped(3_000);
        c.committed();
        c.began("a".into());
        c.wrote(&delta(
            r#"{"type":"response.output_text.delta","response_id":"a","delta":"Hi"}"#,
        ));
        c.spoke("a", 1_000);
        c.spoke("another", 9_000);
        let first = c.estimated();
        assert_eq!(first.len(), 1);
        assert_eq!((first[0].input_tokens, first[0].output_tokens), (20, 21));
        assert_eq!(first[0].cache_read_tokens, 0);

        let mut counted = Usage::new(25, 30);
        counted.input_audio_tokens = Some(20);
        counted.output_audio_tokens = Some(24);
        c.ended("a", Some(&counted));
        assert!(c.unfinished().is_empty());

        // Without speech marks, all audio sent counts.
        c.heard(1_000);
        c.committed();
        c.asked();
        assert_eq!(c.unfinished(), [""]);
        let asked = &c.estimated()[0];
        assert_eq!((asked.input_tokens, asked.cache_read_tokens), (10, 55));
        assert_eq!(asked.cache_read_audio_tokens, Some(44));
        c.refused();
        assert!(c.unfinished().is_empty());
        c.began("b".into());
        assert_eq!(c.unfinished(), ["b"]);
        // One that failed uncounted leaves what it read to the next.
        c.ended("b", None);
        c.began("c".into());
        assert_eq!(c.estimated()[0].input_tokens, 10);
    }
}
