use std::f64::consts::PI;
use std::fmt::Write as _;
use std::sync::{LazyLock, Mutex};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Glow {
    pub seed: u32,
    pub palette: u8,
}

const W: f64 = 840.0;
const H: f64 = 360.0;
const NIGHT: [f64; 3] = [0.0018, 0.0018, 0.0018];
const REACH: f64 = 2.3;
const STOPS: u32 = 40;
const LEAST: f64 = 0.3;
const MARK_WIDTH: f64 = 232.0;
pub(crate) const MAX_BYTES: usize = 40 * 1024;
const SCALE: u32 = 2;
// A glow is a smooth gradient: at this quality a JPEG of it is a fifth of a PNG's bytes, and
// the only loss is faint ringing at the wordmark's edges.
pub(crate) const QUALITY: u8 = 88;

type Linear = [f64; 3];

static LIGHTS: LazyLock<Vec<Vec<[f64; 3]>>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../assets/glows.json")).unwrap_or_default()
});

static WORDMARK: LazyLock<String> = LazyLock::new(wordmark);

static DRAWN: Mutex<Vec<(Glow, Option<Vec<u8>>)>> = Mutex::new(Vec::new());

struct Random(u32);

impl Random {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
}

// The drawing must give the same numbers as the UI library's in JavaScript, so rounding and
// `Math.hypot` follow JavaScript's definitions.
fn js_round(x: f64) -> f64 {
    let floor = x.floor();
    if x - floor >= 0.5 { floor + 1.0 } else { floor }
}

fn round2(n: f64) -> f64 {
    js_round(n * 100.0) / 100.0
}

fn hypot(a: f64, b: f64) -> f64 {
    let (a, b) = (a.abs(), b.abs());
    let max = a.max(b);
    if max == 0.0 {
        return 0.0;
    }
    let mut sum = 0.0;
    let mut compensation = 0.0;
    for v in [a, b] {
        let n = v / max;
        let summand = n * n - compensation;
        let preliminary = sum + summand;
        compensation = (preliminary - sum) - summand;
        sum = preliminary;
    }
    sum.sqrt() * max
}

fn number(n: f64) -> String {
    if n == 0.0 {
        "0".to_owned()
    } else {
        n.to_string()
    }
}

fn clamp01(v: f64) -> f64 {
    v.clamp(0.0, 1.0)
}

fn to_srgb(c: f64) -> f64 {
    if c <= 0.003_130_8 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

fn oklch_to_linear([l, c, hue]: [f64; 3]) -> Linear {
    let a = c * ((hue * PI) / 180.0).cos();
    let b = c * ((hue * PI) / 180.0).sin();
    let l_ = (l + 0.396_337_777_4 * a + 0.215_803_757_3 * b).powf(3.0);
    let m = (l - 0.105_561_345_8 * a - 0.063_854_172_8 * b).powf(3.0);
    let s = (l - 0.089_484_177_5 * a - 1.291_485_548 * b).powf(3.0);
    [
        clamp01(4.076_741_662_1 * l_ - 3.307_711_591_3 * m + 0.230_969_929_2 * s),
        clamp01(-1.268_438_004_6 * l_ + 2.609_757_401_1 * m - 0.341_319_396_5 * s),
        clamp01(-0.004_196_086_3 * l_ - 0.703_418_614_7 * m + 1.707_614_701 * s),
    ]
}

fn hex(c: Linear) -> String {
    c.iter().fold(String::from("#"), |mut out, v| {
        let byte = js_round(clamp01(to_srgb(*v)) * 255.0) as u8;
        let _ = write!(out, "{byte:02x}");
        out
    })
}

fn luminance(c: Linear) -> f64 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

struct Ramp(Vec<[f64; 3]>);

impl Ramp {
    fn of(palette: u8) -> Option<Ramp> {
        let lights = &*LIGHTS;
        let light = lights.get(usize::from(palette) % lights.len().max(1))?;
        let lab = light
            .iter()
            .map(|[l, c, hue]| {
                [
                    *l,
                    c * ((hue * PI) / 180.0).cos(),
                    c * ((hue * PI) / 180.0).sin(),
                ]
            })
            .collect::<Vec<_>>();
        (lab.len() >= 2).then_some(Ramp(lab))
    }

    fn at(&self, t: f64) -> Linear {
        let last = self.0.len() - 1;
        let at = clamp01(t) * last as f64;
        let k = at.floor().min((last - 1) as f64);
        let f = at - k;
        let k = k as usize;
        let [l0, a0, b0] = self.0.get(k).copied().unwrap_or_default();
        let [l1, a1, b1] = self.0.get(k + 1).copied().unwrap_or_default();
        let l = l0 + (l1 - l0) * f;
        let a = a0 + (a1 - a0) * f;
        let b = b0 + (b1 - b0) * f;
        oklch_to_linear([l, hypot(a, b), (b.atan2(a) * 180.0) / PI])
    }
}

#[derive(Clone, Copy)]
struct Bloom {
    x: f64,
    y: f64,
    r: f64,
    strength: f64,
}

fn bloom_light(ramp: &Ramp, bloom: Bloom, d: f64) -> Linear {
    let g = (-((d / bloom.r).powf(2.0))).exp();
    let c = ramp.at(0.15 + 0.85 * g);
    let k = g.powf(1.8) * 0.8 * bloom.strength;
    [c[0] * k, c[1] * k, c[2] * k]
}

fn blooms(seed: u32, ramp: &Ramp) -> (Bloom, Bloom) {
    let mut next = Random(seed);
    let mut attempt = 0;
    loop {
        let top = next.next() < 0.5;
        let x = W * (0.15 + next.next() * 0.7);
        let y = H * if top {
            -0.18 - next.next() * 0.15
        } else {
            1.18 + next.next() * 0.15
        };
        let r = H * (0.42 + next.next() * 0.2);
        let main = Bloom {
            x,
            y,
            r,
            strength: 1.0,
        };
        let x = W * next.next();
        let y = H * if next.next() < 0.5 { -0.3 } else { 1.3 };
        let r = H * (0.3 + next.next() * 0.2);
        let second = Bloom {
            x,
            y,
            r,
            strength: 0.3,
        };
        let at = |x: f64, y: f64| {
            let a = bloom_light(ramp, main, hypot(x - main.x, y - main.y));
            let b = bloom_light(ramp, second, hypot(x - second.x, y - second.y));
            luminance([
                NIGHT[0] + a[0] + b[0],
                NIGHT[1] + a[1] + b[1],
                NIGHT[2] + a[2] + b[2],
            ])
        };
        let mut behind_name: f64 = 0.0;
        let mut x = W * 0.25;
        while x <= W * 0.75 {
            let mut y = H * 0.38;
            while y <= H * 0.62 {
                behind_name = behind_name.max(at(x, y));
                y += H / 40.0;
            }
            x += W / 40.0;
        }
        let mut brightest: f64 = 0.0;
        let mut x = 0.0;
        while x <= W {
            brightest = brightest.max(at(x, 0.0)).max(at(x, H));
            x += W / 32.0;
        }
        let contrast = 1.05 / (behind_name + 0.05);
        if (contrast >= 7.0 && brightest >= LEAST) || attempt >= 63 {
            return (main, second);
        }
        attempt += 1;
    }
}

fn gradient(out: &mut String, id: &str, ramp: &Ramp, bloom: Bloom, ground: Option<Linear>) {
    let reach = bloom.r * REACH;
    let _ = write!(
        out,
        r#"<radialGradient id="{id}" gradientUnits="userSpaceOnUse" cx="{}" cy="{}" r="{}">"#,
        number(round2(bloom.x)),
        number(round2(bloom.y)),
        number(round2(reach)),
    );
    for i in 0..=STOPS {
        let t = (f64::from(i) / f64::from(STOPS)).powf(1.35);
        let light = bloom_light(ramp, bloom, t * reach);
        let offset = number(round2(t * 10000.0) / 10000.0);
        match ground {
            Some(g) => {
                let color = hex([g[0] + light[0], g[1] + light[1], g[2] + light[2]]);
                let _ = write!(out, r#"<stop offset="{offset}" stop-color="{color}"/>"#);
            }
            None => {
                let peak = light[0].max(light[1]).max(light[2]).max(1e-6);
                let alpha = clamp01(to_srgb(peak + NIGHT[0]) - to_srgb(NIGHT[0]));
                let tint = hex([light[0] / peak, light[1] / peak, light[2] / peak]);
                let opacity = number(js_round(alpha * 1000.0) / 1000.0);
                let _ = write!(
                    out,
                    r#"<stop offset="{offset}" stop-color="{tint}" stop-opacity="{opacity}"/>"#
                );
            }
        }
    }
    out.push_str("</radialGradient>");
}

fn wordmark() -> String {
    let svg = include_str!("../assets/wordmark-light.svg");
    let view: Vec<f64> = svg
        .split_once(r#"viewBox=""#)
        .and_then(|(_, rest)| rest.split_once('"'))
        .map(|(view, _)| view.split(' ').filter_map(|n| n.parse().ok()).collect())
        .unwrap_or_default();
    let [x, y, w, h] = view.as_slice() else {
        return String::new();
    };
    let fill = svg
        .rfind("<g ")
        .and_then(|at| svg.get(at..))
        .unwrap_or_default();
    let paths: String = fill
        .split(r#"<path d=""#)
        .skip(1)
        .filter_map(|p| p.split_once(r#""/>"#))
        .map(|(d, _)| format!(r#"<path d="{d}"/>"#))
        .collect();
    let scale = MARK_WIDTH / w;
    let left = (W - MARK_WIDTH) / 2.0;
    let top = (H - h * scale) / 2.0;
    format!(
        r##"<g fill="#ffffff" transform="translate({left:.2} {top:.2}) scale({scale:.6}) translate({} {})">{paths}</g>"##,
        number(-x),
        number(-y),
    )
}

/// The release's own email cover as `scripts/mail-covers.mjs` draws it: its glow in the wide
/// shape, without grain, with the wordmark in the middle. `None` when the lights can't be read.
pub fn cover_svg(glow: Glow) -> Option<String> {
    let ramp = Ramp::of(glow.palette)?;
    let (main, second) = blooms(glow.seed, &ramp);
    let mut out = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {} {}"><defs>"#,
        number(W),
        number(H)
    );
    gradient(&mut out, "cover-bloom", &ramp, main, Some(NIGHT));
    gradient(&mut out, "cover-second", &ramp, second, None);
    let _ = write!(
        out,
        r#"</defs><g><rect width="{w}" height="{h}" fill="url(#cover-bloom)"/><rect width="{w}" height="{h}" fill="url(#cover-second)"/></g>{}</svg>"#,
        *WORDMARK,
        w = number(W),
        h = number(H),
    );
    out.push('\n');
    Some(out)
}

pub(crate) fn render(svg: &str, width: u32) -> Option<(u32, u32, Vec<u8>)> {
    let tree = resvg::usvg::Tree::from_str(svg, &resvg::usvg::Options::default()).ok()?;
    let scale = width as f32 / tree.size().width();
    let size = tree.size().to_int_size().scale_by(scale)?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(size.width(), size.height())?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    let rgb = pixmap
        .data()
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|[r, g, b, _]| [*r, *g, *b])
        .collect();
    Some((size.width(), size.height(), rgb))
}

pub(crate) fn encode(width: u32, height: u32, rgb: &[u8], quality: u8) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality)
        .encode(rgb, width, height, image::ExtendedColorType::Rgb8)
        .ok()?;
    Some(out)
}

fn draw(glow: Glow) -> Option<Vec<u8>> {
    let svg = cover_svg(glow)?;
    let (width, height, rgb) = render(&svg, crate::assets::COVER_RELEASE.width * SCALE)?;
    [QUALITY, 80, 72]
        .into_iter()
        .filter_map(|q| encode(width, height, &rgb, q))
        .find(|jpeg| jpeg.len() < MAX_BYTES)
}

/// The release's own cover as a JPEG for the email, drawn once per release; `None` when it can't
/// be drawn within the size an email cover keeps to.
pub fn cover_jpeg(glow: Glow) -> Option<Vec<u8>> {
    let mut drawn = DRAWN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((_, jpeg)) = drawn.iter().find(|(g, _)| *g == glow) {
        return jpeg.clone();
    }
    let jpeg = draw(glow);
    if drawn.len() >= 8 {
        drawn.remove(0);
    }
    drawn.push((glow, jpeg.clone()));
    jpeg
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    fn sha256(text: &str) -> String {
        Sha256::digest(text.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    #[test]
    fn a_release_cover_is_drawn_as_the_ui_library_draws_it_byte_for_byte() {
        let samples: Vec<serde_json::Value> =
            serde_json::from_str(include_str!("../assets/release-covers.json")).unwrap();
        assert_eq!(samples.len(), 12 * 8);
        for s in samples {
            let glow = Glow {
                seed: u32::try_from(s["seed"].as_u64().unwrap()).unwrap(),
                palette: u8::try_from(s["palette"].as_u64().unwrap()).unwrap(),
            };
            assert_eq!(
                sha256(&cover_svg(glow).unwrap()),
                s["sha256"].as_str().unwrap(),
                "{glow:?} differs from scripts/mail-covers.mjs"
            );
        }
    }

    #[test]
    fn the_fixed_covers_are_their_glows_drawn_here() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/assets");
        for (name, seed, palette) in [
            ("release", 2611, 1),
            ("welcome", 1407, 0),
            ("summary", 3301, 3),
            ("costs", 905, 2),
            ("apps", 7212, 4),
        ] {
            let committed = std::fs::read_to_string(format!("{dir}/cover-{name}.svg")).unwrap();
            assert_eq!(
                cover_svg(Glow { seed, palette }).unwrap(),
                committed,
                "{name}"
            );
        }
    }

    #[test]
    fn a_release_cover_is_a_baseline_jpeg_twice_its_display_size_and_under_40_kib() {
        for palette in 0..12 {
            let glow = Glow {
                seed: 2_516_674_756 + u32::from(palette),
                palette,
            };
            let jpeg = cover_jpeg(glow).unwrap();
            let decoded = image::load_from_memory_with_format(&jpeg, image::ImageFormat::Jpeg)
                .unwrap()
                .to_rgb8();
            assert_eq!(decoded.dimensions(), (1120, 480), "{glow:?}");
            assert!(jpeg.len() < MAX_BYTES, "{glow:?}: {} bytes", jpeg.len());
            let markers: Vec<u8> = jpeg
                .windows(2)
                .filter(|w| w[0] == 0xff)
                .map(|w| w[1])
                .collect();
            assert!(markers.contains(&0xc0), "{glow:?}: no baseline frame");
            assert!(!markers.contains(&0xc2), "{glow:?}: progressive");
            assert_eq!(
                cover_jpeg(glow),
                Some(jpeg),
                "drawn once, the same every time"
            );
        }
    }

    #[test]
    fn the_release_covers_own_glow_is_drawn_as_the_fixed_release_cover() {
        let drawn = cover_jpeg(Glow {
            seed: 2611,
            palette: 1,
        })
        .unwrap();
        assert_eq!(drawn.as_slice(), crate::assets::COVER_RELEASE.jpeg.as_ref());
    }
}
