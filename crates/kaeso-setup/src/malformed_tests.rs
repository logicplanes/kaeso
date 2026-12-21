// Every tool's settings file in every unusual form a person's machine has: each is either
// changed with the person's settings kept, or left byte for byte as it was with the reason.

use std::path::{Path, PathBuf};

use uuid::Uuid;

use crate::record::{apply, undo};
use crate::tests_support::{target, temp_home};
use crate::{Error, Kind, Layout, Os, Scope, Secret, Target, Tool};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Format {
    Json,
    Toml,
    Env,
}

// One file a tool's setup changes, with a setting the person has in it.
struct File {
    tool: Tool,
    path: fn(&Path) -> PathBuf,
    format: Format,
    mine: &'static str,
    // The setting the setup edits, holding a value of another type.
    wrong_type: &'static str,
    wrong_key: &'static str,
    // That setting written twice.
    twice: &'static str,
}

fn files() -> Vec<File> {
    vec![
        File {
            tool: Tool::ClaudeCode,
            path: |h| h.join(".claude/settings.json"),
            format: Format::Json,
            mine: "{\n  \"theme\": \"dark\"\n}\n",
            wrong_type: "{\n  \"theme\": \"dark\",\n  \"env\": \"ANTHROPIC_BASE_URL=x\"\n}\n",
            wrong_key: "env",
            twice: "{\n  \"env\": {},\n  \"theme\": \"dark\",\n  \"env\": {\"A\": \"1\"}\n}\n",
        },
        File {
            tool: Tool::Codex,
            path: |h| h.join(".codex/config.toml"),
            format: Format::Toml,
            mine: "# mine\ntheme = \"dark\"\n",
            wrong_type: "theme = \"dark\"\nmodel_providers = \"kaeso\"\n",
            wrong_key: "model_providers",
            twice: "theme = \"dark\"\nmodel = \"a\"\nmodel = \"b\"\n",
        },
        File {
            tool: Tool::OpenCode,
            path: |h| h.join(".config/opencode/opencode.json"),
            format: Format::Json,
            mine: "{\n  \"theme\": \"dark\"\n}\n",
            wrong_type: "{\n  \"theme\": \"dark\",\n  \"provider\": [\"kaeso\"]\n}\n",
            wrong_key: "provider",
            twice: "{\n  \"provider\": {},\n  \"theme\": \"dark\",\n  \"provider\": {}\n}\n",
        },
        File {
            tool: Tool::OpenCode,
            path: |h| h.join(".config/opencode/opencode.jsonc"),
            format: Format::Json,
            mine: "{\n  // mine\n  \"theme\": \"dark\",\n}\n",
            wrong_type: "{\n  \"theme\": \"dark\",\n  \"provider\": {\"kaeso\": 1},\n}\n",
            wrong_key: "provider.kaeso",
            twice: "{\n  \"provider\": {},\n  \"theme\": \"dark\",\n  \"provider\": {},\n}\n",
        },
        File {
            tool: Tool::GeminiCli,
            path: |h| h.join(".gemini/settings.json"),
            format: Format::Json,
            mine: "{\n  // mine\n  \"theme\": \"dark\"\n}\n",
            wrong_type: "{\n  \"theme\": \"dark\",\n  \"security\": {\"auth\": true}\n}\n",
            wrong_key: "security.auth",
            twice: "{\n  \"security\": {},\n  \"theme\": \"dark\",\n  \"security\": {}\n}\n",
        },
        File {
            tool: Tool::GeminiCli,
            path: |h| h.join(".gemini/.env"),
            format: Format::Env,
            mine: "# mine\nTHEME=dark\n",
            wrong_type: "",
            wrong_key: "",
            twice: "",
        },
    ]
}

fn target_for(tool: Tool, home: &Path) -> Target {
    let mut t = target();
    t.key_command[3] = tool.id().into();
    t.key = Some(Secret::new("sk-kso-new"));
    t.key_file = home.join(".config/kaeso/keys/tool.key");
    t
}

fn plan_for(f: &File, home: &Path) -> Result<crate::Plan, Error> {
    crate::plan(
        f.tool,
        &Scope::User,
        &Layout::plain(Os::Linux, home),
        &target_for(f.tool, home),
    )
}

fn put(f: &File, home: &Path, content: &[u8]) -> PathBuf {
    let path = (f.path)(home);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, content).unwrap();
    path
}

// What the tool reads from the written file: the person's `theme` must still be there.
fn keeps_theme(f: &File, written: &str) {
    let written = written.strip_prefix('\u{feff}').unwrap_or(written);
    match f.format {
        Format::Json => {
            let value = crate::json::to_value(written).unwrap_or_else(|| panic!("{written:?}"));
            assert_eq!(value["theme"], "dark", "{written}");
        }
        Format::Toml => {
            let doc: toml_edit::DocumentMut = written.parse().unwrap();
            assert_eq!(doc["theme"].as_str(), Some("dark"), "{written}");
            assert_eq!(doc["model_provider"].as_str(), Some("kaeso"), "{written}");
        }
        Format::Env => assert!(written.contains("THEME=dark"), "{written}"),
    }
}

// Sets up the tool, checks the result, then undoes it and checks every byte came back.
fn set_up_and_undo(f: &File, content: &[u8]) -> String {
    let home = temp_home();
    let path = put(f, &home, content);
    let plan = plan_for(f, &home).unwrap_or_else(|e| panic!("{:?} {content:?}: {e:?}", f.tool));
    let state = home.join("state");
    apply(&state, &plan, Uuid::nil(), None, false).unwrap();
    let written = String::from_utf8(std::fs::read(&path).unwrap()).unwrap();
    keeps_theme(f, &written);
    undo(&state, f.tool, &Scope::User, false).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), content, "{:?}", f.tool);
    written
}

fn refused(f: &File, content: &[u8]) -> Error {
    let home = temp_home();
    let path = put(f, &home, content);
    let e = match plan_for(f, &home) {
        Err(e) => e,
        Ok(_) => panic!("{:?} took {content:?}", f.tool),
    };
    assert_eq!(std::fs::read(&path).unwrap(), content, "left as it was");
    e
}

#[test]
fn comments_trailing_commas_and_the_persons_formatting_stay() {
    for f in files() {
        let written = set_up_and_undo(&f, f.mine.as_bytes());
        if f.mine.contains("# mine") || f.mine.contains("// mine") {
            assert!(written.contains("mine"), "{:?} {written}", f.tool);
        }
    }
}

#[test]
fn a_byte_order_mark_and_windows_line_endings_stay() {
    for f in files() {
        let content = format!("\u{feff}{}", f.mine.replace('\n', "\r\n"));
        let written = set_up_and_undo(&f, content.as_bytes());
        assert!(written.starts_with('\u{feff}'), "{:?} {written:?}", f.tool);
        assert!(
            !written.replace("\r\n", "").contains('\n'),
            "{:?} {written:?}",
            f.tool
        );
    }
}

#[test]
fn an_empty_or_blank_file_is_set_up_like_a_missing_one() {
    for f in files() {
        for content in ["", "\n\n", "\u{feff}"] {
            let home = temp_home();
            let path = put(&f, &home, content.as_bytes());
            let plan = plan_for(&f, &home).unwrap();
            apply(&home.join("state"), &plan, Uuid::nil(), None, false).unwrap();
            assert_ne!(std::fs::read(&path).unwrap(), content.as_bytes());
        }
    }
}

#[test]
fn a_file_the_tool_cant_read_either_is_left_alone_with_its_line_and_column() {
    for f in files().iter().filter(|f| f.format != Format::Env) {
        let broken = match f.format {
            Format::Toml => "theme = \"dark\"\nmodel = \n",
            _ => "{\n  \"theme\": \"dark\"\n  \"model\": \"x\"\n}\n",
        };
        match refused(f, broken.as_bytes()) {
            // Where the comma or the value is missing.
            Error::Unreadable { at: Some(at), .. } => assert_eq!(at.line, 2, "{:?}", f.tool),
            e => panic!("{:?}: {e:?}", f.tool),
        }
    }
}

#[test]
fn a_file_that_isnt_utf8_is_left_alone() {
    for f in files() {
        assert!(
            matches!(
                refused(&f, b"{\"theme\": \"\xff\"}"),
                Error::Encoding { .. }
            ),
            "{:?}",
            f.tool
        );
    }
}

#[test]
fn a_list_where_an_object_belongs_is_left_alone() {
    for f in files().iter().filter(|f| f.format == Format::Json) {
        assert!(
            matches!(
                refused(f, b"[{\"theme\": \"dark\"}]"),
                Error::WrongType { ref key, expected: Kind::Object, .. } if key.is_empty()
            ),
            "{:?}",
            f.tool
        );
    }
}

#[test]
fn a_setting_of_another_type_is_never_replaced() {
    for f in files().iter().filter(|f| !f.wrong_type.is_empty()) {
        match refused(f, f.wrong_type.as_bytes()) {
            Error::WrongType { key, at, .. } => {
                assert_eq!(key, f.wrong_key, "{:?}", f.tool);
                assert!(at.is_some(), "{:?}", f.tool);
            }
            e => panic!("{:?}: {e:?}", f.tool),
        }
    }
}

#[test]
fn a_setting_written_twice_is_left_to_the_person() {
    for f in files().iter().filter(|f| !f.twice.is_empty()) {
        match refused(f, f.twice.as_bytes()) {
            Error::Duplicate { at, .. } => {
                assert_eq!(at.map(|a| a.line), Some(4), "{:?}", f.tool);
            }
            // TOML itself forbids a key twice.
            Error::Unreadable { at, .. } if f.format == Format::Toml => {
                assert_eq!(at.map(|a| a.line), Some(3));
            }
            e => panic!("{:?}: {e:?}", f.tool),
        }
    }
}

#[test]
fn a_huge_file_is_neither_read_whole_nor_changed() {
    for f in files() {
        let home = temp_home();
        let path = put(&f, &home, b"");
        std::fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_len(crate::disk::MAX_SETTINGS_BYTES + 1)
            .unwrap();
        assert!(
            matches!(plan_for(&f, &home), Err(Error::TooLarge { .. })),
            "{:?}",
            f.tool
        );
    }
}

#[test]
fn a_file_where_the_folder_belongs_and_a_folder_where_the_file_belongs_are_named() {
    for f in files() {
        let home = temp_home();
        let path = (f.path)(&home);
        let parent = path.parent().unwrap().to_owned();
        std::fs::create_dir_all(parent.parent().unwrap()).unwrap();
        std::fs::write(&parent, "a file").unwrap();
        match plan_for(&f, &home) {
            Err(Error::NotAFolder { path }) => assert_eq!(path, parent, "{:?}", f.tool),
            other => panic!("{:?}: {:?}", f.tool, other.err()),
        }
        assert_eq!(std::fs::read(&parent).unwrap(), b"a file");

        let home = temp_home();
        let path = (f.path)(&home);
        std::fs::create_dir_all(&path).unwrap();
        assert!(
            matches!(plan_for(&f, &home), Err(Error::IsAFolder { .. })),
            "{:?}",
            f.tool
        );
    }
}

#[cfg(unix)]
#[test]
fn a_linked_file_stays_a_link_and_a_link_to_nothing_stays_as_it_is() {
    for f in files() {
        let home = temp_home();
        let elsewhere = home.join("dotfiles/settings");
        std::fs::create_dir_all(elsewhere.parent().unwrap()).unwrap();
        std::fs::write(&elsewhere, f.mine).unwrap();
        let path = (f.path)(&home);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&elsewhere, &path).unwrap();
        let plan = plan_for(&f, &home).unwrap();
        let state = home.join("state");
        apply(&state, &plan, Uuid::nil(), None, false).unwrap();
        assert!(
            std::fs::symlink_metadata(&path)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        keeps_theme(&f, &std::fs::read_to_string(&elsewhere).unwrap());
        undo(&state, f.tool, &Scope::User, false).unwrap();
        assert_eq!(std::fs::read_to_string(&elsewhere).unwrap(), f.mine);

        std::fs::remove_file(&elsewhere).unwrap();
        assert!(
            matches!(plan_for(&f, &home), Err(Error::BrokenLink { .. })),
            "{:?}",
            f.tool
        );
        assert!(
            std::fs::symlink_metadata(&path)
                .unwrap()
                .file_type()
                .is_symlink()
        );
    }
}

#[cfg(unix)]
#[test]
fn a_read_only_file_stays_read_only_and_unchanged_and_nothing_else_of_the_tool_changes() {
    use std::os::unix::fs::PermissionsExt;
    for f in files() {
        let home = temp_home();
        // Every other file of the tool exists and is writable, so only this one stops it.
        // OpenCode's two files are one setting, so only Gemini CLI has another.
        for other in files().iter().filter(|o| {
            o.tool == f.tool && o.tool != Tool::OpenCode && (o.path)(&home) != path_of(&f, &home)
        }) {
            put(other, &home, other.mine.as_bytes());
        }
        let path = put(&f, &home, f.mine.as_bytes());
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o444)).unwrap();
        let before = snapshot(&home);
        let plan = plan_for(&f, &home).unwrap();
        let state = home.join("state");
        assert!(
            matches!(
                apply(&state, &plan, Uuid::nil(), None, false),
                Err(Error::ReadOnly { path: p }) if p == path
            ),
            "{:?}",
            f.tool
        );
        assert_eq!(snapshot(&home), before, "{:?}", f.tool);
        assert!(crate::record::setups(&state).unwrap_or_default().is_empty());
    }
}

#[cfg(unix)]
#[test]
fn a_folder_kaeso_may_not_write_in_is_found_before_any_file_changes() {
    use std::os::unix::fs::PermissionsExt;
    let home = temp_home();
    let layout = Layout::plain(Os::Linux, &home);
    let settings = home.join(".config/opencode/opencode.json");
    std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
    std::fs::write(&settings, "{\"theme\": \"dark\"}\n").unwrap();
    let keys = home.join(".config/kaeso/keys");
    std::fs::create_dir_all(&keys).unwrap();
    let mut t = target_for(Tool::OpenCode, &home);
    t.key_file = keys.join("opencode.key");
    let plan = crate::plan(Tool::OpenCode, &Scope::User, &layout, &t).unwrap();
    let state = home.join("state");
    let before = snapshot(&home);
    std::fs::set_permissions(&keys, std::fs::Permissions::from_mode(0o500)).unwrap();
    if std::fs::write(keys.join("x"), "").is_ok() {
        // Root writes anywhere; there is nothing to see for it.
        std::fs::set_permissions(&keys, std::fs::Permissions::from_mode(0o700)).unwrap();
        return;
    }
    let result = apply(&state, &plan, Uuid::nil(), None, false);
    std::fs::set_permissions(&keys, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(
        matches!(result, Err(Error::NoAccess { .. })),
        "{:?}",
        result.err()
    );
    assert_eq!(snapshot(&home), before);
    assert!(crate::record::setups(&state).unwrap_or_default().is_empty());
}

#[test]
fn a_write_that_fails_half_way_puts_back_the_files_written_before_it() {
    for (earlier, settings_before) in [(false, "{\"theme\": \"dark\"}\n"), (true, "")] {
        let home = temp_home();
        let layout = Layout::plain(Os::Linux, &home);
        let settings = home.join(".config/opencode/opencode.json");
        let state = home.join("state");
        let mut t = target_for(Tool::OpenCode, &home);
        if earlier {
            // A setup from before: its record and files must come back as they were.
            let plan = crate::plan(Tool::OpenCode, &Scope::User, &layout, &t).unwrap();
            apply(&state, &plan, Uuid::nil(), Some("key_1".into()), false).unwrap();
        } else {
            std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
            std::fs::write(&settings, settings_before).unwrap();
        }
        t.models = vec![crate::Model {
            id: "gpt-5.6".into(),
            name: "GPT-5.6".into(),
        }];
        t.key = Some(Secret::new("sk-kso-newer"));
        let plan = crate::plan(Tool::OpenCode, &Scope::User, &layout, &t).unwrap();
        let before = snapshot(&home);
        let recorded =
            || serde_json::to_string(&crate::record::setups(&state).unwrap_or_default()).unwrap();
        let record_before = recorded();
        crate::record::FAIL_WRITING.with(|f| *f.borrow_mut() = Some(t.key_file.clone()));
        let result = apply(&state, &plan, Uuid::nil(), Some("key_2".into()), false);
        crate::record::FAIL_WRITING.with(|f| *f.borrow_mut() = None);
        assert!(
            matches!(result, Err(Error::Full { .. })),
            "{:?}",
            result.err()
        );
        assert_eq!(snapshot(&home), before, "earlier setup: {earlier}");
        assert_eq!(recorded(), record_before, "earlier setup: {earlier}");
    }
}

#[test]
fn files_that_cant_be_put_back_are_named_and_undo_still_restores_them() {
    let home = temp_home();
    let layout = Layout::plain(Os::Linux, &home);
    let settings = home.join(".config/opencode/opencode.json");
    std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
    std::fs::write(&settings, "{\"theme\": \"dark\"}\n").unwrap();
    let t = target_for(Tool::OpenCode, &home);
    let plan = crate::plan(Tool::OpenCode, &Scope::User, &layout, &t).unwrap();
    let state = home.join("state");
    crate::record::FAIL_WRITING.with(|f| *f.borrow_mut() = Some(t.key_file.clone()));
    crate::record::FAIL_PUTTING_BACK.with(|f| f.set(true));
    let result = apply(&state, &plan, Uuid::nil(), None, false);
    crate::record::FAIL_WRITING.with(|f| *f.borrow_mut() = None);
    crate::record::FAIL_PUTTING_BACK.with(|f| f.set(false));
    match result {
        Err(Error::HalfWritten { path, left }) => {
            assert_eq!(path, Some(t.key_file.clone()));
            assert_eq!(left, std::slice::from_ref(&settings));
        }
        other => panic!("{:?}", other.err()),
    }
    assert_ne!(
        std::fs::read_to_string(&settings).unwrap(),
        "{\"theme\": \"dark\"}\n"
    );
    undo(&state, Tool::OpenCode, &Scope::User, true).unwrap();
    assert_eq!(
        std::fs::read_to_string(&settings).unwrap(),
        "{\"theme\": \"dark\"}\n"
    );
}

#[cfg(windows)]
#[test]
fn a_file_another_program_holds_is_named_and_left_as_it_was() {
    use std::os::windows::fs::OpenOptionsExt;
    let f = &files()[0];
    let home = temp_home();
    let path = put(f, &home, f.mine.as_bytes());
    let plan = plan_for(f, &home).unwrap();
    let held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&path)
        .unwrap();
    let result = apply(&home.join("state"), &plan, Uuid::nil(), None, false);
    drop(held);
    assert!(
        matches!(result, Err(Error::InUse { .. })),
        "{:?}",
        result.err()
    );
    assert_eq!(std::fs::read(&path).unwrap(), f.mine.as_bytes());
}

fn path_of(f: &File, home: &Path) -> PathBuf {
    (f.path)(home)
}

fn snapshot(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_owned()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            if p.ends_with("state") {
                continue;
            }
            if std::fs::symlink_metadata(&p).unwrap().is_dir() {
                stack.push(p.clone());
                out.push((p, Vec::new()));
            } else {
                out.push((p.clone(), std::fs::read(&p).unwrap_or_default()));
            }
        }
    }
    out.sort();
    out
}
