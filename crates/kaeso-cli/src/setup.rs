use std::io::{BufRead, IsTerminal, Write};
use std::path::PathBuf;

use clap::{Arg, ArgMatches, Command};
use kaeso_setup::{Layout, Model, Scope, Secret, Target, Tool, detect, layout, record};
use reqwest::Method;
use secrecy::{ExposeSecret, SecretString};
use serde_json::{Value, json};
use sha2::Digest;
use uuid::Uuid;

use crate::api::Api;
use crate::cli::{command, flag, options, positional};
use crate::commands::{Ctx, org_id};
use crate::error::{Code, Failure, Outcome};
use crate::i18n::tr;
use crate::instances::Instance;
use crate::output::Reply;
use crate::stop::{Step, archive_id, archive_it, stopped as stopped_failure};

mod headers;

const TOOLS: [&str; 4] = ["claude-code", "codex", "opencode", "gemini-cli"];
const SETUP_DIR: &str = "setup";
const KEYS_DIR: &str = "keys";
const DEFAULT_EXPIRY_DAYS: u32 = 90;

pub(crate) fn slot_arg() -> Arg {
    Arg::new("slot")
        .long("slot")
        .value_name(tr!("NAME", "NAME", "名称"))
        .help_heading(options())
        .help(tr!(
            "The setup the key belongs to, as kaeso setup wrote it into the tool's settings",
            "Die Einrichtung, zu der der Schlüssel gehört, wie kaeso setup sie in die Einstellungen des Tools schrieb",
            "密钥所属的设置，与 kaeso setup 写入工具设置的一致"
        ))
}

pub(crate) fn command_tree() -> Command {
    let key = command(
        "key",
        tr!(
            "Print the key of a coding tool for the tool itself; it refuses a terminal",
            "Den Schlüssel eines Coding-Tools für das Tool selbst ausgeben; in ein Terminal schreibt er nicht",
            "为编程工具本身输出其密钥；不会输出到终端"
        ),
    )
    .arg(
        positional(
            "tool",
            tr!("TOOL", "TOOL", "工具"),
            tr!(
                "claude-code or codex",
                "claude-code oder codex",
                "claude-code 或 codex"
            ),
        )
        .required(true)
        .value_parser(["claude-code", "codex"]),
    )
    .arg(slot_arg());
    let headers = command(
        "headers",
        tr!(
            "Print the repository and branch a coding tool works in, as the headers Kaeso records",
            "Repository und Branch, in denen ein Coding-Tool arbeitet, als die Header ausgeben, die Kaeso speichert",
            "输出编程工具所在的仓库和分支，即 Kaeso 记录的请求头"
        ),
    )
    .arg(flag(
        "parent",
        tr!(
            "Read the folder of the program that runs this command, as Claude Code does",
            "Den Ordner des Programms lesen, das diesen Befehl ausführt, wie bei Claude Code",
            "读取运行此命令的程序所在的文件夹，例如 Claude Code"
        ),
    ))
    .arg(
        Arg::new("dir")
            .long("dir")
            .value_name(tr!("FOLDER", "ORDNER", "文件夹"))
            .help_heading(options())
            .help(tr!(
                "Read this folder instead of the current one",
                "Diesen Ordner statt des aktuellen lesen",
                "读取此文件夹而非当前文件夹"
            ))
            .conflicts_with("parent"),
    );
    let value = |name: &'static str, placeholder: String, help: String| {
        Arg::new(name)
            .long(name)
            .value_name(placeholder)
            .help_heading(options())
            .help(help)
    };
    command(
        "setup",
        tr!(
            "Connect Claude Code, Codex, OpenCode or Gemini CLI to an instance with a key of its own",
            "Claude Code, Codex, OpenCode oder Gemini CLI mit eigenem Schlüssel an eine Instanz anbinden",
            "使用专属密钥将 Claude Code、Codex、OpenCode 或 Gemini CLI 连接到实例"
        ),
    )
    .args_conflicts_with_subcommands(true)
    .after_help(tr!(
        "Examples:\n  kaeso setup                         every tool found here, asking which on a terminal\n  kaeso setup claude-code codex --yes  these two, asking nothing\n  kaeso setup --dry-run               what would change, without a key\n  kaeso setup --undo                  put the settings back and archive the keys\n\nRunning it again keeps a tool's key while it works. Each tool is set up on its own: it exits 0 when every one is set up, otherwise with the code of what failed.",
        "Beispiele:\n  kaeso setup                         jedes hier gefundene Tool, im Terminal mit Auswahl\n  kaeso setup claude-code codex --yes  diese zwei, ohne Fragen\n  kaeso setup --dry-run               was sich ändern würde, ohne Schlüssel\n  kaeso setup --undo                  die Einstellungen zurücksetzen und die Schlüssel archivieren\n\nErneut aufgerufen behält er den Schlüssel eines Tools, solange er funktioniert. Jedes Tool wird für sich eingerichtet: Er endet mit 0, wenn jedes eingerichtet ist, sonst mit dem Code dessen, was scheiterte.",
        "示例：\n  kaeso setup                         设置此处找到的所有工具，在终端中可选择\n  kaeso setup claude-code codex --yes  只设置这两个，不询问\n  kaeso setup --dry-run               显示将要更改的内容，不创建密钥\n  kaeso setup --undo                  恢复设置并归档密钥\n\n再次运行时，只要工具的密钥仍可用就会保留它。每个工具单独设置：全部设置成功时以 0 退出，否则以失败对应的代码退出。"
    ))
    .subcommand_help_heading(tr!("Commands", "Befehle", "命令"))
    .subcommand(key)
    .subcommand(headers)
    .subcommand(crate::status::command_tree())
    .arg(
        positional(
            "tools",
            tr!("TOOL", "TOOL", "工具"),
            tr!(
                "claude-code, codex, opencode or gemini-cli; by default every one found on this machine",
                "claude-code, codex, opencode oder gemini-cli; ohne Angabe jedes auf diesem Rechner gefundene",
                "claude-code、codex、opencode 或 gemini-cli；默认为本机找到的全部工具"
            ),
        )
        .num_args(0..)
        .value_parser(TOOLS),
    )
    .arg(value(
        "org",
        tr!("ORG", "ORG", "组织"),
        tr!(
            "The organization's name or id; not needed when you belong to one",
            "Name oder ID der Organisation; entfällt, wenn Sie nur einer angehören",
            "组织的名称或 ID；只属于一个组织时可省略"
        ),
    ))
    .arg(value(
        "project",
        tr!("PROJECT", "PROJEKT", "项目"),
        tr!(
            "The project's name or id; not needed when the organization has one",
            "Name oder ID des Projekts; entfällt, wenn die Organisation nur eines hat",
            "项目的名称或 ID；组织只有一个项目时可省略"
        ),
    ))
    .arg(
        value(
            "models",
            tr!("MODEL,…", "MODELL,…", "模型,…"),
            tr!(
                "Only these models, as the project names them; by default every model you may use",
                "Nur diese Modelle, wie das Projekt sie nennt; ohne Angabe jedes Modell, das Sie nutzen dürfen",
                "仅限这些模型（按项目中的名称）；默认为您可使用的所有模型"
            ),
        )
        .value_delimiter(','),
    )
    .arg(value(
        "expires",
        tr!("DAYS|DATE|never", "TAGE|DATUM|never", "天数|日期|never"),
        tr!(
            "When the key stops working: after 1, 7, 30 or 90 days, when a day such as 2027-03-31 starts in the instance's time zone, or never; by default after 90 days",
            "Wann der Schlüssel aufhört zu gelten: nach 1, 7, 30 oder 90 Tagen, mit dem Beginn eines Tages wie 2027-03-31 in der Zeitzone der Instanz oder mit never nie; ohne Angabe nach 90 Tagen",
            "密钥失效时间：1、7、30 或 90 天后，某日（例如 2027-03-31，按实例时区）开始时，或 never（永不）；默认 90 天后"
        ),
    ))
    .arg(flag(
        "repo",
        tr!(
            "Change the settings of the repository you are in instead of your own",
            "Die Einstellungen des Repositorys ändern, in dem Sie sind, statt Ihrer eigenen",
            "修改当前所在仓库的设置，而不是您个人的设置"
        ),
    ))
    .arg(flag(
        "managed",
        tr!(
            "Write the administrator's settings that pin Claude Code to this instance for every account on the machine",
            "Die Administratoreinstellungen schreiben, die Claude Code für jedes Konto des Rechners an diese Instanz binden",
            "写入管理员设置，将本机所有账户的 Claude Code 固定到此实例"
        ),
    ))
    .arg(flag(
        "dry-run",
        tr!(
            "Show what would change, and make no key",
            "Zeigen, was sich ändern würde, ohne einen Schlüssel anzulegen",
            "显示将要更改的内容，不创建密钥"
        ),
    ))
    .arg(flag(
        "undo",
        tr!(
            "Put the tools' settings back as they were and archive their keys",
            "Die Einstellungen der Tools wiederherstellen und ihre Schlüssel archivieren",
            "将工具设置恢复原样并归档其密钥"
        ),
    ))
    .arg(flag(
        "force",
        tr!(
            "Change or put back a file even when it changed after kaeso wrote it",
            "Eine Datei auch dann ändern oder wiederherstellen, wenn sie sich geändert hat, nachdem kaeso sie geschrieben hat",
            "即使文件在 kaeso 写入后被修改过，也照样修改或恢复它"
        ),
    ))
    .arg(flag(
        "no-status-line",
        tr!(
            "Don't show Kaeso's budget in Claude Code's status line",
            "Das Budget von Kaeso nicht in der Statuszeile von Claude Code zeigen",
            "不在 Claude Code 的状态栏中显示 Kaeso 预算"
        ),
    ))
    .arg(flag(
        "chain-status-line",
        tr!(
            "Show Kaeso's budget after a status line Claude Code already has",
            "Das Budget von Kaeso hinter einer Statuszeile zeigen, die Claude Code schon hat",
            "在 Claude Code 已有的状态栏之后显示 Kaeso 预算"
        ),
    ))
    .arg(
        flag(
            "yes",
            tr!(
                "Ask nothing: every tool found, and your status line kept unless --chain-status-line",
                "Nichts fragen: jedes gefundene Tool, und Ihre Statuszeile bleibt ohne --chain-status-line",
                "不询问：设置找到的所有工具，除非使用 --chain-status-line，否则保留您的状态栏"
            ),
        )
        .short('y'),
    )
    .arg(flag(
        "no-web-search",
        tr!(
            "Turn off Codex's web search; under a spend budget Kaeso caps its searches at the project's setting",
            "Die Websuche von Codex ausschalten; unter einem Ausgabenbudget begrenzt Kaeso ihre Suchen auf die Einstellung des Projekts",
            "关闭 Codex 的网页搜索；有支出预算时，Kaeso 会按项目设置限制其搜索次数"
        ),
    ))
}

fn at_text(at: Option<kaeso_setup::At>) -> String {
    match at {
        Some(kaeso_setup::At { line, column }) => tr!(
            " (line {line}, column {column})",
            " (Zeile {line}, Spalte {column})",
            "（第 {line} 行，第 {column} 列）"
        ),
        None => String::new(),
    }
}

fn kind_text(kind: kaeso_setup::Kind) -> String {
    match kind {
        kaeso_setup::Kind::Object => tr!("an object", "ein Objekt", "对象"),
        kaeso_setup::Kind::Array => tr!("a list", "eine Liste", "列表"),
        kaeso_setup::Kind::String => tr!("text", "Text", "文本"),
        kaeso_setup::Kind::Table => tr!("a table", "eine Tabelle", "表"),
    }
}

fn fix_it() -> String {
    tr!(
        "Fix it there and run the command again.",
        "Korrigieren Sie das dort und rufen Sie den Befehl erneut auf.",
        "请在该处修正后重新运行命令。"
    )
}

fn setup_failure(e: kaeso_setup::Error, layout: &Layout) -> Failure {
    use kaeso_setup::Error as E;
    let shown = |p: &std::path::Path| layout::display(p, layout);
    match e {
        E::Unreadable { path, format, at } => {
            let path = shown(&path);
            let at = at_text(at);
            Failure::new(
                Code::Failed,
                tr!(
                    "{path} isn't valid {format}{at}, so kaeso leaves it alone.",
                    "{path} ist kein gültiges {format}{at}, darum lässt kaeso die Datei unverändert.",
                    "{path} 不是有效的 {format}{at}，kaeso 不会修改它。"
                ),
            )
            .hint(fix_it())
        }
        E::Encoding { path } => {
            let path = shown(&path);
            Failure::new(
                Code::Failed,
                tr!(
                    "{path} isn't text in UTF-8, so kaeso leaves it alone.",
                    "{path} ist kein Text in UTF-8, darum lässt kaeso die Datei unverändert.",
                    "{path} 不是 UTF-8 文本，kaeso 不会修改它。"
                ),
            )
            .hint(tr!(
                "Save it as UTF-8 in your editor and run the command again.",
                "Speichern Sie die Datei in Ihrem Editor als UTF-8 und rufen Sie den Befehl erneut auf.",
                "请在编辑器中将其另存为 UTF-8 后重新运行命令。"
            ))
        }
        E::WrongType {
            path,
            key,
            expected,
            at,
        } => {
            let path = shown(&path);
            let at = at_text(at);
            let kind = kind_text(expected);
            let message = if key.is_empty() {
                tr!(
                    "{path} holds something else where the tool expects {kind}{at}, so kaeso leaves it alone.",
                    "{path} enthält etwas anderes, wo das Tool {kind} erwartet{at}, darum lässt kaeso die Datei unverändert.",
                    "{path} 中应为{kind}的位置是其他内容{at}，kaeso 不会修改它。"
                )
            } else {
                tr!(
                    "{path} sets {key} to something other than {kind}{at}, so kaeso leaves it alone.",
                    "{path} setzt {key} auf etwas anderes als {kind}{at}, darum lässt kaeso die Datei unverändert.",
                    "{path} 将 {key} 设为了{kind}以外的内容{at}，kaeso 不会修改它。"
                )
            };
            Failure::new(Code::Failed, message).hint(fix_it())
        }
        E::Duplicate { path, key, at } => {
            let path = shown(&path);
            let at = at_text(at);
            Failure::new(
                Code::Failed,
                tr!(
                    "{path} sets {key} twice{at}, so kaeso can't tell which one to change.",
                    "{path} setzt {key} zweimal{at}, darum weiß kaeso nicht, welches es ändern soll.",
                    "{path} 设置了两次 {key}{at}，kaeso 无法确定要修改哪一个。"
                ),
            )
            .hint(tr!(
                "Keep one of them and run the command again.",
                "Behalten Sie einen davon und rufen Sie den Befehl erneut auf.",
                "请只保留其中一个后重新运行命令。"
            ))
        }
        E::TooLarge { path } => {
            let path = shown(&path);
            Failure::new(
                Code::Failed,
                tr!(
                    "{path} is larger than 4 MB, far more than a settings file holds, so kaeso leaves it alone.",
                    "{path} ist größer als 4 MB, weit mehr als eine Einstellungsdatei, darum lässt kaeso die Datei unverändert.",
                    "{path} 大于 4 MB，远超设置文件应有的大小，kaeso 不会修改它。"
                ),
            )
            .hint(fix_it())
        }
        E::NotAFile { path } => {
            let path = shown(&path);
            Failure::new(
                Code::Failed,
                tr!(
                    "{path} is neither a file nor a folder, so kaeso leaves it alone.",
                    "{path} ist weder eine Datei noch ein Ordner, darum lässt kaeso es unverändert.",
                    "{path} 既不是文件也不是文件夹，kaeso 不会修改它。"
                ),
            )
            .hint(tr!(
                "Move it away and run the command again.",
                "Verschieben Sie es und rufen Sie den Befehl erneut auf.",
                "请将其移走后重新运行命令。"
            ))
        }
        E::HalfWritten { path, left } => {
            let what = path.map(|p| shown(&p)).unwrap_or_default();
            let left = left.iter().map(|p| shown(p)).collect::<Vec<_>>().join(", ");
            Failure::new(
                Code::Failed,
                tr!(
                    "Writing {what} failed, and {left} couldn't be put back as it was.",
                    "{what} ließ sich nicht schreiben, und {left} ließ sich nicht wiederherstellen.",
                    "写入 {what} 失败，且 {left} 无法恢复原样。"
                ),
            )
            .hint(tr!(
                "Free some space or fix the access, then run `kaeso setup --undo --force` to put it back.",
                "Geben Sie Speicherplatz frei oder beheben Sie den Zugriff und rufen Sie dann `kaeso setup --undo --force` auf, um es wiederherzustellen.",
                "请释放空间或修复访问权限，然后运行 `kaeso setup --undo --force` 将其恢复。"
            ))
        }
        E::NotAFolder { path } => {
            let path = shown(&path);
            Failure::new(
                Code::Failed,
                tr!(
                    "{path} is a file where the tool keeps a folder, so kaeso leaves it alone.",
                    "{path} ist eine Datei, wo das Tool einen Ordner hat, darum lässt kaeso sie unverändert.",
                    "{path} 是文件，而该工具在此处需要文件夹，kaeso 不会修改它。"
                ),
            )
            .hint(tr!(
                "Move the file away and run the command again.",
                "Verschieben Sie die Datei und rufen Sie den Befehl erneut auf.",
                "请移走该文件后重新运行命令。"
            ))
        }
        E::IsAFolder { path } => {
            let path = shown(&path);
            Failure::new(
                Code::Failed,
                tr!(
                    "{path} is a folder where the tool keeps a file, so kaeso leaves it alone.",
                    "{path} ist ein Ordner, wo das Tool eine Datei hat, darum lässt kaeso ihn unverändert.",
                    "{path} 是文件夹，而该工具在此处需要文件，kaeso 不会修改它。"
                ),
            )
            .hint(tr!(
                "Move the folder away and run the command again.",
                "Verschieben Sie den Ordner und rufen Sie den Befehl erneut auf.",
                "请移走该文件夹后重新运行命令。"
            ))
        }
        E::ReadOnly { path } => {
            let path = shown(&path);
            Failure::new(
                Code::Failed,
                tr!(
                    "{path} is read-only, so kaeso leaves it alone.",
                    "{path} ist schreibgeschützt, darum lässt kaeso die Datei unverändert.",
                    "{path} 为只读，kaeso 不会修改它。"
                ),
            )
            .hint(tr!(
                "Make it writable and run the command again, or change it where it is generated.",
                "Machen Sie sie beschreibbar und rufen Sie den Befehl erneut auf, oder ändern Sie sie dort, wo sie erzeugt wird.",
                "请将其改为可写后重新运行命令，或在生成该文件的地方修改。"
            ))
        }
        E::NoAccess { path } => {
            let path = shown(&path);
            Failure::new(
                Code::PermissionDenied,
                tr!(
                    "This account may not change {path}, so kaeso leaves it alone.",
                    "Dieses Konto darf {path} nicht ändern, darum lässt kaeso es unverändert.",
                    "此账户无权修改 {path}，kaeso 不会修改它。"
                ),
            )
            .hint(tr!(
                "Give your account access to it, or run the command as the account that owns it.",
                "Geben Sie Ihrem Konto Zugriff darauf oder rufen Sie den Befehl mit dem Konto auf, dem es gehört.",
                "请为您的账户授予访问权限，或以其所有者账户运行命令。"
            ))
        }
        E::InUse { path } => {
            let path = shown(&path);
            Failure::new(
                Code::Conflict,
                tr!(
                    "{path} is open in another program, so kaeso couldn't change it.",
                    "{path} ist in einem anderen Programm geöffnet, darum konnte kaeso die Datei nicht ändern.",
                    "{path} 已在其他程序中打开，kaeso 无法修改它。"
                ),
            )
            .hint(tr!(
                "Close that program and run the command again.",
                "Schließen Sie das Programm und rufen Sie den Befehl erneut auf.",
                "请关闭该程序后重新运行命令。"
            ))
        }
        E::BrokenLink { path } => {
            let path = shown(&path);
            Failure::new(
                Code::Failed,
                tr!(
                    "{path} links to a file that isn't there, so kaeso leaves the link alone.",
                    "{path} verweist auf eine Datei, die es nicht gibt, darum lässt kaeso den Verweis unverändert.",
                    "{path} 链接到一个不存在的文件，kaeso 不会修改该链接。"
                ),
            )
            .hint(tr!(
                "Point the link at an existing file, or remove it, and run the command again.",
                "Lassen Sie den Verweis auf eine vorhandene Datei zeigen oder entfernen Sie ihn und rufen Sie den Befehl erneut auf.",
                "请让该链接指向一个存在的文件，或将其删除，然后重新运行命令。"
            ))
        }
        E::Full { path } => {
            let path = shown(&path);
            Failure::new(
                Code::Failed,
                tr!(
                    "There's no room left to write {path}.",
                    "Es ist kein Platz mehr, um {path} zu schreiben.",
                    "没有剩余空间写入 {path}。"
                ),
            )
            .hint(tr!(
                "Free some space and run the command again.",
                "Geben Sie Speicherplatz frei und rufen Sie den Befehl erneut auf.",
                "请释放一些空间后重新运行命令。"
            ))
        }
        E::NoRepositorySettings { tool } => {
            let name = tool.name();
            Failure::usage(tr!(
                "{name} has no settings of a repository; run the command without --repo.",
                "{name} hat keine Einstellungen pro Repository; rufen Sie den Befehl ohne --repo auf.",
                "{name} 没有仓库级设置；请不加 --repo 运行命令。"
            ))
        }
        E::NoManagedSettings { tool } => {
            let name = tool.name();
            Failure::usage(tr!(
                "{name} has no administrator's settings; --managed is for Claude Code.",
                "{name} hat keine Administratoreinstellungen; --managed gilt für Claude Code.",
                "{name} 没有管理员设置；--managed 仅适用于 Claude Code。"
            ))
        }
        E::ChangedSince { path } => {
            let path = shown(&path);
            Failure::new(
                Code::Conflict,
                tr!(
                    "{path} changed after kaeso wrote it.",
                    "{path} hat sich geändert, nachdem kaeso die Datei geschrieben hat.",
                    "{path} 在 kaeso 写入后被修改过。"
                ),
            )
            .hint(tr!(
                "Add --force to put back what it held before anyway; the changes since are lost.",
                "Fügen Sie --force hinzu, um den früheren Inhalt trotzdem wiederherzustellen; die Änderungen danach gehen verloren.",
                "加 --force 可强制恢复原内容；之后的修改将丢失。"
            ))
        }
        E::File { path, source } => Failure::file(&path, &source),
        E::Instances(e) => Failure::failed(e.to_string()),
        E::NoHome => Failure::failed(tr!(
            "This account has no home folder for the tools' settings.",
            "Dieses Konto hat keinen Benutzerordner für die Einstellungen der Tools.",
            "此账户没有可存放工具设置的主文件夹。"
        )),
        E::Broken { path } => {
            let record = path.file_name() == Some(std::ffi::OsStr::new(record::RECORD_FILE));
            let path = shown(&path);
            let failure = Failure::failed(tr!(
                "{path} can't be read.",
                "{path} lässt sich nicht lesen.",
                "无法读取 {path}。"
            ));
            if !record {
                return failure;
            }
            failure.hint(tr!(
                "Move it away and run the command again; kaeso then no longer knows its earlier setups.",
                "Verschieben Sie die Datei und rufen Sie den Befehl erneut auf; kaeso kennt dann seine früheren Einrichtungen nicht mehr.",
                "请将其移走后重新运行命令；之后 kaeso 将不再知道之前的设置。"
            ))
        }
    }
}

fn state_dir() -> Outcome<PathBuf> {
    Ok(crate::paths::config_dir()?.join(SETUP_DIR))
}

// The tools run this command for their key, often from an app with another PATH than this
// terminal's, so the settings name the program by its absolute path: the PATH entry when it is
// this program, as it survives upgrades, else this program's own.
fn program() -> String {
    let me = std::env::current_exe().ok();
    let on_path = std::env::var_os("PATH").and_then(|p| {
        let name = if cfg!(windows) { "kaeso.exe" } else { "kaeso" };
        std::env::split_paths(&p)
            .filter(|d| d.is_absolute())
            .map(|d| d.join(name))
            .find(|c| c.is_file())
    });
    let same = match (&me, &on_path) {
        (Some(me), Some(found)) => {
            std::fs::canonicalize(me).ok() == std::fs::canonicalize(found).ok()
        }
        _ => false,
    };
    match (me, on_path) {
        (_, Some(found)) if same => found.display().to_string(),
        (Some(me), _) => me.display().to_string(),
        (None, _) => "kaeso".to_owned(),
    }
}

fn hostname() -> String {
    let from_env = ["HOSTNAME", "COMPUTERNAME"]
        .iter()
        .filter_map(|v| std::env::var(v).ok())
        .find(|v| !v.trim().is_empty());
    let name = from_env.or_else(|| {
        std::process::Command::new("hostname")
            .output()
            .ok()
            .and_then(|o| String::from_utf8(o.stdout).ok())
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
    });
    let name = name.unwrap_or_else(|| tr!("this computer", "diesem Rechner", "此电脑"));
    name.split('.')
        .next()
        .unwrap_or(&name)
        .chars()
        .take(40)
        .collect()
}

// The folder `git` calls the top of the repository the command runs in.
fn repository_root() -> Outcome<PathBuf> {
    let out = std::process::Command::new("git")
        .args(["rev-parse", "--show-toplevel"])
        .output();
    match out {
        Ok(o) if o.status.success() => {
            let top = String::from_utf8_lossy(&o.stdout).trim().to_owned();
            Ok(PathBuf::from(top))
        }
        _ => Err(Failure::usage(tr!(
            "--repo needs a git repository, and this folder isn't in one.",
            "--repo braucht ein Git-Repository, und dieser Ordner liegt in keinem.",
            "--repo 需要 git 仓库，而当前文件夹不在任何仓库中。"
        ))),
    }
}

struct Expiry(Value);

fn expiry(given: Option<&String>) -> Outcome<Expiry> {
    match given {
        None => Ok(Expiry(json!({ "expires_in_days": DEFAULT_EXPIRY_DAYS }))),
        Some(v) => lifetime(v).map(Expiry),
    }
}

/// What `--expires` says, as the API takes a new key's end.
pub fn lifetime(given: &str) -> Outcome<Value> {
    let bad = |v: &str| {
        Failure::usage(tr!(
            "--expires takes 1, 7, 30 or 90, a date such as 2027-03-31, or never, not \"{v}\".",
            "--expires nimmt 1, 7, 30 oder 90, ein Datum wie 2027-03-31 oder never, nicht „{v}“.",
            "--expires 可取 1、7、30、90、日期（如 2027-03-31）或 never，不能是“{v}”。"
        ))
    };
    match given {
        "never" => Ok(json!({})),
        d @ ("1" | "7" | "30" | "90") => {
            Ok(json!({ "expires_in_days": d.parse::<u32>().unwrap_or(DEFAULT_EXPIRY_DAYS) }))
        }
        v => {
            let format = time::macros::format_description!("[year]-[month]-[day]");
            time::Date::parse(v, &format)
                .map(|_| json!({ "expires_on": v }))
                .map_err(|_| bad(v))
        }
    }
}

fn text(v: &Value, pointer: &str) -> String {
    v.pointer(pointer)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

async fn project_id(
    api: &Api,
    org: &str,
    wanted: Option<&String>,
    interactive: bool,
) -> Outcome<(String, String)> {
    let projects = api.list(&format!("orgs/{org}/projects"), &[], None).await?;
    let hint = tr!(
        "Name one with --project; `kaeso project list` shows them.",
        "Nennen Sie eines mit --project; `kaeso project list` zeigt sie.",
        "请用 --project 指定；`kaeso project list` 可查看所有项目。"
    );
    let found: Vec<&Value> = match wanted {
        Some(w) => projects
            .iter()
            .filter(|p| text(p, "/id") == *w || text(p, "/name").to_lowercase() == w.to_lowercase())
            .collect(),
        None => projects.iter().collect(),
    };
    match (found.as_slice(), wanted) {
        ([one], _) => Ok((text(one, "/id"), text(one, "/name"))),
        ([], Some(w)) => Err(Failure::new(
            Code::NotFound,
            tr!(
                "Found no project called \"{w}\".",
                "Kein Projekt namens „{w}“ gefunden.",
                "未找到名为“{w}”的项目。"
            ),
        )
        .hint(hint)),
        ([], None) => Err(Failure::new(
            Code::NotFound,
            tr!(
                "This organization has no projects you can see.",
                "Diese Organisation hat keine Projekte, die Sie sehen können.",
                "此组织中没有您可见的项目。"
            ),
        )),
        (several, None) if interactive => {
            let names: Vec<String> = several.iter().map(|p| text(p, "/name")).collect();
            let i = choose(
                &tr!(
                    "Which project do the tools use?",
                    "Welches Projekt nutzen die Tools?",
                    "工具使用哪个项目？"
                ),
                &names,
            )?;
            let p = several
                .get(i)
                .ok_or_else(|| Failure::usage(String::new()))?;
            Ok((text(p, "/id"), text(p, "/name")))
        }
        (_, _) => Err(Failure::usage(tr!(
            "This organization has several projects; choose the one the tools use.",
            "Diese Organisation hat mehrere Projekte; wählen Sie das, das die Tools nutzen.",
            "此组织有多个项目；请选择工具要使用的项目。"
        ))
        .hint(hint)),
    }
}

// Several organizations: the person picks one on the terminal; one or none: as `--org` would.
async fn chosen_org(api: &Api) -> Outcome<String> {
    let orgs = crate::commands::memberships(api).await?;
    if orgs.len() < 2 {
        return org_id(api, None).await;
    }
    let names: Vec<String> = orgs.iter().map(|m| text(m, "/org_name")).collect();
    let i = choose(
        &tr!(
            "Which organization do the tools use?",
            "Welche Organisation nutzen die Tools?",
            "工具使用哪个组织？"
        ),
        &names,
    )?;
    let org = orgs.get(i).ok_or_else(|| Failure::usage(String::new()))?;
    Ok(text(org, "/org_id"))
}

fn choose(question: &str, names: &[String]) -> Outcome<usize> {
    let mut stderr = std::io::stderr();
    for (i, name) in names.iter().enumerate() {
        let _ = writeln!(stderr, "  {}  {}", i + 1, crate::output::visible(name));
    }
    let last = names.len();
    loop {
        let _ = write!(stderr, "{question} [1-{last}] ");
        let _ = stderr.flush();
        let mut answer = String::new();
        let read = std::io::stdin()
            .lock()
            .read_line(&mut answer)
            .map_err(|e| Failure::failed(e.to_string()))?;
        if read == 0 {
            return Err(Failure::usage(tr!(
                "Nothing was chosen.",
                "Es wurde nichts gewählt.",
                "未做任何选择。"
            )));
        }
        if let Ok(n) = answer.trim().parse::<usize>()
            && (1..=last).contains(&n)
        {
            return Ok(n - 1);
        }
    }
}

struct ProjectModel {
    id: String,
    model: Model,
}

async fn project_models(
    api: &Api,
    org: &str,
    project: &str,
    wanted: Option<Vec<String>>,
) -> Outcome<(Vec<ProjectModel>, bool)> {
    let listed = api
        .list(&format!("orgs/{org}/projects/{project}/models"), &[], None)
        .await?;
    let usable: Vec<ProjectModel> = listed
        .iter()
        .filter(|m| m.get("delisted_at").is_none_or(Value::is_null))
        .filter(|m| {
            m.pointer("/effective/output_modalities")
                .and_then(Value::as_array)
                .is_none_or(|out| out.is_empty() || out.iter().any(|o| o == "text"))
        })
        .map(|m| {
            let id = text(m, "/model_id");
            let shown = text(m, "/effective/display_name");
            ProjectModel {
                id: text(m, "/id"),
                model: Model {
                    name: if shown.is_empty() { id.clone() } else { shown },
                    id,
                },
            }
        })
        .collect();
    let Some(wanted) = wanted else {
        return Ok((usable, false));
    };
    let mut chosen = Vec::new();
    for w in &wanted {
        match usable.iter().find(|m| m.model.id == *w) {
            Some(m) => chosen.push(ProjectModel {
                id: m.id.clone(),
                model: m.model.clone(),
            }),
            None => {
                return Err(Failure::new(
                    Code::NotFound,
                    tr!(
                        "The project has no model called \"{w}\".",
                        "Das Projekt hat kein Modell namens „{w}“.",
                        "项目中没有名为“{w}”的模型。"
                    ),
                )
                .hint(tr!(
                    "Name models as the project's Models page lists them, such as claude-sonnet-5-5.",
                    "Nennen Sie Modelle so, wie die Modellseite des Projekts sie listet, etwa claude-sonnet-5-5.",
                    "请按项目“模型”页列出的名称填写，例如 claude-sonnet-5-5。"
                )));
            }
        }
    }
    Ok((chosen, true))
}

// One key per tool and scope: a repository's setup never replaces the key of your own, and
// undoing one leaves the others.
pub(crate) fn slot(tool: Tool, scope: &Scope) -> String {
    match scope {
        Scope::Repository(root) => {
            let digest = sha2::Sha256::digest(root.to_string_lossy().as_bytes());
            let short: String = digest.iter().take(6).map(|b| format!("{b:02x}")).collect();
            format!("{}@{short}", tool.id())
        }
        _ => tool.id().to_owned(),
    }
}

fn key_file(slot: &str, instance: Uuid) -> Outcome<PathBuf> {
    Ok(crate::paths::config_dir()?
        .join(KEYS_DIR)
        .join(format!("{instance}-{slot}.key")))
}

// For an app that shows the plan before it runs it: each file, whether it is new, and what kaeso
// sets in it; a key file's content never.
fn planned_json(plan: &kaeso_setup::Plan, layout: &Layout) -> Value {
    let changes: Vec<Value> = plan
        .changes
        .iter()
        .filter(|c| c.changes_anything())
        .map(|c| {
            json!({
                "path": c.path.display().to_string(),
                "shown": layout::display(&c.path, layout),
                "creates": c.before.is_none(),
                "private": c.private,
                "sets": (!c.private).then(|| kaeso_setup::snippet(c)),
            })
        })
        .collect();
    json!({
        "tool": plan.tool.id(),
        "outcome": "planned",
        "dry_run": true,
        "changes": changes,
        "takes_out": plan.removed,
        "replaces": replaced_json(plan),
        "replaces_model": plan.replaced_model.as_ref().map(|(old, new)| json!({ "from": old, "to": new })),
    })
}

fn shown_changes(plan: &kaeso_setup::Plan, layout: &Layout) -> String {
    let name = plan.tool.name();
    let files: Vec<String> = plan
        .changes
        .iter()
        .filter(|c| c.changes_anything())
        .map(|c| {
            let path = layout::display(&c.path, layout);
            if c.private {
                return tr!(
                    "{path}: the key, in a file only you can read",
                    "{path}: der Schlüssel, in einer Datei, die nur Sie lesen können",
                    "{path}：密钥，存放在仅您可读的文件中"
                );
            }
            let action = if c.before.is_some() {
                tr!("would add", "würde ergänzen", "将添加")
            } else {
                tr!("would create", "würde anlegen", "将创建")
            };
            format!("{path} ({action}):\n{}", kaeso_setup::snippet(c))
        })
        .collect();
    if files.is_empty() {
        return tr!(
            "{name}: nothing would change.",
            "{name}: Es würde sich nichts ändern.",
            "{name}：不会有任何更改。"
        );
    }
    let mut lines = vec![format!("{name}:"), files.join("\n\n")];
    for setting in &plan.removed {
        lines.push(tr!(
            "would take out {setting}",
            "würde {setting} entfernen",
            "将移除 {setting}"
        ));
    }
    for (setting, was) in &plan.replaced {
        lines.push(tr!(
            "would replace {setting} = {was}",
            "würde {setting} = {was} ersetzen",
            "将替换 {setting} = {was}"
        ));
    }
    if let Some((old, new)) = &plan.replaced_model {
        lines.push(tr!(
            "would switch the model from {old} to {new}, which the key can call",
            "würde das Modell von {old} auf {new} umstellen, das der Schlüssel aufrufen kann",
            "将把模型从 {old} 切换为密钥可调用的 {new}"
        ));
    }
    lines.join("\n")
}

// Settings a shell exports win over the files kaeso writes, and some send another credential.
fn shadowing_env(tool: Tool) -> Vec<&'static str> {
    let names: &[&'static str] = match tool {
        Tool::ClaudeCode => &[
            "ANTHROPIC_API_KEY",
            "ANTHROPIC_AUTH_TOKEN",
            "ANTHROPIC_BASE_URL",
            "CLAUDE_CODE_USE_BEDROCK",
            "CLAUDE_CODE_USE_VERTEX",
        ],
        Tool::GeminiCli => &[
            "GEMINI_API_KEY",
            "GOOGLE_API_KEY",
            "GOOGLE_GEMINI_BASE_URL",
            "GOOGLE_GENAI_USE_VERTEXAI",
        ],
        Tool::OpenCode => &["OPENCODE_CONFIG", "OPENCODE_CONFIG_CONTENT"],
        Tool::Codex => &[],
    };
    names
        .iter()
        .copied()
        .filter(|n| std::env::var_os(n).is_some_and(|v| !v.is_empty()))
        .collect()
}

// Files of a repository's setup that git would commit: they name paths on this machine.
fn committed(root: &std::path::Path, files: &[PathBuf]) -> Vec<PathBuf> {
    files
        .iter()
        .filter(|f| {
            std::process::Command::new("git")
                .arg("-C")
                .arg(root)
                .args(["check-ignore", "-q"])
                .arg(f)
                .stdin(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .is_ok_and(|s| s.code() == Some(1))
        })
        .cloned()
        .collect()
}

async fn archive(api: &Api, key_path: &str) -> bool {
    archived(api, key_path).await.is_ok()
}

async fn archived(api: &Api, key_path: &str) -> Outcome<()> {
    let id = key_path
        .rsplit('/')
        .next()
        .filter(|id| !id.is_empty())
        .unwrap_or_default();
    api.send::<Value>(Method::POST, &format!("me/keys/{id}/archive"), &[], None)
        .await
        .map(drop)
}

// Why undo left a key, and its name as the console lists it, which the sign-in can read even
// where it may not archive.
async fn left_key(api: &Api, key_path: &str, why: &Failure) -> String {
    let id = key_path.rsplit('/').next().unwrap_or_default();
    let name = api
        .send::<Value>(Method::GET, &format!("me/keys/{id}"), &[], None)
        .await
        .ok()
        .and_then(|k| k.get("name").and_then(Value::as_str).map(str::to_owned))
        .unwrap_or_else(|| id.to_owned());
    let reason = &why.message;
    tr!(
        "archive its key \"{name}\" in the console. {reason}",
        "archivieren Sie seinen Schlüssel „{name}“ in der Konsole. {reason}",
        "请在控制台中归档其密钥“{name}”。{reason}"
    )
}

enum Choosing {
    Setup(kaeso_setup::Error),
    Other(Failure),
}

impl From<Failure> for Choosing {
    fn from(f: Failure) -> Choosing {
        Choosing::Other(f)
    }
}

fn status_line_choice(
    ctx: &Ctx,
    m: &ArgMatches,
    scope: &Scope,
    layout: &Layout,
) -> Result<StatusLine, Choosing> {
    if m.get_flag("no-status-line") || *scope == Scope::Managed {
        return Ok(StatusLine::Off);
    }
    let theirs = kaeso_setup::claude_status_line(scope, layout).map_err(Choosing::Setup)?;
    let Some(theirs) = theirs else {
        return Ok(StatusLine::Add);
    };
    if m.get_flag("chain-status-line") {
        return Ok(StatusLine::Chain);
    }
    if ctx.out.interactive
        && !m.get_flag("yes")
        && crate::commands::confirmed(&tr!(
            "Claude Code already shows a status line ({theirs}). Show Kaeso's budget after it?",
            "Claude Code zeigt schon eine Statuszeile ({theirs}). Das Budget von Kaeso dahinter zeigen?",
            "Claude Code 已有状态栏（{theirs}）。要在其后显示 Kaeso 预算吗？"
        ))?
    {
        return Ok(StatusLine::Chain);
    }
    Ok(StatusLine::Kept)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StatusLine {
    Off,
    Add,
    Chain,
    Kept,
}

struct Common {
    program: String,
    instance_ref: String,
    instance: Uuid,
    // The model API's address, which the tools get.
    origin: String,
    instance_origin: String,
}

impl Common {
    fn has_its_own_address(&self) -> bool {
        self.origin != self.instance_origin
    }
}

fn target_for(tool: Tool, scope: &Scope, c: &Common, status: StatusLine) -> Outcome<Target> {
    let slot = slot(tool, scope);
    let mut extra = Vec::new();
    if matches!(scope, Scope::Repository(_)) {
        extra = vec!["--slot".to_owned(), slot.clone()];
    }
    let mut key_command = vec![
        c.program.clone(),
        "--instance".to_owned(),
        c.instance_ref.clone(),
        "setup".to_owned(),
        "key".to_owned(),
        tool.id().to_owned(),
    ];
    key_command.extend(extra.clone());
    let mut status_line = Vec::new();
    if tool == Tool::ClaudeCode && matches!(status, StatusLine::Add | StatusLine::Chain) {
        status_line = vec![
            c.program.clone(),
            "--instance".to_owned(),
            c.instance_ref.clone(),
            "setup".to_owned(),
            "status".to_owned(),
            "--line".to_owned(),
            tool.id().to_owned(),
        ];
        status_line.extend(extra);
    }
    Ok(Target {
        origin: c.origin.clone(),
        other_origins: vec![c.instance_origin.clone()],
        key_command,
        headers_program: c.program.clone(),
        status_line,
        chain_status_line: status == StatusLine::Chain,
        key: None,
        key_file: key_file(&slot, c.instance)?,
        models: Vec::new(),
        default_model: None,
        web_search: true,
    })
}

pub(crate) async fn run(ctx: &Ctx, m: &ArgMatches) -> Outcome<Reply> {
    match m.subcommand() {
        Some(("key", k)) => return print_key(ctx, k),
        Some(("headers", h)) => return headers::print(h),
        Some(("status", s)) => return crate::status::run(ctx, s).await,
        _ => {}
    }
    let layout = Layout::from_env()
        .map_err(|e| setup_failure(e, &Layout::plain(kaeso_setup::Os::current(), "")))?;
    let scope = if m.get_flag("managed") {
        Scope::Managed
    } else if m.get_flag("repo") {
        Scope::Repository(repository_root()?)
    } else {
        Scope::User
    };
    let wanted: Vec<Tool> = m
        .get_many::<String>("tools")
        .map(|v| v.filter_map(|t| Tool::parse(t)).collect())
        .unwrap_or_default();
    let state = state_dir()?;
    let force = m.get_flag("force");
    if m.get_flag("undo") {
        return undo(ctx, &layout, &state, &scope, &wanted, force).await;
    }
    if scope == Scope::Managed {
        return managed(ctx, m, &layout, &state, force).await;
    }
    let applicable =
        |t: &Tool| !matches!(scope, Scope::Repository(_)) || t.has_repository_settings();
    let mut skipped: Vec<(Tool, Skip)> = Vec::new();
    let interactive = ctx.out.interactive && !m.get_flag("yes");
    let tools: Vec<Tool> = if !wanted.is_empty() {
        wanted
    } else {
        let found: Vec<detect::Found> = detect::tools(&layout, std::env::var_os("PATH").as_deref())
            .into_iter()
            .filter(|f| applicable(&f.tool))
            .collect();
        let chosen = if interactive && found.len() > 1 {
            choose_tools(&found, &layout)?
        } else {
            found.iter().map(|f| f.tool).collect()
        };
        for tool in Tool::ALL {
            let here = found.iter().any(|f| f.tool == tool);
            if !here && !applicable(&tool) {
                skipped.push((tool, Skip::NoRepositorySettings));
            } else if !here {
                skipped.push((tool, Skip::NotFound));
            } else if !chosen.contains(&tool) {
                skipped.push((tool, Skip::NotChosen));
            }
        }
        chosen
    };
    if tools.is_empty() {
        return Err(Failure::new(
            Code::NotFound,
            tr!(
                "Found no coding tool on this machine.",
                "Auf diesem Rechner wurde kein Coding-Tool gefunden.",
                "本机未找到任何编程工具。"
            ),
        )
        .hint(tr!(
            "Name one, such as `kaeso setup claude-code`; it takes claude-code, codex, opencode and gemini-cli.",
            "Nennen Sie eines, etwa `kaeso setup claude-code`; möglich sind claude-code, codex, opencode und gemini-cli.",
            "请指定一个，例如 `kaeso setup claude-code`；可选 claude-code、codex、opencode 和 gemini-cli。"
        )));
    }

    let api = signed_in(ctx).await?;
    let instance = api.instance().clone();
    let org = match m.get_one::<String>("org") {
        None if interactive => chosen_org(&api).await?,
        wanted => org_id(&api, wanted.map(String::as_str)).await?,
    };
    let (project, project_name) =
        project_id(&api, &org, m.get_one::<String>("project"), interactive).await?;
    let wanted_models = m
        .get_many::<String>("models")
        .map(|v| v.cloned().collect::<Vec<_>>());
    let (models, narrowed) = project_models(&api, &org, &project, wanted_models).await?;
    let origin = crate::api::model_api_origin(&ctx.http, &instance).await?;
    if origin != instance.origin() && !m.get_flag("dry-run") {
        crate::api::answers_as_model_api(&ctx.http, &instance, &origin).await?;
    }
    let run = Run {
        api: &api,
        instance: &instance,
        layout: &layout,
        scope: &scope,
        state: &state,
        org: &org,
        project: &project,
        project_name: &project_name,
        models: &models,
        narrowed,
        expires: expiry(m.get_one::<String>("expires"))?,
        dry_run: m.get_flag("dry-run"),
        force,
        web_search: !m.get_flag("no-web-search"),
        common: Common {
            program: program(),
            instance_ref: instance.id.to_string(),
            instance: instance.id,
            origin,
            instance_origin: instance.origin(),
        },
        host: hostname(),
        earlier: record::setups(&state).map_err(|e| setup_failure(e, &layout))?,
        new_key_asked: m.contains_id("models") || m.contains_id("expires"),
        here: match scope {
            Scope::User => repository_root()
                .ok()
                .or_else(|| std::env::current_dir().ok()),
            _ => None,
        },
    };

    let mut results = Vec::new();
    let _listening = ctx.stop.listen();
    for tool in tools {
        if ctx.stop.is_asked() {
            skipped.push((tool, Skip::Stopped));
            continue;
        }
        let mut one = std::pin::pin!(set_up_one(ctx, m, &run, tool));
        let done = tokio::select! {
            biased;
            done = &mut one => Some(done),
            () = ctx.stop.asked() => None,
        };
        let done = match (done, ctx.stop.step()) {
            // Nothing is half done, so the tool is left as it was.
            (None, Step::Free) => None,
            (None, _) => Some(one.await),
            (done, _) => done,
        };
        ctx.stop.enter(Step::Free);
        let result = match done {
            Some(Ok(done)) => done,
            Some(Err(failed)) => failed.into_result(tool, &run),
            None => {
                skipped.push((tool, Skip::Stopped));
                continue;
            }
        };
        ctx.stop.tell(&result.text);
        results.push(result);
    }
    finish(ctx, &run, results, skipped)
}

#[derive(Clone, Copy)]
enum Skip {
    NotFound,
    NotChosen,
    NoRepositorySettings,
    Stopped,
}

// On a terminal, with several tools found: which of them to set up, all of them by default.
fn choose_tools(found: &[detect::Found], layout: &Layout) -> Outcome<Vec<Tool>> {
    let mut stderr = std::io::stderr();
    let _ = writeln!(
        stderr,
        "{}",
        tr!(
            "Found on this machine:",
            "Auf diesem Rechner gefunden:",
            "在本机找到："
        )
    );
    for (i, f) in found.iter().enumerate() {
        let mut places: Vec<String> = Vec::new();
        if let Some(c) = &f.command {
            places.push(layout::display(c, layout));
        }
        if let Some(d) = &f.settings {
            places.push(layout::display(d, layout));
        }
        let _ = writeln!(
            stderr,
            "  {}  {:<12} {}",
            i + 1,
            f.tool.name(),
            places.join(", ")
        );
    }
    let last = found.len();
    loop {
        let _ = write!(
            stderr,
            "{} ",
            tr!(
                "Set up which? Enter for all, or numbers such as 1 3:",
                "Welche einrichten? Eingabe für alle oder Nummern wie 1 3:",
                "要设置哪些？按回车设置全部，或输入编号，例如 1 3："
            )
        );
        let _ = stderr.flush();
        let mut answer = String::new();
        let read = std::io::stdin()
            .lock()
            .read_line(&mut answer)
            .map_err(|e| Failure::failed(e.to_string()))?;
        if read == 0 {
            return Err(Failure::new(
                Code::Cancelled,
                tr!(
                    "Nothing was chosen.",
                    "Es wurde nichts gewählt.",
                    "未做任何选择。"
                ),
            ));
        }
        match picked(&answer, last) {
            Some(p) => {
                return Ok(found
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| p.contains(&(i + 1)))
                    .map(|(_, f)| f.tool)
                    .collect());
            }
            None => {
                let _ = writeln!(
                    stderr,
                    "{}",
                    tr!(
                        "Give numbers from 1 to {last}, or nothing for all.",
                        "Geben Sie Nummern von 1 bis {last} an oder nichts für alle.",
                        "请输入 1 到 {last} 之间的编号，或直接回车选择全部。"
                    )
                );
            }
        }
    }
}

// The numbers of the tools chosen, every one for an empty answer; `None` for anything else.
fn picked(answer: &str, last: usize) -> Option<Vec<usize>> {
    let numbers: Option<Vec<usize>> = answer
        .split([' ', ','])
        .filter(|p| !p.trim().is_empty())
        .map(|p| {
            p.trim()
                .parse::<usize>()
                .ok()
                .filter(|n| (1..=last).contains(n))
        })
        .collect();
    match numbers {
        Some(n) if n.is_empty() => Some((1..=last).collect()),
        other => other,
    }
}

struct Run<'a> {
    api: &'a Api,
    instance: &'a Instance,
    layout: &'a Layout,
    scope: &'a Scope,
    state: &'a std::path::Path,
    org: &'a str,
    project: &'a str,
    project_name: &'a str,
    models: &'a [ProjectModel],
    narrowed: bool,
    expires: Expiry,
    dry_run: bool,
    force: bool,
    web_search: bool,
    common: Common,
    host: String,
    earlier: Vec<record::Setup>,
    // `--models` or `--expires`: the person asks for a key of its own kind, never the one before.
    new_key_asked: bool,
    // The repository or folder the command runs in, whose settings a tool reads after the user's.
    here: Option<PathBuf>,
}

impl Run<'_> {
    fn overrides(&self, tool: Tool) -> Vec<kaeso_setup::overrides::Override> {
        kaeso_setup::overrides::overrides(
            tool,
            self.layout,
            self.here.as_deref(),
            &self.common.origin,
        )
    }
}

struct ToolResult {
    text: String,
    data: Value,
    failure: Option<Failure>,
}

struct ToolFailure {
    failure: Failure,
    file: Option<(PathBuf, Option<kaeso_setup::At>)>,
}

impl From<Failure> for ToolFailure {
    fn from(failure: Failure) -> ToolFailure {
        ToolFailure {
            failure,
            file: None,
        }
    }
}

impl ToolFailure {
    fn of(e: kaeso_setup::Error, run: &Run<'_>) -> ToolFailure {
        ToolFailure::located(e, run.layout)
    }

    fn located(e: kaeso_setup::Error, layout: &Layout) -> ToolFailure {
        let at = match &e {
            kaeso_setup::Error::Unreadable { at, .. }
            | kaeso_setup::Error::WrongType { at, .. }
            | kaeso_setup::Error::Duplicate { at, .. } => *at,
            _ => None,
        };
        let file = e.file_to_fix().map(|p| (p.to_owned(), at));
        ToolFailure {
            failure: setup_failure(e, layout),
            file,
        }
    }

    fn error_json(&self) -> Value {
        let mut error = self
            .failure
            .to_json()
            .get("error")
            .cloned()
            .unwrap_or_default();
        if let (Some((path, at)), Some(e)) = (&self.file, error.as_object_mut()) {
            e.insert("file".to_owned(), json!(path.display().to_string()));
            e.insert("line".to_owned(), json!(at.map(|a| a.line)));
            e.insert("column".to_owned(), json!(at.map(|a| a.column)));
        }
        error
    }

    fn into_result(self, tool: Tool, run: &Run<'_>) -> ToolResult {
        let name = tool.name();
        let message = &self.failure.message;
        let mut lines = vec![tr!(
            "✗ {name} isn't set up: {message}",
            "✗ {name} ist nicht eingerichtet: {message}",
            "✗ {name} 未设置：{message}"
        )];
        if let Some(hint) = &self.failure.hint {
            lines.push(format!("  {hint}"));
        }
        ToolResult {
            text: lines.join("\n"),
            data: json!({
                "tool": tool.id(),
                "outcome": "failed",
                "dry_run": run.dry_run,
                "error": self.error_json(),
            }),
            failure: Some(self.failure),
        }
    }
}

fn skip_reason(skip: Skip) -> &'static str {
    match skip {
        Skip::NotFound => "not_found",
        Skip::NotChosen => "not_chosen",
        Skip::NoRepositorySettings => "no_repository_settings",
        Skip::Stopped => "stopped",
    }
}

fn finish(
    ctx: &Ctx,
    run: &Run<'_>,
    results: Vec<ToolResult>,
    skipped: Vec<(Tool, Skip)>,
) -> Outcome<Reply> {
    let mut texts: Vec<String> = results.iter().map(|r| r.text.clone()).collect();
    let mut data: Vec<Value> = results.iter().map(|r| r.data.clone()).collect();
    let not_found: Vec<&str> = skipped
        .iter()
        .filter(|(_, s)| matches!(s, Skip::NotFound))
        .map(|(t, _)| t.name())
        .collect();
    if !not_found.is_empty() {
        let names = not_found.join(", ");
        texts.push(tr!(
            "Not found on this machine: {names}.",
            "Auf diesem Rechner nicht gefunden: {names}.",
            "本机未找到：{names}。"
        ));
    }
    let not_chosen: Vec<&str> = skipped
        .iter()
        .filter(|(_, s)| matches!(s, Skip::NotChosen))
        .map(|(t, _)| t.name())
        .collect();
    if !not_chosen.is_empty() {
        let names = not_chosen.join(", ");
        texts.push(tr!(
            "Left as they are: {names}.",
            "Unverändert gelassen: {names}.",
            "保持不变：{names}。"
        ));
    }
    let without: Vec<&str> = skipped
        .iter()
        .filter(|(_, s)| matches!(s, Skip::NoRepositorySettings))
        .map(|(t, _)| t.name())
        .collect();
    if !without.is_empty() {
        let names = without.join(", ");
        texts.push(tr!(
            "No settings of a repository: {names}.",
            "Keine Einstellungen pro Repository: {names}.",
            "没有仓库级设置：{names}。"
        ));
    }
    let stopped: Vec<&str> = skipped
        .iter()
        .filter(|(_, s)| matches!(s, Skip::Stopped))
        .map(|(t, _)| t.name())
        .collect();
    if !stopped.is_empty() {
        let names = stopped.join(", ");
        texts.push(tr!(
            "Stopped before: {names}.",
            "Abgebrochen vor: {names}.",
            "停止时尚未处理：{names}。"
        ));
    }
    data.extend(
        skipped.iter().map(
            |(t, s)| json!({ "tool": t.id(), "outcome": "skipped", "reason": skip_reason(*s) }),
        ),
    );
    let failures: Vec<&Failure> = results.iter().filter_map(|r| r.failure.as_ref()).collect();
    let set_up = results.len() - failures.len();
    if !run.dry_run && set_up > 0 {
        texts.push(tr!(
            "Undo it with `kaeso setup --undo`.",
            "Rückgängig machen mit `kaeso setup --undo`.",
            "用 `kaeso setup --undo` 可撤销。"
        ));
    }
    let reply = Reply {
        data: json!({ "instance": run.instance.origin(), "project": run.project, "tools": data }),
        text: texts.join("\n\n"),
    };
    if failures.is_empty() && !ctx.stop.is_asked() {
        return Ok(reply);
    }
    // The others' outcomes are the result, so they go out before the failure that sets the
    // exit status.
    ctx.out.print(&reply);
    let Some(first) = failures.first().filter(|_| !ctx.stop.is_asked()) else {
        return Err(stopped_failure());
    };
    let code = if failures.iter().all(|f| f.code == first.code) {
        first.code
    } else {
        Code::Failed
    };
    let (failed, all) = (failures.len(), results.len());
    Err(Failure::new(
        code,
        tr!(
            "{failed} of {all} tools couldn't be set up.",
            "{failed} von {all} Tools ließen sich nicht einrichten.",
            "{all} 个工具中有 {failed} 个无法设置。"
        ),
    ))
}

async fn set_up_one(
    ctx: &Ctx,
    m: &ArgMatches,
    run: &Run<'_>,
    tool: Tool,
) -> Result<ToolResult, ToolFailure> {
    let layout = run.layout;
    let scope = run.scope;
    let status = if tool == Tool::ClaudeCode {
        match status_line_choice(ctx, m, scope, layout) {
            Ok(status) => status,
            Err(Choosing::Other(f)) => return Err(f.into()),
            Err(Choosing::Setup(e)) => return Err(ToolFailure::of(e, run)),
        }
    } else {
        StatusLine::Off
    };
    let mut target = target_for(tool, scope, &run.common, status)?;
    target.models = run.models.iter().map(|m| m.model.clone()).collect();
    target.default_model = run.models.first().map(|m| m.model.id.clone());
    target.web_search = run.web_search;
    if !tool.runs_a_key_command() {
        target.key = Some(Secret::new("sk-kso-…"));
    }
    // A file kaeso can't change stops here, before a key exists.
    let preview =
        kaeso_setup::plan(tool, scope, layout, &target).map_err(|e| ToolFailure::of(e, run))?;
    if run.dry_run {
        return Ok(ToolResult {
            text: shown_changes(&preview, layout),
            data: planned_json(&preview, layout),
            failure: None,
        });
    }

    let before = run
        .earlier
        .iter()
        .find(|s| s.tool == tool && &s.scope == scope);
    if let Some(kept) = reusable_key(ctx, run, tool, before, &target).await {
        return set_up_again(ctx, run, tool, status, target, &preview, kept).await;
    }

    let name = format!("{} · {}", tool.name(), run.host);
    let mut fields = serde_json::Map::new();
    fields.insert("name".to_owned(), json!(name));
    if let Some(e) = run.expires.0.as_object() {
        fields.extend(e.clone());
        run.api.dated(&mut fields).await?;
    }
    if run.narrowed {
        fields.insert(
            "models".to_owned(),
            json!(run.models.iter().map(|m| m.id.clone()).collect::<Vec<_>>()),
        );
    }
    let body = Value::Object(fields);
    let keys = format!("orgs/{}/projects/{}/keys", run.org, run.project);
    ctx.stop.enter(Step::Making(name.clone()));
    let created: Value = run
        .api
        .send_dated(&ctx.out, Method::POST, &keys, &[], Some(&body))
        .await
        .map_err(|e: Failure| match e.code {
            // No answer to read doesn't mean no key.
            Code::Unreachable | Code::InstanceError => {
                let left = archive_it(&name, None);
                let hint = match &e.hint {
                    Some(hint) => format!("{hint} {left}"),
                    None => left,
                };
                e.hint(hint)
            }
            _ => e,
        })?;
    let key_id = text(&created, "/id");
    let redacted = text(&created, "/redacted");
    let secret: SecretString = text(&created, "/secret").into();
    let key_path = format!("{keys}/{key_id}");
    if ctx.stop.is_asked() {
        return Err(take_back(run, &key_path, &name, stopped_unchanged()).await);
    }

    if !tool.runs_a_key_command() {
        target.key = Some(Secret::new(secret.expose_secret()));
    }
    let written = kaeso_setup::plan(tool, scope, layout, &target)
        .map_err(|e| ToolFailure::of(e, run))
        .and_then(|plan| {
            record::apply(
                run.state,
                &plan,
                run.instance.id,
                Some(key_path.clone()),
                run.force,
            )
            .map_err(|e| ToolFailure::of(e, run))
        })
        .and_then(|applied| {
            // Kept only once the settings that run the helper are written.
            if tool.runs_a_key_command() {
                let kept = ctx.vault.lock().and_then(|_lock| {
                    ctx.vault
                        .put_key(run.instance.id, &slot(tool, scope), &secret)
                });
                if let Err(e) = kept {
                    if before.is_none() {
                        let _ = record::undo(run.state, tool, scope, true);
                    }
                    return Err(e.into());
                }
            }
            Ok(applied)
        });
    let applied = match written {
        Ok(applied) => applied,
        Err(e) => return Err(take_back(run, &key_path, &name, e).await),
    };
    // The key of an earlier setup of this tool has nothing left that uses it.
    let old = before
        .and_then(|s| s.key.clone())
        .filter(|old| *old != key_path);
    let old_id = old
        .as_deref()
        .and_then(|old| old.rsplit('/').next())
        .map(str::to_owned);
    ctx.stop.enter(Step::Finishing(old_id.clone()));
    let old_left = match &old {
        Some(old) if !archive(run.api, old).await => old_id,
        _ => None,
    };
    ctx.stop.enter(Step::Finishing(None));
    // The tool is set up by now, so a stop only ends the check of its key.
    let checked = tokio::select! {
        checked = check_key(ctx, run, tool, &secret) => checked,
        () = ctx.stop.asked() => Checked::Unreachable {
            message: tr!("stopped.", "abgebrochen.", "已停止。"),
        },
    };
    let mut lines = vec![ctx.out.done(&done_text(
        tool,
        &applied,
        layout,
        run.instance,
        &run.common,
        run.project_name,
        Some((&name, &redacted)),
    ))];
    lines.extend(notes(run, tool, &preview, &applied, status));
    if let Some(id) = &old_left {
        let left = archive_id(id);
        lines.push(tr!("  Note: {left}", "  Hinweis: {left}", "  注意：{left}"));
    }
    lines.push(checked.line());
    Ok(ToolResult {
        text: lines.join("\n"),
        data: json!({
            "tool": tool.id(),
            "outcome": "set_up",
            "key": { "id": key_id, "name": name, "redacted": redacted, "reused": false },
            "files": applied.setup.files.iter().map(|w| w.path.display().to_string()).collect::<Vec<_>>(),
            "status_line": status_line_json(status),
            "takes_out": preview.removed,
            "replaces": replaced_json(&preview),
            "provider": preview.provider,
            "overridden_by": overridden_json(&run.overrides(tool)),
            "check": checked.json(),
        }),
        failure: None,
    })
}

// A key whose tool wasn't set up has nothing that uses it: it is archived again, or named.
async fn take_back(run: &Run<'_>, key_path: &str, name: &str, mut why: ToolFailure) -> ToolFailure {
    if !archive(run.api, key_path).await {
        let left = archive_it(name, key_path.rsplit('/').next());
        why.failure.hint = Some(match why.failure.hint.take() {
            Some(hint) => format!("{hint} {left}"),
            None => left,
        });
    }
    why
}

fn stopped_unchanged() -> ToolFailure {
    Failure::new(
        Code::Cancelled,
        tr!(
            "stopped before its settings were written.",
            "abgebrochen, bevor seine Einstellungen geschrieben wurden.",
            "在写入其设置之前已停止。"
        ),
    )
    .into()
}

fn status_line_json(status: StatusLine) -> &'static str {
    match status {
        StatusLine::Add => "added",
        StatusLine::Chain => "chained",
        StatusLine::Kept => "kept",
        StatusLine::Off => "off",
    }
}

// The key of an earlier setup of this tool, when it is still the person's own key of the chosen
// project, active for a while yet, still answers, and may call every model this run would list:
// running the setup again then keeps it. `--models` or `--expires` ask for a new one.
struct Kept {
    path: String,
    secret: SecretString,
    checked: Checked,
    name: String,
    redacted: String,
}

const EXPIRES_SOON: time::Duration = time::Duration::days(7);

async fn reusable_key(
    ctx: &Ctx,
    run: &Run<'_>,
    tool: Tool,
    before: Option<&record::Setup>,
    target: &Target,
) -> Option<Kept> {
    if run.new_key_asked {
        return None;
    }
    let before = before.filter(|s| s.instance == run.instance.id)?;
    let path = before.key.clone()?;
    let keys = format!("orgs/{}/projects/{}/keys/", run.org, run.project);
    let id = path.strip_prefix(&keys)?.to_owned();
    let secret: SecretString = if tool.runs_a_key_command() {
        let _lock = ctx.vault.lock().ok()?;
        ctx.vault
            .get_key(run.instance.id, &slot(tool, run.scope))
            .ok()??
    } else {
        kaeso_setup::key_in_files(tool, run.layout, &target.key_file)?.into()
    };
    // Only a key of the signed-in person's own: another person on this machine, or a key put
    // into a tool's file by hand, gets a key of its own.
    let view: Value = run
        .api
        .send(Method::GET, &format!("me/keys/{id}"), &[], None)
        .await
        .ok()?;
    let redacted = text(&view, "/redacted");
    let tail = redacted.rsplit('…').next().unwrap_or_default();
    let expires_soon = view
        .get("expires_at")
        .and_then(Value::as_str)
        .and_then(|e| {
            time::OffsetDateTime::parse(e, &time::format_description::well_known::Rfc3339).ok()
        })
        .is_some_and(|e| e - time::OffsetDateTime::now_utc() < EXPIRES_SOON);
    if text(&view, "/state") != "active"
        || text(&view, "/project_id") != run.project
        || tail.is_empty()
        || !secret.expose_secret().ends_with(tail)
        || expires_soon
    {
        return None;
    }
    let checked = check_key(ctx, run, tool, &secret).await;
    match &checked {
        // A key narrowed to some models, kept for settings that list every one, would offer
        // models it can't call.
        Checked::Works { models }
            if !run.narrowed && run.models.iter().any(|m| !models.contains(&m.model.id)) =>
        {
            return None;
        }
        Checked::Refused {
            status: 401 | 403, ..
        } => return None,
        // A moment the instance doesn't answer is no reason to replace a key that worked.
        _ => {}
    }
    Some(Kept {
        path,
        secret,
        checked,
        name: text(&view, "/name"),
        redacted,
    })
}

async fn set_up_again(
    ctx: &Ctx,
    run: &Run<'_>,
    tool: Tool,
    status: StatusLine,
    mut target: Target,
    preview: &kaeso_setup::Plan,
    kept: Kept,
) -> Result<ToolResult, ToolFailure> {
    let layout = run.layout;
    if !tool.runs_a_key_command() {
        target.key = Some(Secret::new(kept.secret.expose_secret()));
    }
    let plan =
        kaeso_setup::plan(tool, run.scope, layout, &target).map_err(|e| ToolFailure::of(e, run))?;
    let key_id = kept.path.rsplit('/').next().unwrap_or_default().to_owned();
    let (key_name, redacted) = (kept.name.clone(), kept.redacted.clone());
    let name = tool.name();
    let host = run.instance.host();
    let project = run.project_name;
    let unchanged = plan.changes.iter().all(|c| !c.changes_anything());
    let (outcome, files, mut lines) = if unchanged {
        let line = tr!(
            "{name} already uses {project} on {host}; nothing changed.",
            "{name} nutzt bereits {project} auf {host}; nichts geändert.",
            "{name} 已在使用 {host} 上的 {project}；未做任何更改。"
        );
        ("unchanged", Vec::new(), vec![ctx.out.done(&line)])
    } else {
        let applied = record::apply(run.state, &plan, run.instance.id, None, run.force)
            .map_err(|e| ToolFailure::of(e, run))?;
        let shown = (!key_name.is_empty()).then_some((key_name.as_str(), redacted.as_str()));
        let mut lines = vec![ctx.out.done(&done_text(
            tool,
            &applied,
            layout,
            run.instance,
            &run.common,
            project,
            shown,
        ))];
        lines.extend(notes(run, tool, &plan, &applied, status));
        (
            "set_up",
            applied
                .setup
                .files
                .iter()
                .map(|w| w.path.display().to_string())
                .collect(),
            lines,
        )
    };
    if unchanged {
        lines.extend(overridden_notes(run, tool));
    }
    lines.push(kept.checked.line());
    Ok(ToolResult {
        text: lines.join("\n"),
        data: json!({
            "tool": tool.id(),
            "outcome": outcome,
            "key": { "id": key_id, "name": key_name, "redacted": redacted, "reused": true },
            "files": files,
            "status_line": status_line_json(status),
            "takes_out": preview.removed,
            "replaces": replaced_json(preview),
            "provider": preview.provider,
            "overridden_by": overridden_json(&run.overrides(tool)),
            "check": kept.checked.json(),
        }),
        failure: None,
    })
}

// One request with the tool's key, in the tool's own API format, the way the tool will ask for
// its models: it shows the instance answers on that address and takes the key.
enum Checked {
    Works { models: Vec<String> },
    Refused { status: u16, message: String },
    Unreachable { message: String },
}

async fn check_key(ctx: &Ctx, run: &Run<'_>, tool: Tool, key: &SecretString) -> Checked {
    let origin = &run.common.origin;
    // The model lists are paged (Anthropic's by 20, Gemini's by 50); one page of every model.
    let request = match tool {
        Tool::ClaudeCode => ctx
            .http
            .get(format!("{origin}/v1/models?limit=1000"))
            .header("x-api-key", key.expose_secret())
            .header("anthropic-version", "2023-06-01"),
        Tool::GeminiCli => ctx
            .http
            .get(format!("{origin}/v1beta/models?pageSize=1000"))
            .header("x-goog-api-key", key.expose_secret()),
        Tool::Codex | Tool::OpenCode => ctx
            .http
            .get(format!("{origin}/v1/models"))
            .bearer_auth(key.expose_secret()),
    };
    let reply = match request
        .timeout(std::time::Duration::from_secs(15))
        .send()
        .await
    {
        Ok(reply) => reply,
        Err(e) => {
            return Checked::Unreachable {
                message: crate::api::unreachable(
                    &url::Url::parse(origin).unwrap_or_else(|_| run.instance.url.clone()),
                    &e,
                )
                .message,
            };
        }
    };
    let status = reply.status();
    let body: Value = reply.json().await.unwrap_or(Value::Null);
    if status.is_success() {
        let listed = |key: &str, field: &str| {
            body.get(key).and_then(Value::as_array).map(|items| {
                items
                    .iter()
                    .filter_map(|m| m.get(field).and_then(Value::as_str))
                    .map(|id| id.trim_start_matches("models/").to_owned())
                    .collect::<Vec<_>>()
            })
        };
        let models = listed("data", "id")
            .or_else(|| listed("models", "name"))
            .unwrap_or_default();
        return Checked::Works { models };
    }
    let message = ["/error/message", "/message", "/error"]
        .iter()
        .find_map(|p| body.pointer(p).and_then(Value::as_str))
        .unwrap_or_default()
        .to_owned();
    Checked::Refused {
        status: status.as_u16(),
        message,
    }
}

impl Checked {
    fn line(&self) -> String {
        match self {
            Checked::Works { models } if models.is_empty() => tr!(
                "  Note: the key works, but can call no model; add models to the project.",
                "  Hinweis: Der Schlüssel funktioniert, kann aber kein Modell aufrufen; fügen Sie dem Projekt Modelle hinzu.",
                "  注意：密钥可用，但无法调用任何模型；请为项目添加模型。"
            ),
            Checked::Works { models } if models.len() == 1 => tr!(
                "  Checked: the key works and can call 1 model.",
                "  Geprüft: Der Schlüssel funktioniert und kann 1 Modell aufrufen.",
                "  已检查：密钥可用，可调用 1 个模型。"
            ),
            Checked::Works { models } => {
                let n = models.len();
                tr!(
                    "  Checked: the key works and can call {n} models.",
                    "  Geprüft: Der Schlüssel funktioniert und kann {n} Modelle aufrufen.",
                    "  已检查：密钥可用，可调用 {n} 个模型。"
                )
            }
            Checked::Refused { status, message } if message.is_empty() => tr!(
                "  Note: a request with the key was refused ({status}).",
                "  Hinweis: Eine Anfrage mit dem Schlüssel wurde abgelehnt ({status}).",
                "  注意：使用该密钥的请求被拒绝（{status}）。"
            ),
            Checked::Refused { status, message } => tr!(
                "  Note: a request with the key was refused ({status}): {message}",
                "  Hinweis: Eine Anfrage mit dem Schlüssel wurde abgelehnt ({status}): {message}",
                "  注意：使用该密钥的请求被拒绝（{status}）：{message}"
            ),
            Checked::Unreachable { message } => tr!(
                "  Note: the check request didn't get through: {message}",
                "  Hinweis: Die Prüfanfrage kam nicht durch: {message}",
                "  注意：检查请求未能完成：{message}"
            ),
        }
    }

    fn json(&self) -> Value {
        match self {
            Checked::Works { models } => json!({ "ok": true, "models": models.len() }),
            Checked::Refused { status, message } => {
                json!({ "ok": false, "status": status, "message": message })
            }
            Checked::Unreachable { message } => json!({ "ok": false, "message": message }),
        }
    }
}

fn overridden_json(found: &[kaeso_setup::overrides::Override]) -> Value {
    Value::Array(
        found
            .iter()
            .map(|o| json!({ "file": o.file.display().to_string(), "setting": o.setting }))
            .collect(),
    )
}

// Settings elsewhere that the tool reads after the ones kaeso wrote, and the shell's variables.
fn overridden_notes(run: &Run<'_>, tool: Tool) -> Vec<String> {
    let name = tool.name();
    let mut out = Vec::new();
    for o in run.overrides(tool) {
        let (setting, file) = (&o.setting, layout::display(&o.file, run.layout));
        if setting.is_empty() {
            out.push(tr!(
                "  Note: {name} reads {file} there instead of the file kaeso writes.",
                "  Hinweis: {name} liest dort {file} statt der Datei, die kaeso schreibt.",
                "  注意：{name} 在该处读取 {file}，而不是 kaeso 写入的文件。"
            ));
            continue;
        }
        out.push(tr!(
            "  Note: {file} sets {setting}, which {name} uses instead of these settings there.",
            "  Hinweis: {file} setzt {setting}, das {name} dort statt dieser Einstellungen nutzt.",
            "  注意：{file} 设置了 {setting}，{name} 在该处会优先使用它而不是这些设置。"
        ));
    }
    let shadowing = shadowing_env(tool);
    if !shadowing.is_empty() {
        let vars = shadowing.join(", ");
        out.push(tr!(
            "  Note: your shell sets {vars}, which {name} uses instead of these settings; remove it from your shell profile.",
            "  Hinweis: Ihre Shell setzt {vars}, das {name} statt dieser Einstellungen nutzt; entfernen Sie es aus Ihrem Shell-Profil.",
            "  注意：您的 shell 设置了 {vars}，{name} 会优先使用它而不是这些设置；请将其从 shell 配置文件中删除。"
        ));
    }
    out
}

fn replaced_json(plan: &kaeso_setup::Plan) -> Value {
    Value::Array(
        plan.replaced
            .iter()
            .map(|(setting, was)| json!({ "setting": setting, "was": was }))
            .collect(),
    )
}

fn notes(
    run: &Run<'_>,
    tool: Tool,
    plan: &kaeso_setup::Plan,
    applied: &record::Applied,
    status: StatusLine,
) -> Vec<String> {
    let name = tool.name();
    let layout = run.layout;
    let mut out = Vec::new();
    for setting in &plan.removed {
        out.push(tr!(
            "  Note: kaeso took out {setting}, which sent another credential; --undo puts it back.",
            "  Hinweis: kaeso hat {setting} entfernt, das einen anderen Zugang sendete; --undo stellt es wieder her.",
            "  注意：kaeso 移除了 {setting}，它会发送另一个凭据；--undo 会将其恢复。"
        ));
    }
    for (setting, was) in &plan.replaced {
        out.push(tr!(
            "  Note: {setting} pointed {name} at {was}; --undo puts it back.",
            "  Hinweis: {setting} ließ {name} {was} nutzen; --undo stellt es wieder her.",
            "  注意：{setting} 原先让 {name} 使用 {was}；--undo 会将其恢复。"
        ));
    }
    if let Some(provider) = &plan.provider {
        out.push(tr!(
            "  Note: {name} already had the provider {provider} for this instance; kaeso changed it rather than adding another.",
            "  Hinweis: {name} hatte schon den Anbieter {provider} für diese Instanz; kaeso hat ihn geändert, statt einen weiteren anzulegen.",
            "  注意：{name} 已有指向此实例的提供方 {provider}；kaeso 修改了它，而没有再添加一个。"
        ));
    }
    if let Some((old, new)) = &plan.replaced_model {
        out.push(tr!(
            "  Note: {name} used the model {old}, which this key can't call; it now uses {new}.",
            "  Hinweis: {name} nutzte das Modell {old}, das dieser Schlüssel nicht aufrufen kann; jetzt nutzt es {new}.",
            "  注意：{name} 之前使用的模型 {old} 无法通过此密钥调用；现在改用 {new}。"
        ));
    }
    out.extend(overridden_notes(run, tool));
    if let Scope::Repository(root) = run.scope {
        let files: Vec<PathBuf> = applied.setup.files.iter().map(|w| w.path.clone()).collect();
        for f in committed(root, &files) {
            let path = layout::display(&f, layout);
            out.push(tr!(
                "  Note: git doesn't ignore {path}, which names paths on this machine; add it to .gitignore before you commit.",
                "  Hinweis: Git ignoriert {path} nicht, und die Datei nennt Pfade dieses Rechners; tragen Sie sie vor dem Commit in .gitignore ein.",
                "  注意：git 未忽略 {path}，该文件包含本机路径；提交前请将其加入 .gitignore。"
            ));
        }
    }
    if status == StatusLine::Kept {
        out.push(tr!(
            "  Your status line stays as it was; add --chain-status-line to show Kaeso's budget after it.",
            "  Ihre Statuszeile bleibt, wie sie war; mit --chain-status-line erscheint das Budget von Kaeso dahinter.",
            "  您的状态栏保持不变；加 --chain-status-line 可在其后显示 Kaeso 预算。"
        ));
    }
    out
}

// The administrator's settings name the instance by its address, which every account on the
// machine finds in its own list; nobody signs in and no key is made.
async fn managed(
    ctx: &Ctx,
    m: &ArgMatches,
    layout: &Layout,
    state: &std::path::Path,
    force: bool,
) -> Outcome<Reply> {
    let instance = ctx.target(&ctx.store.load()?)?;
    // An administrator may write these settings where the instance can't be reached.
    let (origin, asked) = match crate::api::model_api_origin(&ctx.http, &instance).await {
        Ok(origin) => (origin, true),
        Err(e) if e.code == Code::Unreachable => (instance.origin(), false),
        Err(e) => return Err(e),
    };
    let common = Common {
        program: program(),
        instance_ref: instance.origin(),
        instance: instance.id,
        origin,
        instance_origin: instance.origin(),
    };
    let target = target_for(Tool::ClaudeCode, &Scope::Managed, &common, StatusLine::Off)?;
    let plan = kaeso_setup::plan(Tool::ClaudeCode, &Scope::Managed, layout, &target)
        .map_err(|e| setup_failure(e, layout))?;
    if m.get_flag("dry-run") {
        return Ok(Reply {
            data: json!({ "tools": [planned_json(&plan, layout)] }),
            text: shown_changes(&plan, layout),
        });
    }
    let applied = record::apply(state, &plan, instance.id, None, force)
        .map_err(|e| setup_failure(e, layout))?;
    let mut text = done_text(
        Tool::ClaudeCode,
        &applied,
        layout,
        &instance,
        &common,
        "",
        None,
    );
    if !asked {
        let host = instance.host();
        text.push('\n');
        text.push_str(&tr!(
            "  Note: {host} didn't answer, so its own address is set; if its model API has another, run this again once it does.",
            "  Hinweis: {host} hat nicht geantwortet, darum ist seine eigene Adresse gesetzt; hat seine Modell-API eine andere, rufen Sie dies erneut auf, sobald es antwortet.",
            "  注意：{host} 没有响应，因此使用了它自己的地址；如果其模型 API 使用其他地址，请在它恢复后重新运行。"
        ));
    }
    Ok(Reply {
        data: json!({ "tools": [{ "tool": "claude-code", "outcome": "set_up", "files": applied.setup.files.iter().map(|w| w.path.display().to_string()).collect::<Vec<_>>() }] }),
        text,
    })
}

// On a machine that isn't signed in to the instance yet, the setup signs in first, so one
// command connects a new machine.
async fn signed_in(ctx: &Ctx) -> Outcome<Api> {
    let list = ctx.store.load()?;
    let ready = match ctx.target(&list) {
        Ok(instance) => {
            std::env::var_os(crate::api::TOKEN_VAR).is_some_and(|v| !v.is_empty())
                || ctx.vault.get(instance.id)?.is_some()
        }
        Err(_) => false,
    };
    if !ready && ctx.out.interactive {
        crate::commands::sign_in(ctx, ctx.chosen.as_deref(), false, false).await?;
    }
    ctx.api()
}

fn done_text(
    tool: Tool,
    applied: &record::Applied,
    layout: &Layout,
    instance: &Instance,
    common: &Common,
    project: &str,
    key: Option<(&str, &str)>,
) -> String {
    let name = tool.name();
    let host = instance.host();
    let mut lines = vec![match key {
        Some((key, redacted)) => tr!(
            "{name} now uses {project} on {host} with the key \"{key}\" ({redacted}).",
            "{name} nutzt jetzt {project} auf {host} mit dem Schlüssel „{key}“ ({redacted}).",
            "{name} 现通过密钥“{key}”（{redacted}）使用 {host} 上的 {project}。"
        ),
        None => tr!(
            "Claude Code on this machine now uses {host} for every account.",
            "Claude Code nutzt auf diesem Rechner jetzt {host} für jedes Konto.",
            "本机所有账户的 Claude Code 现在都使用 {host}。"
        ),
    }];
    for w in &applied.setup.files {
        let path = layout::display(&w.path, layout);
        lines.push(format!("  {path}"));
    }
    if common.has_its_own_address() {
        let address = &common.origin;
        lines.push(tr!(
            "  {name} sends its requests to {address}.",
            "  {name} sendet seine Anfragen an {address}.",
            "  {name} 将请求发送到 {address}。"
        ));
    }
    lines.join("\n")
}

async fn undo(
    ctx: &Ctx,
    layout: &Layout,
    state: &std::path::Path,
    scope: &Scope,
    wanted: &[Tool],
    force: bool,
) -> Outcome<Reply> {
    let setups: Vec<record::Setup> = record::setups(state)
        .map_err(|e| setup_failure(e, layout))?
        .into_iter()
        .filter(|s| &s.scope == scope && (wanted.is_empty() || wanted.contains(&s.tool)))
        .collect();
    if setups.is_empty() {
        return Ok(Reply {
            data: json!({ "undone": [] }),
            text: tr!(
                "kaeso set up no tool here, so there is nothing to undo.",
                "kaeso hat hier kein Tool eingerichtet, es gibt nichts rückgängig zu machen.",
                "kaeso 未在此处设置任何工具，没有可撤销的内容。"
            ),
        });
    }
    let list = ctx.store.load()?;
    let mut texts = Vec::new();
    let mut data = Vec::new();
    let mut failures: Vec<Failure> = Vec::new();
    let _listening = ctx.stop.listen();
    for s in setups {
        let name = s.tool.name();
        if ctx.stop.is_asked() {
            texts.push(tr!(
                "Stopped before {name}; its settings are as kaeso set them up.",
                "Abgebrochen vor {name}; seine Einstellungen sind noch die von kaeso.",
                "在处理 {name} 之前已停止；其设置仍由 kaeso 设置。"
            ));
            data.push(json!({
                "tool": s.tool.id(),
                "outcome": "skipped",
                "reason": skip_reason(Skip::Stopped),
            }));
            continue;
        }
        let undone = match record::undo(state, s.tool, &s.scope, force) {
            Ok(undone) => undone,
            // One tool's file that can't be put back leaves the others' undo to go ahead.
            Err(e) => {
                let located = ToolFailure::located(e, layout);
                let error = located.error_json();
                let failure = located.failure;
                let message = &failure.message;
                let mut text = tr!(
                    "✗ {name}'s settings aren't back: {message}",
                    "✗ Die Einstellungen von {name} sind nicht wiederhergestellt: {message}",
                    "✗ {name} 的设置未恢复：{message}"
                );
                if let Some(hint) = &failure.hint {
                    text.push_str(&format!("\n  {hint}"));
                }
                texts.push(text);
                data.push(json!({
                    "tool": s.tool.id(),
                    "outcome": "failed",
                    "error": error,
                }));
                failures.push(failure);
                continue;
            }
        };
        if undone.is_none() {
            continue;
        }
        if s.tool.runs_a_key_command() {
            let removed = ctx
                .vault
                .lock()
                .and_then(|_lock| ctx.vault.remove_key(s.instance, &slot(s.tool, &s.scope)));
            if let Err(failure) = removed {
                let message = &failure.message;
                texts.push(tr!(
                    "✗ {name}'s settings are back as they were, but its key is still kept on this machine: {message}",
                    "✗ Die Einstellungen von {name} sind wieder wie vorher, aber sein Schlüssel liegt noch auf diesem Rechner: {message}",
                    "✗ {name} 的设置已恢复原样，但其密钥仍保存在本机：{message}"
                ));
                data.push(json!({
                    "tool": s.tool.id(),
                    "outcome": "failed",
                    "error": failure.to_json().get("error"),
                }));
                failures.push(failure);
                continue;
            }
        }
        // The record of the setup is gone, so from here only this names the key.
        ctx.stop.enter(Step::Finishing(
            s.key
                .as_deref()
                .and_then(|key| key.rsplit('/').next())
                .map(str::to_owned),
        ));
        let mut why_left = None;
        let left = match (&s.key, list.instances.iter().find(|i| i.id == s.instance)) {
            (Some(key), Some(instance)) => {
                let api = Api::new(ctx.http.clone(), instance.clone(), ctx.vault.clone());
                match archived(&api, key).await {
                    Ok(()) => None,
                    Err(why) => {
                        let text = left_key(&api, key, &why).await;
                        why_left = Some(why.message);
                        Some(text)
                    }
                }
            }
            (Some(_), None) => Some(tr!(
                "archive its key in the console; kaeso no longer knows its instance.",
                "archivieren Sie seinen Schlüssel in der Konsole; kaeso kennt seine Instanz nicht mehr.",
                "请在控制台中归档其密钥；kaeso 已不再知道其实例。"
            )),
            (None, _) => None,
        };
        ctx.stop.enter(Step::Free);
        let archived = s.key.is_some() && left.is_none();
        texts.push(match left {
            None => tr!(
                "{name}'s settings are back as they were.",
                "Die Einstellungen von {name} sind wieder wie vorher.",
                "{name} 的设置已恢复原样。"
            ),
            Some(left) => tr!(
                "{name}'s settings are back as they were; {left}",
                "Die Einstellungen von {name} sind wieder wie vorher; {left}",
                "{name} 的设置已恢复原样；{left}"
            ),
        });
        data.push(json!({
            "tool": s.tool.id(),
            "outcome": "undone",
            "key": s.key.as_deref().and_then(|k| k.rsplit('/').next()),
            "key_archived": archived,
            "key_left_because": why_left,
        }));
        if let Some(text) = texts.last() {
            ctx.stop.tell(text);
        }
    }
    let all = data.len();
    let reply = Reply {
        data: json!({ "undone": data }),
        text: texts.join("\n"),
    };
    if failures.is_empty() && !ctx.stop.is_asked() {
        return Ok(reply);
    }
    ctx.out.print(&reply);
    let Some(first) = failures.first().filter(|_| !ctx.stop.is_asked()) else {
        return Err(stopped_failure());
    };
    let code = if failures.iter().all(|f| f.code == first.code) {
        first.code
    } else {
        Code::Failed
    };
    let failed = failures.len();
    Err(Failure::new(
        code,
        tr!(
            "The settings of {failed} of {all} tools couldn't be put back.",
            "Die Einstellungen von {failed} der {all} Tools ließen sich nicht wiederherstellen.",
            "{all} 个工具中有 {failed} 个的设置无法恢复。"
        ),
    ))
}

// Claude Code reads its key from this command's output, and Codex its bearer token; a person
// at a terminal never needs it printed.
fn print_key(ctx: &Ctx, m: &ArgMatches) -> Outcome<Reply> {
    if std::io::stdout().is_terminal() {
        return Err(Failure::usage(tr!(
            "This command gives a coding tool its key and prints nothing to a terminal.",
            "Dieser Befehl gibt einem Coding-Tool seinen Schlüssel und schreibt nichts in ein Terminal.",
            "此命令为编程工具提供密钥，不会输出到终端。"
        )));
    }
    let tool = m
        .get_one::<String>("tool")
        .and_then(|t| Tool::parse(t))
        .ok_or_else(|| Failure::usage(String::new()))?;
    let slot = m
        .get_one::<String>("slot")
        .cloned()
        .unwrap_or_else(|| tool.id().to_owned());
    let instance = ctx.target(&ctx.store.load()?)?;
    let Some(key) = ctx.vault.get_key(instance.id, &slot)? else {
        let id = tool.id();
        return Err(Failure::new(
            Code::NotFound,
            tr!(
                "No key for {id} on this machine.",
                "Auf diesem Rechner gibt es keinen Schlüssel für {id}.",
                "本机没有 {id} 的密钥。"
            ),
        )
        .hint(tr!(
            "Run `kaeso setup {id}` to make one.",
            "Rufen Sie `kaeso setup {id}` auf, um einen anzulegen.",
            "请运行 `kaeso setup {id}` 创建一个。"
        )));
    };
    let mut out = std::io::stdout().lock();
    out.write_all(key.expose_secret().as_bytes())
        .and_then(|()| out.write_all(b"\n"))
        .map_err(|e| Failure::failed(e.to_string()))?;
    Ok(Reply::nothing())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_of_tools_takes_numbers_spaces_and_commas_and_nothing_for_all() {
        assert_eq!(picked("\n", 3), Some(vec![1, 2, 3]));
        assert_eq!(picked("1 3\n", 3), Some(vec![1, 3]));
        assert_eq!(picked(" 2,3 ", 3), Some(vec![2, 3]));
        assert_eq!(picked("4", 3), None);
        assert_eq!(picked("all", 3), None);
        assert_eq!(picked("0", 3), None);
    }
}
