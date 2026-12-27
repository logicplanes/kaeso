use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use kaeso_instances::files;

pub const ZOOM_STEPS: [f64; 9] = [0.5, 0.67, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 2.0];

pub fn zoom_step(zoom: f64, by: i32) -> f64 {
    let at = ZOOM_STEPS
        .iter()
        .enumerate()
        .min_by(|a, b| (a.1 - zoom).abs().total_cmp(&(b.1 - zoom).abs()))
        .map_or(4, |(index, _)| index);
    let to = if by > 0 {
        (at + 1).min(ZOOM_STEPS.len() - 1)
    } else {
        at.saturating_sub(1)
    };
    ZOOM_STEPS.get(to).copied().unwrap_or(1.0)
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindowFrame {
    pub width: f64,
    pub height: f64,
    #[serde(default)]
    pub maximized: bool,
}

impl WindowFrame {
    pub const DEFAULT: Self = Self {
        width: 1280.0,
        height: 800.0,
        maximized: false,
    };
    pub const MIN_WIDTH: f64 = 360.0;
    pub const MIN_HEIGHT: f64 = 480.0;

    pub fn usable(self) -> Self {
        let fits = |value: f64, min: f64, fallback: f64| {
            if value.is_finite() && value >= min {
                value
            } else {
                fallback
            }
        };
        Self {
            width: fits(self.width, Self::MIN_WIDTH, Self::DEFAULT.width),
            height: fits(self.height, Self::MIN_HEIGHT, Self::DEFAULT.height),
            maximized: self.maximized,
        }
    }
}

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
struct Stored {
    #[serde(default)]
    window: Option<WindowFrame>,
    #[serde(default)]
    zoom: BTreeMap<Uuid, f64>,
    #[serde(default, deserialize_with = "or_none")]
    automatic_updates: Option<bool>,
    #[serde(default, deserialize_with = "or_none")]
    told_version: Option<String>,
    // The installs on this computer that the app updates by itself. Nobody's, until somebody turns it on.
    #[serde(default, deserialize_with = "or_none")]
    local_updates: Option<BTreeSet<Uuid>>,
}

// One unreadable value costs only itself, not the window's size and every zoom beside it.
fn or_none<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::de::DeserializeOwned,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).ok())
}

#[derive(Debug)]
pub struct Settings {
    path: PathBuf,
    stored: Stored,
}

impl Settings {
    pub fn open(path: PathBuf) -> Self {
        let stored = std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self { path, stored }
    }

    pub fn window(&self) -> WindowFrame {
        self.stored.window.unwrap_or(WindowFrame::DEFAULT).usable()
    }

    pub fn set_window(&mut self, frame: WindowFrame) {
        self.stored.window = Some(frame);
        self.save();
    }

    pub fn zoom(&self, instance: Uuid) -> f64 {
        self.stored
            .zoom
            .get(&instance)
            .copied()
            .filter(|zoom| ZOOM_STEPS.contains(zoom))
            .unwrap_or(1.0)
    }

    pub fn set_zoom(&mut self, instance: Uuid, zoom: f64) {
        if (zoom - 1.0).abs() < f64::EPSILON {
            self.stored.zoom.remove(&instance);
        } else {
            self.stored.zoom.insert(instance, zoom);
        }
        self.save();
    }

    pub fn forget(&mut self, instance: Uuid) {
        if self.stored.zoom.remove(&instance).is_some() {
            self.save();
        }
    }

    pub fn renumber(&mut self, from: Uuid, to: Uuid) {
        if let Some(zoom) = self.stored.zoom.remove(&from) {
            self.stored.zoom.entry(to).or_insert(zoom);
            self.save();
        }
    }

    pub fn updates_local(&self, instance: Uuid) -> bool {
        let chosen = self.stored.local_updates.as_ref();
        chosen.is_some_and(|chosen| chosen.contains(&instance))
    }

    pub fn set_updates_local(&mut self, instance: Uuid, automatic: bool) {
        let chosen = self.stored.local_updates.get_or_insert_default();
        let changed = if automatic {
            chosen.insert(instance)
        } else {
            chosen.remove(&instance)
        };
        if changed {
            self.save();
        }
    }

    pub fn automatic_updates(&self) -> bool {
        self.stored.automatic_updates.unwrap_or(true)
    }

    pub fn set_automatic_updates(&mut self, automatic: bool) {
        self.stored.automatic_updates = Some(automatic);
        self.save();
    }

    pub fn told_version(&self) -> Option<&str> {
        self.stored.told_version.as_deref()
    }

    pub fn set_told_version(&mut self, version: &str) {
        self.stored.told_version = Some(version.to_owned());
        self.save();
    }

    // What the app keeps here is a convenience: when the disk refuses, the app carries on with what it has.
    fn save(&self) {
        if let Ok(bytes) = serde_json::to_vec_pretty(&self.stored) {
            let _ = files::replace(&self.path, &bytes);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_moves_one_step_and_stops_at_the_ends() {
        assert_eq!(zoom_step(1.0, 1), 1.1);
        assert_eq!(zoom_step(1.0, -1), 0.9);
        assert_eq!(zoom_step(2.0, 1), 2.0);
        assert_eq!(zoom_step(0.5, -1), 0.5);
        assert_eq!(zoom_step(1.3, 1), 1.5);
    }

    #[test]
    fn the_window_and_each_instances_zoom_come_back_after_a_restart() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("settings.json");
        let (a, b) = (Uuid::new_v4(), Uuid::new_v4());
        let mut settings = Settings::open(path.clone());
        assert_eq!(settings.window(), WindowFrame::DEFAULT);
        settings.set_window(WindowFrame {
            width: 900.0,
            height: 700.0,
            maximized: true,
        });
        settings.set_zoom(a, 1.25);
        settings.set_zoom(b, 1.5);
        settings.set_zoom(b, 1.0);
        let reopened = Settings::open(path);
        assert_eq!(
            reopened.window(),
            WindowFrame {
                width: 900.0,
                height: 700.0,
                maximized: true
            }
        );
        assert_eq!(reopened.zoom(a), 1.25);
        assert_eq!(reopened.zoom(b), 1.0);
    }

    #[test]
    fn a_removed_instance_takes_its_zoom_along() {
        let folder = tempfile::tempdir().unwrap();
        let instance = Uuid::new_v4();
        let mut settings = Settings::open(folder.path().join("settings.json"));
        settings.set_zoom(instance, 1.5);
        settings.forget(instance);
        assert_eq!(settings.zoom(instance), 1.0);
    }

    #[test]
    fn a_window_too_small_to_use_or_a_broken_file_falls_back() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("settings.json");
        std::fs::write(&path, br#"{"window":{"width":10,"height":900}}"#).unwrap();
        assert_eq!(
            Settings::open(path.clone()).window(),
            WindowFrame {
                width: 1280.0,
                height: 900.0,
                maximized: false
            }
        );
        std::fs::write(&path, b"{").unwrap();
        assert_eq!(Settings::open(path).window(), WindowFrame::DEFAULT);
    }

    #[test]
    fn updates_install_by_themselves_until_someone_chooses_to_be_asked() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("settings.json");
        let mut settings = Settings::open(path.clone());
        assert!(settings.automatic_updates());
        assert_eq!(settings.told_version(), None);
        settings.set_automatic_updates(false);
        settings.set_told_version("1.4.2");
        let reopened = Settings::open(path.clone());
        assert!(!reopened.automatic_updates());
        assert_eq!(reopened.told_version(), Some("1.4.2"));
        std::fs::write(&path, br#"{"automatic_updates":"no"}"#).unwrap();
        assert!(Settings::open(path).automatic_updates());
    }

    #[test]
    fn a_local_install_updates_by_itself_only_once_somebody_asks_for_it() {
        let (local, work) = (Uuid::new_v4(), Uuid::new_v4());
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("settings.json");
        let mut settings = Settings::open(path.clone());
        assert!(!settings.updates_local(local));
        settings.set_updates_local(local, false);
        assert!(!path.exists(), "nothing changed, so nothing is written");
        settings.set_updates_local(local, true);
        let mut again = Settings::open(path.clone());
        assert!(again.updates_local(local) && !again.updates_local(work));
        again.set_updates_local(local, false);
        assert!(!Settings::open(path).updates_local(local));
    }
}
