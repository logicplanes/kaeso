use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;
use std::sync::mpsc::RecvTimeoutError;
use std::time::Duration;

use kaeso_instances::keyring;
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::error::{Failure, Outcome};
use crate::files;
use crate::i18n::tr;
use crate::paths::{CREDENTIALS_FILE, CREDENTIALS_LOCK};

pub const STORE_VAR: &str = "KAESO_CREDENTIAL_STORE";
pub use kaeso_instances::sign_in::KEYRING_SERVICE;
const FILE_VERSION: u32 = 1;

#[derive(Clone, Debug)]
pub struct Credential {
    pub client_id: String,
    pub access_token: SecretString,
    pub refresh_token: SecretString,
    pub expires_at: OffsetDateTime,
}

#[derive(Serialize, Deserialize)]
struct Stored {
    client_id: String,
    access_token: String,
    refresh_token: String,
    #[serde(with = "time::serde::rfc3339")]
    expires_at: OffsetDateTime,
}

impl From<&Credential> for Stored {
    fn from(c: &Credential) -> Stored {
        Stored {
            client_id: c.client_id.clone(),
            access_token: c.access_token.expose_secret().to_owned(),
            refresh_token: c.refresh_token.expose_secret().to_owned(),
            expires_at: c.expires_at,
        }
    }
}

impl From<Stored> for Credential {
    fn from(s: Stored) -> Credential {
        Credential {
            client_id: s.client_id,
            access_token: s.access_token.into(),
            refresh_token: s.refresh_token.into(),
            expires_at: s.expires_at,
        }
    }
}

#[derive(Serialize, Deserialize)]
struct FileContent {
    version: u32,
    #[serde(default)]
    credentials: BTreeMap<Uuid, Stored>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Keyring,
    File,
}

impl Place {
    pub fn name(self) -> &'static str {
        match self {
            Place::Keyring => "keyring",
            Place::File => "file",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Choice {
    Auto,
    Keyring,
    File,
}

#[derive(Clone, Debug)]
pub struct Vault {
    dir: PathBuf,
    choice: Choice,
    json: bool,
}

// The OS store can wait on the person: macOS asks whether a program may read an item that
// another build of it saved, in a dialog that may sit behind other windows. After a moment
// kaeso says so; after a while it stops waiting.
const SAY_AFTER: Duration = Duration::from_secs(2);
const GIVE_UP_AFTER: Duration = Duration::from_secs(120);

enum StoreError {
    Keyring(keyring::Error),
    NoAnswer,
    // The store's call ended without an answer, as when the store's code panicked.
    Failed,
}

impl From<keyring::Error> for StoreError {
    fn from(e: keyring::Error) -> StoreError {
        StoreError::Keyring(e)
    }
}

// Runs one call to the OS store on a thread of its own, so a store that waits on a dialog
// can be named and given up on; the thread is left to the store when kaeso stops waiting.
fn waited<T: Send + 'static>(
    call: impl FnOnce() -> Result<T, keyring::Error> + Send + 'static,
    say_after: Duration,
    give_up_after: Duration,
    say: impl FnOnce(),
) -> Result<T, StoreError> {
    let (send, answer) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("credential-store".into())
        .spawn(move || {
            let _ = send.send(call());
        })
        .map_err(|_| StoreError::Failed)?;
    match answer.recv_timeout(say_after) {
        Ok(result) => return result.map_err(StoreError::Keyring),
        Err(RecvTimeoutError::Disconnected) => return Err(StoreError::Failed),
        Err(RecvTimeoutError::Timeout) => say(),
    }
    match answer.recv_timeout(give_up_after.saturating_sub(say_after)) {
        Ok(result) => result.map_err(StoreError::Keyring),
        Err(RecvTimeoutError::Disconnected) => Err(StoreError::Failed),
        Err(RecvTimeoutError::Timeout) => Err(StoreError::NoAnswer),
    }
}

fn no_answer() -> Failure {
    let keyring = keyring_name();
    let minutes = GIVE_UP_AFTER.as_secs() / 60;
    Failure::failed(tr!(
        "No answer from {keyring} within {minutes} minutes.",
        "Keine Antwort von {keyring} innerhalb von {minutes} Minuten.",
        "{keyring}在 {minutes} 分钟内没有响应。"
    ))
    .hint(tr!(
        "Allow kaeso when your system asks. If it doesn't ask, delete the {KEYRING_SERVICE} items in {keyring} and sign in again, or set {STORE_VAR}=file to keep sign-ins in a file only you can read.",
        "Erlauben Sie kaeso den Zugriff, wenn Ihr System fragt. Fragt es nicht, löschen Sie die Einträge {KEYRING_SERVICE} in {keyring} und melden Sie sich neu an, oder setzen Sie {STORE_VAR}=file, um Anmeldungen in einer nur für Sie lesbaren Datei zu halten.",
        "请在系统询问时允许 kaeso。如果没有询问，请删除{keyring}中的 {KEYRING_SERVICE} 条目并重新登录，或设置 {STORE_VAR}=file，将登录信息保存在仅您可读的文件中。"
    ))
}

fn store_failed() -> Failure {
    let keyring = keyring_name();
    Failure::failed(tr!(
        "The call to {keyring} ended without an answer.",
        "Der Aufruf von {keyring} endete ohne Antwort.",
        "对{keyring}的调用未返回结果。"
    ))
    .hint(tr!(
        "Try again; {STORE_VAR}=file keeps sign-ins in a file only you can read instead.",
        "Versuchen Sie es erneut; {STORE_VAR}=file hält Anmeldungen stattdessen in einer nur für Sie lesbaren Datei.",
        "请重试；设置 {STORE_VAR}=file 可改为将登录信息保存在仅您可读的文件中。"
    ))
}

impl StoreError {
    // A store that doesn't answer is an error whatever `KAESO_CREDENTIAL_STORE` says: kaeso
    // can't tell whether it holds the sign-in.
    fn stops(&self, choice: Choice) -> Option<Failure> {
        match self {
            StoreError::NoAnswer => Some(no_answer()),
            StoreError::Failed => Some(store_failed()),
            StoreError::Keyring(e) if choice == Choice::Keyring => Some(keyring_failed(e)),
            StoreError::Keyring(_) => None,
        }
    }
}

pub fn keyring_name() -> String {
    if cfg!(target_os = "macos") {
        tr!(
            "the macOS Keychain",
            "dem macOS-Schlüsselbund",
            "macOS 钥匙串"
        )
    } else if cfg!(windows) {
        tr!(
            "the Windows Credential Manager",
            "der Windows-Anmeldeinformationsverwaltung",
            "Windows 凭据管理器"
        )
    } else {
        tr!(
            "the Secret Service keyring",
            "dem Secret-Service-Schlüsselbund",
            "Secret Service 密钥环"
        )
    }
}

fn keyring_failed(e: &keyring::Error) -> Failure {
    let keyring = keyring_name();
    Failure::failed(tr!(
        "Can't use {keyring}: {e}",
        "Kein Zugriff auf {keyring}: {e}",
        "无法使用{keyring}：{e}"
    ))
    .hint(tr!(
        "Unlock it and try again, or set {STORE_VAR}=file to keep sign-ins in a file only you can read.",
        "Entsperren Sie ihn und versuchen Sie es erneut, oder setzen Sie {STORE_VAR}=file, um Anmeldungen in einer nur für Sie lesbaren Datei zu halten.",
        "请解锁后重试，或设置 {STORE_VAR}=file，将登录信息保存在仅您可读的文件中。"
    ))
}

impl Vault {
    pub fn open(dir: PathBuf, json: bool) -> Outcome<Vault> {
        let choice = match std::env::var(STORE_VAR).unwrap_or_default().as_str() {
            "" | "auto" => Choice::Auto,
            "keyring" => Choice::Keyring,
            "file" => Choice::File,
            other => {
                return Err(Failure::usage(tr!(
                    "{STORE_VAR} is \"{other}\"; it takes auto, keyring or file.",
                    "{STORE_VAR} ist „{other}“; möglich sind auto, keyring oder file.",
                    "{STORE_VAR} 为“{other}”；可选值为 auto、keyring 或 file。"
                )));
            }
        };
        Ok(Vault { dir, choice, json })
    }

    pub fn file_path(&self) -> PathBuf {
        self.dir.join(CREDENTIALS_FILE)
    }

    // Refresh tokens are good once, so two kaeso processes that renew the same sign-in must
    // take turns: the second one then reads what the first one stored.
    pub fn lock(&self) -> Outcome<files::Locked> {
        files::lock(&self.dir, CREDENTIALS_LOCK)
    }

    // One call to the OS store for `account`, said and given up on as `waited` does.
    fn store<T: Send + 'static>(
        &self,
        account: String,
        call: impl FnOnce(keyring::Entry) -> Result<T, keyring::Error> + Send + 'static,
    ) -> Result<T, StoreError> {
        let json = self.json;
        waited(
            move || call(keyring::entry(&account)?),
            SAY_AFTER,
            GIVE_UP_AFTER,
            || {
                let mut stderr = std::io::stderr();
                if json {
                    let _ = writeln!(
                        stderr,
                        "{}",
                        serde_json::json!({ "event": "waiting_for_credential_store" })
                    );
                    return;
                }
                let keyring = keyring_name();
                let _ = writeln!(
                    stderr,
                    "{}",
                    if cfg!(target_os = "macos") {
                        tr!(
                            "Waiting for an answer from {keyring}: if your system asks whether kaeso may use its sign-in, choose Always Allow.",
                            "Warte auf eine Antwort von {keyring}: Fragt Ihr System, ob kaeso seine Anmeldung nutzen darf, wählen Sie „Immer erlauben“.",
                            "正在等待{keyring}响应：如果系统询问是否允许 kaeso 使用其登录信息，请选择“始终允许”。"
                        )
                    } else {
                        tr!(
                            "Waiting for an answer from {keyring}: if your system asks whether kaeso may use its sign-in, allow it.",
                            "Warte auf eine Antwort von {keyring}: Fragt Ihr System, ob kaeso seine Anmeldung nutzen darf, erlauben Sie es.",
                            "正在等待{keyring}响应：如果系统询问是否允许 kaeso 使用其登录信息，请允许。"
                        )
                    }
                );
            },
        )
    }

    fn in_keyring(&self, instance: Uuid) -> Result<Option<Credential>, StoreError> {
        match self.store(instance.to_string(), |e| e.get_password()) {
            Ok(secret) => Ok(serde_json::from_str::<Stored>(&secret).ok().map(Into::into)),
            Err(StoreError::Keyring(keyring::Error::NoEntry)) => Ok(None),
            Err(e) => Err(e),
        }
    }

    fn file(&self) -> Outcome<FileContent> {
        let empty = FileContent {
            version: FILE_VERSION,
            credentials: BTreeMap::new(),
        };
        let Some(bytes) = files::read(&self.file_path())? else {
            return Ok(empty);
        };
        Ok(serde_json::from_slice::<FileContent>(&bytes)
            .ok()
            .filter(|content| content.version == FILE_VERSION)
            .unwrap_or(empty))
    }

    fn write_file(&self, content: &FileContent) -> Outcome<()> {
        let path = self.file_path();
        if content.credentials.is_empty() {
            return match std::fs::remove_file(&path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(Failure::file(&path, &e)),
                _ => Ok(()),
            };
        }
        let mut bytes =
            serde_json::to_vec_pretty(content).map_err(|e| Failure::failed(e.to_string()))?;
        bytes.push(b'\n');
        files::replace(&path, &bytes)
    }

    // `put` clears the file's copy whenever the OS store takes one, so a copy in the file is the newer one.
    pub fn get(&self, instance: Uuid) -> Outcome<Option<(Credential, Place)>> {
        if self.choice == Choice::Auto
            && let Some(stored) = self.file()?.credentials.remove(&instance)
        {
            return Ok(Some((stored.into(), Place::File)));
        }
        if self.choice != Choice::File {
            match self.in_keyring(instance) {
                Ok(Some(found)) => return Ok(Some((found, Place::Keyring))),
                Ok(None) => {}
                Err(e) => {
                    if let Some(stopped) = e.stops(self.choice) {
                        return Err(stopped);
                    }
                }
            }
        }
        if self.choice == Choice::Keyring {
            return Ok(None);
        }
        let mut content = self.file()?;
        Ok(content
            .credentials
            .remove(&instance)
            .map(|stored| (stored.into(), Place::File)))
    }

    // Callers hold `lock()`.
    pub fn put(&self, instance: Uuid, credential: &Credential) -> Outcome<Place> {
        let stored = Stored::from(credential);
        if self.choice != Choice::File {
            let secret =
                serde_json::to_string(&stored).map_err(|e| Failure::failed(e.to_string()))?;
            match self.store(instance.to_string(), move |e| e.set_password(&secret)) {
                Ok(()) => {
                    self.forget_in_file(instance)?;
                    return Ok(Place::Keyring);
                }
                // A sign-in or key that can't be written to a store that doesn't answer is
                // kept in the file rather than lost; `get` reads the file's copy first.
                Err(e) if self.choice == Choice::Keyring => {
                    return Err(e.stops(self.choice).unwrap_or_else(store_failed));
                }
                Err(_) => {}
            }
        }
        let mut content = self.file()?;
        content.credentials.insert(instance, stored);
        self.write_file(&content)?;
        Ok(Place::File)
    }

    fn forget_in_file(&self, instance: Uuid) -> Outcome<()> {
        let mut content = self.file()?;
        if content.credentials.remove(&instance).is_some() {
            self.write_file(&content)?;
        }
        Ok(())
    }

    // Callers hold `lock()`.
    pub fn remove(&self, instance: Uuid) -> Outcome<()> {
        if self.choice != Choice::File {
            match self.store(instance.to_string(), |e| e.delete_credential()) {
                Ok(()) | Err(StoreError::Keyring(keyring::Error::NoEntry)) => {}
                Err(e) => {
                    if let Some(stopped) = e.stops(self.choice) {
                        return Err(stopped);
                    }
                }
            }
        }
        if self.choice == Choice::Keyring {
            return Ok(());
        }
        self.forget_in_file(instance)
    }
}

// The keys `kaeso setup` makes for coding tools, one per instance and tool, kept like the
// sign-ins: in the OS store, or in a file only the person can read.
const KEYS_FILE: &str = "keys.json";

#[derive(Default, Serialize, Deserialize)]
struct KeysContent {
    version: u32,
    #[serde(default)]
    keys: BTreeMap<String, String>,
}

impl Vault {
    fn key_account(instance: Uuid, name: &str) -> String {
        format!("{instance}/{name}")
    }

    fn keys_path(&self) -> PathBuf {
        self.dir.join(KEYS_FILE)
    }

    fn keys_file(&self) -> Outcome<KeysContent> {
        let Some(bytes) = files::read(&self.keys_path())? else {
            return Ok(KeysContent {
                version: FILE_VERSION,
                keys: BTreeMap::new(),
            });
        };
        Ok(serde_json::from_slice::<KeysContent>(&bytes)
            .ok()
            .filter(|content| content.version == FILE_VERSION)
            .unwrap_or(KeysContent {
                version: FILE_VERSION,
                keys: BTreeMap::new(),
            }))
    }

    fn write_keys(&self, content: &KeysContent) -> Outcome<()> {
        let path = self.keys_path();
        if content.keys.is_empty() {
            return match std::fs::remove_file(&path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(Failure::file(&path, &e)),
                _ => Ok(()),
            };
        }
        let mut bytes =
            serde_json::to_vec_pretty(content).map_err(|e| Failure::failed(e.to_string()))?;
        bytes.push(b'\n');
        files::replace(&path, &bytes)
    }

    pub fn get_key(&self, instance: Uuid, name: &str) -> Outcome<Option<SecretString>> {
        let account = Self::key_account(instance, name);
        if self.choice == Choice::Auto
            && let Some(key) = self.keys_file()?.keys.remove(&account)
        {
            return Ok(Some(key.into()));
        }
        if self.choice != Choice::File {
            match self.store(account.clone(), |e| e.get_password()) {
                Ok(key) => return Ok(Some(key.into())),
                Err(StoreError::Keyring(keyring::Error::NoEntry)) => {}
                Err(e) => {
                    if let Some(stopped) = e.stops(self.choice) {
                        return Err(stopped);
                    }
                }
            }
        }
        if self.choice == Choice::Keyring {
            return Ok(None);
        }
        Ok(self.keys_file()?.keys.remove(&account).map(Into::into))
    }

    // Callers hold `lock()`.
    pub fn put_key(&self, instance: Uuid, name: &str, key: &SecretString) -> Outcome<Place> {
        let account = Self::key_account(instance, name);
        if self.choice != Choice::File {
            let secret = key.clone();
            match self.store(account.clone(), move |e| {
                e.set_password(secret.expose_secret())
            }) {
                Ok(()) => {
                    let mut content = self.keys_file()?;
                    if content.keys.remove(&account).is_some() {
                        self.write_keys(&content)?;
                    }
                    return Ok(Place::Keyring);
                }
                // A sign-in or key that can't be written to a store that doesn't answer is
                // kept in the file rather than lost; `get` reads the file's copy first.
                Err(e) if self.choice == Choice::Keyring => {
                    return Err(e.stops(self.choice).unwrap_or_else(store_failed));
                }
                Err(_) => {}
            }
        }
        let mut content = self.keys_file()?;
        content.version = FILE_VERSION;
        content.keys.insert(account, key.expose_secret().to_owned());
        self.write_keys(&content)?;
        Ok(Place::File)
    }

    // Callers hold `lock()`.
    pub fn remove_key(&self, instance: Uuid, name: &str) -> Outcome<()> {
        let account = Self::key_account(instance, name);
        if self.choice != Choice::File {
            match self.store(account.clone(), |e| e.delete_credential()) {
                Ok(()) | Err(StoreError::Keyring(keyring::Error::NoEntry)) => {}
                Err(e) => {
                    if let Some(stopped) = e.stops(self.choice) {
                        return Err(stopped);
                    }
                }
            }
        }
        if self.choice == Choice::Keyring {
            return Ok(());
        }
        let mut content = self.keys_file()?;
        if content.keys.remove(&account).is_some() {
            self.write_keys(&content)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn vault() -> Vault {
        Vault {
            dir: std::env::temp_dir().join(format!("kaeso-cli-vault-{}", Uuid::now_v7())),
            choice: Choice::File,
            json: false,
        }
    }

    fn credential(access: &str) -> Credential {
        Credential {
            client_id: "client_1".into(),
            access_token: access.to_owned().into(),
            refresh_token: "kso_rt_r".to_owned().into(),
            expires_at: time::macros::datetime!(2026-12-07 11:00:00 UTC),
        }
    }

    #[test]
    fn a_tools_key_is_kept_apart_from_the_sign_ins_and_only_the_person_can_read_it() {
        let file = vault();
        let instance = Uuid::now_v7();
        let _lock = file.lock().unwrap();
        let key: SecretString = "sk-kso-claude".to_owned().into();
        assert_eq!(
            file.put_key(instance, "claude-code", &key).unwrap(),
            Place::File
        );
        assert_eq!(
            file.get_key(instance, "claude-code")
                .unwrap()
                .unwrap()
                .expose_secret(),
            "sk-kso-claude"
        );
        assert!(file.get_key(instance, "codex").unwrap().is_none());
        assert!(
            file.get(instance).unwrap().is_none(),
            "no sign-in came with it"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(file.keys_path())
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        file.remove_key(instance, "claude-code").unwrap();
        assert!(file.get_key(instance, "claude-code").unwrap().is_none());
        assert!(!file.keys_path().exists());
    }

    #[test]
    fn a_sign_in_the_file_had_to_take_is_read_before_the_os_store() {
        let file = vault();
        let instance = Uuid::now_v7();
        let _lock = file.lock().unwrap();
        file.put(instance, &credential("kso_at_newer")).unwrap();
        let auto = Vault {
            dir: file.dir.clone(),
            choice: Choice::Auto,
            json: false,
        };
        let (found, place) = auto.get(instance).unwrap().unwrap();
        assert_eq!(found.access_token.expose_secret(), "kso_at_newer");
        assert_eq!(place, Place::File);
    }

    #[test]
    fn the_file_keeps_one_sign_in_per_instance_and_goes_away_when_empty() {
        let vault = vault();
        let (a, b) = (Uuid::now_v7(), Uuid::now_v7());
        assert!(vault.get(a).unwrap().is_none());
        let _lock = vault.lock().unwrap();
        assert_eq!(vault.put(a, &credential("kso_at_a")).unwrap(), Place::File);
        vault.put(b, &credential("kso_at_b")).unwrap();
        vault.put(a, &credential("kso_at_a2")).unwrap();
        let (found, place) = vault.get(a).unwrap().unwrap();
        assert_eq!(found.access_token.expose_secret(), "kso_at_a2");
        assert_eq!(place, Place::File);
        vault.remove(a).unwrap();
        assert!(vault.get(a).unwrap().is_none());
        assert_eq!(
            vault
                .get(b)
                .unwrap()
                .unwrap()
                .0
                .access_token
                .expose_secret(),
            "kso_at_b"
        );
        vault.remove(b).unwrap();
        assert!(!vault.file_path().exists());
    }

    #[cfg(unix)]
    #[test]
    fn the_file_is_readable_by_its_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let vault = vault();
        let _lock = vault.lock().unwrap();
        vault.put(Uuid::now_v7(), &credential("kso_at_a")).unwrap();
        let mode = |p: PathBuf| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(vault.file_path()), 0o600);
        assert_eq!(mode(vault.dir.clone()), 0o700);
    }

    #[test]
    fn a_credential_never_prints_its_tokens() {
        let shown = format!("{:?}", credential("kso_at_secret"));
        assert!(!shown.contains("kso_at_secret"), "{shown}");
        assert!(!shown.contains("kso_rt_r"), "{shown}");
    }

    #[test]
    fn a_store_that_waits_on_the_person_is_named_then_given_up_on() {
        let long = Duration::from_secs(600);
        let said = std::cell::Cell::new(0);
        let quick = waited(|| Ok(1), long, long, || said.set(said.get() + 1));
        assert!(matches!(quick, Ok(1)));
        assert_eq!(said.get(), 0, "a store that answers is never named");

        // The store answers only once kaeso has said it waits.
        let (release, released) = std::sync::mpsc::channel::<()>();
        let slow = waited(
            move || {
                released.recv().map_err(|_| keyring::Error::NoEntry)?;
                Ok(2)
            },
            Duration::ZERO,
            long,
            || {
                said.set(said.get() + 1);
                release.send(()).unwrap();
            },
        );
        assert!(matches!(slow, Ok(2)));
        assert_eq!(said.get(), 1, "named once, then its answer");

        let (_never, waiting) = std::sync::mpsc::channel::<()>();
        let stuck = waited(
            move || {
                let _ = waiting.recv();
                Ok(3)
            },
            Duration::ZERO,
            Duration::ZERO,
            || {},
        );
        assert!(matches!(stuck, Err(StoreError::NoAnswer)));
        let failure = no_answer();
        assert!(
            failure.message.starts_with("No answer from "),
            "{}",
            failure.message
        );
        assert!(
            failure
                .hint
                .unwrap()
                .contains("KAESO_CREDENTIAL_STORE=file")
        );

        let refused = waited(|| Err::<(), _>(keyring::Error::NoEntry), long, long, || {});
        assert!(matches!(
            refused,
            Err(StoreError::Keyring(keyring::Error::NoEntry))
        ));

        let panicked = waited(
            || -> Result<(), keyring::Error> { panic!("the store's code") },
            long,
            long,
            || {},
        );
        assert!(matches!(panicked, Err(StoreError::Failed)));
    }

    #[test]
    fn only_a_store_that_doesnt_answer_stops_auto_and_writes_go_to_the_file() {
        assert!(StoreError::NoAnswer.stops(Choice::Auto).is_some());
        assert!(StoreError::Failed.stops(Choice::Auto).is_some());
        assert!(
            StoreError::Keyring(keyring::Error::NoEntry)
                .stops(Choice::Auto)
                .is_none()
        );
        assert!(
            StoreError::Keyring(keyring::Error::NoEntry)
                .stops(Choice::Keyring)
                .is_some()
        );
    }
}
