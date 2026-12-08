use std::fs;
use std::path::{Path, PathBuf};

pub use kaeso_instances::Instance;
use kaeso_instances::{Error, List, Store, address, sign_in};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use time::OffsetDateTime;
use url::Url;
use uuid::Uuid;

/// Why the shared list can't be used right now. The app never writes over a list it can't read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Trouble {
    Newer,
    Broken,
    Unusable,
}

impl From<&Error> for Trouble {
    fn from(error: &Error) -> Self {
        match error {
            Error::Newer { .. } => Self::Newer,
            Error::Broken { .. } => Self::Broken,
            Error::File { .. } | Error::Busy { .. } => Self::Unusable,
        }
    }
}

/// Why a change a person asked for wasn't made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Refused {
    Taken,
    Unsaved,
}

impl From<Error> for Refused {
    fn from(_: Error) -> Self {
        Self::Unsaved
    }
}

/// What a look at the file found: whether anything a person sees changed, and the instances that left the list.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Seen {
    pub changed: bool,
    pub gone: Vec<Uuid>,
}

/// The app's former list, of which one instance now lives under the id the shared list already had for its address.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Adopted {
    pub renumbered: Vec<(Uuid, Uuid)>,
}

#[derive(Deserialize)]
struct Former {
    version: u32,
    instances: Vec<Value>,
}

const FORMER_VERSION: u32 = 1;

/// The instances a person added, in their order, in the file the app shares with the `kaeso` command and the app
/// for Mac. Everything that reads or writes the file is here; `list` is what the app last read or wrote.
#[derive(Debug)]
pub struct InstanceStore {
    shared: Store,
    list: List,
    trouble: Option<Trouble>,
    left: Vec<Uuid>,
}

fn seconds(now: OffsetDateTime) -> OffsetDateTime {
    now.replace_nanosecond(0).unwrap_or(now)
}

fn used(list: &List, name: &str) -> bool {
    let lower = name.to_lowercase();
    list.instances
        .iter()
        .any(|known| known.name.to_lowercase() == lower)
}

fn free_name(list: &List, url: &Url) -> String {
    let used = |name: &str| used(list, name);
    let host = address::label(url);
    [address::suggested_name(url), host.clone()]
        .into_iter()
        .chain((2..).map(|n| format!("{host} {n}")))
        .find(|name| !used(name))
        .unwrap_or(host)
}

impl InstanceStore {
    pub fn open(folder: PathBuf) -> Self {
        let shared = Store::at(folder);
        let (list, trouble) = match shared.load() {
            Ok(list) => (list, None),
            Err(error) => (List::default(), Some(Trouble::from(&error))),
        };
        Self {
            shared,
            list,
            trouble,
            left: Vec::new(),
        }
    }

    pub fn folder(&self) -> &Path {
        self.shared.dir()
    }

    pub fn path(&self) -> PathBuf {
        self.shared.path()
    }

    pub const fn trouble(&self) -> Option<Trouble> {
        self.trouble
    }

    pub fn all(&self) -> &[Instance] {
        &self.list.instances
    }

    pub fn get(&self, id: Uuid) -> Option<&Instance> {
        self.list.get(id)
    }

    pub fn owner_of(&self, url: &Url) -> Option<&Instance> {
        self.list.of_origin(url)
    }

    pub fn most_recent(&self) -> Option<&Instance> {
        self.all()
            .iter()
            .filter(|instance| instance.last_opened_at.is_some())
            .max_by_key(|instance| instance.last_opened_at)
    }

    /// Reads the file again, for the changes the `kaeso` command or another app made. A file that stopped being
    /// readable keeps the instances the app has, so no browsing data is deleted for a list nobody can read.
    /// A list without its file, moved aside for a repair or looked for in another folder, takes no instance's data
    /// with it.
    pub fn absent(&self) -> bool {
        !self.path().exists()
    }

    pub fn refresh(&mut self) -> Seen {
        match self.shared.load() {
            Ok(list) => {
                let absent = self.absent();
                let mut seen = self.took(list);
                if absent {
                    seen.gone.clear();
                }
                seen.gone.append(&mut self.left);
                seen.changed |= !seen.gone.is_empty();
                seen
            }
            Err(error) => {
                let trouble = Some(Trouble::from(&error));
                let changed = trouble != self.trouble;
                self.trouble = trouble;
                Seen {
                    changed,
                    gone: Vec::new(),
                }
            }
        }
    }

    fn took(&mut self, list: List) -> Seen {
        let gone = self
            .all()
            .iter()
            .map(|instance| instance.id)
            .filter(|id| list.get(*id).is_none())
            .collect();
        let changed = self.trouble.is_some() || list != self.list;
        self.list = list;
        self.trouble = None;
        Seen { changed, gone }
    }

    // One read-change-write under the file's lock: the change is made to what is on disk now, never to what the app
    // read earlier, so it can't undo what another program wrote in between.
    fn change<T>(&mut self, change: impl FnOnce(&mut List) -> T) -> Result<T, Error> {
        let written = self.shared.change(|list| {
            let result = change(list);
            Ok::<_, Error>((result, list.clone()))
        });
        match written {
            Ok((result, list)) => {
                // The write may be the first to read what the command removed; the next look still reports it.
                let mut seen = self.took(list);
                self.left.append(&mut seen.gone);
                Ok(result)
            }
            Err(error) => {
                self.trouble = Some(Trouble::from(&error));
                Err(error)
            }
        }
    }

    /// A new instance becomes the one `kaeso` commands go to only when none is, as when the command adds one.
    pub fn add(&mut self, url: Url, now: OffsetDateTime) -> Result<Uuid, Error> {
        self.change(|list| {
            if let Some(known) = list.of_origin(&url) {
                return known.id;
            }
            let id = Uuid::new_v4();
            list.instances.push(Instance {
                id,
                name: free_name(list, &url),
                url,
                added_at: seconds(now),
                last_opened_at: None,
                extra: serde_json::Map::new(),
            });
            if list.current().is_none() {
                list.current = Some(id);
            }
            id
        })
    }

    /// The `kaeso` command finds an instance by its name, so no two share one.
    pub fn rename(&mut self, id: Uuid, name: &str) -> Result<(), Refused> {
        let name = name.trim();
        if name.is_empty() {
            return Ok(());
        }
        let lower = name.to_lowercase();
        let free = self.change(|list| {
            if list
                .instances
                .iter()
                .any(|known| known.id != id && known.name.to_lowercase() == lower)
            {
                return false;
            }
            if let Some(instance) = list.instances.iter_mut().find(|known| known.id == id) {
                name.clone_into(&mut instance.name);
            }
            true
        })?;
        if free { Ok(()) } else { Err(Refused::Taken) }
    }

    /// Takes the instance off the list and deletes the sign-in the `kaeso` command kept for it.
    pub fn remove(&mut self, id: Uuid) -> Result<(), Error> {
        self.change(|list| {
            list.instances.retain(|instance| instance.id != id);
            if list.current == Some(id) {
                list.current = None;
            }
        })?;
        let _ = sign_in::forget(self.folder(), id);
        Ok(())
    }

    pub fn reorder(&mut self, id: Uuid, to: usize) -> Result<(), Error> {
        self.change(|list| {
            if let Some(from) = list.instances.iter().position(|known| known.id == id) {
                let moved = list.instances.remove(from);
                list.instances.insert(to.min(list.instances.len()), moved);
            }
        })
    }

    pub fn opened(&mut self, id: Uuid, now: OffsetDateTime) -> Result<(), Error> {
        self.change(|list| {
            if let Some(instance) = list.instances.iter_mut().find(|known| known.id == id) {
                instance.last_opened_at = Some(seconds(now));
            }
        })
    }

    /// Moves the list the app kept for itself before it shared one into the shared list, once: every instance keeps
    /// its id, because its browsing data is filed under it, unless the shared list already has its address.
    pub fn adopt(&mut self, former: &Path) -> Result<Adopted, Error> {
        let Ok(bytes) = fs::read(former) else {
            return Ok(Adopted::default());
        };
        let aside = former.with_extension("unreadable.json");
        let entries = match serde_json::from_slice::<Former>(&bytes) {
            Ok(file) if file.version == FORMER_VERSION => file.instances,
            _ => {
                let _ = fs::rename(former, aside);
                return Ok(Adopted::default());
            }
        };
        let (readable, unreadable): (Vec<_>, Vec<_>) = entries
            .into_iter()
            .map(|entry| serde_json::from_value::<Instance>(entry.clone()).map_err(|_| entry))
            .partition(Result::is_ok);
        let readable: Vec<Instance> = readable.into_iter().filter_map(Result::ok).collect();
        let unreadable: Vec<Value> = unreadable.into_iter().filter_map(Result::err).collect();

        let renumbered = self.change(|list| {
            let mut renumbered = Vec::new();
            let first = list.instances.is_empty();
            let theirs: Vec<String> = readable
                .iter()
                .map(|instance| instance.name.to_lowercase())
                .collect();
            for mut instance in readable {
                if list.get(instance.id).is_some() {
                    continue;
                }
                if let Some(known) = list.of_origin(&instance.url) {
                    renumbered.push((instance.id, known.id));
                    continue;
                }
                // The app's own list let two instances share a name; the command finds an instance by it. A new
                // name is one no instance still to come has, so each keeps the name a person gave it.
                if used(list, &instance.name) {
                    let name = (2..)
                        .map(|n| format!("{} {n}", instance.name))
                        .find(|name| !used(list, name) && !theirs.contains(&name.to_lowercase()));
                    instance.name = name.unwrap_or(instance.name);
                }
                list.instances.push(instance);
            }
            if first && list.current().is_none() {
                list.current = list
                    .instances
                    .iter()
                    .filter(|instance| instance.last_opened_at.is_some())
                    .max_by_key(|instance| instance.last_opened_at)
                    .or(list.instances.first())
                    .map(|instance| instance.id);
            }
            renumbered
        })?;

        // What the app can't read stays in a file beside the old one until someone looks at it.
        if unreadable.is_empty() {
            let _ = fs::remove_file(former);
        } else {
            let kept = serde_json::json!({ "version": FORMER_VERSION, "instances": unreadable });
            if fs::write(&aside, kept.to_string()).is_ok() {
                let _ = fs::remove_file(former);
            }
        }
        Ok(Adopted { renumbered })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]
    use std::sync::{Arc, Barrier};

    use serde_json::json;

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

    fn file(folder: &Path) -> Value {
        serde_json::from_slice(&fs::read(folder.join("instances.json")).unwrap()).unwrap()
    }

    #[test]
    fn an_added_instance_is_there_after_a_restart_with_its_name_and_order() {
        let folder = tempfile::tempdir().unwrap();
        let mut store = InstanceStore::open(folder.path().to_owned());
        assert!(store.all().is_empty());
        let first = store.add(url("kaeso.example.com"), at(0)).unwrap();
        let second = store.add(url("localhost:3000"), at(1)).unwrap();
        assert_eq!(names(&store), ["Example", "localhost:3000"]);
        store.rename(first, " Production ").unwrap();
        store.rename(second, "   ").unwrap();
        store.reorder(second, 0).unwrap();
        store.opened(first, at(5)).unwrap();

        let reopened = InstanceStore::open(folder.path().to_owned());
        assert_eq!(names(&reopened), ["localhost:3000", "Production"]);
        assert_eq!(reopened.get(first).unwrap().last_opened_at, Some(at(5)));
        assert_eq!(reopened.get(first).unwrap().host(), "kaeso.example.com");
        assert_eq!(
            reopened.most_recent().map(|instance| instance.id),
            Some(first)
        );
    }

    #[test]
    fn the_file_is_the_one_the_kaeso_command_reads() {
        let folder = tempfile::tempdir().unwrap();
        let mut store = InstanceStore::open(folder.path().to_owned());
        let first = store.add(url("kaeso.example.com"), at(0)).unwrap();
        store.add(url("localhost:3000"), at(1)).unwrap();
        store.opened(first, at(2)).unwrap();
        assert_eq!(
            file(folder.path()),
            json!({
                "version": 1,
                "current": first,
                "instances": [
                    { "id": first, "name": "Example", "url": "https://kaeso.example.com", "added_at": "2027-01-15T08:00:00Z", "last_opened_at": "2027-01-15T08:00:02Z" },
                    { "id": store.all()[1].id, "name": "localhost:3000", "url": "http://localhost:3000", "added_at": "2027-01-15T08:00:01Z", "last_opened_at": null },
                ],
            })
        );
        assert!(!folder.path().join("instances.json.tmp").exists());
    }

    #[test]
    fn an_address_is_added_once_and_a_name_is_used_once() {
        let folder = tempfile::tempdir().unwrap();
        let mut store = InstanceStore::open(folder.path().to_owned());
        let first = store.add(url("https://kaeso.example.com"), at(0)).unwrap();
        assert_eq!(
            store.add(url("kaeso.example.com:443/orgs"), at(1)).unwrap(),
            first
        );
        let second = store.add(url("kaeso.example.org"), at(2)).unwrap();
        let third = store.add(url("kaeso.example.net"), at(3)).unwrap();
        assert_eq!(
            names(&store),
            ["Example", "kaeso.example.org", "kaeso.example.net"]
        );
        assert_eq!(store.rename(second, "example"), Err(Refused::Taken));
        store.rename(first, "EXAMPLE").unwrap();
        store.rename(third, "Lab").unwrap();
        assert_eq!(names(&store), ["EXAMPLE", "kaeso.example.org", "Lab"]);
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
    fn the_instance_commands_go_to_is_set_only_when_none_is() {
        let folder = tempfile::tempdir().unwrap();
        let mut store = InstanceStore::open(folder.path().to_owned());
        let ids: Vec<Uuid> = ["a.example.com", "b.example.com", "c.example.com"]
            .iter()
            .map(|host| store.add(url(host), at(0)).unwrap())
            .collect();
        assert_eq!(file(folder.path())["current"], json!(ids[0]));
        store.opened(ids[2], at(1)).unwrap();
        store.reorder(ids[0], 9).unwrap();
        assert_eq!(file(folder.path())["current"], json!(ids[0]));
        store.remove(ids[1]).unwrap();
        assert_eq!(file(folder.path())["current"], json!(ids[0]));
        store.remove(ids[0]).unwrap();
        assert_eq!(file(folder.path())["current"], Value::Null);
        let next = store.add(url("d.example.com"), at(2)).unwrap();
        assert_eq!(file(folder.path())["current"], json!(next));
        assert_eq!(names(&store), ["c.example.com", "Example"]);
    }

    #[test]
    fn removing_an_instance_deletes_the_sign_in_the_command_kept_for_it() {
        let folder = tempfile::tempdir().unwrap();
        let mut store = InstanceStore::open(folder.path().to_owned());
        let gone = store.add(url("a.example.com"), at(0)).unwrap();
        let kept = store.add(url("b.example.com"), at(0)).unwrap();
        let sign_in = json!({ "client_id": "client_1", "access_token": "kso_at_example" });
        let credentials = folder.path().join("credentials.json");
        fs::write(
            &credentials,
            json!({ "version": 1, "credentials": { gone.to_string(): sign_in, kept.to_string(): sign_in } })
                .to_string(),
        )
        .unwrap();
        store.remove(gone).unwrap();
        let left: Value = serde_json::from_slice(&fs::read(&credentials).unwrap()).unwrap();
        assert_eq!(
            left,
            json!({ "version": 1, "credentials": { kept.to_string(): sign_in } })
        );
    }

    #[test]
    fn what_another_program_wrote_survives_every_change_the_app_makes() {
        let folder = tempfile::tempdir().unwrap();
        let known = Uuid::new_v4();
        fs::write(
            folder.path().join("instances.json"),
            json!({
                "version": 1,
                "current": known,
                "theme": "from a newer version",
                "instances": [{
                    "id": known, "name": "Example", "url": "https://kaeso.example.com",
                    "added_at": "2026-01-01T00:00:00Z", "last_opened_at": null,
                    "pinned": true, "window": { "width": 900 },
                }],
            })
            .to_string(),
        )
        .unwrap();
        let mut store = InstanceStore::open(folder.path().to_owned());
        let added = store.add(url("localhost:3000"), at(0)).unwrap();
        store.rename(known, "Production").unwrap();
        store.opened(known, at(1)).unwrap();
        store.reorder(known, 1).unwrap();
        store.remove(added).unwrap();
        assert_eq!(
            file(folder.path()),
            json!({
                "version": 1,
                "current": known,
                "theme": "from a newer version",
                "instances": [{
                    "id": known, "name": "Production", "url": "https://kaeso.example.com",
                    "added_at": "2026-01-01T00:00:00Z", "last_opened_at": "2027-01-15T08:00:01Z",
                    "pinned": true, "window": { "width": 900 },
                }],
            })
        );
    }

    #[test]
    fn a_change_the_command_makes_shows_at_the_next_look() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = InstanceStore::open(folder.path().to_owned());
        let mut command = InstanceStore::open(folder.path().to_owned());
        assert_eq!(app.refresh(), Seen::default());

        let first = command.add(url("a.example.com"), at(0)).unwrap();
        let second = command.add(url("b.example.com"), at(1)).unwrap();
        assert_eq!(
            app.refresh(),
            Seen {
                changed: true,
                gone: Vec::new()
            }
        );
        assert_eq!(names(&app), ["Example", "b.example.com"]);
        assert_eq!(app.refresh(), Seen::default());

        command.rename(first, "Production").unwrap();
        command.remove(second).unwrap();
        assert_eq!(
            app.refresh(),
            Seen {
                changed: true,
                gone: vec![second]
            }
        );
        assert_eq!(names(&app), ["Production"]);

        // The app changes what is in the file now, not what it read before the command wrote.
        command.add(url("c.example.com"), at(2)).unwrap();
        app.rename(first, "Work").unwrap();
        assert_eq!(names(&app), ["Work", "Example"]);
        command.refresh();
        assert_eq!(names(&command), ["Work", "Example"]);
    }

    #[test]
    fn a_removal_the_app_first_reads_while_writing_is_still_reported() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = InstanceStore::open(folder.path().to_owned());
        let mut command = InstanceStore::open(folder.path().to_owned());
        let kept = app.add(url("a.example.com"), at(0)).unwrap();
        let removed = app.add(url("b.example.com"), at(1)).unwrap();

        command.remove(removed).unwrap();
        app.opened(kept, at(2)).unwrap();
        assert_eq!(
            app.refresh(),
            Seen {
                changed: true,
                gone: vec![removed]
            }
        );
        assert_eq!(app.refresh(), Seen::default());
    }

    #[test]
    fn a_list_whose_file_is_moved_away_costs_no_instance_its_data() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = InstanceStore::open(folder.path().to_owned());
        assert!(app.absent());
        app.add(url("a.example.com"), at(0)).unwrap();
        assert!(!app.absent());

        fs::remove_file(app.path()).unwrap();
        assert_eq!(
            app.refresh(),
            Seen {
                changed: true,
                gone: Vec::new()
            }
        );
        assert!(app.absent());
        assert!(app.all().is_empty());
    }

    #[test]
    fn instances_the_app_gave_one_name_get_names_of_their_own_in_the_shared_list() {
        let folder = tempfile::tempdir().unwrap();
        let former = folder.path().join("app").join("instances.json");
        fs::create_dir_all(former.parent().unwrap()).unwrap();
        let (one, two) = (Uuid::new_v4(), Uuid::new_v4());
        fs::write(
            &former,
            json!({ "version": 1, "instances": [
                { "id": one, "name": "Example", "url": "https://a.example.com/", "added_at": "2026-01-01T00:00:00Z" },
                { "id": two, "name": "example", "url": "https://b.example.com/", "added_at": "2026-01-02T00:00:00Z" },
                { "id": Uuid::new_v4(), "name": "Example 2", "url": "https://e.example.com/", "added_at": "2026-01-03T00:00:00Z" },
            ] })
            .to_string(),
        )
        .unwrap();

        let shared = folder.path().join("shared");
        let mut command = InstanceStore::open(shared.clone());
        let theirs = command.add(url("c.example.com"), at(0)).unwrap();
        command.remove(theirs).unwrap();
        command.add(url("d.example.com"), at(1)).unwrap();
        command.change(|list| list.current = None).unwrap();

        let mut store = InstanceStore::open(shared.clone());
        store.adopt(&former).unwrap();
        assert_eq!(
            names(&store),
            ["Example", "Example 3", "example 4", "Example 2"]
        );
        assert_eq!(file(&shared)["current"], Value::Null);
    }

    #[test]
    fn a_file_the_app_cannot_read_is_left_alone_and_costs_no_instance() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("instances.json");
        let mut store = InstanceStore::open(folder.path().to_owned());
        let mut known = store.add(url("kaeso.example.com"), at(0)).unwrap();
        for (written, trouble) in [
            ("{ not json", Trouble::Broken),
            (r#"{"version": 2, "instances": []}"#, Trouble::Newer),
        ] {
            fs::write(&path, written).unwrap();
            assert_eq!(
                store.refresh(),
                Seen {
                    changed: true,
                    gone: Vec::new()
                }
            );
            assert_eq!(store.trouble(), Some(trouble));
            assert_eq!(store.refresh(), Seen::default());
            assert!(store.get(known).is_some());
            assert!(store.add(url("localhost:3000"), at(1)).is_err());
            assert_eq!(store.rename(known, "Work"), Err(Refused::Unsaved));
            assert!(store.remove(known).is_err());
            assert_eq!(fs::read_to_string(&path).unwrap(), written);
            assert_eq!(
                InstanceStore::open(folder.path().to_owned()).trouble(),
                Some(trouble)
            );

            fs::write(
                &path,
                json!({ "version": 1, "current": null, "instances": [] }).to_string(),
            )
            .unwrap();
            known = store.add(url("kaeso.example.com"), at(0)).unwrap();
            assert_eq!(store.trouble(), None);
        }
    }

    #[test]
    fn the_apps_own_list_moves_into_the_shared_one_once_with_every_id() {
        let folder = tempfile::tempdir().unwrap();
        let former = folder.path().join("app").join("instances.json");
        fs::create_dir_all(former.parent().unwrap()).unwrap();
        let (work, lab, same) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
        let later = json!({ "id": "not-an-id", "name": "From a later version" });
        fs::write(
            &former,
            json!({ "version": 1, "instances": [
                { "id": work, "name": "Work", "url": "https://kaeso.example.com/", "added_at": "2026-01-01T00:00:00Z", "last_opened_at": "2026-02-01T00:00:00Z" },
                later,
                { "id": lab, "name": "Lab", "url": "http://localhost:3000/", "added_at": "2026-01-02T00:00:00Z" },
                { "id": same, "name": "Mine", "url": "https://shared.example.com/", "added_at": "2026-01-03T00:00:00Z", "last_opened_at": "2026-03-01T00:00:00Z" },
            ] })
            .to_string(),
        )
        .unwrap();

        let shared = folder.path().join("shared");
        let mut command = InstanceStore::open(shared.clone());
        let theirs = command.add(url("shared.example.com"), at(0)).unwrap();

        let mut store = InstanceStore::open(shared.clone());
        assert_eq!(
            store.adopt(&former).unwrap(),
            Adopted {
                renumbered: vec![(same, theirs)]
            }
        );
        assert_eq!(names(&store), ["Example", "Work", "Lab"]);
        assert_eq!(
            store.all().iter().map(|i| i.id).collect::<Vec<_>>(),
            [theirs, work, lab]
        );
        assert_eq!(store.most_recent().map(|i| i.id), Some(work));
        let written = file(&shared);
        assert_eq!(written["current"], json!(theirs));
        assert_eq!(written["instances"][1]["url"], "https://kaeso.example.com");
        assert_eq!(written["instances"][2]["last_opened_at"], Value::Null);

        assert!(!former.exists());
        let aside: Value =
            serde_json::from_slice(&fs::read(former.with_extension("unreadable.json")).unwrap())
                .unwrap();
        assert_eq!(aside, json!({ "version": 1, "instances": [later] }));
        assert_eq!(store.adopt(&former).unwrap(), Adopted::default());
        assert_eq!(names(&store), ["Example", "Work", "Lab"]);
    }

    #[test]
    fn a_first_list_from_the_app_names_the_instance_commands_go_to() {
        let folder = tempfile::tempdir().unwrap();
        let former = folder.path().join("former.json");
        let (old, recent) = (Uuid::new_v4(), Uuid::new_v4());
        fs::write(
            &former,
            json!({ "version": 1, "instances": [
                { "id": old, "name": "Old", "url": "https://a.example.com/", "added_at": "2026-01-01T00:00:00Z" },
                { "id": recent, "name": "Recent", "url": "https://b.example.com/", "added_at": "2026-01-01T00:00:00Z", "last_opened_at": "2026-02-01T00:00:00Z" },
            ] })
            .to_string(),
        )
        .unwrap();
        let shared = folder.path().join("shared");
        let mut store = InstanceStore::open(shared.clone());
        store.adopt(&former).unwrap();
        assert_eq!(file(&shared)["current"], json!(recent));
    }

    #[test]
    fn the_apps_own_list_waits_while_the_shared_one_cannot_be_written() {
        let folder = tempfile::tempdir().unwrap();
        let former = folder.path().join("former.json");
        let content = json!({ "version": 1, "instances": [
            { "id": Uuid::new_v4(), "name": "Work", "url": "https://kaeso.example.com/", "added_at": "2026-01-01T00:00:00Z" },
        ] })
        .to_string();
        fs::write(&former, &content).unwrap();
        let shared = folder.path().join("shared");
        fs::create_dir_all(&shared).unwrap();
        fs::write(shared.join("instances.json"), "{ not json").unwrap();

        let mut store = InstanceStore::open(shared.clone());
        assert!(store.adopt(&former).is_err());
        assert_eq!(fs::read_to_string(&former).unwrap(), content);

        fs::remove_file(shared.join("instances.json")).unwrap();
        store.adopt(&former).unwrap();
        assert_eq!(names(&store), ["Work"]);
        assert!(!former.exists());
    }

    #[test]
    fn a_former_list_that_cannot_be_read_is_set_aside() {
        let folder = tempfile::tempdir().unwrap();
        let former = folder.path().join("instances.json");
        for broken in ["{ not json", r#"{"version": 2, "instances": []}"#] {
            fs::write(&former, broken).unwrap();
            let mut store = InstanceStore::open(folder.path().join("shared"));
            assert_eq!(store.adopt(&former).unwrap(), Adopted::default());
            assert!(store.all().is_empty());
            assert!(!former.exists());
            assert_eq!(
                fs::read_to_string(former.with_extension("unreadable.json")).unwrap(),
                broken
            );
        }
    }

    #[test]
    fn the_app_and_the_command_writing_at_once_lose_nothing() {
        let folder = tempfile::tempdir().unwrap();
        let writers = 8;
        let each = 6;
        let start = Arc::new(Barrier::new(writers));
        let threads: Vec<_> = (0..writers)
            .map(|writer| {
                let folder = folder.path().to_owned();
                let start = Arc::clone(&start);
                std::thread::spawn(move || {
                    let mut store = InstanceStore::open(folder);
                    start.wait();
                    for n in 0..each {
                        let id = store
                            .add(url(&format!("w{writer}n{n}.example.com")), at(0))
                            .unwrap();
                        store
                            .rename(id, &format!("Writer {writer} number {n}"))
                            .unwrap();
                        store.opened(id, at(1)).unwrap();
                        if n % 3 == 2 {
                            store.remove(id).unwrap();
                        }
                    }
                })
            })
            .collect();
        for thread in threads {
            thread.join().unwrap();
        }

        let store = InstanceStore::open(folder.path().to_owned());
        assert_eq!(store.trouble(), None);
        assert_eq!(store.all().len(), writers * (each - each / 3));
        assert!(store.all().iter().all(|instance| {
            instance.name.starts_with("Writer ") && instance.last_opened_at == Some(at(1))
        }));
        let left: Vec<_> = fs::read_dir(folder.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .filter(|name| name != "instances.json" && name != "instances.lock")
            .collect();
        assert!(left.is_empty(), "{left:?}");
    }
}
