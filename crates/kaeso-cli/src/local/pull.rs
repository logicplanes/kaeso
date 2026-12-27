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
                "Downloading" => {
                    *layer = Layer {
                        got: bytes.map_or(layer.got, |(got, _)| got),
                        ..Layer::default()
                    };
                }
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

// `name:tag@digest` without its tag: Docker looks a tag up even beside a digest.
fn repository(image: &str) -> &str {
    let named = image.split_once('@').map_or(image, |(named, _)| named);
    match named.rsplit_once(':') {
        Some((repository, tag)) if !tag.contains('/') => repository,
        _ => named,
    }
}

fn exact(image: &str) -> String {
    match image.split_once('@') {
        Some((_, digest)) => format!("{}@{digest}", repository(image)),
        None => image.to_owned(),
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

// What Docker reads of an image in its registry before it downloads any of it.
pub(super) async fn sizes(image: &str, architecture: &str) -> Option<Vec<(String, u64)>> {
    let inspect = async |image: &str| -> Option<Value> {
        let args = ["manifest", "inspect", image];
        let ran = docker::run_within(REGISTRY_ANSWERS_WITHIN, args)
            .await
            .ok()??;
        serde_json::from_str(&ran.out).ok().filter(|_| ran.ok())
    };
    let named = inspect(&exact(image)).await?;
    if let Some(layers) = layers_of(&named) {
        return Some(layers);
    }
    let digest = of_platform(&named, architecture)?;
    layers_of(&inspect(&format!("{}@{digest}", repository(image))).await?)
}
