use std::path::Path;
use std::time::Duration;

use kaeso_update::{Version, policy};
use serde_json::{Value, json};
use time::OffsetDateTime;

use crate::files;

use super::release;

const FILE: &str = "newest-release.json";
const KEPT: i64 = 6 * 60 * 60;
const TRIED_AGAIN: i64 = 5 * 60;
const WITHIN: Duration = Duration::from_secs(2);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Seen {
    // Where the releases came from.
    source: String,
    version: Option<Version>,
    seen_at: i64,
    tried_at: i64,
}

impl Seen {
    fn read(file: Option<Vec<u8>>, source: &str) -> Seen {
        let json: Value = file
            .and_then(|file| serde_json::from_slice(&file).ok())
            .unwrap_or(Value::Null);
        let text = |key: &str| json.get(key).and_then(Value::as_str);
        let number = |key: &str| json.get(key).and_then(Value::as_i64).unwrap_or(0);
        if text("source") != Some(source) {
            return Seen {
                source: source.to_owned(),
                ..Seen::default()
            };
        }
        Seen {
            source: source.to_owned(),
            version: text("version").and_then(policy::parse_tag),
            seen_at: number("seen_at"),
            tried_at: number("tried_at"),
        }
    }

    // A clock that was set back makes neither last longer.
    fn is_due(&self, now: i64) -> bool {
        let within = |at: i64, limit: i64| (0..limit).contains(&(now - at));
        !within(self.seen_at, KEPT) && !within(self.tried_at, TRIED_AGAIN)
    }

    fn json(&self) -> Value {
        json!({
            "source": self.source,
            "version": self.version.as_ref().map(Version::to_string),
            "seen_at": self.seen_at,
            "tried_at": self.tried_at,
        })
    }
}

// The newest stable release. It is looked up every six hours at most, and one that can't be
// reached right now is the one of the last time.
pub(super) async fn release(root: &Path) -> Option<Version> {
    let source = release::source().ok()?;
    let path = root.join(FILE);
    let mut seen = Seen::read(files::read(&path).ok().flatten(), &source);
    let now = OffsetDateTime::now_utc().unix_timestamp();
    if !seen.is_due(now) {
        return seen.version;
    }
    seen.tried_at = now;
    if let Ok(Some(version)) = tokio::time::timeout(WITHIN, release::newest(&source)).await {
        seen.version = Some(version);
        seen.seen_at = now;
    }
    // Only a cache: the next look asks again when it can't be written.
    let _ = files::replace(&path, seen.json().to_string().as_bytes());
    seen.version
}

pub(super) fn newer(newest: Option<&Version>, installed: Option<&str>) -> Option<String> {
    let newest = newest?;
    let installed = Version::parse(installed?).ok()?;
    (*newest > installed).then(|| newest.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str = "https://example.com/releases";

    fn seen(seen_at: i64, tried_at: i64) -> Seen {
        Seen {
            source: SOURCE.to_owned(),
            version: Some(Version::new(1, 4, 0)),
            seen_at,
            tried_at,
        }
    }

    #[test]
    fn the_newest_release_is_looked_up_again_after_six_hours() {
        let now = 1_800_000_000;
        assert!(!seen(now, now).is_due(now));
        assert!(!seen(now - KEPT + 1, now - KEPT + 1).is_due(now));
        assert!(seen(now - KEPT, now - KEPT).is_due(now));
        assert!(seen(now + 60, now + 60).is_due(now), "the clock went back");
        assert!(!seen(0, now - 60).is_due(now), "it just failed");
        assert!(seen(0, now - TRIED_AGAIN).is_due(now));
    }

    #[test]
    fn what_was_seen_counts_only_for_the_place_it_came_from() {
        let kept = seen(5, 6);
        let file = kept.json().to_string().into_bytes();
        assert_eq!(Seen::read(Some(file.clone()), SOURCE), kept);
        let elsewhere = Seen::read(Some(file), "https://mirror.example.com");
        assert_eq!((elsewhere.version, elsewhere.seen_at), (None, 0));
        assert_eq!(Seen::read(Some(b"{".to_vec()), SOURCE).version, None);
        assert_eq!(Seen::read(None, SOURCE).version, None);
    }

    #[test]
    fn an_update_is_a_release_newer_than_the_installed_one() {
        let newest = Version::new(1, 4, 0);
        assert_eq!(
            newer(Some(&newest), Some("1.3.9")).as_deref(),
            Some("1.4.0")
        );
        for installed in [Some("1.4.0"), Some("1.5.0-rc.1"), Some("odd"), None] {
            assert_eq!(newer(Some(&newest), installed), None, "{installed:?}");
        }
        assert_eq!(newer(None, Some("1.3.9")), None);
    }
}
