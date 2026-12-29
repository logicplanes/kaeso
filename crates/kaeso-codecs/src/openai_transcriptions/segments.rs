use kaeso_kpp::{TranscriptSegment, TranscriptWord, TranscriptionResponse};

// A pause this long ends a segment, and one without a sentence's end stops growing here:
// Whisper's own segments, whose shape apps expect, cover at most 30 seconds.
const PAUSE_SECONDS: f64 = 1.0;
const LONGEST_SECONDS: f64 = 30.0;

/// Whether a provider lists `word` for the silence between two words, as ElevenLabs does.
fn is_spacing(word: &TranscriptWord) -> bool {
    word.text.trim().is_empty()
}

/// Where each word stands in the transcript, up to where the next one begins. `None` when a word
/// isn't found where it should be, since a provider may write its words another way than its text.
fn places<'t>(text: &'t str, words: &[&TranscriptWord]) -> Option<Vec<&'t str>> {
    let mut begins = Vec::with_capacity(words.len());
    let mut cursor = 0;
    for word in words {
        let rest = text.get(cursor..)?;
        let spoken = word.text.trim();
        let mut gap = 0;
        for c in rest.chars() {
            if rest.get(gap..)?.starts_with(spoken) {
                break;
            }
            if c.is_alphanumeric() {
                return None;
            }
            gap += c.len_utf8();
        }
        if !rest.get(gap..)?.starts_with(spoken) {
            return None;
        }
        // What follows a word up to the space is its own, such as a closing quote; what follows
        // the space opens the next word.
        let opens = match rest.get(..gap)?.find(char::is_whitespace) {
            _ if begins.is_empty() => 0,
            Some(space) => space,
            None => gap,
        };
        begins.push(cursor + opens);
        cursor += gap + spoken.len();
    }
    let ends = begins.iter().skip(1).copied().chain([text.len()]);
    begins
        .iter()
        .zip(ends)
        .map(|(begin, end)| text.get(*begin..end))
        .collect()
}

// The words as they are, with a space between two that bring none, for a transcript they can't be
// found in.
fn joined(words: &[&TranscriptWord]) -> Vec<String> {
    words
        .iter()
        .enumerate()
        .map(|(i, w)| {
            let spaced = i == 0 || w.text.starts_with(char::is_whitespace);
            if spaced {
                w.text.clone()
            } else {
                format!(" {}", w.text)
            }
        })
        .collect()
}

fn ends_sentence(piece: &str, next: Option<&str>) -> bool {
    let said = piece
        .trim_end()
        .trim_end_matches(['"', '\'', '”', '’', '»', ')', ']', '」', '』', '）']);
    match said.chars().last() {
        Some('!' | '?' | '…' | '。' | '！' | '？' | '؟' | '۔' | '।') => true,
        // `e.g. this` goes on in lower case, and `J. Doe` is one name.
        Some('.') => {
            let initial = said.trim_start().chars().count() == 2
                && said.trim_start().starts_with(char::is_alphabetic);
            let goes_on = next.is_some_and(|n| n.trim_start().starts_with(char::is_lowercase));
            !initial && !goes_on
        }
        _ => false,
    }
}

/// The segments of a transcript whose provider timed its words only: a new one for another
/// speaker, after a sentence, after a pause, and where a sentence grows too long.
pub(super) fn from_words(r: &TranscriptionResponse) -> Vec<TranscriptSegment> {
    let words: Vec<&TranscriptWord> = r.words.iter().filter(|w| !is_spacing(w)).collect();
    let pieces: Vec<String> = match places(&r.text, &words) {
        Some(places) => places.into_iter().map(str::to_owned).collect(),
        None => joined(&words),
    };
    let mut out: Vec<TranscriptSegment> = Vec::new();
    let mut sentence_ended = true;
    for (i, (word, piece)) in words.iter().zip(&pieces).enumerate() {
        let open = out.last_mut().filter(|s| {
            let other_speaker = matches!((&s.speaker, &word.speaker), (Some(a), Some(b)) if a != b);
            !sentence_ended
                && !other_speaker
                && word.start - s.end <= PAUSE_SECONDS
                && word.end - s.start <= LONGEST_SECONDS
        });
        match open {
            Some(segment) => {
                segment.text.push_str(piece);
                segment.end = segment.end.max(word.end);
                if segment.speaker.is_none() {
                    segment.speaker.clone_from(&word.speaker);
                }
            }
            None => {
                let mut segment = TranscriptSegment::new(word.start, word.end, piece.as_str());
                segment.speaker.clone_from(&word.speaker);
                out.push(segment);
            }
        }
        sentence_ended = ends_sentence(piece, pieces.get(i + 1).map(String::as_str));
    }
    for segment in &mut out {
        segment.text = segment.text.trim().to_owned();
    }
    out
}
