use kaeso_kpp::{
    AudioInput, DialectId, Reply, Request, Source, TimestampGranularity, TranscriptFormat,
    TranscriptWord, TranscriptionOperation, TranscriptionRequest, TranscriptionResponse,
};
use serde_json::{Value, json};

use super::*;

fn asked(format: TranscriptFormat, timestamps: &[TimestampGranularity]) -> Request {
    let mut r = TranscriptionRequest::new(
        "m",
        TranscriptionOperation::Transcribe,
        AudioInput::new(Source::base64("audio/mpeg", "SUQz").unwrap()).with_filename("a.mp3"),
    );
    r.format = Some(format);
    r.timestamps = timestamps.to_vec();
    Request::Transcription(r)
}

fn written(reply: &Reply, req: &Request) -> String {
    let ctx = EncodeCtx::for_request(req.clone());
    String::from_utf8(OpenAiTranscriptions::encode_response(reply, &ctx).unwrap()).unwrap()
}

fn json_of(reply: &Reply, req: &Request) -> Value {
    serde_json::from_str(&written(reply, req)).unwrap()
}

fn from(dialect: DialectId, body: &Value, req: &Request) -> Reply {
    let mut ctx = EgressCtx::new(req);
    crate::dispatch::encode_request(dialect, req, &mut ctx).unwrap();
    let body = serde_json::to_vec(body).unwrap();
    crate::dispatch::decode_response(dialect, 200, &HeaderList::new(), &body, &ctx).unwrap()
}

fn said(text: &str, words: &[(&str, f64, f64)]) -> Reply {
    let mut r = TranscriptionResponse::new("m", text);
    r.words = words
        .iter()
        .map(|(w, start, end)| TranscriptWord::new(*w, *start, *end))
        .collect();
    Reply::Transcription(r)
}

fn texts(reply: &Reply) -> Vec<String> {
    let v = json_of(reply, &asked(TranscriptFormat::VerboseJson, &[]));
    v["segments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["text"].as_str().unwrap().to_owned())
        .collect()
}

// Two speakers, with ElevenLabs' spacing and an audio event among the words.
fn call() -> Value {
    let word = |text: &str, start: f64, end: f64, kind: &str, speaker: &str| json!({"text": text, "start": start, "end": end, "type": kind, "logprob": 0.0, "speaker_id": speaker});
    json!({
        "language_code": "en",
        "language_probability": 1.0,
        "text": "Hello, how can I help? (laughs) My order is late.",
        "words": [
            word("Hello,", 0.1, 0.4, "word", "speaker_0"),
            word(" ", 0.4, 0.5, "spacing", "speaker_0"),
            word("how", 0.5, 0.6, "word", "speaker_0"),
            word(" ", 0.6, 0.6, "spacing", "speaker_0"),
            word("can", 0.6, 0.7, "word", "speaker_0"),
            word(" ", 0.7, 0.7, "spacing", "speaker_0"),
            word("I", 0.7, 0.8, "word", "speaker_0"),
            word(" ", 0.8, 0.8, "spacing", "speaker_0"),
            word("help?", 0.8, 1.2, "word", "speaker_0"),
            word(" ", 1.2, 1.4, "spacing", "speaker_1"),
            word("(laughs)", 1.4, 1.6, "audio_event", "speaker_1"),
            word(" ", 1.6, 1.7, "spacing", "speaker_1"),
            word("My", 1.7, 1.9, "word", "speaker_1"),
            word(" ", 1.9, 1.9, "spacing", "speaker_1"),
            word("order", 1.9, 2.2, "word", "speaker_1"),
            word(" ", 2.2, 2.2, "spacing", "speaker_1"),
            word("is", 2.2, 2.3, "word", "speaker_1"),
            word(" ", 2.3, 2.3, "spacing", "speaker_1"),
            word("late.", 2.3, 2.8, "word", "speaker_1"),
        ],
        "audio_duration_secs": 3.0
    })
}

#[test]
fn elevenlabs_speakers_reach_an_app_that_asked_for_them() {
    let req = asked(TranscriptFormat::DiarizedJson, &[]);
    let reply = from(DialectId::ElevenLabs, &call(), &req);
    assert_eq!(
        json_of(&reply, &req)["segments"],
        json!([
            {"type": "transcript.text.segment", "id": "seg_001", "start": 0.1, "end": 1.2,
             "text": "Hello, how can I help?", "speaker": "speaker_0"},
            {"type": "transcript.text.segment", "id": "seg_002", "start": 1.4, "end": 2.8,
             "text": "(laughs) My order is late.", "speaker": "speaker_1"},
        ])
    );
}

#[test]
fn subtitles_from_timed_words_have_a_cue_for_each_sentence() {
    let req = asked(TranscriptFormat::Srt, &[]);
    let reply = from(DialectId::ElevenLabs, &call(), &req);
    assert_eq!(
        written(&reply, &req),
        "1\n00:00:00,100 --> 00:00:01,200\nHello, how can I help?\n\n\
         2\n00:00:01,400 --> 00:00:02,800\n(laughs) My order is late.\n\n"
    );
    let req = asked(TranscriptFormat::Vtt, &[]);
    assert_eq!(
        written(&reply, &req),
        "WEBVTT\n\n00:00:00.100 --> 00:00:01.200\nHello, how can I help?\n\n\
         00:00:01.400 --> 00:00:02.800\n(laughs) My order is late.\n\n"
    );
}

#[test]
fn verbose_json_has_segments_from_providers_that_time_words_only() {
    let segment = json!([{"id": 0, "start": 0.25, "end": 1.25, "text": "Hello world."}]);
    let replies = [
        (
            DialectId::Cartesia,
            json!({"type": "transcript", "text": " Hello world.", "language": "en", "duration": 1.5,
                   "words": [{"word": " Hello", "start": 0.25, "end": 0.5}, {"word": " world.", "start": 0.75, "end": 1.25}]}),
        ),
        (
            DialectId::AssemblyAi,
            json!({"text": "Hello world.", "audio_duration_ms": 1500, "confidence": 0.9, "session_id": "s", "request_time_ms": 1.0,
                   "words": [{"text": "Hello", "start": 250, "end": 500, "confidence": 0.9}, {"text": "world.", "start": 750, "end": 1250, "confidence": 0.9}]}),
        ),
    ];
    for (dialect, body) in replies {
        let mut req = asked(TranscriptFormat::VerboseJson, &[]);
        if let Request::Transcription(r) = &mut req {
            r.language = Some("en".into());
        }
        let reply = from(dialect, &body, &req);
        let v = json_of(&reply, &req);
        assert_eq!(v["segments"], segment, "{dialect:?}");
        assert_eq!(v["words"].as_array().unwrap().len(), 2, "{dialect:?}");
    }
}

#[test]
fn an_app_that_asked_for_words_only_gets_no_segments() {
    let reply = said("Hi there.", &[("Hi", 0.0, 0.4), ("there.", 0.5, 1.0)]);
    let words = TimestampGranularity::Word;
    let both = [TimestampGranularity::Segment, words.clone()];
    let v = json_of(&reply, &asked(TranscriptFormat::VerboseJson, &[words]));
    assert!(v.get("segments").is_none(), "{v}");
    let v = json_of(&reply, &asked(TranscriptFormat::VerboseJson, &both));
    assert_eq!(v["segments"][0]["text"], "Hi there.");
}

#[test]
fn a_long_pause_and_a_long_stretch_begin_a_segment() {
    let pause = said(
        "so then yes",
        &[("so", 0.0, 0.5), ("then", 1.5, 1.8), ("yes", 2.9, 3.0)],
    );
    assert_eq!(texts(&pause), ["so then", "yes"]);

    let words: Vec<(String, f64, f64)> = (0..70)
        .map(|i| (format!("w{i}"), f64::from(i), f64::from(i) + 1.0))
        .collect();
    let borrowed: Vec<(&str, f64, f64)> =
        words.iter().map(|(w, s, e)| (w.as_str(), *s, *e)).collect();
    let text = words.iter().map(|w| w.0.as_str()).collect::<Vec<_>>();
    let v = json_of(
        &said(&text.join(" "), &borrowed),
        &asked(TranscriptFormat::VerboseJson, &[]),
    );
    let times: Vec<(f64, f64)> = v["segments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| (s["start"].as_f64().unwrap(), s["end"].as_f64().unwrap()))
        .collect();
    assert_eq!(times, [(0.0, 30.0), (30.0, 60.0), (60.0, 70.0)]);
}

#[test]
fn sentences_end_where_the_transcript_ends_them() {
    let cases: &[(&str, &[&str], &[&str])] = &[
        (
            "Ask J. Doe, e.g. today. \u{201c}Why?\u{201d} he said!",
            &["Ask", "J", "Doe", "e.g", "today", "Why", "he", "said"],
            &[
                "Ask J. Doe, e.g. today.",
                "\u{201c}Why?\u{201d}",
                "he said!",
            ],
        ),
        (
            "It costs 3.50 now.",
            &["It", "costs", "3.50", "now."],
            &["It costs 3.50 now."],
        ),
        (
            "你好。世界很大！",
            &["你好", "世界", "很大"],
            &["你好。", "世界很大！"],
        ),
        // Words the text spells another way are joined as they are.
        (
            "It is 5 p.m.",
            &["It", "is", "five", "now"],
            &["It is five now"],
        ),
        ("", &[" Hi", " there"], &["Hi there"]),
    ];
    for (text, words, expected) in cases {
        let timed: Vec<(&str, f64, f64)> = words.iter().map(|w| (*w, 0.0, 0.1)).collect();
        assert_eq!(texts(&said(text, &timed)), *expected, "{text}");
    }
}

#[test]
fn a_transcript_without_timing_has_no_segments() {
    let v = json_of(
        &said("Hi.", &[]),
        &asked(TranscriptFormat::VerboseJson, &[]),
    );
    assert!(v.get("segments").is_none(), "{v}");
    let ctx = EncodeCtx::for_request(asked(TranscriptFormat::Srt, &[]));
    assert!(OpenAiTranscriptions::encode_response(&said("Hi.", &[]), &ctx).is_err());
}

proptest::proptest! {
    #[test]
    fn segments_keep_every_letter_in_order(
        text in "[a-cA-C0-2 .!?,\"()é世]{0,60}",
        times in proptest::collection::vec(0.0f64..60.0, 60),
    ) {
        let words: Vec<(&str, f64, f64)> = text
            .split_whitespace()
            .zip(&times)
            .map(|(w, t)| (w, *t, *t + 0.2))
            .collect();
        proptest::prop_assume!(!words.is_empty());
        let letters = |s: &str| s.split_whitespace().collect::<String>();
        proptest::prop_assert_eq!(letters(&texts(&said(&text, &words)).concat()), letters(&text));
    }
}
