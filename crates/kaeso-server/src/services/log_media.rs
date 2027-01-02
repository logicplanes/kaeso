use std::borrow::Cow;
use std::collections::HashMap;
use std::ops::Range;

use base64::Engine as _;
use base64::alphabet;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use bytes::Bytes;
use kaeso_kpp::Source;

const LENIENT: GeneralPurposeConfig = GeneralPurposeConfig::new()
    .with_decode_padding_mode(DecodePaddingMode::Indifferent)
    .with_decode_allow_trailing_bits(true);
const STANDARD: GeneralPurpose = GeneralPurpose::new(&alphabet::STANDARD, LENIENT);
const URL_SAFE: GeneralPurpose = GeneralPurpose::new(&alphabet::URL_SAFE, LENIENT);
const STANDARD_PADDED: GeneralPurpose = base64::engine::general_purpose::STANDARD;

pub const NOT_KEPT: &str = "not_kept";
pub const TOO_LARGE: &str = "too_large";

// Decoded bytes, so a request's kept media takes at most a third more as base64. Chosen to
// hold a few photos or a minute of speech while one request stays a small part of the log
// buffer.
pub const KEPT_PER_REQUEST: u64 = 10 << 20;

const UNKNOWN_TYPE: &str = "application/octet-stream";

// A JPEG states its size after its metadata, which Exif limits to one 64 KiB segment; the
// count is a multiple of 4 so the cut never splits a base64 group.
const HEAD_CHARS: usize = 87_384;

const MEDIA_MIN_CHARS: usize = 16;
// Under a key that holds a file's bytes, shorter text is a status word or a checksum.
const FILE_KEY_MIN_CHARS: usize = 32;
// Under a key that names content, text this long beside a media type is a file; under any
// other key it must be this long. Shorter text must start like a known file, so a status
// word, an image tag or a digest beside a type stays.
const NAMED_MIN_CHARS: usize = 128;
const UNNAMED_MIN_CHARS: usize = 1024;
// A string this long that is nearly all base64 alphabet is a file even when it isn't valid
// base64: wrapped, cut off or with a stray character.
const BLOB_MIN_CHARS: usize = 4096;
const MEDIA_TYPE_MAX_CHARS: usize = 100;
const DATA_URL_HEADER_MAX: usize = 4096;
const KEY_MAX_CHARS: usize = 256;
// JSON inside a JSON string, such as a tool call's arguments, is read this many levels deep.
const NESTED_MAX: usize = 4;
// The codecs refuse deeper nesting (`kaeso_codecs::limits`); the search keeps a frame per
// level, so a body nested deeper is logged as one file instead of being searched.
const DEPTH_MAX: usize = 128;
// The levels around a message of a request: the request and its list of messages.
const HISTORY_DEPTH: usize = 2;
// Inside text that is no longer read as JSON, a run of base64 alphabet this long is a file.
const RUN_MIN_CHARS: usize = 256;

/// What a request's log keeps of its media: nothing, or files in the order they appear until
/// the request's allowance is used up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Keep {
    left: Option<u64>,
}

impl Keep {
    pub fn nothing() -> Self {
        Keep { left: None }
    }

    pub fn media() -> Self {
        Keep {
            left: Some(KEPT_PER_REQUEST),
        }
    }

    #[cfg(test)]
    pub(crate) fn up_to(bytes: u64) -> Self {
        Keep { left: Some(bytes) }
    }

    pub fn keeps_media(&self) -> bool {
        self.left.is_some()
    }

    fn left_out(&mut self, bytes: u64) -> Option<&'static str> {
        let Some(left) = self.left else {
            return Some(NOT_KEPT);
        };
        match left.checked_sub(bytes) {
            Some(rest) => {
                self.left = Some(rest);
                None
            }
            None => Some(TOO_LARGE),
        }
    }
}

fn placeholder(media_type: &str, bytes: u64, size: Option<(u32, u32)>, reason: &str) -> String {
    let mut media = serde_json::Map::new();
    media.insert("media_type".into(), media_type.into());
    media.insert("bytes".into(), bytes.into());
    if let Some((width, height)) = size {
        media.insert("width".into(), width.into());
        media.insert("height".into(), height.into());
    }
    media.insert("reason".into(), reason.into());
    serde_json::json!({ "kaeso_media": media }).to_string()
}

// A media type as RFC 6838 writes it, without parameters: a placeholder repeats only that,
// never text a request put where a type belongs. The top-level name must be a registered one
// (RFC 6838 section 4.2), or base64 with a `/` in it would pass for a type and be copied back.
fn stated(media_type: Option<&str>) -> Option<&str> {
    const TOP_LEVEL: &[&str] = &[
        "application",
        "audio",
        "example",
        "font",
        "haptics",
        "image",
        "message",
        "model",
        "multipart",
        "text",
        "video",
    ];
    let name = media_type?.split(';').next()?.trim();
    let (kind, subtype) = name.split_once('/')?;
    let part = |p: &str| {
        (1..=MEDIA_TYPE_MAX_CHARS / 2).contains(&p.len())
            && p.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'+' | b'-' | b'_'))
    };
    (TOP_LEVEL.iter().any(|t| kind.eq_ignore_ascii_case(t)) && part(subtype)).then_some(name)
}

fn of_bytes(media_type: Option<&str>, data: &[u8], reason: &str) -> String {
    let media_type = stated(media_type)
        .or(sniff(data).map(|s| s.0))
        .unwrap_or(UNKNOWN_TYPE);
    placeholder(media_type, data.len() as u64, dimensions(data), reason)
}

fn of_base64(media_type: Option<&str>, text: &str, reason: &str) -> String {
    let head = head(text);
    let media_type = stated(media_type)
        .or(sniff(&head).map(|s| s.0))
        .unwrap_or(UNKNOWN_TYPE);
    placeholder(media_type, decoded_len(text), dimensions(&head), reason)
}

fn base64_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'-' | b'_')
}

fn wraps(b: u8) -> bool {
    matches!(b, b' ' | b'\n' | b'\r' | b'\t')
}

const IN_BASE64: u8 = 0;
const WRAPS_BASE64: u8 = 1;
const NOT_BASE64: u8 = 2;

const fn base64_class(b: u8) -> u8 {
    if matches!(b, b' ' | b'\n' | b'\r' | b'\t') {
        WRAPS_BASE64
    } else if b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'-' | b'_' | b'=') {
        IN_BASE64
    } else {
        NOT_BASE64
    }
}

// A table read a block at a time takes a fifth of the time of testing each byte in turn; a
// large body's media is found sooner, and the request lets the body go sooner.
const BASE64_CLASSES: [u8; 256] = {
    let mut table = [NOT_BASE64; 256];
    let mut rest: &mut [u8] = &mut table;
    let mut b = 0u8;
    while let Some((slot, tail)) = rest.split_first_mut() {
        *slot = base64_class(b);
        rest = tail;
        b = b.wrapping_add(1);
    }
    table
};

fn class_of(b: u8) -> u8 {
    BASE64_CLASSES
        .get(usize::from(b))
        .copied()
        .unwrap_or(NOT_BASE64)
}

// Counts only grow, so a text is decided once a block takes it past a limit; a block this
// small still reads as one loop without a branch.
const BLOCK: usize = 64;
const FIRST_BLOCK: usize = 16;

// Base64 as apps really send it: also wrapped into lines, as `base64(1)`, Ruby's `encode64`
// and Python's `encodebytes` write it, or with a stray space. Returns it without the
// whitespace. Prose made of letters and spaces is not base64: it has far more spaces.
fn base64_of(text: &str) -> Option<Cow<'_, str>> {
    let most_spaces = text.len() / 20;
    let mut spaces = 0usize;
    // Its first word gives most text away.
    let (first, rest) = text.as_bytes().split_at(text.len().min(FIRST_BLOCK));
    for block in std::iter::once(first).chain(rest.chunks(BLOCK)) {
        let mut seen = IN_BASE64;
        for &b in block {
            let class = class_of(b);
            seen |= class;
            spaces += usize::from(class & WRAPS_BASE64);
        }
        if seen & NOT_BASE64 != 0 || spaces > most_spaces {
            return None;
        }
    }
    let compact = if spaces == 0 {
        Cow::Borrowed(text)
    } else {
        Cow::Owned(text.chars().filter(|c| !c.is_ascii_whitespace()).collect())
    };
    let body = compact.trim_end_matches('=');
    let whole = !body.contains('=')
        && compact.len() - body.len() <= 2
        && (body.len() % 4 != 1 || body.len() >= NAMED_MIN_CHARS);
    (whole && compact.len() >= MEDIA_MIN_CHARS).then_some(compact)
}

fn blob_like(text: &str) -> bool {
    if text.len() < BLOB_MIN_CHARS {
        return false;
    }
    let (most_spaces, most_other) = (text.len() / 20, text.len() / 33);
    let (mut spaces, mut other) = (0usize, 0usize);
    for block in text.as_bytes().chunks(BLOCK) {
        for &b in block {
            let class = class_of(b);
            spaces += usize::from(class == WRAPS_BASE64);
            other += usize::from(class == NOT_BASE64);
        }
        if spaces > most_spaces || other > most_other {
            return false;
        }
    }
    true
}

fn all_hex(text: &str) -> bool {
    text.bytes().all(|b| b.is_ascii_hexdigit())
}

fn decoded_len(text: &str) -> u64 {
    (text.trim_end_matches('=').len() as u64).saturating_mul(3) / 4
}

fn head(text: &str) -> Vec<u8> {
    let whole = text.trim_end_matches('=');
    let cut = whole
        .get(..whole.len().min(HEAD_CHARS) & !3)
        .unwrap_or(whole);
    let engine = if cut.contains(['-', '_']) {
        URL_SAFE
    } else {
        STANDARD
    };
    engine.decode(cut).unwrap_or_default()
}

fn at<const N: usize>(data: &[u8], from: usize) -> Option<[u8; N]> {
    data.get(from..from.checked_add(N)?)?.try_into().ok()
}

fn starts_like_text(data: &[u8], marks: &[&str]) -> bool {
    let text = data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(data);
    let text = text.trim_ascii_start();
    marks.iter().any(|m| {
        text.get(..m.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(m.as_bytes()))
    })
}

// The media type a file's first bytes show, and whether they are distinctive enough to call
// text of unknown purpose a file: a signature of two bytes, such as an MP3 frame's or a
// bitmap's, also starts one in a few thousand random strings.
fn sniff(data: &[u8]) -> Option<(&'static str, bool)> {
    let brand = || at::<4>(data, 8);
    let strong = |media_type| Some((media_type, true));
    if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        strong("image/png")
    } else if data.starts_with(b"\xff\xd8\xff") {
        strong("image/jpeg")
    } else if data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a") {
        strong("image/gif")
    } else if data.starts_with(b"RIFF") {
        match &brand()? {
            b"WEBP" => strong("image/webp"),
            b"WAVE" => strong("audio/wav"),
            b"AVI " => strong("video/x-msvideo"),
            _ => None,
        }
    } else if data.starts_with(b"II*\0") || data.starts_with(b"MM\0*") {
        strong("image/tiff")
    } else if data.starts_with(b"%PDF-") {
        strong("application/pdf")
    } else if data.starts_with(b"PK\x03\x04") {
        strong("application/zip")
    } else if data.starts_with(b"ID3") {
        strong("audio/mpeg")
    } else if data.starts_with(b"OggS") {
        strong("audio/ogg")
    } else if data.starts_with(b"fLaC") {
        strong("audio/flac")
    } else if data.starts_with(b"\x1a\x45\xdf\xa3") {
        strong("video/webm")
    } else if at::<4>(data, 4).as_ref() == Some(b"ftyp") {
        strong(match &brand()? {
            b"M4A " => "audio/mp4",
            b"avif" => "image/avif",
            b"heic" | b"heix" | b"mif1" => "image/heic",
            b"qt  " => "video/quicktime",
            _ => "video/mp4",
        })
    } else if starts_like_text(data, &["<svg", "<?xml"]) {
        strong("image/svg+xml")
    } else if starts_like_text(data, &["<!doctype html", "<html"]) {
        strong("text/html")
    } else if matches!(data, [0xff, 0xfb | 0xfa | 0xf3 | 0xf2 | 0xe3, ..]) {
        Some(("audio/mpeg", false))
    } else if matches!(data, [0xff, 0xf1 | 0xf9, ..]) {
        Some(("audio/aac", false))
    } else if data.starts_with(b"BM") {
        Some(("image/bmp", false))
    } else {
        None
    }
}

// The first character of base64 is the first six bits of the file, so it alone rules out most
// words. A file that `sniff` knows by what stands in its fifth to eighth byte, `ftyp`, has `Z0` there.
fn may_start_like_a_file(base64: &str) -> bool {
    matches!(
        base64.as_bytes().first(),
        Some(
            b'i' | b'/'
                | b'_'
                | b'R'
                | b'U'
                | b'S'
                | b'T'
                | b'J'
                | b'Z'
                | b'G'
                | b'Q'
                | b'P'
                | b'7'
                | b'I'
                | b'C'
                | b'D'
        )
    ) || base64.get(6..8) == Some("Z0")
}

fn known_start(base64: &str) -> Option<(&'static str, bool)> {
    may_start_like_a_file(base64)
        .then(|| sniff(&head(base64.get(..64).unwrap_or(base64))))
        .flatten()
}

fn be16(data: &[u8], from: usize) -> Option<u32> {
    at::<2>(data, from).map(|b| u32::from(u16::from_be_bytes(b)))
}

fn le16(data: &[u8], from: usize) -> Option<u32> {
    at::<2>(data, from).map(|b| u32::from(u16::from_le_bytes(b)))
}

fn le24(data: &[u8], from: usize) -> Option<u32> {
    at::<3>(data, from).map(|[a, b, c]| u32::from_le_bytes([a, b, c, 0]))
}

// JPEG (ITU-T T.81, B.1.1.3): segments follow each other until a start-of-frame marker, which
// holds the height and then the width.
fn jpeg_size(data: &[u8]) -> Option<(u32, u32)> {
    let mut i = 2;
    loop {
        if *data.get(i)? != 0xff {
            return None;
        }
        let marker = *data.get(i + 1)?;
        match marker {
            0xff => i += 1,
            0xd8 | 0x01 | 0xd0..=0xd7 => i += 2,
            0xc0..=0xcf if !matches!(marker, 0xc4 | 0xc8 | 0xcc) => {
                return Some((be16(data, i + 7)?, be16(data, i + 5)?));
            }
            _ => i = i.checked_add(2 + be16(data, i + 2)? as usize)?,
        }
    }
}

// WebP container specification: the first chunk is VP8X (extended), VP8 (lossy) or VP8L
// (lossless), each with its own place for the canvas size.
fn webp_size(data: &[u8]) -> Option<(u32, u32)> {
    match &at::<4>(data, 12)? {
        b"VP8X" => Some((le24(data, 24)? + 1, le24(data, 27)? + 1)),
        b"VP8 " => Some((le16(data, 26)? & 0x3fff, le16(data, 28)? & 0x3fff)),
        b"VP8L" => {
            let bits = u32::from_le_bytes(at::<4>(data, 21)?);
            Some(((bits & 0x3fff) + 1, ((bits >> 14) & 0x3fff) + 1))
        }
        _ => None,
    }
}

fn dimensions(data: &[u8]) -> Option<(u32, u32)> {
    match sniff(data)?.0 {
        "image/png" => Some((
            u32::from_be_bytes(at::<4>(data, 16)?),
            u32::from_be_bytes(at::<4>(data, 20)?),
        )),
        "image/gif" => Some((le16(data, 6)?, le16(data, 8)?)),
        "image/jpeg" => jpeg_size(data),
        "image/webp" => webp_size(data),
        _ => None,
    }
}

fn audio_format(format: &str) -> Cow<'static, str> {
    Cow::Borrowed(match format {
        "wav" => "audio/wav",
        "mp3" => "audio/mpeg",
        "flac" => "audio/flac",
        "opus" | "ogg" => "audio/ogg",
        "aac" => "audio/aac",
        "m4a" => "audio/mp4",
        "webm" => "audio/webm",
        "pcm16" | "pcm" => "audio/pcm",
        other if other.len() <= 16 && other.bytes().all(|b| b.is_ascii_alphanumeric()) => {
            return Cow::Owned(format!("audio/{other}"));
        }
        _ => "audio/basic",
    })
}

struct DataUrl<'a> {
    media_type: &'a str,
    payload: Cow<'a, str>,
    base64: bool,
}

// The codecs' reading of a `data:` URL (`kaeso_codecs::wire::parse_data_url`): the scheme and
// `base64` in any case, any parameters before it. Here leading space, wrapped or cut-off
// base64 and a URL that is percent-encoded instead of base64 count too, since each still
// carries a file.
fn data_url(text: &str) -> Option<DataUrl<'_>> {
    let text = text.trim_start();
    if !text.get(..5)?.eq_ignore_ascii_case("data:") {
        return None;
    }
    let (header, payload) = text.split_once(',')?;
    if header.len() > DATA_URL_HEADER_MAX {
        return None;
    }
    let params = header.get(5..)?;
    let media_type = params.split(';').next().unwrap_or_default();
    let base64 = params
        .rsplit(';')
        .next()
        .is_some_and(|last| last.eq_ignore_ascii_case("base64"));
    let payload = if base64 {
        match base64_of(payload) {
            Some(compact) => compact,
            None if payload.len() >= 4 && is_short_base64(payload) => Cow::Borrowed(payload),
            None if blob_like(payload) => Cow::Borrowed(payload),
            None => return None,
        }
    } else if !media_type.is_empty() && payload.len() >= MEDIA_MIN_CHARS {
        Cow::Borrowed(payload)
    } else {
        return None;
    };
    Some(DataUrl {
        media_type,
        payload,
        base64,
    })
}

fn is_short_base64(text: &str) -> bool {
    let body = text.trim_end_matches('=');
    body.len() % 4 != 1 && text.len() - body.len() <= 2 && body.bytes().all(base64_byte)
}

struct Span {
    start: usize,
    end: usize,
    media_type: (usize, usize),
    payload: usize,
    base64: bool,
}

// Where base64 that starts at `from` ends: at the first byte outside its alphabet, or, for
// base64 wrapped into lines or broken by a stray space, after its last piece. A short piece
// counts only as the last line of wrapped base64, so the words after a file stay.
fn base64_run(bytes: &[u8], from: usize) -> usize {
    let piece = |at: usize| {
        bytes
            .iter()
            .skip(at)
            .take_while(|b| base64_byte(**b) || **b == b'=')
            .count()
    };
    let mut last = piece(from);
    let mut end = from + last;
    loop {
        let between = bytes
            .get(end..(end + 2).min(bytes.len()))
            .unwrap_or_default();
        let gap = between.iter().take_while(|b| wraps(**b)).count();
        let wrapped = between.iter().take(gap).all(|b| matches!(b, b'\n' | b'\r'));
        let next = piece(end + gap);
        let closes = bytes
            .get(end + gap + next)
            .is_none_or(|b| !b.is_ascii_whitespace() || matches!(b, b'\n' | b'\r'));
        if gap == 0 || next == 0 || !(next >= 60 || (wrapped && last >= 60 && closes)) {
            return end;
        }
        end += gap + next;
        last = next;
    }
}

// `data:` URLs inside longer text, such as Markdown or a tool's answer: from the scheme to the
// end of the file that follows it.
fn data_url_spans(text: &str) -> Vec<Span> {
    let bytes = text.as_bytes();
    let mut spans = Vec::new();
    let mut from = 0;
    // Bytes before this hold no comma that ends a header, so a flood of schemes is read once.
    let mut searched = 0;
    for (colon, _) in text.match_indices(':') {
        let Some(start) = colon.checked_sub(4).filter(|s| *s >= from) else {
            continue;
        };
        if !bytes
            .get(start..colon)
            .is_some_and(|s| s.eq_ignore_ascii_case(b"data"))
        {
            continue;
        }
        let limit = (colon + 1 + DATA_URL_HEADER_MAX).min(bytes.len());
        let mut at = searched.max(colon + 1);
        let mut comma = None;
        let mut quoted = false;
        while at < limit {
            match bytes.get(at) {
                Some(b'"') => {
                    quoted = !quoted;
                    at += 1;
                }
                Some(b',') if !quoted => {
                    comma = Some(at);
                    break;
                }
                Some(b) if !quoted && (b.is_ascii_whitespace() || matches!(b, b'<' | b'>')) => {
                    break;
                }
                _ => at += 1,
            }
        }
        searched = at;
        let Some(comma) = comma else { continue };
        let Some(params) = text.get(colon + 1..comma) else {
            continue;
        };
        let media_type = params.split(';').next().unwrap_or_default();
        let base64 = params
            .rsplit(';')
            .next()
            .is_some_and(|last| last.eq_ignore_ascii_case("base64"));
        let payload = comma + 1;
        let end = if base64 {
            base64_run(bytes, payload)
        } else if media_type.contains('/') {
            payload
                + bytes
                    .iter()
                    .skip(payload)
                    .take_while(|b| {
                        !b.is_ascii_whitespace() && !matches!(b, b'"' | b'\'' | b')' | b'<' | b'>')
                    })
                    .count()
        } else {
            payload
        };
        if end - payload < MEDIA_MIN_CHARS {
            continue;
        }
        spans.push(Span {
            start,
            end,
            media_type: (colon + 1, colon + 1 + media_type.len()),
            payload,
            base64,
        });
        from = end;
        searched = end;
    }
    spans
}

fn note(media_type: &str, bytes: u64, reason: &str) -> String {
    format!("[kaeso_media: {media_type}, {bytes} bytes, {reason}]")
}

fn swap_spans(text: &str, keep: &mut Keep) -> Option<String> {
    let mut out = String::new();
    let mut copied = 0;
    for span in data_url_spans(text) {
        let (Some(payload), Some(media_type)) = (
            text.get(span.payload..span.end),
            text.get(span.media_type.0..span.media_type.1),
        ) else {
            continue;
        };
        let bytes = if span.base64 {
            decoded_len(payload)
        } else {
            payload.len() as u64
        };
        let Some(reason) = keep.left_out(bytes) else {
            continue;
        };
        let media_type = stated(Some(media_type))
            .or(sniff(&head(payload)).map(|s| s.0))
            .unwrap_or(UNKNOWN_TYPE);
        out.push_str(text.get(copied..span.start).unwrap_or_default());
        out.push_str(&note(media_type, bytes, reason));
        copied = span.end;
    }
    (copied > 0).then(|| {
        out.push_str(text.get(copied..).unwrap_or_default());
        out
    })
}

// Text that is no longer read as JSON, because it sits too many strings deep: every long run
// of base64 alphabet in it is taken for a file.
fn swap_runs(text: &str, keep: &mut Keep) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = String::new();
    let mut copied = 0;
    let mut i = 0;
    while i < bytes.len() {
        let run = bytes
            .iter()
            .skip(i)
            .take_while(|b| base64_byte(**b) || **b == b'=')
            .count();
        if run >= RUN_MIN_CHARS
            && let Some(payload) = text.get(i..i + run)
            && let Some(reason) = keep.left_out(decoded_len(payload))
        {
            let media_type = sniff(&head(payload)).map_or(UNKNOWN_TYPE, |s| s.0);
            out.push_str(text.get(copied..i).unwrap_or_default());
            out.push_str(&note(media_type, decoded_len(payload), reason));
            copied = i + run;
        }
        i += run.max(1);
    }
    (copied > 0).then(|| {
        out.push_str(text.get(copied..).unwrap_or_default());
        out
    })
}

// `string_end` has seen whether a string has escapes, so one without isn't searched for them again.
fn read(raw: &str, escaped: bool) -> Cow<'_, str> {
    if escaped {
        unescaped(raw)
    } else {
        Cow::Borrowed(raw)
    }
}

fn hex4(digits: Option<&str>) -> Option<u32> {
    let digits = digits.filter(|d| d.len() == 4 && all_hex(d))?;
    u32::from_str_radix(digits, 16).ok()
}

// A JSON string's text, read as far as it can be: an escape JSON doesn't know stays as written
// and half of a surrogate pair becomes U+FFFD, so a string a strict parser refuses is still read.
fn unescaped(raw: &str) -> Cow<'_, str> {
    if memchr::memchr(b'\\', raw.as_bytes()).is_none() {
        return Cow::Borrowed(raw);
    }
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(at) = memchr::memchr(b'\\', rest.as_bytes()) {
        out.push_str(rest.get(..at).unwrap_or_default());
        let after = rest.get(at + 1..).unwrap_or_default();
        let mut chars = after.chars();
        let (c, used) = match chars.next() {
            Some('n') => ('\n', 1),
            Some('t') => ('\t', 1),
            Some('r') => ('\r', 1),
            Some('b') => ('\u{8}', 1),
            Some('f') => ('\u{c}', 1),
            Some('u') => match hex4(after.get(1..5)) {
                Some(high @ 0xd800..=0xdbff) => {
                    let low = after
                        .get(5..7)
                        .filter(|s| *s == "\\u")
                        .and_then(|_| hex4(after.get(7..11)))
                        .filter(|l| (0xdc00..=0xdfff).contains(l));
                    match low {
                        Some(low) => (
                            char::from_u32(0x10000 + ((high - 0xd800) << 10) + (low - 0xdc00))
                                .unwrap_or('\u{fffd}'),
                            11,
                        ),
                        None => ('\u{fffd}', 5),
                    }
                }
                Some(code) => (char::from_u32(code).unwrap_or('\u{fffd}'), 5),
                None => ('u', 1),
            },
            Some(other) => (other, other.len_utf8()),
            None => ('\\', 0),
        };
        out.push(c);
        rest = after.get(used..).unwrap_or_default();
    }
    out.push_str(rest);
    Cow::Owned(out)
}

const TYPE_KEYS: [&str; 6] = [
    "media_type",
    "mime_type",
    "mimeType",
    "mediaType",
    "content_type",
    "contentType",
];
// Keys that hold a file's bytes in the formats Kaeso reads and in MCP: base64 under one of
// them is a file even without a type beside it. `data_base64` holds a System One asset and
// `base64` an image of Cloudflare's Clef (`{"content_type", "base64"}`).
const FILE_KEYS: [&str; 6] = [
    "b64_json",
    "file_data",
    "blob",
    "bytes",
    "data_base64",
    "base64",
];
// Lists of files, such as the top-level `images` of Clef, Liquid, vLLM and llama.cpp: long
// base64 that is itself an item of one is a file.
const FILE_LISTS: [&str; 1] = ["images"];
const CONTENT_KEYS: [&str; 6] = ["data", "result", "image", "audio", "video", "input_audio"];
// Objects that hold one file: long base64 in or under one of these keys is that file even
// when nothing states its type.
const MEDIA_KEYS: [&str; 7] = [
    "audio",
    "input_audio",
    "image",
    "video",
    "inline_data",
    "inlineData",
    "source",
];
// Text that is never a file, however long: what providers sign or encrypt, and what names or
// locates something.
const TEXT_KEYS: [&str; 12] = [
    "signature",
    "encrypted_content",
    "thoughtSignature",
    "thought_signature",
    "id",
    "text",
    "path",
    "name",
    "uri",
    "url",
    "title",
    "filename",
];
const OPAQUE_KINDS: [&str; 4] = ["thinking", "reasoning", "signature", "encrypted"];
// What shows a `data:` URL somewhere in a text.
const MARKS: [&str; 2] = ["base64,", "data:"];

// How many characters of base64 under a key are a file when they don't start like one.
fn least_chars(key: &str) -> usize {
    if FILE_KEYS.contains(&key) {
        FILE_KEY_MIN_CHARS
    } else if CONTENT_KEYS.contains(&key) {
        NAMED_MIN_CHARS
    } else if TEXT_KEYS.contains(&key) {
        usize::MAX
    } else {
        UNNAMED_MIN_CHARS
    }
}

#[derive(Clone, Copy)]
struct Token {
    start: usize,
    inner_end: usize,
    end: usize,
    escaped: bool,
}

struct Candidate<'a> {
    token: Token,
    key: Option<Cow<'a, str>>,
    len: usize,
    starts_like_a_file: bool,
    certain: bool,
}

struct Frame<'a> {
    object: bool,
    under: Option<Cow<'a, str>>,
    key: Option<Cow<'a, str>>,
    declared: Option<Cow<'a, str>>,
    kind: Option<Cow<'a, str>>,
    format: Option<Cow<'a, str>>,
    holds_text: bool,
    opaque: bool,
    candidates: Vec<Candidate<'a>>,
}

impl<'a> Frame<'a> {
    fn new(object: bool, under: Option<Cow<'a, str>>) -> Self {
        Frame {
            object,
            holds_text: under.as_deref() == Some("text"),
            under,
            key: None,
            declared: None,
            kind: None,
            format: None,
            opaque: false,
            candidates: Vec::new(),
        }
    }

    fn current_key(&self) -> Option<Cow<'a, str>> {
        if self.object {
            self.key.clone()
        } else {
            self.under.clone()
        }
    }
}

enum Kind {
    DataUrl,
    Base64(Option<String>),
    Inner,
}

struct Finding {
    token: Token,
    kind: Kind,
}

// Media beside the type it is in is decided once the whole object has been read, since the
// type may follow the bytes. A text source holds text and a reasoning block what its provider
// signed, so in those only what starts like a file is one.
fn close(frame: &mut Frame<'_>, found: &mut Vec<Finding>) {
    let declared = frame.declared.as_deref().or(frame.kind.as_deref());
    let in_media = frame
        .under
        .as_deref()
        .is_some_and(|under| MEDIA_KEYS.contains(&under));
    for c in std::mem::take(&mut frame.candidates) {
        let key = c.key.as_deref().unwrap_or_default();
        let media_type = if c.certain {
            Some(declared.map(str::to_owned))
        } else if frame.holds_text || frame.opaque {
            None
        } else {
            if declared.is_some() && (c.len >= least_chars(key) || c.starts_like_a_file) {
                Some(declared.map(str::to_owned))
            } else if key == "data"
                && c.len >= NAMED_MIN_CHARS
                && let Some(format) = &frame.format
            {
                Some(Some(audio_format(format).into_owned()))
            } else if c.len >= UNNAMED_MIN_CHARS
                && (MEDIA_KEYS.contains(&key) || (key == "data" && in_media))
            {
                Some(None)
            } else {
                None
            }
        };
        if let Some(media_type) = media_type {
            found.push(Finding {
                token: c.token,
                kind: Kind::Base64(media_type),
            });
        }
    }
}

fn contains_mark(text: &str, mark: &str) -> bool {
    let Some(last) = mark.as_bytes().last().copied() else {
        return false;
    };
    memchr::memchr_iter(last, text.as_bytes()).any(|at| {
        (at + 1)
            .checked_sub(mark.len())
            .and_then(|from| text.get(from..=at))
            .is_some_and(|found| found.eq_ignore_ascii_case(mark))
    })
}

fn note_type<'a>(frame: &mut Frame<'a>, key: &str, text: Cow<'a, str>) {
    if TYPE_KEYS.contains(&key) {
        frame.declared = Some(text);
    } else if key == "format" {
        frame.format = Some(text);
    } else if key == "type" || key == "kind" {
        if OPAQUE_KINDS.iter().any(|kind| text.contains(kind)) {
            frame.opaque = true;
        }
        if key == "type" && text == "text" {
            frame.holds_text = true;
        } else if key == "type" && text.contains('/') && !text.contains(' ') {
            frame.kind = Some(text);
        }
    }
}

// Most keys are none of these, and their first letter says so.
fn names_a_type(key: &str) -> bool {
    key.starts_with(['m', 'c', 'f', 't', 'k'])
        && (TYPE_KEYS.contains(&key) || matches!(key, "format" | "type" | "kind"))
}

fn value<'a>(raw: &'a str, token: Token, stack: &mut [Frame<'a>], found: &mut Vec<Finding>) {
    let key = stack.last().and_then(Frame::current_key);
    let key_name = key.as_deref().unwrap_or_default();
    let named_type = names_a_type(key_name);
    if named_type && let Some(frame) = stack.last_mut().filter(|f| f.object) {
        // A type too long to be one still says that the object holds a file.
        let text = if raw.len() <= DATA_URL_HEADER_MAX {
            read(raw, token.escaped)
        } else {
            Cow::Borrowed("")
        };
        note_type(frame, key_name, text);
    }
    if raw.len() < MEDIA_MIN_CHARS {
        return;
    }
    let text = read(raw, token.escaped);
    let finding = |kind| Finding { token, kind };
    if data_url(&text).is_some() {
        found.push(finding(Kind::DataUrl));
    } else if let Some(base64) = base64_of(&text) {
        let sniffed = known_start(&base64);
        let plain = all_hex(&base64) || (base64.starts_with('/') && sniffed.is_none());
        let listed = stack.last().is_some_and(|f| {
            !f.object && f.under.as_deref().is_some_and(|u| FILE_LISTS.contains(&u))
        });
        let certain = sniffed.is_some_and(|s| s.1)
            || (FILE_KEYS.contains(&key_name) && base64.len() >= FILE_KEY_MIN_CHARS && !plain)
            || (listed && base64.len() >= NAMED_MIN_CHARS && !plain);
        let object = stack.iter_mut().rev().find(|f| f.object);
        match object {
            Some(frame) if certain || !(plain || named_type || TEXT_KEYS.contains(&key_name)) => {
                frame.candidates.push(Candidate {
                    token,
                    len: base64.len(),
                    starts_like_a_file: sniffed.is_some(),
                    certain,
                    key,
                });
            }
            None if certain => found.push(finding(Kind::Base64(None))),
            _ => {}
        }
    } else if reads_as_json(&text) || MARKS.iter().any(|mark| contains_mark(&text, mark)) {
        found.push(finding(Kind::Inner));
    } else if blob_like(&text) {
        found.push(finding(Kind::Base64(None)));
    }
}

// Where the string that starts at `from` ends, whether a quote ends it, and whether it has escapes.
fn string_end(bytes: &[u8], from: usize) -> (usize, bool, bool) {
    let mut at = from;
    let mut escaped = false;
    while let Some(found) = bytes
        .get(at..)
        .and_then(|rest| memchr::memchr2(b'"', b'\\', rest))
    {
        at += found;
        if bytes.get(at) == Some(&b'"') {
            return (at, true, escaped);
        }
        escaped = true;
        at += 2;
    }
    (bytes.len(), false, escaped)
}

pub(crate) struct TooDeep;

// Reads JSON's strings without parsing it, so a body a parser refuses (cut off, with a lone
// surrogate or a trailing comma) is searched like any other. Objects that start at one of
// `skip`, in order, are passed over. `outer` levels are open around the text.
fn find(
    text: &str,
    skip: impl Iterator<Item = Range<usize>>,
    outer: usize,
) -> Result<Vec<Finding>, TooDeep> {
    let bytes = text.as_bytes();
    let mut skip = skip.peekable();
    let mut stack: Vec<Frame<'_>> = Vec::new();
    let mut found = Vec::new();
    let mut i = 0;
    while let Some(&b) = bytes.get(i) {
        match b {
            b'{' | b'[' => {
                if stack.len() + outer >= DEPTH_MAX {
                    return Err(TooDeep);
                }
                let under = stack.last().and_then(Frame::current_key);
                let known = skip.next_if(|at| at.start == i);
                if let Some(at) = known
                    && stack.len() <= HISTORY_DEPTH
                    && !under
                        .as_deref()
                        .is_some_and(|key| MEDIA_KEYS.contains(&key))
                {
                    i = at.end;
                    continue;
                }
                stack.push(Frame::new(b == b'{', under));
                i += 1;
            }
            b'}' | b']' => {
                if let Some(frame) = stack.last_mut() {
                    close(frame, &mut found);
                }
                stack.truncate(stack.len().saturating_sub(1));
                i += 1;
            }
            b'"' => {
                let (inner_end, closed, escaped) = string_end(bytes, i + 1);
                let token = Token {
                    start: i,
                    inner_end,
                    end: if closed { inner_end + 1 } else { inner_end },
                    escaped,
                };
                let raw = text.get(i + 1..inner_end).unwrap_or_default();
                let next = bytes
                    .iter()
                    .skip(token.end)
                    .find(|b| !b.is_ascii_whitespace());
                match stack.last_mut().filter(|f| f.object) {
                    Some(frame) if next == Some(&b':') => {
                        frame.key = (raw.len() <= KEY_MAX_CHARS).then(|| read(raw, escaped));
                    }
                    _ => value(raw, token, &mut stack, &mut found),
                }
                i = token.end;
            }
            _ => i += 1,
        }
    }
    while let Some(mut frame) = stack.pop() {
        close(&mut frame, &mut found);
    }
    found.sort_by_key(|f| f.token.start);
    Ok(found)
}

// A quick look before the search, without its stack and its findings: most of what is logged
// holds nothing the search could find. It may say no only where the search finds nothing, so a
// change to what the search finds belongs here too. Each case names the part of the search it
// follows from; whatever none of them covers is for the search to decide. `skip` is as in `find`,
// and `depth` counts the strings around the text as in `nested`.
fn may_hold_media(text: &str, skip: impl Iterator<Item = Range<usize>>, depth: usize) -> bool {
    let bytes = text.as_bytes();
    let mut skip = skip.peekable();
    // A bit for each open level, the innermost lowest: whether it is an object, and whether it
    // surely stands under none of `MEDIA_KEYS` and `FILE_KEYS`.
    let (mut objects, mut plain) = (0u128, 0u128);
    let mut levels = 0;
    // The key right before a value. `find` gives a value without one the last key of its object;
    // here it has none, and the shortest limit counts.
    let mut key = None;
    let mut i = 0;
    while let Some(&b) = bytes.get(i) {
        let in_object = levels > 0 && objects & 1 == 1;
        match b {
            b'{' | b'[' => {
                // `find` counts up to `HISTORY_DEPTH` levels around the text.
                if levels >= DEPTH_MAX - HISTORY_DEPTH {
                    return true;
                }
                let under_plain = if in_object {
                    key.take()
                        .is_some_and(|key| !MEDIA_KEYS.contains(&key) && !FILE_KEYS.contains(&key))
                } else {
                    levels == 0 || plain & 1 == 1
                };
                if let Some(at) = skip.next_if(|at| at.start == i) {
                    if levels > HISTORY_DEPTH || !under_plain {
                        return true;
                    }
                    i = at.end;
                    continue;
                }
                objects = (objects << 1) | u128::from(b == b'{');
                plain = (plain << 1) | u128::from(under_plain);
                levels += 1;
                i += 1;
            }
            b'}' | b']' => {
                objects >>= 1;
                plain >>= 1;
                levels = levels.saturating_sub(1);
                key = None;
                i += 1;
            }
            b'"' => {
                let (end, closed, escaped) = string_end(bytes, i + 1);
                let raw = text.get(i + 1..end).unwrap_or_default();
                i = if closed { end + 1 } else { end };
                let next = bytes.iter().skip(i).find(|b| !b.is_ascii_whitespace());
                if in_object && next == Some(&b':') {
                    key = (!escaped).then_some(raw);
                    continue;
                }
                let key = key.take();
                // An item of a list is under the list's key, and only under one of `FILE_KEYS` is
                // anything shorter than `NAMED_MIN_CHARS` a file.
                let least = || {
                    if in_object {
                        key.map_or(FILE_KEY_MIN_CHARS, least_chars)
                    } else if levels == 0 || plain & 1 == 1 {
                        NAMED_MIN_CHARS
                    } else {
                        FILE_KEY_MIN_CHARS
                    }
                };
                if string_may_be_media(raw, escaped, least, depth) {
                    return true;
                }
            }
            b':' => i += 1,
            _ => {
                if !b.is_ascii_whitespace() {
                    key = None;
                }
                i += 1;
            }
        }
    }
    false
}

fn string_may_be_media(
    raw: &str,
    escaped: bool,
    least_chars: impl FnOnce() -> usize,
    depth: usize,
) -> bool {
    // `value` reads nothing shorter.
    if raw.len() < MEDIA_MIN_CHARS {
        return false;
    }
    // The cases below read the string as it is written, and `value` what it stands for.
    if escaped && !escapes_hide_no_mark(raw) {
        return true;
    }
    // `data_url`, and the spans `nested` looks for in text of any kind.
    if MARKS.iter().any(|mark| contains_mark(raw, mark)) {
        return true;
    }
    // `nested` reads JSON inside a string as the search reads the whole, a few strings deep, and
    // `swapped` asks `blob_like` when that finds nothing.
    if raw.trim_start().starts_with(['{', '[', '\\']) {
        let text = read(raw, escaped);
        if reads_as_json(&text) {
            return depth >= NESTED_MAX
                || blob_like(&text)
                || may_hold_media(&text, std::iter::empty(), depth + 1);
        }
    }
    if escaped {
        return !loose_for_base64(raw);
    }
    match base64_of(raw) {
        // `value` and `close`: it is a file by how it starts, or by how long it is under its key.
        Some(base64) => known_start(&base64).is_some() || base64.len() >= least_chars(),
        None => blob_like(raw),
    }
}

// Whether each escape is one JSON has and stands for no character of `MARKS`.
fn escapes_hide_no_mark(raw: &str) -> bool {
    let in_a_mark = |code| {
        char::from_u32(code)
            .map(|c| c.to_ascii_lowercase())
            .is_some_and(|c| MARKS.iter().any(|mark| mark.contains(c)))
    };
    let mut rest = raw;
    while let Some(at) = memchr::memchr(b'\\', rest.as_bytes()) {
        let after = rest.get(at + 1..).unwrap_or_default();
        let used = match after.as_bytes().first() {
            Some(b'n' | b't' | b'r' | b'b' | b'f' | b'"' | b'\\' | b'/') => 1,
            Some(b'u') if hex4(after.get(1..5)).is_some_and(|code| !in_a_mark(code)) => 5,
            _ => return false,
        };
        rest = after.get(used..).unwrap_or_default();
    }
    true
}

// More spaces, or more of what base64 doesn't have, than `base64_of` and `blob_like` let pass.
// Undoing escapes only makes a string shorter and takes away none of what is counted: every byte
// outside base64's alphabet but the backslash stands for itself.
fn loose_for_base64(raw: &str) -> bool {
    let most_spaces = raw.len() / 20;
    let most_other = if raw.len() < BLOB_MIN_CHARS {
        0
    } else {
        raw.len() / 33
    };
    let (mut spaces, mut other) = (0usize, 0usize);
    let (first, rest) = raw.as_bytes().split_at(raw.len().min(FIRST_BLOCK));
    std::iter::once(first)
        .chain(rest.chunks(BLOCK))
        .any(|block| {
            for &b in block {
                let class = class_of(b);
                spaces += usize::from(class == WRAPS_BASE64);
                other += usize::from(class == NOT_BASE64 && b != b'\\');
            }
            spaces > most_spaces || other > most_other
        })
}

// What is read as JSON inside a string: an object, a list, or nothing but one more string. Searched
// as it is written, that string's quotes and escapes would hide a file or end it early.
fn reads_as_json(text: &str) -> bool {
    let text = text.trim_start();
    text.starts_with(['{', '['])
        || text.strip_prefix('"').is_some_and(|rest| {
            let (end, closed, _) = string_end(rest.as_bytes(), 0);
            let after = rest.get(end + usize::from(closed)..).unwrap_or_default();
            after.trim_start().is_empty()
        })
}

fn nested(text: &str, keep: &mut Keep, depth: usize) -> Option<String> {
    let json = reads_as_json(text);
    if json && depth < NESTED_MAX {
        return strip(text, keep, depth + 1).or_else(|| swap_spans(text, keep));
    }
    let spans = swap_spans(text, keep);
    if !json {
        return spans;
    }
    swap_runs(spans.as_deref().unwrap_or(text), keep).or(spans)
}

/// A body without the media the log leaves out.
pub(crate) struct Swapped {
    pub(crate) text: String,
    /// Where each string left out was, and how long what the log has in its place is.
    pub(crate) at: Vec<(Range<usize>, usize)>,
}

fn strip(text: &str, keep: &mut Keep, depth: usize) -> Option<String> {
    let Ok(found) = find(text, std::iter::empty(), 0) else {
        let bytes = text.len() as u64;
        return keep
            .left_out(bytes)
            .map(|reason| placeholder("application/json", bytes, None, reason));
    };
    swapped(text, found, keep, depth).map(|swapped| swapped.text)
}

/// [`without_media`] of `text`, which holds nothing of the kind in the objects at `skip`.
/// Nothing is taken from `keep` when the text is nested too deep.
pub(crate) fn media(
    text: &str,
    keep: &mut Keep,
    skip: impl Iterator<Item = Range<usize>> + Clone,
) -> Result<Option<Swapped>, TooDeep> {
    if !may_hold_media(text, skip.clone(), 0) {
        return Ok(None);
    }
    let found = find(text, skip, 0)?;
    Ok(swapped(text, found, keep, 0))
}

/// Whether an object inside a request's history holds no media however much of it is kept:
/// searching a request finds the same in it as searching it alone, since what decides is in the
/// object itself, unless it is nested deeper or under a key that holds media.
pub(crate) fn holds_no_media(object: &str) -> bool {
    !may_hold_media(object, std::iter::empty(), 0)
        || find(object, std::iter::empty(), HISTORY_DEPTH)
            .is_ok_and(|found| swapped(object, found, &mut Keep::nothing(), 0).is_none())
}

fn swapped(text: &str, found: Vec<Finding>, keep: &mut Keep, depth: usize) -> Option<Swapped> {
    let mut out = String::new();
    let mut swaps = Vec::new();
    let mut copied = 0;
    for Finding { token, kind } in found {
        let Some(raw) = text.get(token.start + 1..token.inner_end) else {
            continue;
        };
        let content = unescaped(raw);
        let with = match kind {
            Kind::DataUrl => data_url(&content).and_then(|url| {
                if url.base64 {
                    let reason = keep.left_out(decoded_len(&url.payload))?;
                    Some(of_base64(Some(url.media_type), &url.payload, reason))
                } else {
                    let bytes = url.payload.len() as u64;
                    let reason = keep.left_out(bytes)?;
                    let media_type = stated(Some(url.media_type)).unwrap_or(UNKNOWN_TYPE);
                    Some(placeholder(media_type, bytes, None, reason))
                }
            }),
            Kind::Base64(media_type) => {
                let base64 = base64_of(&content).unwrap_or(Cow::Borrowed(&content));
                keep.left_out(decoded_len(&base64))
                    .map(|reason| of_base64(media_type.as_deref(), &base64, reason))
            }
            Kind::Inner => match nested(&content, keep, depth) {
                Some(inner) => serde_json::to_string(&inner).ok(),
                None if blob_like(&content) => keep
                    .left_out(decoded_len(&content))
                    .map(|reason| of_base64(None, &content, reason)),
                None => None,
            },
        };
        if let Some(with) = with {
            out.push_str(text.get(copied..token.start).unwrap_or_default());
            out.push_str(&with);
            copied = token.end;
            swaps.push((token.start..token.end, with.len()));
        }
    }
    (!swaps.is_empty()).then(|| {
        out.push_str(text.get(copied..).unwrap_or_default());
        Swapped {
            text: out,
            at: swaps,
        }
    })
}

/// JSON as the log keeps it: each image, audio clip, video and file that isn't kept replaced
/// by its media type and size, with everything else byte for byte as it was. `None` when
/// nothing is left out.
///
/// Media is found by its shape, never by a format's field names alone, and without parsing:
/// a `data:` URL, alone in a string or inside longer text; base64 next to the media type or
/// audio format it is in, or under a key that holds a file's bytes; base64 that starts like a
/// known file; and any of these inside JSON that is itself a string, such as a tool call's
/// arguments.
pub fn without_media(text: &str, keep: &mut Keep) -> Option<String> {
    may_hold_media(text, std::iter::empty(), 0)
        .then(|| strip(text, keep, 0))
        .flatten()
}

fn whole_file(media_type: Option<&'static str>, bytes: &[u8], keep: &mut Keep) -> String {
    match keep.left_out(bytes.len() as u64) {
        Some(reason) => of_bytes(media_type, bytes, reason),
        None => serde_json::Value::String(format!(
            "data:{};base64,{}",
            media_type
                .or(sniff(bytes).map(|s| s.0))
                .unwrap_or(UNKNOWN_TYPE),
            STANDARD_PADDED.encode(bytes)
        ))
        .to_string(),
    }
}

/// A request body as the log keeps it. A body that isn't JSON, such as an upload that could
/// not be read, is one file: kept as a `data:` URL, or logged as its type and size alone,
/// never as its text.
pub fn body(bytes: &[u8], keep: &mut Keep) -> String {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return whole_file(None, bytes, keep);
    };
    let start = text.trim_start();
    if start.is_empty() || start.starts_with(['{', '[', '"']) {
        without_media(text, keep).unwrap_or_else(|| text.to_owned())
    } else if start.starts_with("--") {
        whole_file(Some("multipart/form-data"), bytes, keep)
    } else {
        let sniffed = sniff(bytes).map(|s| s.0);
        whole_file(sniffed.or(Some("text/plain")), bytes, keep)
    }
}

/// [`body`] of a body the log may share: JSON kept whole is the same bytes, not a copy.
pub fn shared_body(bytes: Bytes, keep: &mut Keep) -> Bytes {
    let Ok(text) = std::str::from_utf8(&bytes) else {
        return Bytes::from(body(&bytes, keep));
    };
    let start = text.trim_start();
    if !(start.is_empty() || start.starts_with(['{', '[', '"'])) {
        return Bytes::from(body(&bytes, keep));
    }
    match without_media(text, keep) {
        Some(stripped) => Bytes::from(stripped),
        None => bytes,
    }
}

/// Text the log already keeps, as a `String`, without a copy when nothing else holds it.
pub fn into_text(bytes: Bytes) -> String {
    String::from_utf8(Vec::from(bytes))
        .unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}

/// The media of a decoded request or reply, taken out before it is written as JSON so the
/// bytes are never encoded only to be dropped.
#[derive(Debug)]
pub struct LeftOut {
    // Each file taken out leaves a mark where it stood. The marks carry a random part, so
    // nothing an app sends can be one.
    nonce: uuid::Uuid,
    marks: HashMap<String, String>,
}

impl Default for LeftOut {
    fn default() -> Self {
        LeftOut {
            nonce: uuid::Uuid::now_v7(),
            marks: HashMap::new(),
        }
    }
}

impl LeftOut {
    /// Leaves `source` as it is when the request's allowance still holds it, and takes it
    /// out otherwise.
    pub fn fit(&mut self, source: &mut Source, keep: &mut Keep) {
        let Source::Base64(media) = source else {
            return;
        };
        if let Some(reason) = keep.left_out(media.data.len() as u64) {
            let bytes = media.data.len() as u64;
            self.take(source, bytes, reason);
        }
    }

    /// Takes `source` out as a file of `bytes` in all, of which `source` holds at least the
    /// start: its type and, for an image, its dimensions are read from that.
    pub fn take(&mut self, source: &mut Source, bytes: u64, reason: &str) {
        let Source::Base64(media) = source else {
            return;
        };
        let media_type = stated(Some(&media.media_type))
            .or(sniff(&media.data).map(|s| s.0))
            .unwrap_or(UNKNOWN_TYPE);
        let mark = Bytes::from(format!("kaeso media {} {}", self.nonce, self.marks.len()));
        self.marks.insert(
            STANDARD_PADDED.encode(&mark),
            placeholder(media_type, bytes, dimensions(&media.data), reason),
        );
        *source = Source::bytes(media.media_type.clone(), mark);
    }

    pub fn write<T: serde::Serialize>(&self, value: &T) -> Result<String, serde_json::Error> {
        let text = serde_json::to_string(value)?;
        if self.marks.is_empty() {
            return Ok(text);
        }
        let bytes = text.as_bytes();
        let mut out = String::with_capacity(text.len());
        let mut copied = 0;
        let mut i = 0;
        while let Some(&b) = bytes.get(i) {
            if b != b'"' {
                i += 1;
                continue;
            }
            let mut end = i + 1;
            while let Some(&b) = bytes.get(end) {
                match b {
                    b'\\' => end += 2,
                    b'"' => break,
                    _ => end += 1,
                }
            }
            if let Some(new) = text.get(i + 1..end).and_then(|s| self.marks.get(s)) {
                out.push_str(text.get(copied..i).unwrap_or_default());
                out.push_str(new);
                copied = end + 1;
            }
            i = end + 1;
        }
        out.push_str(text.get(copied..).unwrap_or_default());
        Ok(out)
    }
}

#[cfg(test)]
mod tests;
