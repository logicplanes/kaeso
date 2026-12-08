use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use clap::ArgMatches;
use kaeso_update::signature;
use reqwest::{StatusCode, Url, redirect};
use semver::Version;
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::commands::Ctx;
use crate::error::{Code, Failure, Outcome};
use crate::i18n::tr;
use crate::output::Reply;
use crate::release::{self, Install, RELEASES, TARGET, VERSION};
use crate::{files, paths};

pub const DOWNLOAD_VAR: &str = "KAESO_DOWNLOAD_URL";
const CHECKSUMS: &str = "kaeso-checksums.txt";
const LOCK: &str = "upgrade.lock";
const CONNECT: Duration = Duration::from_secs(15);
const TIMEOUT: Duration = Duration::from_secs(600);
const MAX_LIST: usize = 64 * 1024;
// Several times the largest archive, so a wrong or hostile answer can't fill the memory.
const MAX_ARCHIVE: usize = 256 * 1024 * 1024;

fn local(url: &Url) -> bool {
    matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))
}

// A download never leaves TLS, on the first request or after a redirect; only this machine
// itself may be asked in clear text.
fn safe(url: &Url) -> bool {
    url.scheme() == "https" || (url.scheme() == "http" && local(url))
}

fn source() -> Outcome<Url> {
    let given = std::env::var(DOWNLOAD_VAR)
        .ok()
        .filter(|v| !v.trim().is_empty());
    let text = given.as_deref().unwrap_or(RELEASES).trim();
    let text = text.trim_end_matches('/');
    match Url::parse(&format!("{text}/")) {
        Ok(url) if safe(&url) => Ok(url),
        _ => Err(Failure::usage(tr!(
            "{DOWNLOAD_VAR} is \"{text}\", which is no https address.",
            "{DOWNLOAD_VAR} ist „{text}“ und damit keine https-Adresse.",
            "{DOWNLOAD_VAR} 为“{text}”，不是 https 地址。"
        ))
        .hint(tr!(
            "Set it to the address of a copy of {RELEASES}, or unset it.",
            "Setzen Sie die Adresse einer Kopie von {RELEASES} oder entfernen Sie die Variable.",
            "请将其设为 {RELEASES} 的镜像地址，或取消设置。"
        ))),
    }
}

fn client() -> Outcome<reqwest::Client> {
    kaeso_crypto::tls::install();
    reqwest::Client::builder()
        .user_agent(concat!("kaeso-cli/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(CONNECT)
        .timeout(TIMEOUT)
        .redirect(redirect::Policy::custom(|attempt| {
            if attempt.previous().len() > 8 || !safe(attempt.url()) {
                attempt.stop()
            } else {
                attempt.follow()
            }
        }))
        .build()
        .map_err(|e| Failure::failed(e.to_string()))
}

fn unreachable(url: &Url) -> Failure {
    let host = url.host_str().unwrap_or_default();
    Failure::new(
        Code::Unreachable,
        tr!(
            "kaeso can't reach {host} for the download.",
            "kaeso erreicht {host} für den Download nicht.",
            "kaeso 无法连接 {host} 进行下载。"
        ),
    )
    .hint(tr!(
        "Check the connection and try again. Behind a proxy, set HTTPS_PROXY.",
        "Prüfen Sie die Verbindung und versuchen Sie es erneut. Hinter einem Proxy setzen Sie HTTPS_PROXY.",
        "请检查网络后重试。如使用代理，请设置 HTTPS_PROXY。"
    ))
}

async fn fetch(http: &reqwest::Client, url: &Url, most: usize) -> Outcome<Option<Vec<u8>>> {
    let mut response = http
        .get(url.clone())
        .send()
        .await
        .map_err(|_| unreachable(url))?;
    let status = response.status();
    if status == StatusCode::NOT_FOUND {
        return Ok(None);
    }
    if !status.is_success() {
        let (host, status) = (url.host_str().unwrap_or_default(), status.as_u16());
        return Err(Failure::failed(tr!(
            "{host} answered the download with HTTP {status}.",
            "{host} hat den Download mit HTTP {status} beantwortet.",
            "{host} 对下载请求返回了 HTTP {status}。"
        ))
        .hint(tr!(
            "Try again in a few minutes.",
            "Versuchen Sie es in einigen Minuten erneut.",
            "请几分钟后重试。"
        )));
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| unreachable(url))? {
        if body.len() + chunk.len() > most {
            return Err(Failure::failed(tr!(
                "{url} is larger than any kaeso download, so kaeso stopped reading it.",
                "{url} ist größer als jeder kaeso-Download, daher hat kaeso das Lesen beendet.",
                "{url} 超出了 kaeso 下载文件应有的大小，kaeso 已停止读取。"
            )));
        }
        body.extend_from_slice(&chunk);
    }
    Ok(Some(body))
}

#[derive(Debug, PartialEq, Eq)]
struct Archive {
    version: Version,
    name: String,
    sha256: String,
}

fn extension(target: &str) -> &'static str {
    if target.contains("windows") {
        "zip"
    } else {
        "tar.gz"
    }
}

// The list is what `sha256sum` writes: a hash, two spaces and `kaeso-<version>-<target>.<ext>`.
fn listed(list: &str, target: &str) -> Option<Archive> {
    let end = format!("-{target}.{}", extension(target));
    list.lines().find_map(|line| {
        let (sha256, name) = line.split_once(char::is_whitespace)?;
        let name = name.trim().trim_start_matches('*');
        let version = name.strip_prefix("kaeso-")?.strip_suffix(&end)?;
        let hex = sha256.len() == 64 && sha256.bytes().all(|b| b.is_ascii_hexdigit());
        Some(Archive {
            version: Version::parse(version).ok().filter(|_| hex)?,
            name: name.to_owned(),
            sha256: sha256.to_ascii_lowercase(),
        })
    })
}

fn join(base: &Url, path: &str) -> Outcome<Url> {
    base.join(path).map_err(|e| Failure::failed(e.to_string()))
}

async fn release(http: &reqwest::Client, base: &Url, wanted: Option<&Version>) -> Outcome<Archive> {
    let folder = match wanted {
        Some(version) => format!("download/v{version}/"),
        None => "latest/download/".to_owned(),
    };
    let folder = join(base, &folder)?;
    let url = join(&folder, CHECKSUMS)?;
    let Some(list) = fetch(http, &url, MAX_LIST).await? else {
        return Err(match wanted {
            Some(version) => Failure::new(
                Code::NotFound,
                tr!(
                    "There is no kaeso {version} to download.",
                    "Es gibt kein kaeso {version} zum Herunterladen.",
                    "没有可下载的 kaeso {version}。"
                ),
            )
            .hint(tr!(
                "{RELEASES} lists every release.",
                "{RELEASES} führt alle Versionen auf.",
                "{RELEASES} 列出了所有版本。"
            )),
            None => Failure::new(
                Code::NotFound,
                tr!(
                    "The newest Kaeso release has no kaeso to download.",
                    "Die neueste Kaeso-Version enthält kein kaeso zum Herunterladen.",
                    "最新的 Kaeso 版本没有可下载的 kaeso。"
                ),
            )
            .hint(tr!(
                "Name a release with --to; {RELEASES} lists every release.",
                "Nennen Sie eine Version mit --to; {RELEASES} führt alle Versionen auf.",
                "请用 --to 指定版本；{RELEASES} 列出了所有版本。"
            )),
        });
    };
    let keys = signature::built_in_keys();
    if !keys.is_empty() {
        let signed = fetch(http, &join(&folder, &format!("{CHECKSUMS}.sig"))?, MAX_LIST).await?;
        signature::verify(&list, signed.as_deref(), &keys).map_err(|_| {
            Failure::failed(tr!(
                "The release's list of downloads isn't signed with Kaeso's release keys.",
                "Die Downloadliste der Version ist nicht mit Kaesos Release-Schlüsseln signiert.",
                "该版本的下载列表没有 Kaeso 发布密钥的签名。"
            ))
            .hint(tr!(
                "Nothing was changed. Try again later, and report it if it stays.",
                "Es wurde nichts geändert. Versuchen Sie es später erneut und melden Sie es, wenn es bleibt.",
                "未做任何更改。请稍后重试；若问题持续，请报告。"
            ))
        })?;
    }
    let found = listed(&String::from_utf8_lossy(&list), TARGET)
        .filter(|archive| wanted.is_none_or(|version| *version == archive.version));
    found.ok_or_else(|| {
        Failure::new(
            Code::NotFound,
            tr!(
                "This release has no kaeso for {TARGET}.",
                "Diese Version enthält kein kaeso für {TARGET}.",
                "该版本没有适用于 {TARGET} 的 kaeso。"
            ),
        )
        .hint(tr!(
            "{RELEASES} lists the downloads of every release.",
            "{RELEASES} führt die Downloads aller Versionen auf.",
            "{RELEASES} 列出了所有版本的下载文件。"
        ))
    })
}

fn damaged(name: &str) -> Failure {
    Failure::failed(tr!(
        "{name} is not the archive the release lists, so kaeso left it alone.",
        "{name} ist nicht das Archiv, das die Version aufführt, daher hat kaeso es nicht angerührt.",
        "{name} 与版本列出的归档不符，kaeso 未使用它。"
    ))
    .hint(tr!(
        "Nothing was changed. Try again; a download can break on the way.",
        "Es wurde nichts geändert. Versuchen Sie es erneut; ein Download kann unterwegs beschädigt werden.",
        "未做任何更改。请重试；下载过程中文件可能损坏。"
    ))
}

#[cfg(not(windows))]
fn binary_in(archive: &[u8]) -> Option<Vec<u8>> {
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(archive));
    for entry in archive.entries().ok()? {
        let mut entry = entry.ok()?;
        let wanted = entry.header().entry_type().is_file()
            && entry.path().ok()?.file_name().is_some_and(|n| n == "kaeso");
        if wanted {
            let mut binary = Vec::new();
            entry.read_to_end(&mut binary).ok()?;
            return Some(binary);
        }
    }
    None
}

#[cfg(windows)]
fn binary_in(archive: &[u8]) -> Option<Vec<u8>> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(archive)).ok()?;
    let name = archive
        .file_names()
        .filter_map(Result::ok)
        .find(|name| *name == "kaeso.exe" || name.ends_with("/kaeso.exe"))?
        .into_owned();
    let mut binary = Vec::new();
    archive.by_name(&name).ok()?.read_to_end(&mut binary).ok()?;
    Some(binary)
}

struct Places {
    fresh: PathBuf,
    old: PathBuf,
}

fn places(binary: &Path) -> Places {
    let name = binary.file_name().unwrap_or_default().to_string_lossy();
    let (stem, ext) = match name.strip_suffix(".exe") {
        Some(stem) => (stem, ".exe"),
        None => (name.as_ref(), ""),
    };
    Places {
        fresh: binary.with_file_name(format!(".{stem}-upgrade{ext}")),
        old: binary.with_file_name(format!(".{stem}-old{ext}")),
    }
}

fn unwritable(binary: &Path, e: &std::io::Error) -> Failure {
    let folder = release::shown(binary.parent().unwrap_or(binary));
    if e.kind() != std::io::ErrorKind::PermissionDenied {
        return Failure::file(binary, e);
    }
    Failure::failed(tr!(
        "You may not write to {folder}, where this kaeso is installed.",
        "Sie dürfen nicht in {folder} schreiben, wo dieses kaeso installiert ist.",
        "您无权写入此 kaeso 所在的 {folder}。"
    ))
    .hint(if cfg!(windows) {
        tr!(
            "Run `kaeso upgrade` in a terminal started as administrator.",
            "Führen Sie `kaeso upgrade` in einem als Administrator gestarteten Terminal aus.",
            "请在以管理员身份启动的终端中运行 `kaeso upgrade`。"
        )
    } else {
        tr!(
            "Run `sudo kaeso upgrade`.",
            "Führen Sie `sudo kaeso upgrade` aus.",
            "请运行 `sudo kaeso upgrade`。"
        )
    })
}

fn write(path: &Path, binary: &[u8]) -> std::io::Result<()> {
    let _ = std::fs::remove_file(path);
    let mut options = std::fs::OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o755);
    let mut file = options.open(path)?;
    file.write_all(binary)?;
    file.sync_all()
}

// The new binary proves that it starts on this machine and is the release it claims to be
// before it takes the place of the one that works.
async fn starts(fresh: &Path, version: &Version) -> bool {
    let run = tokio::process::Command::new(fresh)
        .args(["version", "--json"])
        .stdin(std::process::Stdio::null())
        .output();
    let Ok(Ok(output)) = tokio::time::timeout(Duration::from_secs(30), run).await else {
        return false;
    };
    serde_json::from_slice::<serde_json::Value>(&output.stdout).is_ok_and(|said| {
        output.status.success() && said.get("version") == Some(&json!(version.to_string()))
    })
}

// A rename within one folder is one step everywhere. Windows refuses to overwrite a program
// that runs but lets it be renamed, so the running one steps aside first and is deleted by
// the next upgrade.
fn swap(binary: &Path, places: &Places) -> std::io::Result<()> {
    if cfg!(windows) {
        let _ = std::fs::remove_file(&places.old);
        std::fs::rename(binary, &places.old)?;
        if let Err(e) = std::fs::rename(&places.fresh, binary) {
            let _ = std::fs::rename(&places.old, binary);
            return Err(e);
        }
        Ok(())
    } else {
        std::fs::rename(&places.fresh, binary)
    }
}

fn checked(current: &Version, found: &Version, install: &Install) -> Reply {
    let newer = found > current;
    let command = install
        .manager
        .map_or(Some("kaeso upgrade"), |manager| manager.command());
    let text = if !newer {
        tr!(
            "kaeso {current} is the newest release.",
            "kaeso {current} ist die neueste Version.",
            "kaeso {current} 已是最新版本。"
        )
    } else {
        let how = match (install.manager, command) {
            (None, _) => tr!(
                "Run `kaeso upgrade` to install it.",
                "Führen Sie `kaeso upgrade` aus, um sie zu installieren.",
                "运行 `kaeso upgrade` 即可安装。"
            ),
            (Some(_), Some(command)) => tr!(
                "Run `{command}` to install it.",
                "Führen Sie `{command}` aus, um sie zu installieren.",
                "运行 `{command}` 即可安装。"
            ),
            (Some(manager), None) => {
                let name = manager.name();
                tr!(
                    "{name} installed this kaeso and updates it.",
                    "{name} hat dieses kaeso installiert und aktualisiert es.",
                    "此 kaeso 由 {name} 安装并负责更新。"
                )
            }
        };
        let news = tr!(
            "kaeso {found} is out; this is {current}.",
            "kaeso {found} ist erschienen; dies ist {current}.",
            "kaeso {found} 已发布；当前为 {current}。"
        );
        format!("{news}\n{how}")
    };
    Reply {
        data: json!({
            "current": current.to_string(),
            "latest": found.to_string(),
            "newer": newer,
            "installed_by": install.manager.map(release::Manager::id),
            "upgrade_command": command,
        }),
        text,
    }
}

pub async fn run(ctx: &Ctx, matches: &ArgMatches) -> Outcome<Reply> {
    let current = Version::parse(VERSION).map_err(|e| Failure::failed(e.to_string()))?;
    let wanted = match matches.get_one::<String>("to") {
        Some(text) => Some(
            Version::parse(text.trim().trim_start_matches('v')).map_err(|_| {
                Failure::usage(tr!(
                    "\"{text}\" is no version; write one as 1.2.3.",
                    "„{text}“ ist keine Version; schreiben Sie sie wie 1.2.3.",
                    "“{text}”不是版本号；请写成 1.2.3 的形式。"
                ))
            })?,
        ),
        None => None,
    };
    let check = matches.get_flag("check");
    let install = release::install()?;
    if let (Some(manager), false) = (install.manager, check) {
        let name = manager.name();
        return Err(Failure::failed(tr!(
            "{name} installed this kaeso, so `kaeso upgrade` leaves it alone.",
            "{name} hat dieses kaeso installiert, daher rührt `kaeso upgrade` es nicht an.",
            "此 kaeso 由 {name} 安装，因此 `kaeso upgrade` 不会改动它。"
        ))
        .hint(manager.how()));
    }
    let base = source()?;
    let http = client()?;
    let found = release(&http, &base, wanted.as_ref()).await?;
    if check {
        return Ok(checked(&current, &found.version, &install));
    }
    let path = release::shown(&install.binary);
    let to = found.version.to_string();
    let same = found.version == current && !matches.get_flag("force");
    if same || (wanted.is_none() && found.version < current) {
        let text = if found.version == current {
            tr!(
                "kaeso {current} is already installed.",
                "kaeso {current} ist bereits installiert.",
                "已安装 kaeso {current}。"
            )
        } else {
            tr!(
                "kaeso {current} is newer than the newest release, {to}. Nothing was changed.",
                "kaeso {current} ist neuer als die neueste Version {to}. Es wurde nichts geändert.",
                "kaeso {current} 比最新版本 {to} 更新。未做任何更改。"
            )
        };
        return Ok(Reply {
            data: json!({ "from": VERSION, "to": VERSION, "changed": false, "path": path }),
            text,
        });
    }
    let _lock = files::lock(&paths::config_dir()?, LOCK)?;
    let places = places(&install.binary);
    let _ = std::fs::remove_file(&places.old);
    write(&places.fresh, &[]).map_err(|e| unwritable(&install.binary, &e))?;
    let removed = |failure: Failure| {
        let _ = std::fs::remove_file(&places.fresh);
        failure
    };
    ctx.out.progress(&tr!(
        "Downloading kaeso {to} for {TARGET}…",
        "kaeso {to} für {TARGET} wird heruntergeladen …",
        "正在下载适用于 {TARGET} 的 kaeso {to}…"
    ));
    let folder = join(&base, &format!("download/v{to}/")).map_err(removed)?;
    let url = join(&folder, &found.name).map_err(removed)?;
    let archive = fetch(&http, &url, MAX_ARCHIVE)
        .await
        .map_err(removed)?
        .ok_or_else(|| removed(damaged(&found.name)))?;
    let sum: String = Sha256::digest(&archive)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let binary = (sum == found.sha256)
        .then(|| binary_in(&archive))
        .flatten()
        .ok_or_else(|| removed(damaged(&found.name)))?;
    write(&places.fresh, &binary).map_err(|e| removed(unwritable(&install.binary, &e)))?;
    if !starts(&places.fresh, &found.version).await {
        return Err(removed(
            Failure::failed(tr!(
                "The downloaded kaeso {to} doesn't start on this machine, so {current} stays.",
                "Das heruntergeladene kaeso {to} startet auf diesem Rechner nicht, daher bleibt {current}.",
                "下载的 kaeso {to} 无法在本机启动，因此保留 {current}。"
            ))
            .hint(tr!(
                "Nothing was changed. Report it at https://github.com/logicplanes/kaeso/issues with the output of `kaeso version`.",
                "Es wurde nichts geändert. Melden Sie es unter https://github.com/logicplanes/kaeso/issues mit der Ausgabe von `kaeso version`.",
                "未做任何更改。请附上 `kaeso version` 的输出，在 https://github.com/logicplanes/kaeso/issues 报告。"
            )),
        ));
    }
    swap(&install.binary, &places).map_err(|e| removed(unwritable(&install.binary, &e)))?;
    let done = ctx.out.done(&if found.version == current {
        tr!(
            "kaeso {to} is installed again.",
            "kaeso {to} ist erneut installiert.",
            "已重新安装 kaeso {to}。"
        )
    } else {
        tr!(
            "kaeso {current} is now {to}.",
            "kaeso {current} ist jetzt {to}.",
            "kaeso {current} 已更新为 {to}。"
        )
    });
    Ok(Reply {
        data: json!({ "from": VERSION, "to": to, "changed": true, "path": path }),
        text: format!("{done}\n{}", ctx.out.dim(&path)),
    })
}

#[cfg(test)]
mod tests {
    use super::{Archive, listed, places, safe};
    use reqwest::Url;
    use semver::Version;
    use std::path::Path;

    const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    #[test]
    fn the_list_names_the_archive_of_a_target_and_its_version() {
        let list = format!(
            "{A}  kaeso-1.2.3-rc.1-x86_64-unknown-linux-gnu.tar.gz\n{B} *kaeso-1.2.3-rc.1-aarch64-pc-windows-msvc.zip\nshort  kaeso-1.2.3-rc.1-aarch64-apple-darwin.tar.gz\n{A}  kaeso_1.2.3_amd64.deb\n"
        );
        assert_eq!(
            listed(&list, "x86_64-unknown-linux-gnu"),
            Some(Archive {
                version: Version::parse("1.2.3-rc.1").unwrap_or(Version::new(0, 0, 0)),
                name: "kaeso-1.2.3-rc.1-x86_64-unknown-linux-gnu.tar.gz".to_owned(),
                sha256: A.to_owned(),
            })
        );
        let windows = listed(&list, "aarch64-pc-windows-msvc");
        assert_eq!(windows.map(|a| a.sha256), Some(B.to_owned()));
        assert_eq!(listed(&list, "aarch64-apple-darwin"), None);
        assert_eq!(listed(&list, "x86_64-unknown-linux-musl"), None);
    }

    #[test]
    fn downloads_stay_on_tls_except_from_this_machine() {
        let safe = |url: &str| Url::parse(url).is_ok_and(|url| safe(&url));
        assert!(safe("https://github.com/logicplanes/kaeso/releases/"));
        assert!(safe("http://127.0.0.1:8080/"));
        assert!(safe("http://localhost/"));
        assert!(!safe("http://kaeso.example.com/"));
        assert!(!safe("file:///tmp/kaeso"));
    }

    #[test]
    fn the_new_and_the_old_binary_lie_beside_the_installed_one() {
        let unix = places(Path::new("/home/owner/.local/bin/kaeso"));
        assert_eq!(
            unix.fresh,
            Path::new("/home/owner/.local/bin/.kaeso-upgrade")
        );
        assert_eq!(unix.old, Path::new("/home/owner/.local/bin/.kaeso-old"));
        let windows = places(Path::new("bin/kaeso.exe"));
        assert_eq!(windows.fresh, Path::new("bin/.kaeso-upgrade.exe"));
        assert_eq!(windows.old, Path::new("bin/.kaeso-old.exe"));
    }
}
