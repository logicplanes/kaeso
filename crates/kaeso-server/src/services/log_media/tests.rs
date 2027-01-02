use serde_json::{Value, json};

use super::*;

const PNG: [u8; 33] = [
    0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13, b'I', b'H', b'D', b'R', 0, 0, 3,
    0x20, 0, 0, 2, 0x58, 8, 6, 0, 0, 0, 0, 0, 0, 0,
];

fn b64(data: &[u8]) -> String {
    STANDARD_PADDED.encode(data)
}

fn off(text: &str) -> Option<String> {
    without_media(text, &mut Keep::nothing())
}

fn stripped(text: &str) -> Value {
    serde_json::from_str(&off(text).unwrap()).unwrap()
}

fn png_left_out() -> Value {
    json!({ "kaeso_media": {
        "media_type": "image/png", "bytes": 33, "width": 800, "height": 600, "reason": "not_kept"
    }})
}

// Bytes no signature knows, long enough to count as a file beside a media type.
fn noise(len: usize) -> String {
    b64(&(0..len)
        .map(|i| (i * 31 % 251) as u8 | 1)
        .collect::<Vec<_>>())
}

#[test]
fn every_way_an_app_sends_media_inline_is_left_out_with_its_type_and_size() {
    let png = b64(&PNG);
    let wav = b64(b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0");
    let pdf = b64(b"%PDF-1.7 a short document");
    let mp3 = b64(b"ID3\x04\0\0\0\0\0\0 a short sound");
    let chat = format!(
        r#"{{"messages":[{{"role":"user","content":[{{"type":"text","text":"What is this?"}},{{"type":"image_url","image_url":{{"url":"data:image/png;base64,{png}"}}}},{{"type":"input_audio","input_audio":{{"data":"{wav}","format":"wav"}}}},{{"type":"file","file":{{"filename":"a.pdf","file_data":"{pdf}"}}}}]}}]}}"#
    );
    let out = stripped(&chat);
    let parts = &out["messages"][0]["content"];
    assert_eq!(parts[0]["text"], "What is this?");
    assert_eq!(parts[1]["image_url"]["url"], png_left_out());
    assert_eq!(
        parts[2]["input_audio"]["data"]["kaeso_media"]["media_type"],
        "audio/wav"
    );
    assert_eq!(
        parts[3]["file"]["file_data"]["kaeso_media"],
        json!({ "media_type": "application/pdf", "bytes": 25, "reason": "not_kept" })
    );
    assert_eq!(parts[3]["file"]["filename"], "a.pdf");

    let anthropic = format!(
        r#"{{"messages":[{{"role":"user","content":[{{"type":"image","source":{{"data":"{png}","type":"base64","media_type":"image/png"}}}}]}}]}}"#
    );
    assert_eq!(
        stripped(&anthropic)["messages"][0]["content"][0]["source"]["data"],
        png_left_out()
    );

    let gemini = format!(
        r#"{{"contents":[{{"parts":[{{"inlineData":{{"mimeType":"application/pdf","data":"{pdf}"}}}},{{"inline_data":{{"mime_type":"audio/mpeg","data":"{mp3}"}}}}]}}]}}"#
    );
    let parts = &stripped(&gemini)["contents"][0]["parts"];
    assert_eq!(
        parts[0]["inlineData"]["data"]["kaeso_media"]["media_type"],
        "application/pdf"
    );
    assert_eq!(parts[1]["inline_data"]["data"]["kaeso_media"]["bytes"], 24);

    let reply = format!(
        r#"{{"id":"r","blocks":[{{"image":{{"source":{{"base64":{{"media_type":"image/png","data":"{png}"}}}}}}}}]}}"#
    );
    assert_eq!(
        stripped(&reply)["blocks"][0]["image"]["source"]["base64"]["data"],
        png_left_out()
    );
}

#[test]
fn a_body_no_parser_accepts_is_still_searched() {
    let png = b64(&PNG);
    let url = format!("data:image/png;base64,{png}");
    let deep = "[".repeat(300);
    for broken in [
        format!(r#"{{"messages":[{{"content":[{{"image_url":{{"url":"{url}"}}}}]"#),
        format!(r#"{{"a":"{url}",}}"#),
        format!(r#"{{"note":"\ud83d","a":"{url}"}}"#),
        format!(r#"{{"n":1e999,"a":"{url}"}}"#),
        format!(r#"{deep}{{"a":"{url}"}}"#),
        format!(r#"{{"a":"{url}"#),
        format!(r#"{{"a":"{url}"#).trim_end_matches('=').to_owned(),
    ] {
        assert!(serde_json::from_str::<Value>(&broken).is_err());
        let out = off(&broken).unwrap();
        assert!(!out.contains(&png[..20]), "{out}");
        assert!(out.contains(r#""reason":"not_kept""#), "{out}");
    }
    let cut = format!(
        r#"{{"model":"m","image":{{"media_type":"image/png","data":"{}"#,
        noise(120)
    );
    let out = off(&cut).unwrap();
    assert!(out.ends_with(r#""reason":"not_kept"}}"#), "{out}");
}

#[test]
fn media_inside_a_string_is_found() {
    let png = b64(&PNG);
    let arguments = serde_json::to_string(&json!({
        "path": "receipt.png",
        "upload": { "mimeType": "image/png", "data": png },
        "preview": format!("data:image/png;base64,{png}"),
    }))
    .unwrap();
    let output = serde_json::to_string(&json!([
        { "type": "image", "data": png, "mimeType": "image/png" }
    ]))
    .unwrap();
    let body = json!({
        "messages": [
            { "role": "assistant", "tool_calls": [{ "function": { "name": "save", "arguments": arguments } }] },
            { "role": "tool", "content": output },
            { "role": "user", "content": format!("Look: ![receipt](data:image/png;base64,{png}) and tell me.") },
        ],
        "input": [{ "type": "function_call_output", "output": format!("saved data:IMAGE/PNG;name=a.png;BASE64,{png}") }],
    })
    .to_string();
    let out = stripped(&body);
    let arguments: Value = serde_json::from_str(
        out["messages"][0]["tool_calls"][0]["function"]["arguments"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(arguments["path"], "receipt.png");
    assert_eq!(arguments["upload"]["data"], png_left_out());
    assert_eq!(arguments["preview"], png_left_out());
    let output: Value =
        serde_json::from_str(out["messages"][1]["content"].as_str().unwrap()).unwrap();
    assert_eq!(output[0]["data"], png_left_out());
    assert_eq!(
        out["messages"][2]["content"],
        "Look: ![receipt]([kaeso_media: image/png, 33 bytes, not_kept]) and tell me."
    );
    assert_eq!(
        out["input"][0]["output"],
        "saved [kaeso_media: IMAGE/PNG, 33 bytes, not_kept]"
    );
    assert!(!out.to_string().contains(&png[..20]));
}

// Writers of JSON differ in what they escape, and a string written twice has those escapes in it.
#[test]
fn media_in_a_string_written_twice_is_found() {
    let file = [&PNG[..], &[0xff; 300], &[0xfb_u8, 0xef, 0xbe].repeat(100)].concat();
    let png = b64(&file);
    assert!(png.contains('/') && png.contains('+'));
    let url = format!("data:image/png;base64,{png}");
    let mut left = png_left_out();
    left["kaeso_media"]["bytes"] = file.len().into();
    let logged = |twice: &str| -> Value {
        let out = stripped(&json!({ "output": twice }).to_string());
        serde_json::from_str(out["output"].as_str().unwrap()).unwrap()
    };
    for (plain, written) in [
        ("/", "/"),
        ("/", "\\/"),
        ("+", "\\u002B"),
        ("d", "\\u0064"),
        ("6", "\\u0036"),
        (";", "\\u003b"),
        (",", "\\u002c"),
    ] {
        let url = url.replace(plain, written);
        assert_eq!(logged(&format!(r#""{url}""#)), left, "{written}");
        assert_eq!(
            logged(&format!(r#""See {url} and tell me.""#)),
            format!(
                "See [kaeso_media: image/png, {} bytes, not_kept] and tell me.",
                file.len()
            ),
            "{written}"
        );
    }
    let lines = format!("data:image/png;base64,{}", wrapped(&png, 76, "\n"));
    assert_eq!(logged(&json!(lines).to_string()), left);
    assert_eq!(logged(&json!(png).to_string()), left);
    let object = json!({ "name": "a.png", "b64_json": png }).to_string();
    let object: Value =
        serde_json::from_str(logged(&json!(object).to_string()).as_str().unwrap()).unwrap();
    assert_eq!(object, json!({ "name": "a.png", "b64_json": left }));

    for text in [
        r#""He said hi and left.""#,
        r#""He said \"hi\" and left.\n""#,
        r#""C:\\Users\\a \/ caf\u00e9""#,
        r#""one\n", "two" and a little more"#,
    ] {
        assert_eq!(off(&json!({ "output": text }).to_string()), None, "{text}");
    }
}

#[test]
fn a_data_url_is_read_as_the_codecs_read_it() {
    let png = b64(&PNG);
    let long = format!("data:image/png;name={};base64,{png}", "n".repeat(600));
    for url in [
        format!("DATA:image/png;base64,{png}"),
        format!("Data:image/png;BASE64,{png}"),
        format!("  \n data:image/png;base64,{png}"),
        long,
        format!("data:image/png;base64,{}", png.replace('/', "\\/")),
    ] {
        let text = format!(r#"{{"url":"{}"}}"#, url.replace('\n', "\\n"));
        assert_eq!(stripped(&text)["url"], png_left_out(), "{url}");
    }
    let svg = "data:image/svg+xml,%3Csvg%20xmlns%3D%22http%3A%2F%2Fwww.w3.org%2F2000%2Fsvg%22%3E%3C%2Fsvg%3E";
    assert_eq!(
        stripped(&format!(r#"{{"url":"{svg}"}}"#))["url"]["kaeso_media"],
        json!({ "media_type": "image/svg+xml", "bytes": svg.len() - "data:image/svg+xml,".len(), "reason": "not_kept" })
    );
    assert_eq!(off(r#"{"url":"data:,hi"}"#), None);
}

#[test]
fn a_file_is_known_by_the_type_beside_it_whatever_its_key_or_by_how_it_starts() {
    let unknown = noise(60);
    let resource = format!(
        r#"{{"content":[{{"type":"resource","resource":{{"uri":"file:///a.bin","mimeType":"application/x-thing","blob":"{unknown}"}}}}]}}"#
    );
    assert_eq!(
        stripped(&resource)["content"][0]["resource"]["blob"]["kaeso_media"],
        json!({ "media_type": "application/x-thing", "bytes": 60, "reason": "not_kept" })
    );
    for key in ["b64_json", "bytes", "blob", "file_data", "data_base64"] {
        let text = format!(r#"{{"{key}":"{unknown}"}}"#);
        assert_eq!(stripped(&text)[key]["kaeso_media"]["bytes"], 60, "{key}");
    }
    let asset = format!(
        r#"{{"assets":{{"<photo>":{{"type":"image","format":"png","data_base64":"{unknown}"}}}}}}"#
    );
    assert_eq!(
        stripped(&asset)["assets"]["<photo>"]["data_base64"]["kaeso_media"]["bytes"],
        60
    );
    let odd = format!(
        r#"{{"payload":"{}","content_type":"audio/pcm"}}"#,
        noise(900)
    );
    assert_eq!(
        stripped(&odd)["payload"]["kaeso_media"]["media_type"],
        "audio/pcm"
    );
    let pcm = format!(r#"{{"mediaType":"audio/pcm","data":"{}"}}"#, noise(120));
    assert_eq!(stripped(&pcm)["data"]["kaeso_media"]["bytes"], 120);

    for (start, media_type) in [
        (&b"II*\0 a scan"[..], "image/tiff"),
        (b"PK\x03\x04 a document", "application/zip"),
        (
            b"<svg xmlns='http://www.w3.org/2000/svg'/>",
            "image/svg+xml",
        ),
        (b"  <!DOCTYPE html><p>hi", "text/html"),
        (b"GIF89a\x02\x00\x03\x00 short", "image/gif"),
        (b"RIFF\0\0\0\0AVI LIST", "video/x-msvideo"),
    ] {
        let text = format!(r#"{{"result":"{}"}}"#, b64(start));
        assert_eq!(
            stripped(&text)["result"]["kaeso_media"]["media_type"],
            media_type,
            "known by its first bytes, however short"
        );
    }
    for (start, media_type) in [
        (&b"\xff\xfa\x90\0 a sound"[..], "audio/mpeg"),
        (b"\xff\xe3\x18\0 a sound", "audio/mpeg"),
        (b"\xff\xf1\x50\x80 a sound", "audio/aac"),
        (b"BM a small bitmap", "image/bmp"),
    ] {
        assert_eq!(sniff(start), Some((media_type, false)));
        let typed = format!(
            r#"{{"media_type":"{media_type}","value":"{}"}}"#,
            b64(start)
        );
        assert_eq!(
            stripped(&typed)["value"]["kaeso_media"]["media_type"],
            media_type
        );
        assert_eq!(off(&format!(r#"{{"value":"{}"}}"#, b64(start))), None);
    }
}

#[test]
fn media_without_a_stated_type_is_known_by_how_its_file_starts() {
    let mut jpeg = vec![
        0xff, 0xd8, 0xff, 0xe0, 0, 4, 0, 0, 0xff, 0xc0, 0, 17, 8, 1, 0x40, 2, 0x80,
    ];
    jpeg.resize(400, 0);
    let text = format!(r#"{{"blob":"{}"}}"#, b64(&jpeg));
    assert_eq!(
        stripped(&text)["blob"],
        json!({ "kaeso_media": {
            "media_type": "image/jpeg", "bytes": 400, "width": 640, "height": 320, "reason": "not_kept"
        }})
    );
    for (start, media_type) in [
        (&b"GIF89a\x02\x00\x03\x00"[..], "image/gif"),
        (
            b"RIFF\0\0\0\0WEBPVP8X\0\0\0\0\0\0\0\0\x0f\0\0\x07\0\0",
            "image/webp",
        ),
        (b"RIFF\0\0\0\0WAVEfmt ", "audio/wav"),
        (b"%PDF-1.7", "application/pdf"),
        (b"ID3\x04", "audio/mpeg"),
        (b"OggS", "audio/ogg"),
        (b"fLaC", "audio/flac"),
        (b"\0\0\0\x18ftypmp42", "video/mp4"),
        (b"\0\0\0\x18ftypM4A ", "audio/mp4"),
        (b"\x1a\x45\xdf\xa3", "video/webm"),
    ] {
        assert_eq!(sniff(start), Some((media_type, true)));
    }
    assert_eq!(dimensions(b"GIF89a\x02\x00\x03\x00"), Some((2, 3)));
    assert_eq!(
        dimensions(b"RIFF\0\0\0\0WEBPVP8X\0\0\0\0\0\0\0\0\x0f\0\0\x07\0\0"),
        Some((16, 8))
    );
}

#[test]
fn images_sent_as_base64_without_a_data_url_are_left_out() {
    let unknown = noise(60);
    let object = format!(
        r#"{{"model":"clef","images":[{{"content_type":"image/webp","base64":"{unknown}"}}]}}"#
    );
    assert_eq!(
        stripped(&object)["images"][0]["base64"]["kaeso_media"],
        json!({ "media_type": "image/webp", "bytes": 60, "reason": "not_kept" })
    );
    let long = noise(120);
    let bare = format!(r#"{{"model":"clef","images":["{long}","{long}"]}}"#);
    let out = stripped(&bare);
    for i in 0..2 {
        assert_eq!(out["images"][i]["kaeso_media"]["bytes"], 120, "{i}");
    }
    let photo = format!(r#"{{"images":["{}"]}}"#, b64(&PNG));
    assert_eq!(stripped(&photo)["images"][0], png_left_out());
    for kept in [
        r#"{"images":["front-door-camera-2026-11-13","https://example.com/cat.png"]}"#,
        r#"{"images":["file-0123456789abcdefghijklmnopqrstuvwxyz0123"]}"#,
        r#"{"images":[{"content_type":"image/png","base64":"short"}]}"#,
        r#"{"base64":"0123456789abcdef0123456789abcdef0123456789abcdef"}"#,
    ] {
        assert_eq!(off(kept), None, "{kept}");
    }
}

#[test]
fn text_that_only_looks_like_media_stays() {
    let signature = "c2lnbmF0dXJl".repeat(40);
    let sound_like = b64(b"\xff\xfb\x90\0 an encrypted thought, not a sound, of some length here");
    let kept = [
        r#"{"messages":[{"role":"user","content":"data: the plan, base64 or not"}]}"#.to_owned(),
        format!(r#"{{"content":[{{"type":"thinking","thinking":"hm","signature":"{signature}"}}]}}"#),
        format!(r#"{{"reasoning":{{"opaque":[{{"kind":"anthropic_redacted_thinking","data":"{sound_like}"}}]}}}}"#),
        format!(r#"{{"type":"reasoning","encrypted_content":"{sound_like}","media_type":"x/y"}}"#),
        r#"{"source":{"type":"text","media_type":"text/plain","data":"SGVsbG8gd29ybGQgYWdhaW4="}}"#.to_owned(),
        r#"{"blocks":[{"document":{"source":{"text":{"media_type":"text/plain","data":"SGVsbG8gd29ybGQgYWdhaW4="}}}}]}"#.to_owned(),
        r#"{"image_url":{"url":"https://example.com/base64/cat.png"}}"#.to_owned(),
        r#"{"response_format":{"type":"json_schema","format":"wav","name":"configuration_name_1"}}"#.to_owned(),
        r#"{"media_type":"image/png","name":"a_reasonably_long_file_name","id":"msg_0123456789abcdefghijklmnopqrstuvwxyz0123456789abcdefghijklmnopqrstuvwxyz"}"#.to_owned(),
        r#"{"arguments":"{\"city\":\"Paris\",\"note\":\"plain words\"}"}"#.to_owned(),
        format!(r#"{{"mimeType":"inode/directory","location":"/{}"}}"#, "projects/".repeat(9)),
        format!(r#"{{"content_type":"application/json","sha256":"{}"}}"#, "0123456789abcdef".repeat(4)),
        format!(r#"{{"content_type":"application/json","digest":"{}"}}"#, "0123456789abcdef".repeat(80)),
        r#"{"mimeType":"application/json","result":"completed_successfully"}"#.to_owned(),
        r#"{"image":"library/postgres-alpine","mimeType":"application/vnd.oci.image"}"#.to_owned(),
        format!(r#"{{"resource":{{"uri":"file:///a.txt","mimeType":"text/plain","text":"{}"}}}}"#, "token".repeat(300)),
        format!(r#"{{"mimeType":"text/plain","name":"{}","path":"{}"}}"#, "n".repeat(1100), "p".repeat(1100)),
        format!(r#"{{"content":"{}"}}"#, "please summarise the following report for the team ".repeat(100)),
        r#"{"data":"configuration_name_1","media_type":"application/json"}"#.to_owned(),
    ];
    for text in kept {
        assert_eq!(off(&text), None, "{text}");
    }
}

#[test]
fn only_the_media_itself_is_swapped_and_the_rest_stays_byte_for_byte() {
    let png = b64(&PNG);
    let text = format!(
        r#"{{"z":1.50,"a":"café \"x\"","big":12345678901234567890123,"{png}":"a key that reads like the file","same":"{png}x","url":"data:image\/png;base64,{}"}}"#,
        png.replace('/', "\\/")
    );
    let out = off(&text).unwrap();
    assert_eq!(
        out,
        format!(
            r#"{{"z":1.50,"a":"café \"x\"","big":12345678901234567890123,"{png}":"a key that reads like the file","same":"{png}x","url":{}}}"#,
            png_left_out()
        )
    );
}

#[test]
fn a_body_that_is_not_json_is_logged_as_its_type_and_size_never_as_its_text() {
    let mut upload = PNG.to_vec();
    upload.extend([0xff, 0xfe]);
    let logged: Value = serde_json::from_str(&body(&upload, &mut Keep::nothing())).unwrap();
    assert_eq!(logged["kaeso_media"]["media_type"], "image/png");
    assert_eq!(logged["kaeso_media"]["bytes"], 35);

    let form = b"--kb\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.svg\"\r\n\r\n<svg/>\r\n--kb--\r\n";
    let logged: Value = serde_json::from_str(&body(form, &mut Keep::nothing())).unwrap();
    assert_eq!(
        logged["kaeso_media"],
        json!({ "media_type": "multipart/form-data", "bytes": form.len(), "reason": "not_kept" })
    );
    let logged: Value = serde_json::from_str(&body(b"prompt=hello", &mut Keep::nothing())).unwrap();
    assert_eq!(logged["kaeso_media"]["media_type"], "text/plain");
    assert_eq!(body(b" {\"a\":1}", &mut Keep::nothing()), " {\"a\":1}");
    assert_eq!(body(b"", &mut Keep::nothing()), "");
}

#[test]
fn decoded_media_is_left_out_before_it_is_written() {
    let mut image = Source::bytes("image/png", PNG.to_vec());
    let mut link = Source::Url("https://example.com/a.png".into());
    let mut left_out = LeftOut::default();
    let mut keep = Keep::nothing();
    left_out.fit(&mut image, &mut keep);
    left_out.fit(&mut link, &mut keep);
    let written: Value =
        serde_json::from_str(&left_out.write(&vec![image, link]).unwrap()).unwrap();
    assert_eq!(written[0]["base64"]["data"], png_left_out());
    assert_eq!(written[1]["url"], "https://example.com/a.png");
    assert_eq!(LeftOut::default().write(&"plain").unwrap(), "\"plain\"");
}

fn within(limit: std::time::Duration, work: impl FnOnce() -> Option<String>) -> Option<String> {
    let started = std::time::Instant::now();
    let out = work();
    assert!(started.elapsed() < limit, "took {:?}", started.elapsed());
    out
}

#[test]
fn nesting_no_format_has_is_logged_as_one_file_at_once() {
    let limit = std::time::Duration::from_secs(5);
    let strings = "\"AAAAAAAAAAAAAAAA\",".repeat((1 << 20) / 38);
    let nested = format!("{}{strings}", "[".repeat(1 << 19));
    let brackets = "[".repeat(8 << 20);
    let keyed = format!(r#"{{"{}":{}"#, "k".repeat(200), "[".repeat(8 << 20));
    let objects = r#"{"a":"#.repeat(1 << 20);
    for body in [nested, brackets, keyed, objects] {
        let out = within(limit, || off(&body)).unwrap();
        let out: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(
            out["kaeso_media"],
            json!({ "media_type": "application/json", "bytes": body.len(), "reason": "not_kept" })
        );
    }
    let wide = format!(r#"{{"data":[{}"x"]}}"#, strings.repeat(8));
    assert_eq!(
        within(limit, || off(&wide)),
        None,
        "many strings in one array are read once"
    );
    let at_the_limit = format!("{}{}", "[".repeat(128), "]".repeat(128));
    assert_eq!(off(&at_the_limit), None);
}

#[test]
fn a_flood_of_schemes_is_read_once() {
    let flood = serde_json::to_string(&"data:".repeat(400_000)).unwrap();
    assert_eq!(
        within(std::time::Duration::from_secs(5), || off(&flood)),
        None
    );
    let headers = serde_json::to_string(&"data:image/png;".repeat(150_000)).unwrap();
    assert_eq!(
        within(std::time::Duration::from_secs(5), || off(&headers)),
        None
    );
}

fn wrapped(text: &str, every: usize, with: &str) -> String {
    text.as_bytes()
        .chunks(every)
        .map(|line| std::str::from_utf8(line).unwrap())
        .collect::<Vec<_>>()
        .join(with)
}

#[test]
fn base64_that_is_wrapped_or_not_quite_valid_is_still_a_file() {
    let mut file = PNG.to_vec();
    file.resize(600, 5);
    let clean = b64(&file);
    for (name, text) in [
        ("lines of 76", wrapped(&clean, 76, "\n")),
        (
            "lines of 60 with carriage returns",
            wrapped(&clean, 60, "\r\n"),
        ),
        (
            "a stray space",
            format!("{} {}", &clean[..300], &clean[300..]),
        ),
        ("one character too many", format!("{clean}A")),
    ] {
        let typed =
            json!({ "source": { "type": "base64", "media_type": "image/png", "data": text } })
                .to_string();
        let media = &stripped(&typed)["source"]["data"]["kaeso_media"];
        assert_eq!(media["media_type"], "image/png", "{name}");
        assert_eq!(media["width"], 800, "{name}");
        assert!(
            media["bytes"].as_u64().unwrap().abs_diff(600) <= 1,
            "{name}"
        );
        let keyed = json!({ "data": [{ "b64_json": text }] }).to_string();
        assert!(
            stripped(&keyed)["data"][0]["b64_json"]["kaeso_media"].is_object(),
            "{name}"
        );
        let url = json!({ "url": format!("data:image/png;base64,{text}") }).to_string();
        assert_eq!(
            stripped(&url)["url"]["kaeso_media"]["media_type"],
            "image/png",
            "{name}"
        );
        let inside =
            json!({ "content": format!("See data:image/png;base64,{text}\nand tell me.") })
                .to_string();
        let out = off(&inside).unwrap();
        assert!(
            !out.contains(&clean[80..120]) && !out.contains(&clean[700..740]),
            "{name}: {out}"
        );
    }
    let noisy = noise(6000).replace('A', "!");
    assert!(noisy.contains('!') && base64_of(&noisy).is_none());
    assert_eq!(
        stripped(&json!({ "anything": noisy }).to_string())["anything"]["kaeso_media"]["media_type"],
        "application/octet-stream",
        "long text that is nearly all base64 alphabet is a file"
    );
}

#[test]
fn a_file_inside_a_text_block_is_found_by_how_it_starts() {
    let png = b64(&PNG);
    let result = format!(
        r#"{{"type":"tool_result","content":[{{"type":"text","text":"{png}"}},{{"type":"text","text":"SGVsbG8gd29ybGQgYWdhaW4="}}]}}"#
    );
    let out = stripped(&result);
    assert_eq!(out["content"][0]["text"], png_left_out());
    assert_eq!(out["content"][1]["text"], "SGVsbG8gd29ybGQgYWdhaW4=");
}

#[test]
fn audio_is_found_where_nothing_states_a_type_the_search_knows() {
    let sound = noise(1200);
    let short = noise(150);
    for (text, at, media_type) in [
        (
            format!(r#"{{"input_audio":{{"data":"{short}","format":"aiff"}}}}"#),
            "/input_audio/data",
            "audio/aiff",
        ),
        (
            format!(r#"{{"audio":{{"id":"audio_abc","data":"{sound}"}}}}"#),
            "/audio/data",
            "application/octet-stream",
        ),
        (
            format!(r#"{{"input_audio":"{sound}"}}"#),
            "/input_audio",
            "application/octet-stream",
        ),
        (
            format!(r#"{{"type":"audio/pcm","data":"{short}"}}"#),
            "/data",
            "audio/pcm",
        ),
        (
            format!(
                r#"{{"media_type":"audio/{}","data":"{short}"}}"#,
                "x".repeat(200)
            ),
            "/data",
            "application/octet-stream",
        ),
    ] {
        let out = stripped(&text);
        assert_eq!(
            out.pointer(at).unwrap()["kaeso_media"]["media_type"],
            media_type,
            "{text:.80}"
        );
    }
}

#[test]
fn media_hidden_by_escapes_depth_or_quotes_is_found() {
    let png = b64(&PNG);
    let escaped = format!(r#"{{"url":"\u0064\u0061ta:image/png\u003bbase64\u002c{png}"}}"#);
    assert_eq!(stripped(&escaped)["url"], png_left_out());
    assert_eq!(
        unescaped(r"\u+041 \u-041"),
        r"u+041 u-041",
        "a signed number is no escape"
    );

    let mut deep = json!({ "media_type": "image/png", "data": noise(300) }).to_string();
    for _ in 0..7 {
        deep = json!({ "arguments": deep }).to_string();
    }
    let out = off(&deep).unwrap();
    assert!(!out.contains(&noise(300)[40..120]), "{out}");
    assert!(out.contains("kaeso_media"), "{out}");

    let svg = "data:image/svg+xml,%3Csvg%20xmlns%3D%22http%3A%2F%2Fwww.w3.org%2F2000%2Fsvg%22%3E%3C%2Fsvg%3E";
    let text = json!({ "content": format!("![a]({svg}) and ![b](data:image/png;name=\"a b.png\";base64,{png}) end") }).to_string();
    assert_eq!(
        stripped(&text)["content"],
        format!(
            "![a]([kaeso_media: image/svg+xml, {} bytes, not_kept]) and ![b]([kaeso_media: image/png, 33 bytes, not_kept]) end",
            svg.len() - "data:image/svg+xml,".len()
        )
        .as_str()
    );
}

#[test]
fn nothing_an_app_sends_can_pass_for_a_file_taken_out() {
    let mut image = Source::bytes("image/png", PNG.to_vec());
    let mut left_out = LeftOut::default();
    left_out.fit(&mut image, &mut Keep::nothing());
    let old_mark = b64(b"kaeso media left out 0");
    let prompt = format!("a quote \" then \"{old_mark}");
    let text = left_out
        .write(&json!({ "prompt": prompt, "old": old_mark, "image": image }))
        .unwrap();
    let written: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(written["prompt"], prompt.as_str());
    assert_eq!(written["old"], old_mark.as_str());
    assert_eq!(written["image"]["base64"]["data"], png_left_out());
    let mut again = Source::bytes("image/png", PNG.to_vec());
    let mut other = LeftOut::default();
    other.fit(&mut again, &mut Keep::nothing());
    assert_ne!(
        serde_json::to_string(&image).unwrap(),
        serde_json::to_string(&again).unwrap()
    );
}

#[test]
fn a_file_where_a_type_belongs_is_found_and_never_repeated_as_the_type() {
    let both = r#"{"media_type":"see data:audio/wav;base64,AAAAAAAAAAAAAAAA here","text":"data:image/png;base64,AAAAAAAAAAAAAAAA"}"#;
    let out = stripped(both);
    assert_eq!(
        out["media_type"],
        "see [kaeso_media: audio/wav, 12 bytes, not_kept] here"
    );
    assert_eq!(out["text"]["kaeso_media"]["media_type"], "image/png");

    let mut file = PNG.to_vec();
    file.resize(45, 0);
    let png = b64(&file);
    let out = off(&format!(r#"{{"media_type":"{png}","data":"{png}"}}"#)).unwrap();
    assert!(!out.contains(&png[..16]), "{out}");
    assert_eq!(
        serde_json::from_str::<Value>(&out).unwrap()["data"]["kaeso_media"]["media_type"],
        "image/png",
        "the type the bytes show, not the text that stood where a type belongs"
    );
}

#[test]
fn a_file_where_a_media_type_belongs_is_never_copied_into_its_placeholder() {
    let png = "iVBORw0KGgoAAAANSUhEUgAAAyAAAAJYCAYAAAAAAAAAK/AAAAAABAAAAAAAAAAAAAAAAAAAAAAAAAAA";
    let text = json!({ "media_type": png }).to_string();
    let out = off(&text).expect("the file is left out");
    assert_eq!(off(&out), None, "what is left holds no file: {out}");
    let out: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(out["media_type"]["kaeso_media"]["media_type"], "image/png");
    assert_eq!(stated(Some("iVBORw0KGgo/AAAA")), None);
    assert_eq!(stated(Some("Image/PNG; q=1")), Some("Image/PNG"));
    assert_eq!(
        stated(Some("application/vnd.api+json")),
        Some("application/vnd.api+json")
    );
}

mod property {
    use proptest::prelude::*;

    use super::*;

    fn media() -> impl Strategy<Value = String> {
        let bytes = prop::collection::vec(any::<u8>(), 12..200);
        prop_oneof![
            bytes.clone().prop_map(|b| b64(&b)),
            bytes
                .clone()
                .prop_map(|b| format!("data:image/png;base64,{}", b64(&b))),
            bytes.clone().prop_map(|mut b| {
                b.splice(0..0, PNG);
                b64(&b)
            }),
            bytes.prop_map(|b| format!("see data:audio/wav;base64,{} here", b64(&b))),
        ]
    }

    fn key() -> impl Strategy<Value = String> {
        prop_oneof![
            Just("data".to_owned()),
            Just("media_type".to_owned()),
            Just("mimeType".to_owned()),
            Just("type".to_owned()),
            Just("format".to_owned()),
            Just("text".to_owned()),
            Just("b64_json".to_owned()),
            Just("audio".to_owned()),
            "[a-z]{1,6}",
        ]
    }

    fn leaf() -> impl Strategy<Value = Value> {
        prop_oneof![
            Just(Value::Null),
            any::<bool>().prop_map(Value::from),
            any::<i64>().prop_map(Value::from),
            any::<String>().prop_map(Value::from),
            "[ -~]{0,40}".prop_map(Value::from),
            Just(Value::from("image/png")),
            Just(Value::from("text")),
            Just(Value::from("wav")),
            media().prop_map(Value::from),
        ]
    }

    fn document() -> impl Strategy<Value = Value> {
        leaf().prop_recursive(5, 48, 6, |inner| {
            prop_oneof![
                prop::collection::vec(inner.clone(), 0..6).prop_map(Value::Array),
                prop::collection::vec((key(), inner.clone()), 0..6)
                    .prop_map(|fields| Value::Object(fields.into_iter().collect())),
                inner.prop_map(|v| Value::from(v.to_string())),
            ]
        })
    }

    fn left_out(v: &Value) -> bool {
        v.as_object()
            .is_some_and(|o| o.len() == 1 && o.get("kaeso_media").is_some_and(Value::is_object))
    }

    // Whether a string could hold a file at all: only such a string may differ in the log.
    fn could_hold_media(text: &str) -> bool {
        let mut run = 0;
        text.bytes().any(|b| {
            run = if base64_byte(b) || b == b'=' {
                run + 1
            } else {
                0
            };
            run >= MEDIA_MIN_CHARS
        })
    }

    fn same_but_for_media(before: &Value, after: &Value) -> Result<(), TestCaseError> {
        match (before, after) {
            (Value::Array(a), Value::Array(b)) => {
                prop_assert_eq!(a.len(), b.len());
                a.iter()
                    .zip(b)
                    .try_for_each(|(a, b)| same_but_for_media(a, b))
            }
            (Value::Object(a), Value::Object(b)) => {
                prop_assert!(a.keys().eq(b.keys()));
                a.values()
                    .zip(b.values())
                    .try_for_each(|(a, b)| same_but_for_media(a, b))
            }
            (Value::String(a), after) if Some(a.as_str()) != after.as_str() => {
                prop_assert!(could_hold_media(a), "{a:?} became {after}");
                prop_assert!(left_out(after) || after.is_string(), "{a:?} became {after}");
                Ok(())
            }
            (a, b) => {
                prop_assert_eq!(a, b);
                Ok(())
            }
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(256))]

        #[test]
        fn valid_json_stays_valid_and_only_media_changes(doc in document(), pretty in any::<bool>()) {
            let text = if pretty {
                serde_json::to_string_pretty(&doc).unwrap()
            } else {
                doc.to_string()
            };
            match off(&text) {
                None => {}
                Some(out) => {
                    let after: Value = serde_json::from_str(&out)
                        .map_err(|e| TestCaseError::fail(format!("{e}: {out}")))?;
                    same_but_for_media(&doc, &after)?;
                    prop_assert_eq!(off(&out), None, "what is left holds no file: {}", out);
                }
            }
        }

        #[test]
        fn any_text_is_searched_without_failing(text in "\\PC{0,400}", cut in 0usize..400) {
            let _ = off(&text);
            let json = json!({ "media_type": "image/png", "data": text, "nested": [text] }).to_string();
            let end = json.char_indices().map(|(i, _)| i).nth(cut).unwrap_or(json.len());
            let _ = off(&json[..end]);
        }
    }
}

#[test]
fn kept_media_stays_as_sent_until_the_request_has_used_its_allowance() {
    let small = b64(&PNG);
    let mut big = PNG.to_vec();
    big.resize(6 << 20, 7);
    let big = b64(&big);
    let mut other = PNG.to_vec();
    other.resize((6 << 20) + 3, 9);
    let other = b64(&other);
    let request = format!(
        r#"{{"a":"data:image/png;base64,{big}","b":"data:image/png;base64,{other}","c":"data:image/png;base64,{small}"}}"#
    );
    let mut keep = Keep::media();
    let out: Value = serde_json::from_str(&without_media(&request, &mut keep).unwrap()).unwrap();
    assert_eq!(out["a"], format!("data:image/png;base64,{big}").as_str());
    assert_eq!(out["b"]["kaeso_media"]["reason"], "too_large");
    assert_eq!(out["b"]["kaeso_media"]["bytes"], (6 << 20) + 3);
    assert_eq!(out["c"], format!("data:image/png;base64,{small}").as_str());

    let reply = format!(r#"{{"image":"data:image/png;base64,{other}"}}"#);
    let out: Value = serde_json::from_str(&without_media(&reply, &mut keep).unwrap()).unwrap();
    assert_eq!(
        out["image"]["kaeso_media"]["reason"], "too_large",
        "the reply shares the request's allowance"
    );
    assert_eq!(
        without_media(
            &format!(r#"{{"c":"data:image/png;base64,{small}"}}"#),
            &mut Keep::media()
        ),
        None
    );
}

#[test]
fn a_body_no_parser_accepts_never_gets_past_the_allowance() {
    let mut big = PNG.to_vec();
    big.resize(11 << 20, 7);
    let cut = format!(r#"{{"a":"data:image/png;base64,{}","b":["#, b64(&big));
    let out = without_media(&cut, &mut Keep::media()).unwrap();
    assert!(
        out.len() < 200 && out.contains(r#""reason":"too_large""#),
        "{}",
        out.len()
    );
    let text = format!("see data:image/png;base64,{} here", b64(&big));
    let out = without_media(&serde_json::to_string(&text).unwrap(), &mut Keep::media()).unwrap();
    assert_eq!(
        out,
        r#""see [kaeso_media: image/png, 11534336 bytes, too_large] here""#
    );
}

#[test]
fn a_kept_body_that_is_not_json_is_one_file() {
    let mut upload = PNG.to_vec();
    upload.extend([0xff, 0xfe]);
    let kept: Value = serde_json::from_str(&body(&upload, &mut Keep::media())).unwrap();
    assert_eq!(
        kept,
        format!("data:image/png;base64,{}", b64(&upload)).as_str()
    );
    let kept: Value = serde_json::from_str(&body(b"prompt=hello", &mut Keep::media())).unwrap();
    assert_eq!(
        kept,
        format!("data:text/plain;base64,{}", b64(b"prompt=hello")).as_str()
    );
}

#[test]
fn an_upload_beyond_the_allowance_is_taken_out_before_it_is_encoded() {
    let mut first = Source::bytes("audio/wav", vec![1; 6 << 20]);
    let mut second = Source::bytes("audio/wav", vec![2; 6 << 20]);
    let mut third = Source::bytes("image/png", PNG.to_vec());
    let mut left_out = LeftOut::default();
    let mut keep = Keep::media();
    for source in [&mut first, &mut second, &mut third] {
        left_out.fit(source, &mut keep);
    }
    let text = left_out.write(&vec![first, second, third]).unwrap();
    let written: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        written[0]["base64"]["data"].as_str().unwrap().len(),
        8 << 20
    );
    assert_eq!(
        written[1]["base64"]["data"]["kaeso_media"],
        json!({ "media_type": "audio/wav", "bytes": 6 << 20, "reason": "too_large" })
    );
    assert_eq!(written[2]["base64"]["data"], b64(&PNG).as_str());
    assert_eq!(
        without_media(&text, &mut Keep::media()),
        None,
        "what was kept still fits"
    );
}

mod kept_property {
    use proptest::prelude::*;

    use super::*;

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(128))]

        #[test]
        fn what_fits_the_allowance_is_kept_as_it_was_sent(
            files in prop::collection::vec(prop::collection::vec(any::<u8>(), 12..300), 0..6),
            text in "[ -~]{0,60}",
        ) {
            let doc = json!({
                "text": text,
                "files": files.iter().map(|f| json!({ "media_type": "image/png", "data": b64(f) })).collect::<Vec<_>>(),
                "urls": files.iter().map(|f| format!("data:image/png;base64,{}", b64(f))).collect::<Vec<_>>(),
            });
            prop_assert_eq!(without_media(&doc.to_string(), &mut Keep::media()), None);
        }
    }
}

#[test]
fn nesting_no_format_has_is_kept_only_within_the_allowance() {
    let small = "[".repeat(200);
    assert_eq!(without_media(&small, &mut Keep::media()), None);
    let big = "[".repeat(11 << 20);
    let out: Value =
        serde_json::from_str(&without_media(&big, &mut Keep::media()).unwrap()).unwrap();
    assert_eq!(out["kaeso_media"]["reason"], "too_large");
    let mut file = PNG.to_vec();
    file.resize(11 << 20, 5);
    let wrapped_url =
        json!({ "url": format!("data:image/png;base64,{}", wrapped(&b64(&file), 76, "\n")) })
            .to_string();
    let out = without_media(&wrapped_url, &mut Keep::media()).unwrap();
    assert!(
        out.len() < 200 && out.contains("too_large"),
        "{}",
        out.len()
    );
}

#[test]
fn the_byte_table_reads_base64_as_testing_each_byte_does() {
    for b in 0..=u8::MAX {
        let expected = if wraps(b) {
            WRAPS_BASE64
        } else if base64_byte(b) || b == b'=' {
            IN_BASE64
        } else {
            NOT_BASE64
        };
        assert_eq!(BASE64_CLASSES[usize::from(b)], expected, "{b}");
    }
    let long = b64(&[7; 9000]);
    assert!(base64_of(&long).is_some());
    let mut broken = long.clone();
    broken.insert(5000, '!');
    assert!(base64_of(&broken).is_none());
}

#[test]
fn a_body_written_as_the_log_keeps_it_reads_the_same_when_it_is_written_again() {
    let mut file = PNG.to_vec();
    file.resize(300 << 10, 3);
    let request = json!({ "model": "m", "messages": [{ "role": "user", "content": [
        { "type": "text", "text": "Look" },
        { "type": "image_url", "image_url": { "url": format!("data:image/png;base64,{}", b64(&file)) } },
        { "type": "input_audio", "input_audio": { "format": "wav", "data": b64(&file) } },
        { "type": "text", "text": json!({ "nested": format!("data:image/png;base64,{}", b64(&PNG)) }).to_string() },
    ]}]})
    .to_string();
    for keep in [Keep::nothing(), Keep::media()] {
        let (mut first, mut again, mut direct) = (keep, keep, keep);
        let once = into_text(shared_body(Bytes::from(request.clone()), &mut first));
        let twice = into_text(shared_body(Bytes::from(once.clone()), &mut again));
        assert_eq!(once, twice, "{keep:?}");
        assert_eq!(first, again, "{keep:?}");
        assert_eq!(once, body(request.as_bytes(), &mut direct), "{keep:?}");
    }
    let text_only =
        Bytes::from(json!({ "messages": [{ "content": "x".repeat(300 << 10) }] }).to_string());
    let held = text_only.clone();
    let shared = shared_body(text_only, &mut Keep::nothing());
    assert_eq!(
        shared.as_ptr(),
        held.as_ptr(),
        "text the log keeps whole is shared"
    );
    let kept = Bytes::from(request);
    let at = kept.as_ptr();
    let logged = into_text(shared_body(kept, &mut Keep::media()));
    assert_eq!(logged.as_ptr(), at, "a body kept whole is not copied");
}

// What a request's history elements are under decides nothing about the media in them, so one
// searched alone is searched as in its request.
#[test]
fn no_member_that_holds_history_says_that_it_holds_media() {
    use kaeso_kpp::DialectId;
    for dialect in [
        DialectId::AnthropicMessages,
        DialectId::OpenAiChat,
        DialectId::OpenAiResponses,
        DialectId::Gemini,
    ] {
        for key in crate::services::log_parts::history_keys(dialect) {
            assert!(!MEDIA_KEYS.contains(key), "{key}");
            assert!(!FILE_LISTS.contains(key), "{key}");
            assert_ne!(*key, "text");
        }
    }
    let nested = |levels: usize| format!("{}1{}", "{\"a\":".repeat(levels), "}".repeat(levels));
    for levels in [DEPTH_MAX - 2, DEPTH_MAX - 1] {
        let request = format!("{{\"messages\":[{}]}}", nested(levels));
        let whole = without_media(&request, &mut Keep::nothing()).is_none();
        assert_eq!(holds_no_media(&nested(levels)), whole, "{levels} levels");
    }
}

mod scans {
    use proptest::prelude::*;

    use super::*;

    fn string_end_byte_by_byte(bytes: &[u8], from: usize) -> (usize, bool, bool) {
        let mut end = from;
        let mut escaped = false;
        let closed = loop {
            match bytes.get(end) {
                Some(b'\\') => {
                    escaped = true;
                    end += 2;
                }
                Some(b'"') => break true,
                Some(_) => end += 1,
                None => break false,
            }
        };
        (end.min(bytes.len()), closed, escaped)
    }

    fn blob_like_byte_by_byte(text: &str) -> bool {
        if text.len() < BLOB_MIN_CHARS {
            return false;
        }
        let (mut spaces, mut other) = (0usize, 0usize);
        for b in text.bytes() {
            if wraps(b) {
                spaces += 1;
            } else if !base64_byte(b) && b != b'=' {
                other += 1;
            }
        }
        spaces.saturating_mul(20) <= text.len() && other.saturating_mul(33) <= text.len()
    }

    fn base64_of_in_big_blocks(text: &str) -> Option<String> {
        let mut spaces = 0usize;
        for block in text.as_bytes().chunks(4096) {
            let mut seen = IN_BASE64;
            for &b in block {
                let class = class_of(b);
                seen |= class;
                spaces += usize::from(class & WRAPS_BASE64);
            }
            if seen & NOT_BASE64 != 0 {
                return None;
            }
        }
        if spaces.saturating_mul(20) > text.len() {
            return None;
        }
        let compact: String = text.chars().filter(|c| !c.is_ascii_whitespace()).collect();
        let body = compact.trim_end_matches('=');
        let whole = !body.contains('=')
            && compact.len() - body.len() <= 2
            && (body.len() % 4 != 1 || body.len() >= NAMED_MIN_CHARS);
        (whole && compact.len() >= MEDIA_MIN_CHARS).then_some(compact)
    }

    fn contains_mark_byte_by_byte(text: &str, mark: &str) -> bool {
        (0..text.len()).any(|from| {
            text.get(from..from + mark.len())
                .is_some_and(|found| found.eq_ignore_ascii_case(mark))
        })
    }

    // Quotes, backslashes and base64 letters often enough to meet each case, in texts long enough
    // to cross several blocks.
    fn scanned() -> impl Strategy<Value = String> {
        let piece = prop_oneof![
            4 => "[A-Za-z0-9+/]{1,90}",
            2 => Just(" ".to_owned()),
            1 => Just("\n".to_owned()),
            1 => Just("\\".to_owned()),
            1 => Just("\"".to_owned()),
            1 => Just("\\\"".to_owned()),
            1 => Just("=".to_owned()),
            1 => Just("é".to_owned()),
            1 => prop::sample::select(vec!["base64,", "BASE64,", "data:", "Data:", ",", ":", ".", "!"])
                .prop_map(str::to_owned),
        ];
        prop::collection::vec(piece, 0..400).prop_map(|pieces| pieces.concat())
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(512))]

        #[test]
        fn a_string_ends_where_reading_each_byte_ends_it(text in scanned(), from in 0usize..60) {
            let bytes = text.as_bytes();
            let from = from.min(bytes.len());
            let (end, closed, escaped) = string_end(bytes, from);
            prop_assert_eq!((end, closed, escaped), string_end_byte_by_byte(bytes, from));
            if let Some(raw) = text.get(from..end) {
                prop_assert_eq!(read(raw, escaped), unescaped(raw));
            }
        }

        #[test]
        fn blocks_decide_a_text_as_its_whole_count_does(text in scanned(), padding in 0usize..5000) {
            let long = format!("{}{text}", "QUJD".repeat(padding / 4));
            prop_assert_eq!(blob_like(&long), blob_like_byte_by_byte(&long));
            prop_assert_eq!(base64_of(&long).map(Cow::into_owned), base64_of_in_big_blocks(&long));
        }

        #[test]
        fn a_mark_is_found_wherever_it_is(text in scanned()) {
            for mark in ["base64,", "data:"] {
                prop_assert_eq!(contains_mark(&text, mark), contains_mark_byte_by_byte(&text, mark));
            }
        }
    }
}

const STARTS: [&[u8]; 24] = [
    &PNG,
    b"\xff\xd8\xff",
    b"GIF87a",
    b"GIF89a",
    b"RIFF\0\0\0\0WEBP",
    b"II*\0",
    b"MM\0*",
    b"%PDF-",
    b"PK\x03\x04",
    b"ID3",
    b"OggS",
    b"fLaC",
    b"\x1a\x45\xdf\xa3",
    b"\0\0\0\0ftypisom",
    b"<svg",
    b"<?xml",
    b"<!doctype html",
    b"<html",
    b"\xef\xbb\xbf<svg",
    b"\xff\xfb",
    b"\xff\xe3",
    b"\xff\xf1",
    b"\xff\xf9",
    b"BM",
];

#[test]
fn every_file_the_search_knows_by_its_start_is_expected_from_its_first_characters() {
    let expected = |data: &[u8]| {
        for text in [b64(data), b64(data).replace('+', "-").replace('/', "_")] {
            if sniff(&head(&text)).is_some() {
                assert!(may_start_like_a_file(&text), "{data:?} as {text}");
            }
        }
    };
    for start in STARTS {
        // Whatever comes before or after it, and white space of every kind before a page.
        for b in 0..=u8::MAX {
            expected(&[start, &[b; 24][..]].concat());
            expected(&[&[b][..], start, &[0; 24]].concat());
            expected(&[&[b; 4][..], b"ftypisom", &[b; 16]].concat());
        }
    }
    // Every two bytes before a page, white space among them, and at the start of what `ftyp` names.
    for (a, b) in (0..=u8::MAX).flat_map(|a| (0..=u8::MAX).map(move |b| (a, b))) {
        expected(&[&[a, b][..], b"<svg", &[0; 24]].concat());
        expected(&[&[a, b, b, a][..], b"ftypisom", &[0; 24]].concat());
    }
    for start in [&b" \n<svg"[..], b"\t\r<html", b"\x0c <?xml"] {
        let text = b64(&[start, &[0; 24]].concat());
        assert!(sniff(&head(&text)).is_some(), "{text}");
    }
}

#[test]
fn every_key_that_states_a_type_is_known_by_its_first_letter() {
    for key in TYPE_KEYS.iter().chain(&["format", "type", "kind"]) {
        assert!(names_a_type(key), "{key}");
    }
    for key in ["", "x", "text", "content", "data", "Type"] {
        assert!(!names_a_type(key), "{key}");
    }
}

#[test]
fn a_space_in_the_first_characters_of_base64_counts_like_any_other() {
    let png = b64(&PNG);
    let spaced = format!("{} {}", &png[..8], &png[8..]);
    assert_eq!(
        stripped(&json!({ "b64_json": spaced }).to_string()),
        json!({ "b64_json": png_left_out() })
    );
    // One space in twenty characters at the most.
    let word = "QwErTyUi";
    let two = format!("{word} {word}{word}{word} {word}");
    assert_eq!(two.len(), 42);
    assert!(base64_of(&two).is_some());
    let three = format!("{word} {word} {word}{word} {word}");
    assert!(base64_of(&three).is_none());
}

#[test]
fn a_file_in_an_object_closed_by_the_wrong_bracket_is_found() {
    let file = noise(120);
    for text in [
        format!(r#"{{"mimeType":"image/png","data":"{file}"],"x":1}}"#),
        format!(r#"]}}{{"mimeType":"image/png","data":"{file}"}}"#),
        format!(r#"[{{"mimeType":"image/png","data":"{file}""#),
    ] {
        let logged = off(&text).unwrap();
        assert!(!logged.contains(&file), "{logged}");
        assert!(logged.contains(r#""media_type":"image/png""#), "{logged}");
    }
}

mod quick_look {
    use proptest::prelude::*;

    use super::*;

    // What the search finds without the quick look before it.
    fn searched(text: &str, skip: &[Range<usize>]) -> bool {
        find(text, skip.iter().cloned(), 0).map_or(true, |found| {
            swapped(text, found, &mut Keep::nothing(), 0).is_some()
        })
    }

    // Whether the search finds something in the text, which the quick look then has to expect.
    fn found(text: &str) -> bool {
        let found = searched(text, &[]);
        assert!(
            !found || may_hold_media(text, std::iter::empty(), 0),
            "{text}"
        );
        found
    }

    fn keys() -> Vec<&'static str> {
        [
            &TYPE_KEYS[..],
            &FILE_KEYS,
            &FILE_LISTS,
            &CONTENT_KEYS,
            &MEDIA_KEYS,
            &TEXT_KEYS,
            &["format", "type", "kind", "other", ""],
        ]
        .concat()
    }

    const LIMITS: [usize; 5] = [
        MEDIA_MIN_CHARS,
        FILE_KEY_MIN_CHARS,
        NAMED_MIN_CHARS,
        UNNAMED_MIN_CHARS,
        BLOB_MIN_CHARS,
    ];

    // Where a string can stand, with what decides about it beside it.
    fn places(key: &str, text: &str) -> Vec<String> {
        let escaped = key.replacen(|c: char| c.is_ascii_alphabetic(), "\\u0061", 1);
        let item = format!(r#""{key}":"{text}""#);
        let typed = r#""media_type":"image/png""#;
        let mut places = vec![
            format!(r#""{text}""#),
            format!(r#"["{text}"]"#),
            format!("{{{item}}}"),
            format!("{{{typed},{item}}}"),
            format!("{{{item},{typed}}}"),
            format!(r#"{{"format":"wav",{item}}}"#),
            format!(r#"{{"type":"text",{typed},{item}}}"#),
            format!(r#"{{{typed},"{escaped}":"{text}"}}"#),
            format!(r#"{{{typed},"{key}":["{text}"]}}"#),
            format!(r#"{{{typed},"{key}":[["a","{text}"]]}}"#),
            format!(r#"{{"{key}":{{{typed},"data":"{text}"}}}}"#),
            format!(r#"{{"{key}":{{"data":"{text}"}}}}"#),
            format!(r#"{{"{key}":[{{"data":"{text}"}}]}}"#),
            format!(r#"{{{typed},"{key}":1,"{text}"}}"#),
            format!(r#"{{{typed},"{key}" "{text}"}}"#),
            format!(r#"{{{typed},"{key}":{{}}"{text}"}}"#),
            format!(r#"{{{typed},"{key}" : "{text}"#),
        ];
        for at in 0..places.len() {
            let mut inside = places[at].clone();
            for _ in 0..2 {
                inside = json!({ "arguments": inside }).to_string();
                places.push(inside.clone());
            }
        }
        places
    }

    #[test]
    fn every_key_and_length_the_search_goes_by_is_known() {
        let mut files = 0;
        for limit in LIMITS {
            for len in [limit - 1, limit, limit + 1] {
                let plain = &noise(len)[..len];
                let wrapped = wrapped(plain, 76, "\\n");
                for text in [plain, &wrapped] {
                    for key in keys() {
                        files += places(key, text).iter().filter(|text| found(text)).count();
                    }
                }
            }
        }
        assert!(files > 10_000, "{files}");
    }

    #[test]
    fn every_start_of_a_file_is_known_wherever_it_stands() {
        let mut files = 0;
        for start in STARTS {
            let file = b64(&[start, &[7; 24]].concat());
            for text in [file.replace('+', "-").replace('/', "_"), file] {
                for before in ["x", " ", "\\n", "\\u3000", "é", "{", "data:"] {
                    for times in 0..=20 {
                        let text = format!("{}{text}", before.repeat(times));
                        for key in ["data", "text", "other"] {
                            files += places(key, &text).iter().filter(|text| found(text)).count();
                        }
                    }
                }
            }
        }
        assert!(files > 10_000, "{files}");
    }

    #[test]
    fn a_data_url_is_known_however_it_is_written() {
        let url = format!("data:image/png;base64,{}", b64(&PNG));
        let head = url.find(',').unwrap() + 1;
        let mut ways = vec![url.to_uppercase(), url.replacen("data", "Data", 1)];
        for (at, c) in url[..head].char_indices() {
            for written in [
                format!("\\u{:04x}", u32::from(c)),
                format!("\\u{:04X}", u32::from(c)),
                format!("\\{c}"),
                c.to_ascii_uppercase().to_string(),
            ] {
                // An escape of its own stands for what it always does, as `\b`.
                if !matches!(
                    written.as_str(),
                    "\\b" | "\\n" | "\\r" | "\\t" | "\\f" | "\\u"
                ) {
                    ways.push(format!("{}{written}{}", &url[..at], &url[at + 1..]));
                }
            }
        }
        for way in ways {
            for before in [
                "", " ", "\\n", "\\u0020", "\\u3000", "See ", "(", "\\u007b", "\\u005B",
            ] {
                for after in ["", ")", " and more"] {
                    for text in places("text", &format!("{before}{way}{after}")) {
                        assert!(found(&text), "{text}");
                    }
                }
            }
        }
    }

    // The quick look is worth its time only when it ends the search for most of what is logged.
    #[test]
    fn what_holds_no_file_is_not_searched() {
        let call = json!({ "path": "src/main.rs", "old": "fn main() {\n\tlet a = 1;\n}\n", "ids": [
            "0b9f3c52-7c5e-4e07-9a53-3f6f3ad0a1b2", "3f6f3ad0a1b23f6f3ad0a1b2",
        ]});
        let signed = noise(6000);
        for text in [
            json!({ "model": "claude-sonnet-5-6", "max_tokens": 64, "stream": true, "messages": [
                { "role": "user", "content": "Say hello to the \"world\", in one line.\n\n\u{1b}[1m1. Hi" },
                { "role": "assistant", "content": [
                    { "type": "thinking", "thinking": "They want a greeting.", "signature": signed },
                    { "type": "tool_use", "id": "toolu_01A09q90qw90lq917835lq9", "name": "edit", "input": call },
                ]},
            ]}),
            json!({ "id": "msg_01XFDUDYJgAACzvnptvVoYEL", "finish_reason": "stop", "tool_calls": [
                { "id": "call_9Xq2", "function": { "name": "edit", "arguments": call.to_string() } },
            ]}),
            json!({ "input": [{ "type": "reasoning", "summary": [], "encrypted_content": signed }] }),
            json!("fn main() { println!(\"{}\", 1); }\n".repeat(400)),
            json!({ "output": json!("He said \"hi\" and left.\n\n1. Hi").to_string() }),
        ] {
            let text = text.to_string();
            assert!(!searched(&text, &[]), "{text}");
            assert!(!may_hold_media(&text, std::iter::empty(), 0), "{text}");
        }
    }

    // A string as it stands in a body, with what the search goes by often enough to meet each rule.
    fn string() -> impl Strategy<Value = String> {
        let base64 = (
            prop::sample::select(LIMITS.to_vec()),
            -2isize..=2,
            any::<u8>(),
            prop::sample::select(vec!["", "\n", "\\n", " ", "\\u000a", "\\/"]),
        )
            .prop_map(|(limit, more, first, with)| {
                let len = limit.saturating_add_signed(more);
                let text = b64(&vec![first; len]);
                wrapped(&text[..len], 76, with)
            });
        let start = (prop::sample::select(STARTS.to_vec()), 0usize..40)
            .prop_map(|(start, more)| b64(&[start, &vec![9; more][..]].concat()));
        let piece = prop_oneof![
            4 => base64,
            3 => start,
            3 => prop::sample::select(vec![
                "base64,", "BASE64,", "data:", "Data:", "data:image/png;base64,", "\\u0064ata:", "\\data:",
                "base64\\u002C", "image/png", "text", "{", "[", "\\u007b", "\\u3000", "\\n", "\\\"", "\\\\",
                "\\ud83d\\ude00", "\\", "\\u00", "=", "==", " ", "é", ",", ":", ".", "-", "_",
            ]).prop_map(str::to_owned),
            2 => "[A-Za-z0-9+/ ]{1,40}",
            1 => "[ -!#-\\[\\]-~]{1,60}",
        ];
        prop::collection::vec(piece, 0..4).prop_map(|pieces| pieces.concat())
    }

    fn key() -> impl Strategy<Value = String> {
        let written = |key: &str| vec![key.to_owned(), key.replacen('a', "\\u0061", 1)];
        let mut keys: Vec<String> = keys().into_iter().flat_map(written).collect();
        keys.push("k".repeat(KEY_MAX_CHARS + 1));
        prop::sample::select(keys)
    }

    // Pieces of a body, each with whether the search is told to pass it over.
    fn hostile() -> impl Strategy<Value = (String, Vec<Range<usize>>)> {
        let member = || (key(), string()).prop_map(|(key, text)| format!(r#""{key}":"{text}""#));
        let object = || {
            prop::collection::vec(member(), 0..4)
                .prop_map(|members| format!("{{{}}}", members.join(",")))
        };
        let within = prop::collection::vec(object(), 1..3).prop_flat_map(|objects| {
            (key(), 1usize..8, any::<bool>()).prop_map(move |(key, deep, twice)| {
                let mut text = format!(r#"{{"{key}":[{}]}}"#, objects.join(","));
                if twice {
                    text = json!(text).to_string();
                }
                // Each string around it doubles the backslashes.
                for _ in 0..deep.min(if text.len() > 2000 { 2 } else { 7 }) {
                    text = json!({ "arguments": text }).to_string();
                }
                text
            })
        });
        let piece = prop_oneof![
            4 => member(),
            3 => object(),
            1 => within,
            2 => key().prop_map(|key| format!(r#""{key}":"#)),
            2 => string().prop_map(|text| format!(r#""{text}""#)),
            2 => string().prop_map(|text| json!({ "output": format!(r#""{text}""#) }).to_string()),
            6 => prop::sample::select(vec![
                "{", "[", "}", "]", ",", ":", " ", "\n", "\"", "1", "null", r#""type":"text","#,
                r#""media_type":"image/png","#, r#""format":"wav","#,
            ]).prop_map(str::to_owned),
        ];
        let pieces = prop::collection::vec((piece, any::<bool>()), 0..12);
        (
            pieces,
            prop::option::weighted(0.3, any::<prop::sample::Index>()),
        )
            .prop_map(|(pieces, cut)| {
                let (mut text, mut skip) = (String::new(), Vec::new());
                for (piece, known) in pieces {
                    let from = text.len();
                    text.push_str(&piece);
                    if known && piece.starts_with('{') && piece.ends_with('}') {
                        skip.push(from..text.len());
                    }
                }
                if let Some(cut) = cut {
                    let mut end = cut.index(text.len() + 1);
                    while !text.is_char_boundary(end) {
                        end -= 1;
                    }
                    text.truncate(end);
                    skip.retain(|at| at.end <= end);
                }
                (text, skip)
            })
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(4096))]

        #[test]
        fn nothing_the_search_finds_is_passed_over((text, skip) in hostile()) {
            found(&text);
            prop_assert!(!searched(&text, &skip) || may_hold_media(&text, skip.iter().cloned(), 0));
            let alone = find(&text, std::iter::empty(), HISTORY_DEPTH)
                .is_ok_and(|found| swapped(&text, found, &mut Keep::nothing(), 0).is_none());
            prop_assert_eq!(holds_no_media(&text), alone);
        }
    }
}
