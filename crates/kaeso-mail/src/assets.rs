#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Image {
    pub cid: &'static str,
    pub width: u32,
    pub height: u32,
    pub jpeg: &'static [u8],
}

macro_rules! cover {
    ($name:literal) => {
        Image {
            cid: concat!("cover-", $name, "@kaeso"),
            width: 560,
            height: 240,
            jpeg: include_bytes!(concat!("../assets/cover-", $name, ".jpg")),
        }
    };
}

pub const COVER_RELEASE: Image = cover!("release");
pub const COVER_WELCOME: Image = cover!("welcome");
pub const COVER_SUMMARY: Image = cover!("summary");
pub const COVER_COSTS: Image = cover!("costs");
pub const COVER_APPS: Image = cover!("apps");

pub const COVERS: [Image; 5] = [
    COVER_RELEASE,
    COVER_WELCOME,
    COVER_SUMMARY,
    COVER_COSTS,
    COVER_APPS,
];

macro_rules! band {
    ($name:literal) => {
        Image {
            cid: concat!("band-", $name, "@kaeso"),
            width: 560,
            height: 96,
            jpeg: include_bytes!(concat!("../assets/band-", $name, ".jpg")),
        }
    };
}

pub const BAND_REQUEST: Image = band!("request");
pub const BAND_SECURITY: Image = band!("security");
pub const BAND_ORG: Image = band!("org");
pub const BAND_ALERT: Image = band!("alert");
pub const BAND_NOTICE: Image = band!("notice");

pub const BANDS: [Image; 5] = [
    BAND_REQUEST,
    BAND_SECURITY,
    BAND_ORG,
    BAND_ALERT,
    BAND_NOTICE,
];

#[cfg(test)]
mod tests {

    use super::*;

    const SCALE: u32 = 2;
    // A glow is a smooth gradient: at this quality a JPEG of it is a fifth of a PNG's bytes,
    // and the only loss is faint ringing at the wordmark's edges.
    const QUALITY: u8 = 88;

    fn render(svg: &str, width: u32) -> (u32, u32, Vec<u8>) {
        let tree = resvg::usvg::Tree::from_str(svg, &resvg::usvg::Options::default()).unwrap();
        let scale = width as f32 / tree.size().width();
        let size = tree.size().to_int_size().scale_by(scale).unwrap();
        let mut pixmap = resvg::tiny_skia::Pixmap::new(size.width(), size.height()).unwrap();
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
        (size.width(), size.height(), rgb)
    }

    fn encode(width: u32, height: u32, rgb: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, QUALITY)
            .encode(rgb, width, height, image::ExtendedColorType::Rgb8)
            .unwrap();
        out
    }

    fn decode(jpeg: &[u8]) -> image::RgbImage {
        image::load_from_memory_with_format(jpeg, image::ImageFormat::Jpeg)
            .unwrap()
            .to_rgb8()
    }

    fn name(image: &Image) -> &'static str {
        image.cid.trim_end_matches("@kaeso")
    }

    fn psnr(a: &[u8], b: &[u8]) -> f64 {
        let squared: f64 = a
            .iter()
            .zip(b)
            .map(|(x, y)| (f64::from(*x) - f64::from(*y)).powi(2))
            .sum();
        let mse = squared / a.len() as f64;
        10.0 * (255.0 * 255.0 / mse).log10()
    }

    #[test]
    fn the_jpegs_are_the_svgs_rendered() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/assets");
        for image in COVERS.into_iter().chain(BANDS) {
            let name = name(&image);
            let svg = std::fs::read_to_string(format!("{dir}/{name}.svg")).unwrap();
            let (width, height, rgb) = render(&svg, image.width * SCALE);
            if std::env::var_os("KAESO_UPDATE_MAIL_ASSETS").is_some() {
                std::fs::write(format!("{dir}/{name}.jpg"), encode(width, height, &rgb)).unwrap();
                continue;
            }
            let committed = decode(image.jpeg);
            assert_eq!(committed.dimensions(), (width, height), "{name}");
            let quality = psnr(committed.as_raw(), &rgb);
            assert!(
                quality > 40.0,
                "assets/{name}.jpg is not assets/{name}.svg rendered ({quality:.1} dB); run the tests with KAESO_UPDATE_MAIL_ASSETS=1"
            );
        }
    }

    #[test]
    fn covers_and_bands_are_twice_their_display_size_and_under_40_kib() {
        for image in COVERS.into_iter().chain(BANDS) {
            let decoded = decode(image.jpeg);
            assert_eq!(
                decoded.dimensions(),
                (image.width * SCALE, image.height * SCALE),
                "{}",
                image.cid
            );
            assert!(
                image.jpeg.len() < 40 * 1024,
                "{}: {} bytes",
                image.cid,
                image.jpeg.len()
            );
        }
    }

    #[test]
    fn every_image_is_a_baseline_jpeg() {
        for image in COVERS.into_iter().chain(BANDS) {
            let markers: Vec<u8> = image
                .jpeg
                .windows(2)
                .filter(|w| w[0] == 0xff)
                .map(|w| w[1])
                .collect();
            assert!(markers.contains(&0xc0), "{}: no baseline frame", image.cid);
            assert!(!markers.contains(&0xc2), "{}: progressive", image.cid);
        }
    }

    #[test]
    fn every_image_has_its_own_content_id() {
        let all: Vec<&str> = COVERS.iter().chain(&BANDS).map(|i| i.cid).collect();
        for cid in &all {
            assert_eq!(all.iter().filter(|c| *c == cid).count(), 1, "{cid}");
        }
    }
}
