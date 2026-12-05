use kaeso_kpp::{Extras, ImageRequest, VideoRequest};
use serde_json::Value;

// Vercel's AI Gateway takes a provider's own settings in `providerOptions.<provider>`, as the AI
// SDK sends them (https://ai-sdk.dev/providers/ai-sdk-providers/klingai#video-provider-options);
// a provider's own API takes them at the top of the body.
const PROVIDER_OPTIONS: &str = "providerOptions";

fn setting(extras: &Extras, names: &[&str]) -> Option<Value> {
    let field = |name: &str| {
        extras
            .body_fields()
            .find(|(k, _)| *k == name)
            .and_then(|(_, raw)| raw.to_value().ok())
    };
    names.iter().find_map(|n| field(n)).or_else(|| {
        let options = field(PROVIDER_OPTIONS)?;
        options
            .as_object()?
            .values()
            .find_map(|o| names.iter().find_map(|n| o.get(*n).cloned()))
    })
}

fn word(extras: &Extras, name: &str) -> Option<String> {
    setting(extras, &[name])
        .and_then(|v| v.as_str().map(str::trim).map(str::to_owned))
        .filter(|s| !s.is_empty())
}

/// The style an image request asks for, such as Recraft's `vector_illustration`.
pub fn image_style(r: &ImageRequest) -> Option<String> {
    word(&r.extras, "style")
}

/// What a video request asks for that a provider prices by and KPP has no field for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VideoSettings {
    pub mode: Option<String>,
    pub voice_control: bool,
    pub input_video: bool,
    pub audio: Option<bool>,
}

/// The mode a video request names, such as Kling's `std` or `pro`; whether it names voices for
/// the speech (Kling's `voice_list`); whether it sends a video to change; and whether the video
/// has sound, from Kling's `sound` when the request's own field doesn't say.
pub fn video_settings(r: &VideoRequest) -> VideoSettings {
    let voices = setting(&r.extras, &["voice_list", "voiceList"])
        .is_some_and(|v| v.as_array().is_some_and(|a| !a.is_empty()));
    let sound = setting(&r.extras, &["sound"]).and_then(|v| match v.as_str() {
        Some("on") => Some(true),
        Some("off") => Some(false),
        _ => None,
    });
    VideoSettings {
        mode: word(&r.extras, "mode"),
        voice_control: voices,
        input_video: r.source_video.is_some() || r.remix_of.is_some(),
        audio: r.audio.or(sound),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kaeso_kpp::{DialectId, ImageOperation, Origin, RawJson, Source, VideoOperation};
    use serde_json::json;

    fn extras(fields: &Value) -> Extras {
        let mut e = Extras::new(Origin::new(DialectId::OpenAiImages));
        for (k, v) in fields.as_object().into_iter().flatten() {
            e.fields
                .insert(k.clone(), RawJson::from_serialize(v).unwrap());
        }
        e
    }

    #[test]
    fn an_image_style_is_read_at_the_top_or_in_a_providers_options() {
        let mut r = ImageRequest::new("recraft/recraft-v3", ImageOperation::Generate);
        assert_eq!(image_style(&r), None);
        r.extras =
            extras(&json!({"providerOptions": {"recraft": {"style": "vector_illustration"}}}));
        assert_eq!(image_style(&r).as_deref(), Some("vector_illustration"));
        r.extras =
            extras(&json!({"style": "vivid", "providerOptions": {"recraft": {"style": "x"}}}));
        assert_eq!(image_style(&r).as_deref(), Some("vivid"));
        r.extras = extras(&json!({"style": 3}));
        assert_eq!(
            image_style(&r),
            None,
            "a style that isn't a word names none"
        );
        r.extras = extras(&json!({"style": "  "}));
        assert_eq!(image_style(&r), None);
    }

    #[test]
    fn a_videos_mode_voices_sound_and_input_video_are_read() {
        let mut r = VideoRequest::new("klingai/kling-v3.0-t2v", VideoOperation::Generate);
        assert_eq!(video_settings(&r), VideoSettings::default());
        r.extras = extras(&json!({
            "providerOptions": {"klingai": {"mode": "pro", "sound": "on", "voiceList": [{"voice_id": "v1"}]}}
        }));
        assert_eq!(
            video_settings(&r),
            VideoSettings {
                mode: Some("pro".into()),
                voice_control: true,
                input_video: false,
                audio: Some(true),
            }
        );
        r.audio = Some(false);
        assert_eq!(
            video_settings(&r).audio,
            Some(false),
            "the request's own sound field decides"
        );
        r.extras = extras(&json!({"mode": "std", "voice_list": [], "sound": "loud"}));
        r.audio = None;
        let s = video_settings(&r);
        assert_eq!(s.mode.as_deref(), Some("std"));
        assert!(!s.voice_control, "an empty voice list names no voices");
        assert_eq!(s.audio, None);
        r.source_video = Some(Source::Url("https://example.com/a.mp4".into()));
        assert!(video_settings(&r).input_video);
        r.source_video = None;
        r.remix_of = Some("video_1".into());
        assert!(video_settings(&r).input_video);
    }
}
