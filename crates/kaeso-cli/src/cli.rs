use clap::builder::styling::{AnsiColor, Styles};
use clap::error::{ContextKind, ContextValue, ErrorKind};
use clap::{Arg, ArgAction, ArgMatches, Command};
use clap_complete::Shell;

use crate::api::TOKEN_VAR;
use crate::credentials::STORE_VAR;
use crate::error::{Failure, Outcome};
use crate::i18n::{LANG_VAR, tr};
use crate::instances::INSTANCE_VAR;
use crate::paths::CONFIG_DIR_VAR;

pub const INSTANCE: &str = "instance";
pub const JSON: &str = "json";
pub const EVENTS: &str = "events";

fn styles() -> Styles {
    Styles::styled()
        .header(AnsiColor::Green.on_default().bold())
        .usage(AnsiColor::Green.on_default().bold())
        .literal(AnsiColor::Cyan.on_default().bold())
        .placeholder(AnsiColor::Cyan.on_default())
}

fn arguments() -> String {
    tr!("Arguments", "Argumente", "参数")
}

pub(crate) fn options() -> String {
    tr!("Options", "Optionen", "选项")
}

fn template() -> String {
    let usage = tr!("Usage:", "Aufruf:", "用法：");
    let style = styles();
    let style = style.get_usage();
    format!("{{about}}\n\n{style}{usage}{style:#} {{usage}}\n\n{{all-args}}{{after-help}}")
}

pub(crate) fn command(name: &'static str, about: String) -> Command {
    Command::new(name)
        .about(about)
        .disable_help_flag(true)
        .disable_help_subcommand(true)
        .disable_version_flag(true)
}

fn help_flag() -> Arg {
    Arg::new("help")
        .short('h')
        .long("help")
        .action(ArgAction::Help)
        .help_heading(options())
        .help(tr!("Show this help", "Diese Hilfe anzeigen", "显示此帮助"))
}

fn everywhere() -> String {
    tr!("On every command", "Bei jedem Befehl", "适用于所有命令")
}

pub(crate) fn group(name: &'static str, about: String, commands: Vec<Command>) -> Command {
    command(name, about)
        .subcommand_required(true)
        .arg_required_else_help(true)
        .subcommand_help_heading(tr!("Commands", "Befehle", "命令"))
        .subcommands(commands)
}

pub(crate) fn positional(name: &'static str, value: String, help: String) -> Arg {
    Arg::new(name)
        .value_name(value)
        .help(help)
        .help_heading(arguments())
}

pub(crate) fn flag(name: &'static str, help: String) -> Arg {
    Arg::new(name)
        .long(name)
        .action(ArgAction::SetTrue)
        .help(help)
        .help_heading(options())
}

fn instance_value() -> String {
    tr!("INSTANCE", "INSTANZ", "实例")
}

fn instance_argument(help: String) -> Arg {
    positional("target", instance_value(), help).required(true)
}

fn instance_commands() -> Command {
    let add = command(
        "add",
        tr!(
            "Add an instance to your list and make it the current one",
            "Eine Instanz zur Liste hinzufügen und zur aktuellen machen",
            "将实例添加到列表并设为当前实例"
        ),
    )
    .arg(
        positional(
            "address",
            tr!("ADDRESS", "ADRESSE", "地址"),
            tr!(
                "The address you open its console at, such as kaeso.example.com",
                "Die Adresse, unter der Sie ihre Konsole öffnen, etwa kaeso.example.com",
                "打开其控制台所用的地址，例如 kaeso.example.com"
            ),
        )
        .required(true),
    )
    .arg(
        Arg::new("name")
            .long("name")
            .value_name(tr!("NAME", "NAME", "名称"))
            .help_heading(options())
            .help(tr!(
                "What to call it; by default a name from its address",
                "Wie sie heißen soll; ohne Angabe ein Name aus ihrer Adresse",
                "实例名称；默认取自其地址"
            )),
    )
    .arg(flag(
        "no-use",
        tr!(
            "Keep the current instance as it is",
            "Die aktuelle Instanz beibehalten",
            "保持当前实例不变"
        ),
    ));
    let list = command(
        "list",
        tr!(
            "List your instances",
            "Ihre Instanzen auflisten",
            "列出您的实例"
        ),
    )
    .visible_alias("ls");
    let switch = command(
        "use",
        tr!(
            "Make an instance the current one",
            "Eine Instanz zur aktuellen machen",
            "将某个实例设为当前实例"
        ),
    )
    .visible_alias("switch")
    .arg(instance_argument(tr!(
        "Its name, address or id",
        "Ihr Name, ihre Adresse oder ihre ID",
        "实例的名称、地址或 ID"
    )));
    let rename = command(
        "rename",
        tr!(
            "Give an instance another name",
            "Einer Instanz einen anderen Namen geben",
            "重命名实例"
        ),
    )
    .arg(instance_argument(tr!(
        "Its name, address or id",
        "Ihr Name, ihre Adresse oder ihre ID",
        "实例的名称、地址或 ID"
    )))
    .arg(
        positional(
            "name",
            tr!("NAME", "NAME", "名称"),
            tr!("The new name", "Der neue Name", "新名称"),
        )
        .required(true),
    );
    let remove = command(
        "remove",
        tr!(
            "Take an instance off your list and sign out of it",
            "Eine Instanz von der Liste nehmen und sich dort abmelden",
            "从列表中移除实例并退出登录"
        ),
    )
    .visible_alias("rm")
    .arg(instance_argument(tr!(
        "Its name, address or id",
        "Ihr Name, ihre Adresse oder ihre ID",
        "实例的名称、地址或 ID"
    )))
    .arg(
        flag(
            "yes",
            tr!(
                "Don't ask before removing",
                "Vor dem Entfernen nicht nachfragen",
                "移除前不询问"
            ),
        )
        .short('y'),
    );
    let current = command(
        "current",
        tr!(
            "Show the instance commands run against",
            "Die Instanz anzeigen, mit der Befehle arbeiten",
            "显示命令所使用的实例"
        ),
    )
    .visible_alias("show");
    group(
        "instance",
        tr!(
            "Manage the list of Kaeso instances you use",
            "Die Liste Ihrer Kaeso-Instanzen verwalten",
            "管理您使用的 Kaeso 实例列表"
        ),
        vec![add, list, switch, rename, remove, current],
    )
    .visible_alias("instances")
}

fn resource_commands() -> [Command; 2] {
    let org = group(
        "org",
        tr!(
            "Work with organizations",
            "Mit Organisationen arbeiten",
            "管理组织"
        ),
        vec![
            command(
                "list",
                tr!(
                    "List the organizations you belong to",
                    "Die Organisationen auflisten, denen Sie angehören",
                    "列出您所属的组织"
                ),
            )
            .visible_alias("ls"),
        ],
    )
    .subcommands(crate::resources::org_commands())
    .visible_alias("orgs");
    let project = group(
        "project",
        tr!("Work with projects", "Mit Projekten arbeiten", "管理项目"),
        vec![
            command(
                "list",
                tr!(
                    "List an organization's projects",
                    "Die Projekte einer Organisation auflisten",
                    "列出组织的项目"
                ),
            )
            .visible_alias("ls")
            .arg(
                Arg::new("org")
                    .long("org")
                    .value_name(tr!("ORG", "ORG", "组织"))
                    .help_heading(options())
                    .help(tr!(
                        "The organization's name or id; not needed when you belong to one",
                        "Name oder ID der Organisation; entfällt, wenn Sie nur einer angehören",
                        "组织的名称或 ID；只属于一个组织时可省略"
                    )),
            )
            .arg(flag(
                "archived",
                tr!(
                    "Include archived projects",
                    "Archivierte Projekte einschließen",
                    "包含已归档的项目"
                ),
            ))
            .arg(
                Arg::new("limit")
                    .long("limit")
                    .value_name(tr!("COUNT", "ANZAHL", "数量"))
                    .value_parser(clap::value_parser!(usize))
                    .help_heading(options())
                    .help(tr!(
                        "Stop after this many; by default all",
                        "Nach so vielen aufhören; ohne Angabe alle",
                        "最多列出的数量；默认全部"
                    )),
            ),
        ],
    )
    .subcommands(crate::resources::project_commands())
    .visible_alias("projects");
    [org, project]
}

pub fn build() -> Command {
    let login = command(
        "login",
        tr!(
            "Sign in to an instance through your browser",
            "Sich über den Browser bei einer Instanz anmelden",
            "通过浏览器登录实例"
        ),
    )
    .visible_alias("sign-in")
    .arg(positional(
        "target",
        instance_value(),
        tr!(
            "An instance from your list, or the address of a new one; by default the current one",
            "Eine Instanz Ihrer Liste oder die Adresse einer neuen; ohne Angabe die aktuelle",
            "列表中的实例，或新实例的地址；默认为当前实例"
        ),
    ))
    .arg(flag(
        "device",
        tr!(
            "Show a code to enter in a browser on any device, for machines without one",
            "Einen Code zeigen, den Sie im Browser eines beliebigen Geräts eingeben; für Rechner ohne Browser",
            "显示一个验证码，可在任意设备的浏览器中输入；适用于没有浏览器的机器"
        ),
    ))
    .arg(flag(
        "no-browser",
        tr!(
            "Print the sign-in address instead of opening the browser",
            "Die Anmeldeadresse ausgeben, statt den Browser zu öffnen",
            "输出登录地址而不打开浏览器"
        ),
    ));
    let logout = command(
        "logout",
        tr!(
            "Sign out of an instance and forget its sign-in on this machine",
            "Sich bei einer Instanz abmelden und die Anmeldung auf diesem Rechner vergessen",
            "退出实例登录并清除本机保存的登录信息"
        ),
    )
    .visible_alias("sign-out");
    let whoami = command(
        "whoami",
        tr!(
            "Show who is signed in to an instance",
            "Anzeigen, wer bei einer Instanz angemeldet ist",
            "显示实例的当前登录用户"
        ),
    );
    let completions = command(
        "completions",
        tr!(
            "Print the completion script for a shell",
            "Das Vervollständigungsskript für eine Shell ausgeben",
            "输出某种 shell 的补全脚本"
        ),
    )
    .arg(
        positional(
            "shell",
            "SHELL".to_owned(),
            tr!("The shell", "Die Shell", "shell 类型"),
        )
        .required(true)
        .value_parser(clap::value_parser!(Shell)),
    );
    let [org, project] = resource_commands();
    let variables = [
        (
            INSTANCE_VAR,
            tr!(
                "The instance to use, as --instance",
                "Die zu verwendende Instanz, wie --instance",
                "要使用的实例，同 --instance"
            ),
        ),
        (
            TOKEN_VAR,
            tr!(
                "An access token or a platform key to use instead of the stored sign-in",
                "Ein Zugriffstoken oder ein Plattform-Schlüssel anstelle der gespeicherten Anmeldung",
                "用于替代已保存登录的访问Token 或平台密钥"
            ),
        ),
        (
            STORE_VAR,
            tr!(
                "Where sign-ins are kept: auto, keyring or file",
                "Wo Anmeldungen liegen: auto, keyring oder file",
                "登录信息的保存位置：auto、keyring 或 file"
            ),
        ),
        (
            CONFIG_DIR_VAR,
            tr!(
                "The folder of the instance list",
                "Der Ordner der Instanzliste",
                "实例列表所在的文件夹"
            ),
        ),
        (
            crate::upgrade::DOWNLOAD_VAR,
            tr!(
                "A copy of the releases page for `kaeso upgrade` to download from",
                "Eine Kopie der Release-Seite, von der `kaeso upgrade` lädt",
                "供 `kaeso upgrade` 下载的发布页镜像地址"
            ),
        ),
        (
            LANG_VAR,
            tr!(
                "The language: en, de or zh",
                "Die Sprache: en, de oder zh",
                "语言：en、de 或 zh"
            ),
        ),
        (
            "NO_COLOR",
            tr!(
                "Any value but an empty one turns colors off",
                "Jeder nicht leere Wert schaltet Farben aus",
                "任意非空值即关闭颜色"
            ),
        ),
    ];
    let width = variables
        .iter()
        .map(|(name, _)| name.len())
        .max()
        .unwrap_or(0);
    let style = styles();
    let (head, name) = (style.get_header(), style.get_literal());
    let environment: String = variables
        .iter()
        .map(|(var, text)| format!("  {name}{var:<width$}{name:#}  {text}\n"))
        .collect();
    let after = tr!(
        "{head}Environment:{head:#}\n{environment}\n{head}Exit codes:{head:#}\n  0 done, 1 failed, 2 wrong usage, 3 no such instance, 4 sign-in needed, 5 not allowed,\n  6 not found, 7 conflict, 8 rate limited, 9 unreachable, 10 instance error, 11 cancelled\n\n{head}Documentation:{head:#} https://docs.kaeso.app/cli",
        "{head}Umgebung:{head:#}\n{environment}\n{head}Exit-Codes:{head:#}\n  0 erledigt, 1 fehlgeschlagen, 2 falscher Aufruf, 3 Instanz unbekannt, 4 Anmeldung nötig,\n  5 nicht erlaubt, 6 nicht gefunden, 7 Konflikt, 8 Limit erreicht, 9 nicht erreichbar,\n  10 Fehler der Instanz, 11 abgebrochen\n\n{head}Dokumentation:{head:#} https://docs.kaeso.app/de/cli",
        "{head}环境变量：{head:#}\n{environment}\n{head}退出码：{head:#}\n  0 完成，1 失败，2 用法错误，3 无此实例，4 需要登录，5 无权限，6 未找到，\n  7 冲突，8 请求过于频繁，9 无法连接，10 实例错误，11 已取消\n\n{head}文档：{head:#} https://docs.kaeso.app/zh-CN/cli"
    );
    let root = group(
        "kaeso",
        tr!(
            "One command for every Kaeso instance you use",
            "Ein Befehl für alle Ihre Kaeso-Instanzen",
            "用一个命令管理您使用的所有 Kaeso 实例"
        ),
        [
            instance_commands(),
            login,
            logout,
            whoami,
            crate::setup::command_tree(),
            org,
            project,
        ]
        .into_iter()
        .chain(crate::resources::commands())
        .chain(crate::local::commands())
        .chain(crate::release::commands())
        .chain([completions])
        .collect(),
    )
    .version(env!("CARGO_PKG_VERSION"))
    .styles(styles())
    .after_help(after)
    .arg(
        Arg::new(INSTANCE)
            .short('i')
            .long(INSTANCE)
            .global(true)
            .env(INSTANCE_VAR)
            .hide_env(true)
            .value_name(instance_value())
            .help_heading(everywhere())
            .help(tr!(
                "The instance to use instead of the current one: its name, address or id",
                "Die Instanz anstelle der aktuellen: ihr Name, ihre Adresse oder ihre ID",
                "替代当前实例使用的实例：名称、地址或 ID"
            )),
    )
    .arg(
        flag(
            JSON,
            tr!(
                "Print the result as JSON, and never ask anything",
                "Das Ergebnis als JSON ausgeben und nie nachfragen",
                "以 JSON 输出结果，且从不询问"
            ),
        )
        .help_heading(everywhere())
        .global(true),
    )
    .arg(events())
    .arg(
        Arg::new("version")
            .short('V')
            .long("version")
            .action(ArgAction::Version)
            .help_heading(options())
            .help(tr!("Show the version", "Die Version anzeigen", "显示版本")),
    );
    templated(crate::examples::apply(root))
}

// Not on every command: `webhook create` has an --events of its own.
pub(crate) fn events() -> Arg {
    flag(
        EVENTS,
        tr!(
            "With --json, print one line of JSON per step and the result last, for up, down, restart, update, local servers and local remove; closing standard input cancels",
            "Mit --json eine Zeile JSON je Schritt und zuletzt das Ergebnis ausgeben, bei up, down, restart, update, local servers und local remove; das Schließen der Standardeingabe bricht ab",
            "与 --json 一起使用，每一步输出一行 JSON，最后输出结果，适用于 up、down、restart、update、local servers 和 local remove；关闭标准输入即取消"
        ),
    )
}

pub fn wants_events(matches: &ArgMatches) -> bool {
    matches.get_flag(EVENTS) || crate::local::wants_events(matches)
}

// For a command line that clap refuses.
pub fn asks_for_events(args: &[String]) -> bool {
    args.iter().any(|arg| arg == "--events") && !args.iter().any(|arg| arg.starts_with("webhook"))
}

pub fn events_fit(matches: &ArgMatches) -> Outcome<()> {
    if !wants_events(matches) {
        return Ok(());
    }
    if !matches.get_flag(JSON) {
        return Err(Failure::usage(tr!(
            "--events needs --json.",
            "--events braucht --json.",
            "--events 需要与 --json 一起使用。"
        )));
    }
    if !crate::local::changes_an_install(matches) {
        return Err(Failure::usage(tr!(
            "--events works with up, down, restart, update, local servers and local remove.",
            "--events funktioniert mit up, down, restart, update, local servers und local remove.",
            "--events 适用于 up、down、restart、update、local servers 和 local remove。"
        ))
        .hint(tr!(
            "Leave it out for this command.",
            "Lassen Sie es bei diesem Befehl weg.",
            "此命令请去掉该选项。"
        )));
    }
    Ok(())
}

// The help flag goes in last, so a command's arguments stand above its options, and those above
// the options every command takes.
fn templated(command: Command) -> Command {
    command
        .arg(help_flag())
        .help_template(template())
        .subcommand_value_name(tr!("COMMAND", "BEFEHL", "命令"))
        .mut_subcommands(templated)
}

// clap words its refusals in English only, so they are said again here, in the reader's language
// and with what to do next.
// clap has no hook for these words, so its rendered help is translated after the fact.
pub fn help(e: &clap::Error, colors: bool) -> String {
    let rendered = e.render();
    let text = if colors {
        rendered.ansi().to_string()
    } else {
        rendered.to_string()
    };
    text.replace("[OPTIONS]", &tr!("[OPTIONS]", "[OPTIONEN]", "[选项]"))
        .replace("[aliases: ", &tr!("[aliases: ", "[Aliasse: ", "[别名："))
        .replace("[alias: ", &tr!("[alias: ", "[Alias: ", "[别名："))
        .replace(
            "[possible values: ",
            &tr!("[possible values: ", "[mögliche Werte: ", "[可选值："),
        )
}

pub fn refused(e: &clap::Error) -> Failure {
    let named = |kind: ContextKind| e.get(kind).map(ToString::to_string);
    let message = match e.kind() {
        ErrorKind::InvalidSubcommand => {
            let name = named(ContextKind::InvalidSubcommand).unwrap_or_default();
            tr!(
                "kaeso has no command \"{name}\".",
                "kaeso kennt keinen Befehl „{name}“.",
                "kaeso 没有命令“{name}”。"
            )
        }
        ErrorKind::UnknownArgument => {
            let name = named(ContextKind::InvalidArg).unwrap_or_default();
            tr!(
                "This command doesn't take \"{name}\".",
                "Dieser Befehl kennt „{name}“ nicht.",
                "此命令不接受“{name}”。"
            )
        }
        ErrorKind::MissingRequiredArgument => {
            let names = named(ContextKind::InvalidArg).unwrap_or_default();
            tr!(
                "This command needs {names}.",
                "Dieser Befehl braucht {names}.",
                "此命令需要 {names}。"
            )
        }
        ErrorKind::InvalidValue | ErrorKind::ValueValidation => {
            let name = named(ContextKind::InvalidArg).unwrap_or_default();
            let value = named(ContextKind::InvalidValue).unwrap_or_default();
            tr!(
                "\"{value}\" isn't a value {name} takes.",
                "„{value}“ ist kein Wert, den {name} annimmt.",
                "“{value}”不是 {name} 可接受的值。"
            )
        }
        ErrorKind::ArgumentConflict => {
            let name = named(ContextKind::InvalidArg).unwrap_or_default();
            let other = named(ContextKind::PriorArg).unwrap_or_default();
            tr!(
                "{name} and {other} can't be used together.",
                "{name} und {other} lassen sich nicht zusammen verwenden.",
                "{name} 与 {other} 不能同时使用。"
            )
        }
        ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand | ErrorKind::MissingSubcommand => tr!(
            "This command needs a subcommand.",
            "Dieser Befehl braucht einen Unterbefehl.",
            "此命令需要一个子命令。"
        ),
        _ => tr!(
            "kaeso can't read this command line.",
            "kaeso kann diesen Aufruf nicht lesen.",
            "kaeso 无法解析此命令行。"
        ),
    };
    let help = tr!(
        "Add --help to the command to see what it takes.",
        "Hängen Sie --help an den Befehl an, um zu sehen, was er annimmt.",
        "在命令后加 --help 可查看其用法。"
    );
    // clap suggests a command and its alias alike; the last is the closest, and one is enough.
    let first = |kind: ContextKind| match e.get(kind) {
        Some(ContextValue::String(one)) => Some(one.clone()),
        Some(ContextValue::Strings(many)) => many.last().cloned(),
        _ => None,
    };
    let suggestion = first(ContextKind::SuggestedSubcommand)
        .or_else(|| first(ContextKind::SuggestedArg))
        .or_else(|| first(ContextKind::SuggestedValue));
    let choices = match e.get(ContextKind::ValidValue) {
        Some(ContextValue::Strings(many)) if !many.is_empty() => Some(many.join(", ")),
        _ => None,
    };
    let hint = match (suggestion, choices) {
        (Some(close), _) => tr!(
            "Did you mean `{close}`? {help}",
            "Meinten Sie `{close}`? {help}",
            "您是想输入 `{close}` 吗？{help}"
        ),
        (None, Some(choices)) => tr!(
            "It takes one of: {choices}.",
            "Möglich sind: {choices}.",
            "可选值：{choices}。"
        ),
        (None, None) => help,
    };
    Failure::usage(message).hint(hint)
}
