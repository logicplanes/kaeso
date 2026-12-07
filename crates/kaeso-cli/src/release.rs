use std::path::{Path, PathBuf};

use clap::{ArgMatches, Command};
use serde_json::json;

use crate::cli::{self, command, flag};
use crate::error::{Failure, Outcome};
use crate::i18n::tr;
use crate::output::{Out, Reply};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const TARGET: &str = env!("KAESO_BUILD_TARGET");
pub const RELEASES: &str = "https://github.com/logicplanes/kaeso/releases";
const COMMIT: &str = env!("KAESO_BUILD_COMMIT");
const DATE: &str = env!("KAESO_BUILD_DATE");
const RUSTC: &str = env!("KAESO_BUILD_RUSTC");

// What put this kaeso where it is and therefore replaces it: `kaeso upgrade` leaves such a
// binary alone, because the manager would no longer know which version it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Manager {
    Homebrew,
    Scoop,
    Winget,
    Nix,
    Deb,
    Rpm,
}

impl Manager {
    pub fn id(self) -> &'static str {
        match self {
            Manager::Homebrew => "homebrew",
            Manager::Scoop => "scoop",
            Manager::Winget => "winget",
            Manager::Nix => "nix",
            Manager::Deb => "deb",
            Manager::Rpm => "rpm",
        }
    }

    pub fn name(self) -> String {
        match self {
            Manager::Homebrew => "Homebrew".to_owned(),
            Manager::Scoop => "Scoop".to_owned(),
            Manager::Winget => "winget".to_owned(),
            Manager::Nix => "Nix".to_owned(),
            Manager::Deb => tr!("A .deb package", "Ein .deb-Paket", ".deb 软件包"),
            Manager::Rpm => tr!("An .rpm package", "Ein .rpm-Paket", ".rpm 软件包"),
        }
    }

    pub fn command(self) -> Option<&'static str> {
        match self {
            Manager::Homebrew => Some("brew upgrade kaeso"),
            Manager::Scoop => Some("scoop update kaeso"),
            Manager::Winget => Some("winget upgrade Logicplanes.KaesoCLI"),
            Manager::Nix | Manager::Deb | Manager::Rpm => None,
        }
    }

    pub fn how(self) -> String {
        match (self, self.command()) {
            (_, Some(command)) => tr!(
                "Run `{command}` instead.",
                "Führen Sie stattdessen `{command}` aus.",
                "请改为运行 `{command}`。"
            ),
            (Manager::Nix, _) => tr!(
                "Update it through Nix instead.",
                "Aktualisieren Sie es stattdessen über Nix.",
                "请改为通过 Nix 更新。"
            ),
            (Manager::Rpm, _) => tr!(
                "Install the newer .rpm from {RELEASES}/latest instead.",
                "Installieren Sie stattdessen das neuere .rpm von {RELEASES}/latest.",
                "请改为安装 {RELEASES}/latest 上较新的 .rpm。"
            ),
            _ => tr!(
                "Install the newer .deb from {RELEASES}/latest instead.",
                "Installieren Sie stattdessen das neuere .deb von {RELEASES}/latest.",
                "请改为安装 {RELEASES}/latest 上较新的 .deb。"
            ),
        }
    }
}

// Decided from where the binary lies, with links resolved: each manager keeps its packages in
// a folder of its own, and only system packages write to /usr/bin.
pub fn manager_of(binary: &Path, dpkg_knows: bool) -> Option<Manager> {
    let path = binary.to_string_lossy().replace('\\', "/").to_lowercase();
    let within = |folder: &str| path.contains(folder);
    if within("/cellar/") || within("/homebrew/") || within("/linuxbrew/") {
        Some(Manager::Homebrew)
    } else if within("/scoop/apps/") {
        Some(Manager::Scoop)
    } else if within("/winget/packages/") || within("/winget/links/") {
        Some(Manager::Winget)
    } else if path.starts_with("/nix/store/") {
        Some(Manager::Nix)
    } else if path == "/usr/bin/kaeso" || path == "/bin/kaeso" {
        Some(if dpkg_knows {
            Manager::Deb
        } else {
            Manager::Rpm
        })
    } else {
        None
    }
}

pub struct Install {
    pub binary: PathBuf,
    pub manager: Option<Manager>,
}

pub fn install() -> Outcome<Install> {
    let binary = std::env::current_exe()
        .and_then(std::fs::canonicalize)
        .map_err(|e| {
            Failure::failed(tr!(
                "kaeso can't tell where it is installed: {e}",
                "kaeso kann nicht feststellen, wo es installiert ist: {e}",
                "kaeso 无法确定自己的安装位置：{e}"
            ))
        })?;
    let dpkg_knows = Path::new("/var/lib/dpkg/info/kaeso-cli.list").exists();
    let manager = manager_of(&binary, dpkg_knows);
    Ok(Install { binary, manager })
}

// Windows names a canonical path with a `\\?\` prefix that no one types.
pub fn shown(path: &Path) -> String {
    let text = path.display().to_string();
    text.strip_prefix(r"\\?\").unwrap_or(&text).to_owned()
}

pub fn commands() -> [Command; 3] {
    let version = command(
        "version",
        tr!(
            "Show this kaeso's version and how it was built and installed",
            "Version, Build und Installation dieses kaeso anzeigen",
            "显示此 kaeso 的版本、构建与安装信息"
        ),
    );
    let upgrade = command(
        "upgrade",
        tr!(
            "Replace this kaeso with the newest release",
            "Dieses kaeso durch die neueste Version ersetzen",
            "将此 kaeso 更新为最新版本"
        ),
    )
    .arg(flag(
        "check",
        tr!(
            "Only say whether a newer release exists",
            "Nur melden, ob es eine neuere Version gibt",
            "仅检查是否有新版本"
        ),
    ))
    .arg(flag(
        "force",
        tr!(
            "Install the release again when it is the version in use",
            "Die Version erneut installieren, wenn sie schon in Gebrauch ist",
            "即使已是当前版本也重新安装"
        ),
    ))
    .arg(
        clap::Arg::new("to")
            .long("to")
            .value_name(tr!("VERSION", "VERSION", "版本"))
            .help_heading(tr!("Options", "Optionen", "选项"))
            .help(tr!(
                "The release to install instead of the newest, such as 1.2.3",
                "Die Version, die anstelle der neuesten installiert wird, etwa 1.2.3",
                "要安装的版本（而非最新版本），如 1.2.3"
            )),
    )
    .after_help(tr!(
        "This changes the kaeso command only. An instance updates itself or through its own install.",
        "Das ändert nur den Befehl kaeso. Eine Instanz aktualisiert sich selbst oder über ihre eigene Installation.",
        "此命令只更新 kaeso 命令本身。实例由其自身或其安装方式更新。"
    ));
    let man = command(
        "man",
        tr!(
            "Print the manual page",
            "Die Handbuchseite ausgeben",
            "输出手册页"
        ),
    )
    .arg(
        clap::Arg::new("dir")
            .long("dir")
            .value_name(tr!("FOLDER", "ORDNER", "文件夹"))
            .value_parser(clap::value_parser!(PathBuf))
            .help_heading(tr!("Options", "Optionen", "选项"))
            .help(tr!(
                "Write one page per command into this folder instead",
                "Stattdessen je Befehl eine Seite in diesen Ordner schreiben",
                "改为在此文件夹中为每个命令写入一页"
            )),
    );
    [version, upgrade, man]
}

pub fn version(out: &Out) -> Outcome<Reply> {
    let install = install()?;
    let path = shown(&install.binary);
    let known = |value: &'static str| (!value.is_empty()).then_some(value);
    let short: String = COMMIT.chars().take(12).collect();
    let commit = match (known(COMMIT), known(DATE)) {
        (Some(_), Some(date)) => Some(format!("{short}, {date}")),
        (Some(_), None) => Some(short),
        _ => None,
    };
    let updates = match install.manager {
        Some(manager) => match manager.command() {
            Some(command) => format!("{command} ({})", manager.name()),
            None => manager.name(),
        },
        None => "kaeso upgrade".to_owned(),
    };
    let rows = [
        (tr!("Commit", "Commit", "提交"), commit),
        (
            tr!("Target", "Zielsystem", "目标平台"),
            known(TARGET).map(str::to_owned),
        ),
        (
            tr!("Compiler", "Compiler", "编译器"),
            known(RUSTC).map(|v| format!("rustc {v}")),
        ),
        (tr!("Path", "Pfad", "路径"), Some(path.clone())),
        (tr!("Updates", "Updates", "更新方式"), Some(updates)),
    ];
    let rows: Vec<Vec<String>> = rows
        .into_iter()
        .filter_map(|(label, value)| Some(vec![format!("  {}", out.dim(&label)), value?]))
        .collect();
    let width = rows
        .iter()
        .filter_map(|row| row.first())
        .map(|label| unicode_width::UnicodeWidthStr::width(label.as_str()))
        .max()
        .unwrap_or(0);
    let mut text = out.bold(&format!("kaeso {VERSION}"));
    for row in &rows {
        if let [label, value] = row.as_slice() {
            let pad = width - unicode_width::UnicodeWidthStr::width(label.as_str());
            text.push_str(&format!("\n{label}{}  {value}", " ".repeat(pad)));
        }
    }
    Ok(Reply {
        data: json!({
            "version": VERSION,
            "commit": known(COMMIT),
            "commit_date": known(DATE),
            "target": known(TARGET),
            "rustc": known(RUSTC),
            "path": path,
            "installed_by": install.manager.map(Manager::id),
            "upgrade_command": install.manager.map_or(Some("kaeso upgrade"), Manager::command),
        }),
        text,
    })
}

pub fn man(matches: &ArgMatches) -> Outcome<Reply> {
    let root = cli::build();
    let Some(dir) = matches.get_one::<PathBuf>("dir") else {
        let mut page = Vec::new();
        clap_mangen::Man::new(root)
            .render(&mut page)
            .map_err(|e| Failure::failed(e.to_string()))?;
        let page = String::from_utf8_lossy(&page).trim_end().to_owned();
        return Ok(Reply {
            data: json!({ "page": page }),
            text: page,
        });
    };
    std::fs::create_dir_all(dir).map_err(|e| Failure::file(dir, &e))?;
    clap_mangen::generate_to(root, dir).map_err(|e| Failure::file(dir, &e))?;
    let mut pages: Vec<String> = std::fs::read_dir(dir)
        .map_err(|e| Failure::file(dir, &e))?
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with("kaeso") && name.ends_with(".1"))
        .collect();
    pages.sort();
    let (count, folder) = (pages.len(), shown(dir));
    Ok(Reply {
        data: json!({ "dir": folder, "pages": pages }),
        text: tr!(
            "Wrote {count} manual pages to {folder}.",
            "{count} Handbuchseiten nach {folder} geschrieben.",
            "已将 {count} 个手册页写入 {folder}。"
        ),
    })
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{Manager, manager_of};

    #[test]
    fn a_package_manager_is_known_by_the_folder_it_keeps_kaeso_in() {
        let by = |path: &str| manager_of(Path::new(path), false);
        assert_eq!(
            by("/opt/homebrew/Cellar/kaeso/1.2.3/bin/kaeso"),
            Some(Manager::Homebrew)
        );
        assert_eq!(
            by("/usr/local/Cellar/kaeso/1.2.3/bin/kaeso"),
            Some(Manager::Homebrew)
        );
        assert_eq!(
            by("/home/linuxbrew/.linuxbrew/bin/kaeso"),
            Some(Manager::Homebrew)
        );
        assert_eq!(
            by(r"\\?\C:\Users\owner\scoop\apps\kaeso\current\kaeso.exe"),
            Some(Manager::Scoop)
        );
        assert_eq!(
            by(
                r"C:\Users\owner\AppData\Local\Microsoft\WinGet\Packages\Logicplanes.Kaeso_x\kaeso.exe"
            ),
            Some(Manager::Winget)
        );
        assert_eq!(
            by("/nix/store/abc-kaeso-1.2.3/bin/kaeso"),
            Some(Manager::Nix)
        );
        assert_eq!(by("/usr/bin/kaeso"), Some(Manager::Rpm));
        assert_eq!(
            manager_of(Path::new("/usr/bin/kaeso"), true),
            Some(Manager::Deb)
        );
        for own in [
            "/home/owner/.local/bin/kaeso",
            "/usr/local/bin/kaeso",
            r"C:\Users\owner\AppData\Local\Programs\Kaeso\bin\kaeso.exe",
            "/home/owner/.cargo/bin/kaeso",
        ] {
            assert_eq!(by(own), None, "{own}");
        }
    }
}
