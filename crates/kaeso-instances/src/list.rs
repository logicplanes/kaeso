use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use time::OffsetDateTime;
use url::Url;
use uuid::Uuid;

use crate::paths::{INSTANCES_FILE, INSTANCES_LOCK};
use crate::{Error, address, files};

pub const VERSION: u32 = 1;

// Fields this version doesn't know stay as they are in `extra`, so a desktop app or a newer
// kaeso can keep its own beside these without a writer of this version erasing them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Instance {
    pub id: Uuid,
    pub name: String,
    #[serde(with = "origin")]
    pub url: Url,
    #[serde(with = "time::serde::rfc3339")]
    pub added_at: OffsetDateTime,
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub last_opened_at: Option<OffsetDateTime>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

// The file holds an instance's address as its origin, without a path or a final slash.
mod origin {
    use serde::{Deserialize, Deserializer, Serializer};
    use url::Url;

    pub(super) fn serialize<S: Serializer>(url: &Url, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(&crate::address::origin(url))
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Url, D::Error> {
        let raw = String::deserialize(from)?;
        crate::address::normalize(&raw).map_err(serde::de::Error::custom)
    }
}

impl Instance {
    pub fn origin(&self) -> String {
        address::origin(&self.url)
    }

    pub fn host(&self) -> String {
        address::label(&self.url)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct List {
    pub version: u32,
    #[serde(default)]
    pub current: Option<Uuid>,
    #[serde(default)]
    pub instances: Vec<Instance>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for List {
    fn default() -> List {
        List {
            version: VERSION,
            current: None,
            instances: Vec::new(),
            extra: Map::new(),
        }
    }
}

impl List {
    pub fn current(&self) -> Option<&Instance> {
        self.current.and_then(|id| self.get(id))
    }

    pub fn get(&self, id: Uuid) -> Option<&Instance> {
        self.instances.iter().find(|i| i.id == id)
    }

    pub fn of_origin(&self, url: &Url) -> Option<&Instance> {
        self.instances
            .iter()
            .find(|i| address::same_origin(&i.url, url))
    }
}

#[derive(Clone, Debug)]
pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn at(dir: PathBuf) -> Store {
        Store { dir }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn path(&self) -> PathBuf {
        self.dir.join(INSTANCES_FILE)
    }

    pub fn load(&self) -> Result<List, Error> {
        let path = self.path();
        match files::read(&path)? {
            Some(bytes) => parse(&path, &bytes),
            None => Ok(List::default()),
        }
    }

    // One read-change-write under the lock every writer takes, so no writer's change is lost.
    pub fn change<T, E: From<Error>>(
        &self,
        change: impl FnOnce(&mut List) -> Result<T, E>,
    ) -> Result<T, E> {
        let _lock = files::lock(&self.dir, INSTANCES_LOCK)?;
        let mut list = self.load()?;
        let before = list.clone();
        let result = change(&mut list)?;
        if list != before {
            let path = self.path();
            let mut content = serde_json::to_vec_pretty(&list)
                .map_err(|e| Error::file(&path, std::io::Error::other(e)))?;
            content.push(b'\n');
            files::replace(&path, &content)?;
        }
        Ok(result)
    }
}

fn parse(path: &Path, bytes: &[u8]) -> Result<List, Error> {
    let version = serde_json::from_slice::<Value>(bytes)
        .ok()
        .and_then(|v| v.get("version").and_then(Value::as_u64));
    if version.is_some_and(|v| v > u64::from(VERSION)) {
        return Err(Error::Newer {
            path: path.to_owned(),
        });
    }
    serde_json::from_slice::<List>(bytes)
        .ok()
        .filter(|list| list.version == VERSION)
        .ok_or_else(|| Error::Broken {
            path: path.to_owned(),
        })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]
    use serde_json::json;

    use super::*;

    const WRITER_DIR: &str = "KAESO_INSTANCES_TEST_WRITER_DIR";
    const WRITER_NAME: &str = "KAESO_INSTANCES_TEST_WRITER_NAME";

    fn store(name: &str) -> Store {
        Store::at(std::env::temp_dir().join(format!("kaeso-instances-{name}-{}", Uuid::now_v7())))
    }

    fn instance(name: &str, address: &str) -> Instance {
        Instance {
            id: Uuid::now_v7(),
            name: name.to_owned(),
            url: address::normalize(address).unwrap(),
            added_at: time::macros::datetime!(2026-12-07 10:00:00 UTC),
            last_opened_at: None,
            extra: Map::new(),
        }
    }

    fn add(store: &Store, name: &str) {
        store
            .change(|list| {
                list.instances.push(instance(name, "kaeso.example.com"));
                Ok::<(), Error>(())
            })
            .unwrap();
    }

    #[test]
    fn a_missing_file_is_an_empty_list_and_an_address_is_written_as_its_origin() {
        let store = store("empty");
        assert_eq!(store.load().unwrap(), List::default());
        let added = instance("Acme", "https://Kaeso.Example.com/orgs");
        store
            .change(|list| {
                list.instances.push(added.clone());
                Ok::<(), Error>(())
            })
            .unwrap();
        let written: Value = serde_json::from_slice(&std::fs::read(store.path()).unwrap()).unwrap();
        assert_eq!(
            written,
            json!({
                "version": 1,
                "current": null,
                "instances": [{
                    "id": added.id,
                    "name": "Acme",
                    "url": "https://kaeso.example.com",
                    "added_at": "2026-12-07T10:00:00Z",
                    "last_opened_at": null,
                }],
            })
        );
    }

    #[test]
    fn a_change_that_changes_nothing_writes_nothing() {
        let store = store("unchanged");
        store.change(|_| Ok::<(), Error>(())).unwrap();
        assert!(!store.path().exists());
    }

    #[test]
    fn fields_of_other_writers_survive_a_change() {
        let store = store("extra");
        std::fs::create_dir_all(store.dir()).unwrap();
        let id = Uuid::now_v7();
        let file = json!({
            "version": 1,
            "current": id,
            "theme": "dark",
            "instances": [{
                "id": id,
                "name": "Acme",
                "url": "https://kaeso.example.com",
                "added_at": "2026-12-07T10:00:00Z",
                "color": { "accent": "blue" },
            }],
        });
        std::fs::write(store.path(), file.to_string()).unwrap();
        add(&store, "Second");
        let written: Value = serde_json::from_slice(&std::fs::read(store.path()).unwrap()).unwrap();
        assert_eq!(written["theme"], "dark");
        assert_eq!(written["current"], json!(id));
        assert_eq!(written["instances"][0]["color"]["accent"], "blue");
        assert_eq!(written["instances"][1]["name"], "Second");
    }

    #[test]
    fn a_newer_or_broken_file_is_refused_and_left_alone() {
        for (content, newer) in [
            (r#"{"version":2,"instances":[],"shape":"new"}"#, true),
            (r#"{"version":1,"instances":[{"id":"x"}]}"#, false),
            ("{ not json", false),
        ] {
            let store = store("refused");
            std::fs::create_dir_all(store.dir()).unwrap();
            std::fs::write(store.path(), content).unwrap();
            let refused = store
                .change(|list| {
                    list.current = None;
                    list.instances.clear();
                    Ok::<(), Error>(())
                })
                .unwrap_err();
            assert_eq!(matches!(refused, Error::Newer { .. }), newer, "{content}");
            assert_eq!(matches!(refused, Error::Broken { .. }), !newer, "{content}");
            assert_eq!(std::fs::read_to_string(store.path()).unwrap(), content);
        }
    }

    #[test]
    fn writers_in_one_process_lose_no_change() {
        let store = store("threads");
        let threads: Vec<_> = (0..8)
            .map(|n| {
                let store = store.clone();
                std::thread::spawn(move || {
                    for m in 0..5 {
                        add(&store, &format!("i{n}-{m}"));
                    }
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        assert_eq!(store.load().unwrap().instances.len(), 40);
    }

    // Run again by the test below as one of several programs that write the same file.
    #[test]
    fn one_writer_among_programs() {
        let (Some(dir), Ok(name)) = (std::env::var_os(WRITER_DIR), std::env::var(WRITER_NAME))
        else {
            return;
        };
        let store = Store::at(dir.into());
        for m in 0..10 {
            add(&store, &format!("{name}-{m}"));
        }
    }

    #[test]
    fn writers_in_several_programs_lose_no_change_and_readers_never_see_half_a_file() {
        let store = store("programs");
        let writers: Vec<_> = (0..6)
            .map(|n| {
                std::process::Command::new(std::env::current_exe().unwrap())
                    .args(["--exact", "list::tests::one_writer_among_programs"])
                    .env(WRITER_DIR, store.dir())
                    .env(WRITER_NAME, format!("w{n}"))
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn()
                    .unwrap()
            })
            .collect();
        for mut writer in writers {
            while writer.try_wait().unwrap().is_none() {
                store.load().unwrap();
            }
            assert!(writer.wait().unwrap().success());
        }
        let list = store.load().unwrap();
        assert_eq!(list.instances.len(), 60);
        let names: std::collections::BTreeSet<_> = list.instances.iter().map(|i| &i.name).collect();
        assert_eq!(names.len(), 60);
        let leftovers = std::fs::read_dir(store.dir())
            .unwrap()
            .filter(|entry| {
                let name = entry.as_ref().unwrap().file_name();
                name.to_string_lossy().ends_with(".tmp")
            })
            .count();
        assert_eq!(leftovers, 0);
    }
}
