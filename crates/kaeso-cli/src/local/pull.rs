use std::collections::BTreeMap;
use std::time::Duration;

use serde_json::Value;

use crate::i18n::tr;

use super::docker;

// One line of what Compose says on standard error.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Line {
    // What happens to one thing: an image, a layer, a container.
    Event {
        id: String,
        doing: String,
        // A size, or in Compose 5 why something failed.
        detail: String,
        bytes: Option<(u64, u64)>,
    },
    Said(String),
}

// A layer is named by the first 12 characters of its digest.
fn is_layer(id: &str) -> bool {
    id.len() == 12 && id.bytes().all(|b| b.is_ascii_hexdigit())
}

// `[==>   ]  1.049MB/30.15MB`, as Docker writes a size for people: four digits and a power of 1000.
fn bytes_of(progress: &str) -> Option<(u64, u64)> {
    let (_, sizes) = progress.rsplit_once(']')?;
    let (current, total) = sizes.trim().split_once('/')?;
    Some((size(current)?, size(total)?))
}

fn size(text: &str) -> Option<u64> {
    let digits = text.find(|c: char| !(c.is_ascii_digit() || c == '.'))?;
    let (number, unit) = text.split_at(digits);
    let power = match unit {
        "B" => 0,
        "kB" => 1,
        "MB" => 2,
        "GB" => 3,
        "TB" => 4,
        _ => return None,
    };
    let number: rust_decimal::Decimal = number.parse().ok()?;
    let bytes = number.checked_mul(rust_decimal::Decimal::from(1000_u64.pow(power)))?;
    u64::try_from(bytes.round()).ok()
}

impl Line {
    pub(super) fn read(line: &str) -> Line {
        let line = line.trim();
        if line.starts_with('{')
            && let Ok(json) = serde_json::from_str::<Value>(line)
        {
            return Line::of_json(&json).unwrap_or_else(|| Line::Said(line.to_owned()));
        }
        Line::of_text(line)
    }

    fn of_json(json: &Value) -> Option<Line> {
        let text = |key: &str| json.get(key).and_then(Value::as_str);
        if let Some(said) = text("message").or_else(|| text("msg")) {
            return Some(Line::Said(said.to_owned()));
        }
        let Some(id) = text("id") else {
            return text("text").map(|said| Line::Said(said.to_owned()));
        };
        // Compose 5 moved the size to `details` and gave `status` another meaning.
        let detail = text("details")
            .or_else(|| text("status").filter(|status| !matches!(*status, "Working" | "Done")))
            .unwrap_or_default();
        let number = |key: &str| json.get(key).and_then(Value::as_u64);
        Some(Line::Event {
            id: id.to_owned(),
            doing: text("text").unwrap_or_default().to_owned(),
            detail: detail.to_owned(),
            bytes: number("total")
                .map(|total| (number("current").unwrap_or(0), total))
                .or_else(|| bytes_of(detail)),
        })
    }

    fn of_text(line: &str) -> Line {
        let event = |id: &str, doing: &str, detail: &str| Line::Event {
            id: id.trim().to_owned(),
            doing: doing.to_owned(),
            detail: detail.trim().to_owned(),
            bytes: bytes_of(detail),
        };
        if let Some((id, rest)) = line.split_once(' ')
            && is_layer(id)
        {
            for doing in ["Downloading", "Extracting"] {
                if let Some(detail) = rest.strip_prefix(doing) {
                    return event(id, doing, detail);
                }
            }
            return event(id, rest, "");
        }
        for doing in ["Pulling", "Pulled"] {
            if let Some(id) = line.strip_suffix(doing).filter(|id| id.ends_with(' ')) {
                return event(id, doing, "");
            }
        }
        Line::Said(line.to_owned())
    }

    pub(super) fn text(&self) -> String {
        match self {
            Line::Event {
                id, doing, detail, ..
            } => format!(" {id} {doing} {detail}").trim_end().to_owned(),
            Line::Said(said) => said.clone(),
        }
    }

    // Said many times a second, and never why something failed.
    pub(super) fn is_a_layer(&self) -> bool {
        matches!(self, Line::Event { id, .. } if is_layer(id))
    }

    // What Compose makes once every image is there.
    pub(super) fn is_past_the_images(&self) -> bool {
        let text = self.text();
        ["Network ", "Volume ", "Container "]
            .iter()
            .any(|made| text.trim_start().starts_with(made))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Unit {
    Bytes,
    Images,
}

impl Unit {
    pub(super) fn name(self) -> &'static str {
        match self {
            Unit::Bytes => "bytes",
            Unit::Images => "images",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Amount {
    pub(super) done: u64,
    pub(super) total: u64,
    pub(super) unit: Unit,
}

pub(super) fn megabytes(bytes: u64) -> String {
    if bytes < 1_000_000_000 {
        return format!("{} MB", bytes / 1_000_000);
    }
    let (whole, tenth) = (bytes / 1_000_000_000, bytes % 1_000_000_000 / 100_000_000);
    tr!(
        "{whole}.{tenth} GB",
        "{whole},{tenth} GB",
        "{whole}.{tenth} GB"
    )
}

impl Amount {
    pub(super) fn words(&self) -> String {
        let of = |done: String, total: String| {
            tr!(
                "{done} of {total}",
                "{done} von {total}",
                "{done} / {total}"
            )
        };
        match self.unit {
            Unit::Bytes => of(megabytes(self.done), megabytes(self.total)),
            Unit::Images => {
                let of = of(self.done.to_string(), self.total.to_string());
                tr!("{of} images", "{of} Images", "{of} 个镜像")
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Layer {
    got: u64,
    // Docker was missing it and has all of it now, whatever size that is.
    whole: bool,
    // Docker had it before, so it isn't downloaded.
    had: bool,
}

#[derive(Clone, Debug, Default)]
struct Image {
    services: Vec<String>,
    // Every layer with its size, as the registry says.
    layers: Option<Vec<(String, u64)>>,
    pulled: bool,
}

// How far the download of an install's images is.
#[derive(Debug, Default)]
pub(super) struct Pull {
    images: BTreeMap<String, Image>,
    layers: BTreeMap<String, Layer>,
}

impl Pull {
    // The images of what `docker compose config --format json` prints.
    pub(super) fn of(config: &str) -> Pull {
        let config: Value = serde_json::from_str(config).unwrap_or(Value::Null);
        let mut pull = Pull::default();
        let services = config.get("services").and_then(Value::as_object);
        for (name, service) in services.into_iter().flatten() {
            if let Some(image) = service.get("image").and_then(Value::as_str) {
                let image = pull.images.entry(image.to_owned()).or_default();
                image.services.push(name.clone());
            }
        }
        pull
    }

    pub(super) fn images(&self) -> Vec<String> {
        self.images.keys().cloned().collect()
    }

    pub(super) fn sized(&mut self, image: &str, layers: Vec<(String, u64)>) {
        if let Some(image) = self.images.get_mut(image) {
            image.layers = Some(layers);
        }
    }

    pub(super) fn hear(&mut self, line: &Line) {
        let Line::Event {
            id, doing, bytes, ..
        } = line
        else {
            return;
        };
        if is_layer(id) {
            let layer = self.layers.entry(id.clone()).or_default();
            match doing.as_str() {
                // Two images that share a layer each report it, one a little behind the other.
                "Downloading" => {
                    layer.got = bytes.map_or(layer.got, |(got, _)| got.max(layer.got));
                    layer.had = false;
                }
                retry if retry.starts_with("Retrying in") => *layer = Layer::default(),
                // The image beside it brought the layer.
                "Already exists" => layer.had = !layer.whole && layer.got == 0,
                "Verifying Checksum" | "Download complete" | "Extracting" | "Pull complete" => {
                    layer.whole = true;
                    layer.had = false;
                }
                _ => {}
            }
            return;
        }
        let pulled = match doing.as_str() {
            "Pulling" => false,
            "Pulled" => true,
            _ => return,
        };
        // Compose names the service that pulls an image, and since version 5 the image.
        let name = id.strip_prefix("Image ").unwrap_or(id);
        let known = self
            .images
            .iter_mut()
            .find(|(image, of)| *image == name || of.services.iter().any(|s| s == name));
        match known {
            Some((_, image)) => image.pulled = pulled,
            None => {
                self.images.entry(name.to_owned()).or_default().pulled = pulled;
            }
        }
    }

    pub(super) fn is_going_on(&self) -> bool {
        self.images.values().any(|image| !image.pulled)
    }

    pub(super) fn amount(&self) -> Option<Amount> {
        if self.images.is_empty() {
            return None;
        }
        Some(self.bytes().unwrap_or_else(|| Amount {
            done: self.images.values().filter(|image| image.pulled).count() as u64,
            total: self.images.len() as u64,
            unit: Unit::Images,
        }))
    }

    // Docker says how large a layer is once it downloads that layer, a few at a time. So the total
    // is known when the registry said it for every image that has to come.
    fn bytes(&self) -> Option<Amount> {
        let mut sizes: BTreeMap<&str, u64> = BTreeMap::new();
        for image in self.images.values() {
            let Some(layers) = &image.layers else {
                if image.pulled {
                    continue;
                }
                return None;
            };
            let downloads = layers.iter().any(|(id, _)| self.layers.contains_key(id));
            if image.pulled && !downloads {
                continue;
            }
            sizes.extend(layers.iter().map(|(id, size)| (id.as_str(), *size)));
        }
        // A layer the registry didn't name: what comes is made for another architecture.
        if sizes.is_empty()
            || self
                .layers
                .keys()
                .any(|id| !sizes.contains_key(id.as_str()))
        {
            return None;
        }
        let (mut done, mut total) = (0, 0);
        for (id, size) in sizes {
            let layer = self.layers.get(id).copied().unwrap_or_default();
            if layer.had {
                continue;
            }
            total += size;
            done += if layer.whole {
                size
            } else {
                layer.got.min(size)
            };
        }
        (total > 0).then_some(Amount {
            done,
            total,
            unit: Unit::Bytes,
        })
    }
}

const REGISTRY_ANSWERS_WITHIN: Duration = Duration::from_secs(20);

fn repository(image: &str) -> &str {
    let named = image.split_once('@').map_or(image, |(named, _)| named);
    match named.rsplit_once(':') {
        Some((repository, tag)) if !tag.contains('/') => repository,
        _ => named,
    }
}

fn of_platform(index: &Value, architecture: &str) -> Option<String> {
    let architecture = match architecture {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        other => other,
    };
    let manifests = index.get("manifests")?.as_array()?;
    let platform = |manifest: &Value, key: &str| {
        let value = manifest.get("platform")?.get(key)?.as_str()?;
        Some(value.to_owned())
    };
    let manifest = manifests.iter().find(|manifest| {
        platform(manifest, "os").as_deref() == Some("linux")
            && platform(manifest, "architecture").as_deref() == Some(architecture)
    })?;
    Some(manifest.get("digest")?.as_str()?.to_owned())
}

fn layers_of(manifest: &Value) -> Option<Vec<(String, u64)>> {
    let layers = manifest.get("layers")?.as_array()?;
    layers
        .iter()
        .map(|layer| {
            let digest = layer.get("digest")?.as_str()?.strip_prefix("sha256:")?;
            Some((digest.get(..12)?.to_owned(), layer.get("size")?.as_u64()?))
        })
        .collect()
}

// What Docker reads of an image in its registry before it downloads any of it. `docker manifest
// inspect` would read it for every architecture, each of which counts toward a registry's limit.
pub(super) async fn sizes(image: &str, architecture: &str) -> Option<Vec<(String, u64)>> {
    let inspect = async |image: &str| -> Option<Value> {
        let args = ["buildx", "imagetools", "inspect", "--raw", image];
        let ran = docker::run_within(REGISTRY_ANSWERS_WITHIN, args)
            .await
            .ok()??;
        serde_json::from_str(&ran.out).ok().filter(|_| ran.ok())
    };
    let named = inspect(image).await?;
    if let Some(layers) = layers_of(&named) {
        return Some(layers);
    }
    let digest = of_platform(&named, architecture)?;
    layers_of(&inspect(&format!("{}@{digest}", repository(image))).await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    const OLD: &str = include_str!("../../tests/fixtures/compose/pull-2.24.0.txt");
    const NEW: [&str; 2] = [
        include_str!("../../tests/fixtures/compose/pull-2.40.3.txt"),
        include_str!("../../tests/fixtures/compose/pull-5.8.0.txt"),
    ];
    const CONFIG: &str = r#"{"services":{"postgres":{"image":"postgres:18.7-alpine"},"valkey":{"image":"valkey/valkey:9.2.2-alpine"}}}"#;
    // What the pull was recorded with: `valkey` shares its first layer with `postgres`.
    const POSTGRES: [(&str, u64); 3] = [
        ("da0a1c98e295", 3_873_817),
        ("c680e1a233ab", 1_651_080),
        ("e46820fa2c6d", 118_055_647),
    ];
    const VALKEY: [(&str, u64); 2] = [("da0a1c98e295", 3_873_817), ("aa11bb22cc33", 17_055_647)];
    const ALL: u64 = 3_873_817 + 1_651_080 + 118_055_647 + 17_055_647;

    fn owned(layers: &[(&str, u64)]) -> Vec<(String, u64)> {
        layers
            .iter()
            .map(|(id, size)| ((*id).to_owned(), *size))
            .collect()
    }

    fn sized() -> Pull {
        let mut pull = Pull::of(CONFIG);
        pull.sized("postgres:18.7-alpine", owned(&POSTGRES));
        pull.sized("valkey/valkey:9.2.2-alpine", owned(&VALKEY));
        pull
    }

    fn amounts(mut pull: Pull, said: &str) -> Vec<Amount> {
        let mut amounts = Vec::new();
        for line in said.lines() {
            pull.hear(&Line::read(line));
            amounts.extend(pull.amount());
        }
        assert!(!pull.is_going_on(), "every image is there at the end");
        amounts.dedup();
        amounts
    }

    #[test]
    fn every_compose_gives_the_bytes_of_the_download() {
        for said in [OLD, NEW[0], NEW[1]] {
            let amounts = amounts(sized(), said);
            assert!(
                amounts
                    .iter()
                    .all(|a| a.unit == Unit::Bytes && a.total == ALL)
            );
            assert!(amounts.is_sorted_by_key(|a| a.done), "{amounts:?}");
            assert_eq!(amounts.first().map(|a| a.done), Some(0));
            assert_eq!(amounts.last().map(|a| a.done), Some(ALL));
            assert!(amounts.len() > 8, "{amounts:?}");
        }
        // Compose 2.24 gives four digits, the later ones every byte.
        assert_eq!(
            Line::read(" e46820fa2c6d Downloading [====>      ]  88.54MB/118.1MB"),
            Line::Event {
                id: "e46820fa2c6d".to_owned(),
                doing: "Downloading".to_owned(),
                detail: "[====>      ]  88.54MB/118.1MB".to_owned(),
                bytes: Some((88_540_000, 118_100_000)),
            }
        );
    }

    #[test]
    fn without_every_size_the_images_are_counted() {
        for said in [OLD, NEW[0], NEW[1]] {
            for pull in [Pull::of(CONFIG), Pull::default()] {
                let amounts = amounts(pull, said);
                assert!(amounts.iter().all(|a| a.unit == Unit::Images));
                assert_eq!(amounts.last().map(|a| (a.done, a.total)), Some((2, 2)));
            }
        }
        let mut other = Pull::of(CONFIG);
        other.sized("postgres:18.7-alpine", vec![("000000000000".to_owned(), 5)]);
        other.sized("valkey/valkey:9.2.2-alpine", owned(&VALKEY));
        other.hear(&Line::read(" da0a1c98e295 Pulling fs layer "));
        other.hear(&Line::read(" e46820fa2c6d Pulling fs layer "));
        assert_eq!(
            other.amount().map(|a| a.unit),
            Some(Unit::Images),
            "the layers of another architecture than the one the registry was asked about"
        );
    }

    #[test]
    fn what_docker_has_already_is_not_part_of_the_download() {
        let mut pull = sized();
        for line in [
            " postgres Pulling ",
            " valkey Pulling ",
            " postgres Pulled ",
            " da0a1c98e295 Already exists ",
            " aa11bb22cc33 Downloading [=>  ]  1MB/17.06MB",
        ] {
            pull.hear(&Line::read(line));
        }
        let expected = Amount {
            done: 1_000_000,
            total: 17_055_647 + 1_651_080 + 118_055_647,
            unit: Unit::Bytes,
        };
        assert_eq!(
            pull.amount(),
            Some(expected),
            "a layer the two share came with postgres"
        );

        let mut same = Pull::of(CONFIG);
        same.sized("postgres:18.7-alpine", owned(&POSTGRES[1..]));
        same.sized("valkey/valkey:9.2.2-alpine", owned(&VALKEY[1..]));
        same.hear(&Line::read(" postgres Pulled "));
        same.hear(&Line::read(" valkey Pulling "));
        assert_eq!(same.amount().map(|a| a.total), Some(17_055_647));
    }

    #[test]
    fn a_layer_docker_starts_over_counts_from_the_beginning() {
        let mut pull = sized();
        let done = |pull: &Pull| pull.amount().map(|amount| amount.done);
        pull.hear(&Line::read(" aa11bb22cc33 Downloading [=>  ]  9MB/17.06MB"));
        assert_eq!(done(&pull), Some(9_000_000));
        pull.hear(&Line::read(" aa11bb22cc33 Retrying in 5 seconds "));
        assert_eq!(done(&pull), Some(0));
    }

    #[test]
    fn a_failed_pull_says_why_in_the_words_of_docker() {
        for said in [
            include_str!("../../tests/fixtures/compose/pull-fails-2.40.3.txt"),
            include_str!("../../tests/fixtures/compose/pull-fails-5.8.0.txt"),
        ] {
            let text: Vec<String> = said.lines().map(|line| Line::read(line).text()).collect();
            assert_eq!(
                docker::said(&text.join("\n")),
                "failed to register layer: write /usr/bin/x: no space left on device"
            );
        }
        let kept = r#"{"level":"warning","msg":"network kaeso-local_edge config has changed but it is still used by caddy","time":"2026-12-27T18:00:00Z"}"#;
        assert!(
            Line::read(kept)
                .text()
                .starts_with("network kaeso-local_edge config")
        );
        for odd in ["", "{", "{}", "[]", r#"{"text":"tail"}"#] {
            let _ = Line::read(odd).text();
        }
    }

    #[test]
    fn a_download_is_told_in_megabytes_or_images() {
        let amount = |done, total, unit| Amount { done, total, unit }.words();
        assert_eq!(
            amount(312_400_000, 512_900_000, Unit::Bytes),
            "312 MB of 512 MB"
        );
        assert_eq!(
            amount(999_999_999, 1_550_000_000, Unit::Bytes),
            "999 MB of 1.5 GB"
        );
        assert_eq!(amount(2, 6, Unit::Images), "2 of 6 images");
    }

    #[test]
    fn the_layers_are_those_of_docker_s_architecture() {
        for (image, expected) in [
            ("postgres:18@sha256:ab", "postgres"),
            (
                "ghcr.io/logicplanes/kaeso-gateway:1.4.0",
                "ghcr.io/logicplanes/kaeso-gateway",
            ),
            (
                "registry.example.com:5000/kaeso@sha256:ab",
                "registry.example.com:5000/kaeso",
            ),
        ] {
            assert_eq!(repository(image), expected);
        }
        let index = serde_json::json!({ "manifests": [
            { "digest": "sha256:none", "platform": { "architecture": "unknown", "os": "unknown" } },
            { "digest": "sha256:amd", "platform": { "architecture": "amd64", "os": "linux" } },
            { "digest": "sha256:arm", "platform": { "architecture": "arm64", "os": "linux" } },
        ]});
        assert_eq!(of_platform(&index, "x86_64").as_deref(), Some("sha256:amd"));
        assert_eq!(
            of_platform(&index, "aarch64").as_deref(),
            Some("sha256:arm")
        );
        assert_eq!(of_platform(&index, "riscv64"), None);
        assert_eq!(layers_of(&index), None);
    }
}
