use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{Error, Plan, Scope, Tool};

pub const RECORD_FILE: &str = "setup.json";
const LOCK_FILE: &str = "setup.lock";
const BACKUPS: &str = "backups";
const VERSION: u32 = 1;

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Record {
    pub version: u32,
    #[serde(default)]
    pub setups: Vec<Setup>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Setup {
    pub id: Uuid,
    pub tool: Tool,
    pub scope: Scope,
    pub instance: Uuid,
    #[serde(default)]
    pub key: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub at: OffsetDateTime,
    pub files: Vec<Written>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Written {
    pub path: PathBuf,
    pub backup: Option<String>,
    // The SHA-256 of what the setup wrote, to see whether someone changed it since.
    pub written: String,
    #[serde(default)]
    pub mode: Option<u32>,
    #[serde(default)]
    pub made: Vec<PathBuf>,
}

#[derive(Debug)]
pub struct Applied {
    pub setup: Setup,
    pub unchanged: Vec<PathBuf>,
}

#[derive(Debug)]
pub struct Undone {
    pub setup: Setup,
}

fn digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn load(dir: &Path) -> Result<Record, Error> {
    let path = dir.join(RECORD_FILE);
    match crate::read(&path)? {
        None => Ok(Record {
            version: VERSION,
            setups: Vec::new(),
        }),
        Some(bytes) => serde_json::from_slice(&bytes).map_err(|_| Error::Broken { path }),
    }
}

fn save(dir: &Path, record: &Record) -> Result<(), Error> {
    let bytes = serde_json::to_vec_pretty(record).map_err(|_| Error::Broken {
        path: dir.join(RECORD_FILE),
    })?;
    kaeso_instances::files::replace(&dir.join(RECORD_FILE), &bytes)?;
    Ok(())
}

pub fn setups(dir: &Path) -> Result<Vec<Setup>, Error> {
    Ok(load(dir)?.setups)
}

#[cfg(unix)]
fn mode_of(path: &Path) -> Option<u32> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path)
        .ok()
        .map(|m| m.permissions().mode() & 0o7777)
}

#[cfg(not(unix))]
fn mode_of(_: &Path) -> Option<u32> {
    None
}

// The content goes to a file beside the target, which is then renamed over it in one step, so a
// tool reading its settings never sees half of them. A file with a key is created readable by
// the person alone; another keeps the permissions it had.
fn write_atomically(
    path: &Path,
    content: &[u8],
    mode: Option<u32>,
    private: bool,
) -> Result<(), Error> {
    // Windows keeps a file in the person's profile to them by its folder's access list.
    #[cfg(not(unix))]
    let _ = (mode, private);
    #[cfg(test)]
    if FAIL_WRITING.with(|f| f.borrow().as_deref() == Some(path)) {
        return Err(Error::Full {
            path: path.to_owned(),
        });
    }
    let mut name = std::ffi::OsString::from(".");
    name.push(path.file_name().unwrap_or_default());
    name.push(format!(".kaeso-{}.tmp", Uuid::now_v7().simple()));
    let temporary = path.with_file_name(name);
    let result = (|| {
        let mut options = std::fs::OpenOptions::new();
        // A new name every time, so nothing already there, such as a link, takes the write.
        options.create_new(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(if private {
                0o600
            } else {
                mode.unwrap_or(0o644)
            });
        }
        let mut file = options.open(&temporary)?;
        file.write_all(content)?;
        file.sync_all()?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let wanted = if private {
                0o600
            } else {
                mode.unwrap_or(0o644)
            };
            file.set_permissions(std::fs::Permissions::from_mode(wanted))?;
        }
        drop(file);
        rename(&temporary, path)
    })();
    result.map_err(|e| {
        let _ = std::fs::remove_file(&temporary);
        Error::file(path, e)
    })
}

// A write to this path fails, as on a full disk, for tests of what a failure half way leaves.
#[cfg(test)]
thread_local! {
    pub(crate) static FAIL_WRITING: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
    pub(crate) static FAIL_PUTTING_BACK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

// Windows refuses to replace a file another program has open, often only for a moment while
// an editor or a scanner reads it: a few tries over a second before giving up. A file opened
// without sharing its deletion refuses the rename as access denied (5) rather than in use.
fn rename(from: &Path, to: &Path) -> std::io::Result<()> {
    let held = |e: &std::io::Error| {
        crate::disk::in_use(e) || (cfg!(windows) && e.raw_os_error() == Some(5))
    };
    let mut tries = 0;
    loop {
        match std::fs::rename(from, to) {
            Err(e) if held(&e) && tries < 10 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            other => return other,
        }
    }
}

// Folders that don't exist yet on the way to `file`, deepest first.
fn missing_dirs(file: &Path) -> Vec<PathBuf> {
    let mut missing = Vec::new();
    let mut at = file.parent();
    while let Some(dir) = at {
        if dir.as_os_str().is_empty() || dir.exists() {
            break;
        }
        missing.push(dir.to_owned());
        at = dir.parent();
    }
    missing
}

// Writes `plan`, keeping a backup of what each file held before the first setup of this tool
// and scope, so undoing it restores that. `key` is the key the setup created. A file the person
// changed since an earlier setup wrote it is left alone unless `force`, as undo would lose it.
// It writes every file of the plan or none: when one write fails, the files written before it
// get back what they held and the record what it said.
pub fn apply(
    dir: &Path,
    plan: &Plan,
    instance: Uuid,
    key: Option<String>,
    force: bool,
) -> Result<Applied, Error> {
    let _locked = kaeso_instances::files::lock(dir, LOCK_FILE)?;
    let mut record = load(dir)?;
    let kept = record.setups.clone();
    let earlier = record
        .setups
        .iter()
        .position(|s| s.tool == plan.tool && s.scope == plan.scope);
    let mut setup = match earlier {
        Some(i) => record.setups.remove(i),
        None => Setup {
            id: Uuid::now_v7(),
            tool: plan.tool,
            scope: plan.scope.clone(),
            instance,
            key: None,
            at: OffsetDateTime::now_utc(),
            files: Vec::new(),
        },
    };
    setup.instance = instance;
    setup.at = OffsetDateTime::now_utc();
    if key.is_some() {
        setup.key = key;
    }
    let backups = dir.join(BACKUPS).join(setup.id.to_string());
    let mut targets = Vec::new();
    for change in &plan.changes {
        let path = resolved(&change.path)?;
        if !force
            && let Some(w) = setup.files.iter().find(|w| w.path == path)
            && change.before.as_deref().map(digest).as_deref() != Some(w.written.as_str())
        {
            return Err(Error::ChangedSince { path });
        }
        // The file must still be what the plan read, or the plan is out of date.
        if crate::read(&change.path)? != change.before {
            return Err(Error::ChangedSince {
                path: change.path.clone(),
            });
        }
        if change.changes_anything() {
            crate::disk::check_writable(&path)?;
        }
        targets.push(path);
    }

    let mut unchanged = Vec::new();
    let mut done: Vec<Done> = Vec::new();
    for (change, path) in plan.changes.iter().zip(targets) {
        if !change.changes_anything() {
            unchanged.push(change.path.clone());
            continue;
        }
        let wrote = write_one(dir, &mut record, &mut setup, &backups, change, &path);
        match wrote {
            Ok(one) => done.push(one),
            Err((e, one)) => {
                done.extend(one);
                let left = roll_back(&done);
                if !left.is_empty() {
                    // The record still names those files with their backups, so undo can
                    // put them back.
                    return Err(Error::HalfWritten {
                        path: e.file_to_fix().map(Path::to_owned),
                        left,
                    });
                }
                record.setups = kept;
                if save(dir, &record).is_ok() {
                    for d in &done {
                        if let Some(b) = &d.backup {
                            let _ = std::fs::remove_file(b);
                        }
                    }
                    if earlier.is_none() {
                        let _ = std::fs::remove_dir_all(&backups);
                    }
                }
                return Err(e);
            }
        }
    }
    save_with(dir, &mut record, &setup)?;
    Ok(Applied { setup, unchanged })
}

struct Done {
    path: PathBuf,
    before: Option<Vec<u8>>,
    mode: Option<u32>,
    made: Vec<PathBuf>,
    backup: Option<PathBuf>,
}

fn write_one(
    dir: &Path,
    record: &mut Record,
    setup: &mut Setup,
    backups: &Path,
    change: &crate::Change,
    path: &Path,
) -> Result<Done, (Error, Option<Done>)> {
    // A settings file that links elsewhere, as dotfile managers keep them, stays a link: its
    // target takes the content, and undo puts the target back.
    let known = setup.files.iter().position(|w| w.path == path);
    let mode = mode_of(path);
    let made = missing_dirs(path);
    let mut done = Done {
        path: path.to_owned(),
        before: change.before.clone(),
        mode,
        made: Vec::new(),
        backup: None,
    };
    let mut written = match known {
        Some(i) => setup.files.remove(i),
        None => {
            let backup = match &change.before {
                Some(bytes) => {
                    let name = next_backup(backups).map_err(|e| (e, None))?.to_string();
                    std::fs::create_dir_all(backups)
                        .map_err(|e| (Error::file(backups, e), None))?;
                    write_atomically(&backups.join(&name), bytes, None, true)
                        .map_err(|e| (e, None))?;
                    done.backup = Some(backups.join(&name));
                    Some(name)
                }
                None => None,
            };
            Written {
                path: path.to_owned(),
                backup,
                written: String::new(),
                mode,
                made: Vec::new(),
            }
        }
    };
    // Until the write itself, nothing reached the file; only folders and the backup are undone.
    let untouched = |mut done: Done| {
        done.path = PathBuf::new();
        Some(done)
    };
    for d in made.iter().rev() {
        if let Err(e) = std::fs::create_dir(d) {
            return Err((Error::file(d, e), untouched(done)));
        }
        done.made.push(d.clone());
    }
    written.made.extend(made);
    written.written = digest(&change.after);
    // Recorded before the write, so undo knows the file whatever happens next.
    setup.files.push(written);
    if let Err(e) = save_with(dir, record, setup) {
        return Err((e, untouched(done)));
    }
    match write_atomically(path, &change.after, mode, change.private) {
        Ok(()) => Ok(done),
        Err(e) => Err((e, untouched(done))),
    }
}

// Puts back what each written file held, last first; the files it couldn't put back.
fn roll_back(done: &[Done]) -> Vec<PathBuf> {
    let mut left = Vec::new();
    for d in done.iter().rev() {
        if !d.path.as_os_str().is_empty() {
            #[cfg(test)]
            if FAIL_PUTTING_BACK.with(std::cell::Cell::get) {
                left.push(d.path.clone());
                continue;
            }
            let put_back = match &d.before {
                Some(bytes) => write_atomically(&d.path, bytes, d.mode, false),
                None => match std::fs::remove_file(&d.path) {
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                        Err(Error::file(&d.path, e))
                    }
                    _ => Ok(()),
                },
            };
            if put_back.is_err() {
                left.push(d.path.clone());
                continue;
            }
        }
        for m in d.made.iter().rev() {
            let _ = std::fs::remove_dir(m);
        }
    }
    left
}

fn save_with(dir: &Path, record: &mut Record, setup: &Setup) -> Result<(), Error> {
    record.version = VERSION;
    record.setups.retain(|s| s.id != setup.id);
    record.setups.push(setup.clone());
    save(dir, record)
}

// A link that leads nowhere is the person's to fix: writing there would replace the link.
fn resolved(path: &Path) -> Result<PathBuf, Error> {
    match std::fs::symlink_metadata(path) {
        Ok(m) if m.file_type().is_symlink() => {
            std::fs::canonicalize(path).map_err(|_| Error::BrokenLink {
                path: path.to_owned(),
            })
        }
        _ => Ok(path.to_owned()),
    }
}

fn next_backup(backups: &Path) -> Result<usize, Error> {
    match std::fs::read_dir(backups) {
        Ok(entries) => Ok(entries.count()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(0),
        Err(e) => Err(Error::file(backups, e)),
    }
}

// Puts back what the files of the setup of `tool` and `scope` held before, byte for byte, and
// forgets the setup. A file someone changed since is left alone unless `force`.
pub fn undo(dir: &Path, tool: Tool, scope: &Scope, force: bool) -> Result<Option<Undone>, Error> {
    let _locked = kaeso_instances::files::lock(dir, LOCK_FILE)?;
    let mut record = load(dir)?;
    let Some(setup) = record
        .setups
        .iter()
        .find(|s| s.tool == tool && &s.scope == scope)
        .cloned()
    else {
        return Ok(None);
    };
    let backups = dir.join(BACKUPS).join(setup.id.to_string());
    if !force {
        for w in &setup.files {
            let now = crate::read(&w.path)?;
            if now.as_deref().map(digest).as_deref() != Some(w.written.as_str()) {
                return Err(Error::ChangedSince {
                    path: w.path.clone(),
                });
            }
        }
    }
    for w in setup.files.iter().rev() {
        match &w.backup {
            Some(name) => {
                let path = backups.join(name);
                let bytes = crate::read(&path)?.ok_or(Error::Broken { path })?;
                write_atomically(&w.path, &bytes, w.mode, false)?;
            }
            None => match std::fs::remove_file(&w.path) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(Error::file(&w.path, e)),
            },
        }
        for d in &w.made {
            // Only an empty folder goes: the person may have put something there since.
            let _ = std::fs::remove_dir(d);
        }
    }
    record.setups.retain(|s| s.id != setup.id);
    save(dir, &record)?;
    let _ = std::fs::remove_dir_all(&backups);
    Ok(Some(Undone { setup }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests_support::{target, temp_home};
    use crate::{Layout, Os, Secret};

    fn files_under(root: &Path) -> Vec<(PathBuf, Vec<u8>, Option<u32>)> {
        let mut out = Vec::new();
        let mut stack = vec![root.to_owned()];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p.clone());
                    out.push((p, Vec::new(), None));
                } else {
                    out.push((p.clone(), std::fs::read(&p).unwrap(), mode_of(&p)));
                }
            }
        }
        out.sort();
        out
    }

    #[test]
    fn undo_restores_every_file_byte_for_byte_for_each_tool_on_each_system() {
        for os in [Os::Linux, Os::MacOs, Os::Windows] {
            for tool in Tool::ALL {
                let home = temp_home();
                let state = home.join(".kaeso-state");
                let layout = Layout::plain(os, &home);
                let file = layout.settings_file(tool, &Scope::User).unwrap();
                std::fs::create_dir_all(file.parent().unwrap()).unwrap();
                let original: &[u8] = match tool {
                    Tool::Codex => b"# mine\nmodel = \"gpt-5.6\"\r\n",
                    _ => b"{ \"theme\":\"dark\" ,\"env\" : {\"A\":\"1\"} }",
                };
                std::fs::write(&file, original).unwrap();
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o640))
                        .unwrap();
                }
                let before = files_under(&home);
                let mut t = target();
                t.key = Some(Secret::new("sk-kso-secret"));
                t.key_file = home.join(".config/kaeso/keys/tool.key");
                let plan = crate::plan(tool, &Scope::User, &layout, &t).unwrap();
                apply(&state, &plan, Uuid::nil(), Some("key_1".into()), false).unwrap();
                assert_ne!(std::fs::read(&file).unwrap(), original, "{tool:?} {os:?}");
                // A second setup keeps the first backup: undo goes back to before Kaeso.
                let again = crate::plan(tool, &Scope::User, &layout, &t).unwrap();
                apply(&state, &again, Uuid::nil(), None, false).unwrap();
                let undone = undo(&state, tool, &Scope::User, false).unwrap().unwrap();
                assert_eq!(undone.setup.key.as_deref(), Some("key_1"));
                std::fs::remove_dir_all(&state).unwrap();
                assert_eq!(files_under(&home), before, "{tool:?} {os:?}");
            }
        }
    }

    #[test]
    fn a_new_file_and_its_folders_go_again_on_undo() {
        let home = temp_home();
        let state = home.join("state");
        let layout = Layout::plain(Os::Linux, &home);
        let plan = crate::plan(Tool::Codex, &Scope::User, &layout, &target()).unwrap();
        apply(&state, &plan, Uuid::nil(), None, false).unwrap();
        assert!(home.join(".codex/config.toml").exists());
        undo(&state, Tool::Codex, &Scope::User, false).unwrap();
        assert!(!home.join(".codex").exists());
        assert!(
            undo(&state, Tool::Codex, &Scope::User, false)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn undo_leaves_a_file_someone_changed_since_unless_forced() {
        let home = temp_home();
        let state = home.join("state");
        let layout = Layout::plain(Os::Linux, &home);
        let plan = crate::plan(Tool::ClaudeCode, &Scope::User, &layout, &target()).unwrap();
        apply(&state, &plan, Uuid::nil(), None, false).unwrap();
        let file = home.join(".claude/settings.json");
        std::fs::write(&file, "{\"edited\": true}").unwrap();
        assert!(matches!(
            undo(&state, Tool::ClaudeCode, &Scope::User, false),
            Err(Error::ChangedSince { .. })
        ));
        assert_eq!(std::fs::read(&file).unwrap(), b"{\"edited\": true}");
        undo(&state, Tool::ClaudeCode, &Scope::User, true).unwrap();
        assert!(!file.exists());
    }

    #[test]
    fn a_second_setup_leaves_a_file_the_person_edited_since_unless_forced() {
        let home = temp_home();
        let state = home.join("state");
        let layout = Layout::plain(Os::Linux, &home);
        let plan = crate::plan(Tool::ClaudeCode, &Scope::User, &layout, &target()).unwrap();
        apply(&state, &plan, Uuid::nil(), None, false).unwrap();
        let file = home.join(".claude/settings.json");
        let mut edited = std::fs::read_to_string(&file).unwrap();
        edited = edited.replacen('{', "{\n  \"theme\": \"dark\",", 1);
        std::fs::write(&file, &edited).unwrap();
        let again = crate::plan(Tool::ClaudeCode, &Scope::User, &layout, &target()).unwrap();
        assert!(matches!(
            apply(&state, &again, Uuid::nil(), None, false),
            Err(Error::ChangedSince { .. })
        ));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), edited);
        apply(&state, &again, Uuid::nil(), None, true).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_settings_file_stays_a_link_and_its_target_comes_back() {
        let home = temp_home();
        let state = home.join("state");
        let layout = Layout::plain(Os::Linux, &home);
        let dotfiles = home.join("dotfiles/claude.json");
        std::fs::create_dir_all(dotfiles.parent().unwrap()).unwrap();
        std::fs::write(&dotfiles, "{\"model\": \"opus\"}\n").unwrap();
        let link = home.join(".claude/settings.json");
        std::fs::create_dir_all(link.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&dotfiles, &link).unwrap();
        let plan = crate::plan(Tool::ClaudeCode, &Scope::User, &layout, &target()).unwrap();
        apply(&state, &plan, Uuid::nil(), None, false).unwrap();
        assert!(
            std::fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert!(
            std::fs::read_to_string(&dotfiles)
                .unwrap()
                .contains("ANTHROPIC_BASE_URL")
        );
        undo(&state, Tool::ClaudeCode, &Scope::User, false).unwrap();
        assert!(
            std::fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(
            std::fs::read_to_string(&dotfiles).unwrap(),
            "{\"model\": \"opus\"}\n"
        );
    }

    #[test]
    fn apply_refuses_a_plan_whose_file_changed_after_it_was_read() {
        let home = temp_home();
        let layout = Layout::plain(Os::Linux, &home);
        let plan = crate::plan(Tool::ClaudeCode, &Scope::User, &layout, &target()).unwrap();
        let file = home.join(".claude/settings.json");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "{}").unwrap();
        assert!(matches!(
            apply(&home.join("state"), &plan, Uuid::nil(), None, false),
            Err(Error::ChangedSince { .. })
        ));
    }

    #[cfg(unix)]
    #[test]
    fn a_key_file_and_the_backups_are_readable_by_the_person_alone() {
        let home = temp_home();
        let state = home.join("state");
        let layout = Layout::plain(Os::Linux, &home);
        let gemini = layout.gemini_dir();
        std::fs::create_dir_all(&gemini).unwrap();
        std::fs::write(gemini.join(".env"), "GEMINI_API_KEY=AIza-old\n").unwrap();
        let mut t = target();
        t.key = Some(Secret::new("sk-kso-secret"));
        let plan = crate::plan(Tool::GeminiCli, &Scope::User, &layout, &t).unwrap();
        let applied = apply(&state, &plan, Uuid::nil(), None, false).unwrap();
        assert_eq!(mode_of(&gemini.join(".env")), Some(0o600));
        let backup = applied
            .setup
            .files
            .iter()
            .find_map(|w| w.backup.clone())
            .unwrap();
        let backups = state.join(BACKUPS).join(applied.setup.id.to_string());
        let any = std::fs::read_dir(&backups)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        assert_eq!(mode_of(&any), Some(0o600));
        assert!(backups.join(backup).exists());
        assert_eq!(mode_of(&gemini.join("settings.json")), Some(0o644));
    }
}
