use std::{
    fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use time::OffsetDateTime;
use url::Url;
use uuid::Uuid;

use crate::address;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Instance {
    pub id: Uuid,
    pub name: String,
    pub url: Url,
    #[serde(with = "time::serde::rfc3339")]
    pub added_at: OffsetDateTime,
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub last_opened_at: Option<OffsetDateTime>,
}

impl Instance {
    pub fn host(&self) -> String {
        address::label(&self.url)
    }

    pub fn owns(&self, other: &Url) -> bool {
        address::same_origin(&self.url, other)
    }
}

const VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct File {
    version: u32,
    instances: Vec<Value>,
}

/// The instances a person added, in their order, kept in one JSON file. Everything that reads or writes the file is here.
#[derive(Debug)]
pub struct InstanceStore {
    path: PathBuf,
    instances: Vec<Instance>,
    unreadable: Vec<Value>,
}

impl InstanceStore {
    pub fn open(path: PathBuf) -> Self {
        let (instances, unreadable) = read(&path);
        Self {
            path,
            instances,
            unreadable,
        }
    }

    pub fn all(&self) -> &[Instance] {
        &self.instances
    }

    pub fn get(&self, id: Uuid) -> Option<&Instance> {
        self.instances.iter().find(|instance| instance.id == id)
    }

    pub fn owner_of(&self, url: &Url) -> Option<&Instance> {
        self.instances.iter().find(|instance| instance.owns(url))
    }

    pub fn most_recent(&self) -> Option<&Instance> {
        self.instances
            .iter()
            .filter(|instance| instance.last_opened_at.is_some())
            .max_by_key(|instance| instance.last_opened_at)
    }

    pub fn add(&mut self, url: Url, name: Option<&str>, now: OffsetDateTime) -> io::Result<Uuid> {
        if let Some(known) = self.owner_of(&url) {
            return Ok(known.id);
        }
        let name = name
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map_or_else(|| address::suggested_name(&url), str::to_owned);
        let id = Uuid::new_v4();
        self.instances.push(Instance {
            id,
            name,
            url,
            added_at: now,
            last_opened_at: None,
        });
        self.save().map(|()| id)
    }

    pub fn rename(&mut self, id: Uuid, name: &str) -> io::Result<()> {
        let name = name.trim();
        match self.instances.iter_mut().find(|instance| instance.id == id) {
            Some(instance) if !name.is_empty() => {
                instance.name = name.to_owned();
                self.save()
            }
            _ => Ok(()),
        }
    }

    pub fn remove(&mut self, id: Uuid) -> io::Result<()> {
        let before = self.instances.clone();
        self.instances.retain(|instance| instance.id != id);
        self.save().inspect_err(|_| self.instances = before)
    }

    pub fn reorder(&mut self, id: Uuid, to: usize) -> io::Result<()> {
        let Some(from) = self.instances.iter().position(|instance| instance.id == id) else {
            return Ok(());
        };
        let moved = self.instances.remove(from);
        self.instances.insert(to.min(self.instances.len()), moved);
        self.save()
    }

    pub fn opened(&mut self, id: Uuid, now: OffsetDateTime) -> io::Result<()> {
        match self.instances.iter_mut().find(|instance| instance.id == id) {
            Some(instance) => {
                instance.last_opened_at = Some(now);
                self.save()
            }
            None => Ok(()),
        }
    }

    // An entry a newer version wrote and this one can't read is written back as it was, after the ones it can.
    fn save(&self) -> io::Result<()> {
        let mut instances = Vec::with_capacity(self.instances.len() + self.unreadable.len());
        for instance in &self.instances {
            instances.push(serde_json::to_value(instance)?);
        }
        instances.extend(self.unreadable.iter().cloned());
        write(
            &self.path,
            &serde_json::to_vec_pretty(&File {
                version: VERSION,
                instances,
            })?,
        )
    }
}

fn read(path: &Path) -> (Vec<Instance>, Vec<Value>) {
    let Ok(text) = fs::read(path) else {
        return (Vec::new(), Vec::new());
    };
    match serde_json::from_slice::<File>(&text) {
        Ok(file) if file.version == VERSION => {
            let mut instances: Vec<Instance> = Vec::new();
            let mut unreadable = Vec::new();
            for entry in file.instances {
                match serde_json::from_value::<Instance>(entry.clone()) {
                    Ok(instance) if !instances.iter().any(|known| known.id == instance.id) => {
                        instances.push(instance)
                    }
                    _ => unreadable.push(entry),
                }
            }
            (instances, unreadable)
        }
        _ => {
            // A file of another version or a broken write stays beside the new one until someone looks at it.
            let aside = path.with_extension("unreadable.json");
            if !aside.exists() {
                let _ = fs::copy(path, aside);
            }
            (Vec::new(), Vec::new())
        }
    }
}

/// Writes beside the file and renames over it, so a crash mid-write never leaves half a file.
pub fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let partial = path.with_extension("partial");
    fs::write(&partial, bytes)?;
    fs::rename(partial, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(text: &str) -> Url {
        address::normalize(text).unwrap()
    }

    fn at(seconds: i64) -> OffsetDateTime {
        OffsetDateTime::from_unix_timestamp(1_800_000_000 + seconds).unwrap()
    }

    fn names(store: &InstanceStore) -> Vec<&str> {
        store
            .all()
            .iter()
            .map(|instance| instance.name.as_str())
            .collect()
    }

    #[test]
    fn an_instance_whose_removal_can_not_be_saved_stays() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("instances.json");
        let mut store = InstanceStore::open(path.clone());
        let first = store.add(url("kaeso.example.com"), None, at(0)).unwrap();
        let second = store.add(url("localhost:3000"), None, at(1)).unwrap();
        fs::create_dir(path.with_extension("partial")).unwrap();
        assert!(store.remove(first).is_err());
        assert!(store.get(first).is_some());
        fs::remove_dir(path.with_extension("partial")).unwrap();
        store.opened(second, at(2)).unwrap();
        assert!(InstanceStore::open(path).get(first).is_some());
    }

    #[test]
    fn an_added_instance_is_there_after_a_restart_with_its_name_and_order() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("instances.json");
        let mut store = InstanceStore::open(path.clone());
        assert!(store.all().is_empty());
        let first = store.add(url("kaeso.example.com"), None, at(0)).unwrap();
        let second = store
            .add(url("localhost:3000"), Some("  Local  "), at(1))
            .unwrap();
        assert_eq!(names(&store), ["Example", "Local"]);
        store.rename(first, " Production ").unwrap();
        store.rename(second, "   ").unwrap();
        store.reorder(second, 0).unwrap();
        store.opened(first, at(5)).unwrap();

        let reopened = InstanceStore::open(path);
        assert_eq!(names(&reopened), ["Local", "Production"]);
        assert_eq!(reopened.get(first).unwrap().last_opened_at, Some(at(5)));
        assert_eq!(reopened.get(first).unwrap().host(), "kaeso.example.com");
        assert_eq!(
            reopened.most_recent().map(|instance| instance.id),
            Some(first)
        );
    }

    #[test]
    fn an_address_is_added_once() {
        let folder = tempfile::tempdir().unwrap();
        let mut store = InstanceStore::open(folder.path().join("instances.json"));
        let first = store
            .add(url("https://kaeso.example.com"), None, at(0))
            .unwrap();
        assert_eq!(
            store
                .add(url("kaeso.example.com:443/orgs"), Some("Again"), at(1))
                .unwrap(),
            first
        );
        assert_eq!(names(&store), ["Example"]);
        assert_eq!(
            store
                .owner_of(&Url::parse("https://kaeso.example.com/settings").unwrap())
                .map(|instance| instance.id),
            Some(first)
        );
        assert!(
            store
                .owner_of(&Url::parse("https://sso.example.com").unwrap())
                .is_none()
        );
    }

    #[test]
    fn a_removed_instance_is_gone_and_the_others_keep_their_order() {
        let folder = tempfile::tempdir().unwrap();
        let mut store = InstanceStore::open(folder.path().join("instances.json"));
        let ids: Vec<Uuid> = ["a.example.com", "b.example.com", "c.example.com"]
            .iter()
            .map(|host| store.add(url(host), Some(host), at(0)).unwrap())
            .collect();
        store.remove(ids[1]).unwrap();
        assert_eq!(names(&store), ["a.example.com", "c.example.com"]);
        store.reorder(ids[0], 9).unwrap();
        assert_eq!(names(&store), ["c.example.com", "a.example.com"]);
    }

    #[test]
    fn an_entry_this_version_cannot_read_survives_the_next_save() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("instances.json");
        let newer = serde_json::json!({ "id": "not-an-id", "name": "From a newer version", "address": "https://later.example.com" });
        let known = serde_json::json!({ "id": Uuid::new_v4(), "name": "Example", "url": "https://kaeso.example.com/", "added_at": "2026-01-01T00:00:00Z" });
        fs::write(
            &path,
            serde_json::to_vec(&serde_json::json!({ "version": 1, "instances": [newer, known] }))
                .unwrap(),
        )
        .unwrap();

        let mut store = InstanceStore::open(path.clone());
        assert_eq!(names(&store), ["Example"]);
        store.add(url("localhost:3000"), None, at(0)).unwrap();

        let written: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        let entries = written["instances"].as_array().unwrap();
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[2], newer);
    }

    #[test]
    fn a_file_that_cannot_be_read_is_set_aside_not_overwritten() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("instances.json");
        for broken in ["{ not json", r#"{"version": 2, "instances": []}"#] {
            fs::write(&path, broken).unwrap();
            let mut store = InstanceStore::open(path.clone());
            assert!(store.all().is_empty());
            store.add(url("kaeso.example.com"), None, at(0)).unwrap();
            assert_eq!(
                fs::read_to_string(path.with_extension("unreadable.json")).unwrap(),
                "{ not json"
            );
        }
    }
}
