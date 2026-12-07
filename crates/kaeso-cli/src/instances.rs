use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use time::OffsetDateTime;
use url::Url;
use uuid::Uuid;

use crate::address;
use crate::error::{Code, Failure, Outcome};
use crate::files;
use crate::i18n::tr;
use crate::paths::{INSTANCES_FILE, INSTANCES_LOCK};

pub const VERSION: u32 = 1;
pub const INSTANCE_VAR: &str = "KAESO_INSTANCE";
const MAX_NAME: usize = 100;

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

// The file holds an instance's address as its origin, without a path or a final slash, which
// is how the desktop apps write it too.
mod origin {
    use serde::{Deserialize, Deserializer, Serializer};
    use url::Url;

    pub(super) fn serialize<S: Serializer>(url: &Url, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(&crate::address::origin(url))
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Url, D::Error> {
        let raw = String::deserialize(from)?;
        crate::address::normalize(&raw).map_err(|e| serde::de::Error::custom(e.message))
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
        self.current
            .and_then(|id| self.instances.iter().find(|i| i.id == id))
    }

    pub fn of_origin(&self, url: &Url) -> Option<&Instance> {
        self.instances
            .iter()
            .find(|i| i.url.origin() == url.origin())
    }

    // An instance is named by its id, its name or its address; names compare without case.
    pub fn find(&self, wanted: &str) -> Outcome<&Instance> {
        let wanted = wanted.trim();
        if let Ok(id) = wanted.parse::<Uuid>()
            && let Some(found) = self.instances.iter().find(|i| i.id == id)
        {
            return Ok(found);
        }
        if wanted.contains("://")
            && let Ok(url) = address::normalize(wanted)
            && let Some(found) = self.of_origin(&url)
        {
            return Ok(found);
        }
        let lower = wanted.to_lowercase();
        let named: Vec<&Instance> = self
            .instances
            .iter()
            .filter(|i| i.name.to_lowercase() == lower)
            .collect();
        if let [one] = named.as_slice() {
            return Ok(one);
        }
        if named.len() > 1 {
            return Err(Failure::new(
                Code::NoInstance,
                tr!(
                    "More than one instance is called \"{wanted}\".",
                    "Mehr als eine Instanz heißt „{wanted}“.",
                    "有多个实例名为“{wanted}”。"
                ),
            )
            .hint(tr!(
                "Name it by its address or its id from `kaeso instance list --json`.",
                "Nennen Sie sie bei ihrer Adresse oder ihrer ID aus `kaeso instance list --json`.",
                "请用地址或 `kaeso instance list --json` 中的 ID 指定它。"
            )));
        }
        if let Ok(url) = address::normalize(wanted)
            && let Some(found) = self.of_origin(&url)
        {
            return Ok(found);
        }
        if let Some(found) = self.instances.iter().find(|i| i.host() == lower) {
            return Ok(found);
        }
        let on_host: Vec<&Instance> = self
            .instances
            .iter()
            .filter(|i| i.url.host_str() == Some(lower.as_str()))
            .collect();
        if let [one] = on_host.as_slice() {
            return Ok(one);
        }
        Err(Failure::new(
            Code::NoInstance,
            tr!(
                "No instance \"{wanted}\" is in your list.",
                "Keine Instanz „{wanted}“ steht in Ihrer Liste.",
                "您的列表中没有实例“{wanted}”。"
            ),
        )
        .hint(tr!(
            "See your instances with `kaeso instance list`, or add one with `kaeso instance add <address>`.",
            "Ihre Instanzen zeigt `kaeso instance list`; `kaeso instance add <Adresse>` fügt eine hinzu.",
            "用 `kaeso instance list` 查看实例，或用 `kaeso instance add <地址>` 添加。"
        )))
    }
}

pub fn valid_name(raw: &str) -> Outcome<String> {
    let name = raw.trim();
    if name.is_empty() || name.chars().count() > MAX_NAME || name.chars().any(char::is_control) {
        return Err(Failure::usage(tr!(
            "An instance's name has 1 to {MAX_NAME} characters on one line.",
            "Der Name einer Instanz hat 1 bis {MAX_NAME} Zeichen in einer Zeile.",
            "实例名称为 1 到 {MAX_NAME} 个字符，且只占一行。"
        )));
    }
    Ok(name.to_owned())
}

#[derive(Clone, Debug)]
pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn at(dir: PathBuf) -> Store {
        Store { dir }
    }

    pub fn path(&self) -> PathBuf {
        self.dir.join(INSTANCES_FILE)
    }

    pub fn load(&self) -> Outcome<List> {
        let path = self.path();
        match files::read(&path)? {
            Some(bytes) => parse(&path, &bytes),
            None => Ok(List::default()),
        }
    }

    pub fn change<T>(&self, change: impl FnOnce(&mut List) -> Outcome<T>) -> Outcome<T> {
        let _lock = files::lock(&self.dir, INSTANCES_LOCK)?;
        let mut list = self.load()?;
        let before = list.clone();
        let result = change(&mut list)?;
        if list != before {
            let mut content =
                serde_json::to_vec_pretty(&list).map_err(|e| Failure::failed(e.to_string()))?;
            content.push(b'\n');
            files::replace(&self.path(), &content)?;
        }
        Ok(result)
    }
}

fn parse(path: &Path, bytes: &[u8]) -> Outcome<List> {
    let shown = path.display();
    let version = serde_json::from_slice::<Value>(bytes)
        .ok()
        .and_then(|v| v.get("version").and_then(Value::as_u64));
    if version.is_some_and(|v| v > u64::from(VERSION)) {
        return Err(Failure::failed(tr!(
            "A newer Kaeso wrote your instance list ({shown}); this kaeso can't read it.",
            "Ein neueres Kaeso hat Ihre Instanzliste geschrieben ({shown}); dieses kaeso kann sie nicht lesen.",
            "您的实例列表（{shown}）由较新的 Kaeso 写入，此 kaeso 无法读取。"
        ))
        .hint(tr!(
            "Update kaeso to the newest version.",
            "Aktualisieren Sie kaeso auf die neueste Version.",
            "请将 kaeso 更新到最新版本。"
        )));
    }
    serde_json::from_slice::<List>(bytes)
        .ok()
        .filter(|list| list.version == VERSION)
        .ok_or_else(|| {
            Failure::failed(tr!(
                "Your instance list ({shown}) can't be read; kaeso left it as it is.",
                "Ihre Instanzliste ({shown}) ist nicht lesbar; kaeso hat sie unverändert gelassen.",
                "无法读取您的实例列表（{shown}）；kaeso 未改动它。"
            ))
            .hint(tr!(
                "Repair the file, or move it away to start with an empty list.",
                "Reparieren Sie die Datei oder verschieben Sie sie, um mit einer leeren Liste zu beginnen.",
                "请修复该文件，或将其移走以从空列表开始。"
            ))
        })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]
    use super::*;

    fn store(name: &str) -> Store {
        let dir = std::env::temp_dir().join(format!("kaeso-cli-{name}-{}", Uuid::now_v7()));
        Store::at(dir)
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

    #[test]
    fn a_full_address_names_its_own_instance_before_one_called_like_it() {
        let owner = instance("Acme", "kaeso.example.com");
        let list = List {
            instances: vec![
                instance("https://kaeso.example.com", "other.example.com"),
                owner.clone(),
            ],
            ..List::default()
        };
        assert_eq!(list.find("https://kaeso.example.com").unwrap().id, owner.id);
    }

    #[test]
    fn a_missing_file_is_an_empty_list_and_a_change_writes_version_one() {
        let store = store("empty");
        assert_eq!(store.load().unwrap(), List::default());
        let added = instance("Acme", "kaeso.example.com");
        store
            .change(|list| {
                list.current = Some(added.id);
                list.instances.push(added.clone());
                Ok(())
            })
            .unwrap();
        let written: Value = serde_json::from_slice(&std::fs::read(store.path()).unwrap()).unwrap();
        assert_eq!(
            written,
            serde_json::json!({
                "version": 1,
                "current": added.id,
                "instances": [{
                    "id": added.id,
                    "name": "Acme",
                    "url": "https://kaeso.example.com",
                    "added_at": "2026-12-07T10:00:00Z",
                    "last_opened_at": null,
                }],
            })
        );
        assert_eq!(store.load().unwrap().current().unwrap().name, "Acme");
    }

    #[test]
    fn fields_of_other_writers_survive_a_change() {
        let store = store("extra");
        std::fs::create_dir_all(&store.dir).unwrap();
        std::fs::write(
            store.path(),
            r#"{"version":1,"current":null,"app":{"zoom":1.1},"instances":[{"id":"0193a1c2-0000-7000-8000-000000000001","name":"Acme","url":"https://kaeso.example.com","added_at":"2026-12-07T10:00:00+01:00","zoom":1.25}]}"#,
        )
        .unwrap();
        store
            .change(|list| {
                list.instances[0].name = "Acme Labs".to_owned();
                Ok(())
            })
            .unwrap();
        let written: Value = serde_json::from_slice(&std::fs::read(store.path()).unwrap()).unwrap();
        assert_eq!(written["app"]["zoom"], 1.1);
        assert_eq!(written["instances"][0]["zoom"], 1.25);
        assert_eq!(written["instances"][0]["name"], "Acme Labs");
    }

    #[test]
    fn a_newer_or_broken_file_is_refused_and_left_alone() {
        for (content, says) in [
            (r#"{"version":2,"instances":[]}"#, "newer Kaeso"),
            (r#"{"version":1,"instances":"#, "can't be read"),
            (r#"{"instances":[]}"#, "can't be read"),
        ] {
            let store = store("refused");
            std::fs::create_dir_all(&store.dir).unwrap();
            std::fs::write(store.path(), content).unwrap();
            let e = store.change(|list| {
                list.instances.clear();
                list.current = Some(Uuid::now_v7());
                Ok(())
            });
            assert!(e.unwrap_err().message.contains(says));
            assert_eq!(std::fs::read_to_string(store.path()).unwrap(), content);
        }
    }

    #[test]
    fn an_instance_is_found_by_id_name_or_address() {
        let mut list = List::default();
        list.instances.push(instance("Acme", "kaeso.example.com"));
        list.instances.push(instance("Local", "localhost:8080"));
        let id = list.instances[0].id;
        assert_eq!(list.find(&id.to_string()).unwrap().name, "Acme");
        assert_eq!(list.find("acme").unwrap().name, "Acme");
        assert_eq!(
            list.find("https://kaeso.example.com/orgs").unwrap().name,
            "Acme"
        );
        assert_eq!(list.find("kaeso.example.com").unwrap().name, "Acme");
        assert_eq!(list.find("localhost:8080").unwrap().name, "Local");
        assert_eq!(list.find("localhost").unwrap().name, "Local");
        assert_eq!(list.find("nope").unwrap_err().code, Code::NoInstance);
        list.instances.push(instance("Other", "localhost:9090"));
        assert_eq!(list.find("localhost").unwrap_err().code, Code::NoInstance);
        list.instances.push(instance("ACME", "other.example.com"));
        assert!(
            list.find("acme")
                .unwrap_err()
                .message
                .contains("More than one")
        );
    }

    #[test]
    fn writers_at_the_same_time_lose_no_change() {
        let store = store("concurrent");
        let threads: Vec<_> = (0..8)
            .map(|n| {
                let store = store.clone();
                std::thread::spawn(move || {
                    for m in 0..5 {
                        store
                            .change(|list| {
                                list.instances
                                    .push(instance(&format!("i{n}-{m}"), "kaeso.example.com"));
                                Ok(())
                            })
                            .unwrap();
                    }
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        assert_eq!(store.load().unwrap().instances.len(), 40);
    }

    #[test]
    fn names_are_trimmed_and_kept_to_one_short_line() {
        assert_eq!(valid_name("  Acme ").unwrap(), "Acme");
        assert!(valid_name(" ").is_err());
        assert!(valid_name("a\nb").is_err());
        assert!(valid_name(&"x".repeat(101)).is_err());
    }
}
