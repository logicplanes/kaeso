use std::io::{IsTerminal, Write};
use std::path::PathBuf;

use clap::{Arg, ArgMatches, Command};
use kaeso_setup::{Layout, Model, Scope, Secret, Target, Tool, detect, layout, record};
use reqwest::Method;
use secrecy::{ExposeSecret, SecretString};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::api::Api;
use crate::cli::{command, flag, options, positional};
use crate::commands::{Ctx, org_id};
use crate::error::{Code, Failure, Outcome};
use crate::i18n::tr;
use crate::instances::Instance;
use crate::output::Reply;

mod headers;

const TOOLS: [&str; 4] = ["claude-code", "codex", "opencode", "gemini-cli"];
const SETUP_DIR: &str = "setup";
const KEYS_DIR: &str = "keys";
const DEFAULT_EXPIRY_DAYS: u32 = 90;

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
    );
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
    .subcommand_help_heading(tr!("Commands", "Befehle", "命令"))
    .subcommand(key)
    .subcommand(headers)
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
            "When the key stops working: 1, 7, 30 or 90 days, a date such as 2027-03-31, or never; by default 90 days",
            "Wann der Schlüssel aufhört zu gelten: 1, 7, 30 oder 90 Tage, ein Datum wie 2027-03-31 oder never; ohne Angabe 90 Tage",
            "密钥失效时间：1、7、30 或 90 天，日期（例如 2027-03-31），或 never；默认 90 天"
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
            "With --undo, also put back a file that changed after the setup",
            "Mit --undo auch eine Datei wiederherstellen, die sich nach der Einrichtung geändert hat",
            "与 --undo 一起使用时，也恢复设置之后被修改过的文件"
        ),
    ))
    .arg(flag(
        "no-web-search",
        tr!(
            "Turn off Codex's web search, which a project's spend budget refuses without a cap on searches",
            "Die Websuche von Codex ausschalten, die ein Ausgabenbudget des Projekts ohne Obergrenze für Suchen ablehnt",
            "关闭 Codex 的网页搜索；项目设有花费预算时，未限制搜索次数的请求会被拒绝"
        ),
    ))
}

fn setup_failure(e: kaeso_setup::Error, layout: &Layout) -> Failure {
    use kaeso_setup::Error as E;
    let shown = |p: &std::path::Path| layout::display(p, layout);
    match e {
        E::Unreadable { path, format } => {
            let path = shown(&path);
            Failure::new(
                Code::Failed,
                tr!(
                    "{path} isn't valid {format}, so kaeso leaves it alone.",
                    "{path} ist kein gültiges {format}, darum lässt kaeso die Datei unverändert.",
                    "{path} 不是有效的 {format}，kaeso 不会修改它。"
                ),
            )
            .hint(tr!(
                "Fix the file, or move it away and run the command again.",
                "Korrigieren Sie die Datei oder verschieben Sie sie und rufen Sie den Befehl erneut auf.",
                "请修正该文件，或将其移走后重新运行命令。"
            ))
        }
        E::Unsupported { path } => {
            let path = shown(&path);
            Failure::new(
                Code::Failed,
                tr!(
                    "{path} has comments, which a rewrite would lose, so kaeso leaves it alone.",
                    "{path} enthält Kommentare, die beim Neuschreiben verloren gingen, darum lässt kaeso die Datei unverändert.",
                    "{path} 含有注释，改写会丢失这些注释，因此 kaeso 不会修改它。"
                ),
            )
            .hint(tr!(
                "Run the command with --dry-run and add what it shows to the file yourself.",
                "Rufen Sie den Befehl mit --dry-run auf und tragen Sie das Gezeigte selbst in die Datei ein.",
                "请加 --dry-run 运行命令，然后将显示的内容自行添加到文件中。"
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
            let path = shown(&path);
            Failure::failed(tr!(
                "{path} can't be read.",
                "{path} lässt sich nicht lesen.",
                "无法读取 {path}。"
            ))
        }
    }
}

fn state_dir() -> Outcome<PathBuf> {
    Ok(crate::paths::config_dir()?.join(SETUP_DIR))
}

// The tools run this command for their key, so it must still find the program when the shell
// they use has another PATH: the bare name only when it is this program.
fn program() -> String {
    let me = std::env::current_exe().ok();
    let on_path = std::env::var_os("PATH").and_then(|p| {
        let name = if cfg!(windows) { "kaeso.exe" } else { "kaeso" };
        std::env::split_paths(&p)
            .map(|d| d.join(name))
            .find(|c| c.is_file())
    });
    let same = match (&me, &on_path) {
        (Some(me), Some(found)) => {
            std::fs::canonicalize(me).ok() == std::fs::canonicalize(found).ok()
        }
        _ => false,
    };
    match me {
        Some(me) if !same => me.display().to_string(),
        _ => "kaeso".to_owned(),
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
    let bad = |v: &str| {
        Failure::usage(tr!(
            "--expires takes 1, 7, 30 or 90, a date such as 2027-03-31, or never, not \"{v}\".",
            "--expires nimmt 1, 7, 30 oder 90, ein Datum wie 2027-03-31 oder never, nicht „{v}“.",
            "--expires 可取 1、7、30、90、日期（如 2027-03-31）或 never，不能是“{v}”。"
        ))
    };
    match given.map(String::as_str) {
        None => Ok(Expiry(json!({ "expires_in_days": DEFAULT_EXPIRY_DAYS }))),
        Some("never") => Ok(Expiry(json!({}))),
        Some(d @ ("1" | "7" | "30" | "90")) => Ok(Expiry(
            json!({ "expires_in_days": d.parse::<u32>().unwrap_or(DEFAULT_EXPIRY_DAYS) }),
        )),
        Some(v) => {
            let format = time::macros::format_description!("[year]-[month]-[day]");
            time::Date::parse(v, &format)
                .map(|_| Expiry(json!({ "expires_on": v })))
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

/// Asks on the terminal for one of several names and returns its index.
fn choose(question: &str, names: &[String]) -> Outcome<usize> {
    let mut stderr = std::io::stderr();
    for (i, name) in names.iter().enumerate() {
        let _ = writeln!(stderr, "  {}  {name}", i + 1);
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

fn key_file(tool: Tool, instance: Uuid) -> Outcome<PathBuf> {
    Ok(crate::paths::config_dir()?
        .join(KEYS_DIR)
        .join(format!("{instance}-{}.key", tool.id())))
}

fn shown_changes(plan: &kaeso_setup::Plan, layout: &Layout, key: Option<&str>) -> String {
    plan.changes
        .iter()
        .filter(|c| c.changes_anything())
        .map(|c| {
            let path = layout::display(&c.path, layout);
            let mut body = String::from_utf8_lossy(&c.after).into_owned();
            if let Some(key) = key.filter(|k| !k.is_empty()) {
                body = body.replace(key, "sk-kso-…");
            }
            let action = if c.before.is_some() {
                tr!("would change", "würde ändern", "将修改")
            } else {
                tr!("would create", "würde anlegen", "将创建")
            };
            format!("{path} ({action}):\n{body}")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub(crate) async fn run(ctx: &Ctx, m: &ArgMatches) -> Outcome<Reply> {
    match m.subcommand() {
        Some(("key", k)) => return print_key(ctx, k),
        Some(("headers", h)) => return headers::print(h),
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
    if m.get_flag("undo") {
        return undo(ctx, &layout, &state, &scope, &wanted, m.get_flag("force")).await;
    }
    let tools: Vec<Tool> = if !wanted.is_empty() {
        wanted
    } else if scope == Scope::Managed {
        vec![Tool::ClaudeCode]
    } else {
        detect::tools(&layout, std::env::var_os("PATH").as_deref())
            .into_iter()
            .map(|f| f.tool)
            .filter(|t| !matches!(scope, Scope::Repository(_)) || t.has_repository_settings())
            .collect()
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
        None if ctx.out.interactive => chosen_org(&api).await?,
        wanted => org_id(&api, wanted.map(String::as_str)).await?,
    };
    let (project, project_name) = project_id(
        &api,
        &org,
        m.get_one::<String>("project"),
        ctx.out.interactive,
    )
    .await?;
    let wanted_models = m
        .get_many::<String>("models")
        .map(|v| v.cloned().collect::<Vec<_>>());
    let (models, narrowed) = project_models(&api, &org, &project, wanted_models).await?;
    let expires = expiry(m.get_one::<String>("expires"))?;
    let dry_run = m.get_flag("dry-run");
    let program = program();
    let host = hostname();
    let earlier = record::setups(&state).map_err(|e| setup_failure(e, &layout))?;

    let mut texts = Vec::new();
    let mut data = Vec::new();
    for tool in tools {
        let instance_ref = match scope {
            // Every account on the machine finds the instance by its address in its own list.
            Scope::Managed => instance.origin(),
            _ => instance.id.to_string(),
        };
        let mut target = Target {
            origin: instance.origin(),
            key_command: vec![
                program.clone(),
                "--instance".to_owned(),
                instance_ref,
                "setup".to_owned(),
                "key".to_owned(),
                tool.id().to_owned(),
            ],
            headers_program: program.clone(),
            key: None,
            key_file: key_file(tool, instance.id)?,
            models: models.iter().map(|m| m.model.clone()).collect(),
            default_model: models.first().map(|m| m.model.id.clone()),
            web_search: !m.get_flag("no-web-search"),
        };
        if scope == Scope::Managed {
            target.models.clear();
        }
        if !tool.runs_a_key_command() && scope != Scope::Managed {
            target.key = Some(Secret::new("sk-kso-…"));
        }
        // A file kaeso can't change stops here, before a key exists.
        let preview = kaeso_setup::plan(tool, &scope, &layout, &target)
            .map_err(|e| setup_failure(e, &layout))?;
        if dry_run {
            texts.push(shown_changes(&preview, &layout, None));
            data.push(json!({ "tool": tool.id(), "dry_run": true }));
            continue;
        }
        if scope == Scope::Managed {
            let applied = record::apply(&state, &preview, instance.id, None)
                .map_err(|e| setup_failure(e, &layout))?;
            texts.push(done_text(
                tool,
                &applied,
                &layout,
                &instance,
                &project_name,
                None,
            ));
            data.push(json!({ "tool": tool.id(), "files": applied.setup.files.iter().map(|w| w.path.display().to_string()).collect::<Vec<_>>() }));
            continue;
        }

        let name = format!("{} · {host}", tool.name());
        let mut body = json!({ "name": name });
        if let (Some(b), Some(e)) = (body.as_object_mut(), expires.0.as_object()) {
            b.extend(e.clone());
        }
        if narrowed {
            body["models"] = json!(models.iter().map(|m| m.id.clone()).collect::<Vec<_>>());
        }
        let keys = format!("orgs/{org}/projects/{project}/keys");
        let created: Value = api.send(Method::POST, &keys, &[], Some(&body)).await?;
        let key_id = text(&created, "/id");
        let redacted = text(&created, "/redacted");
        let secret: SecretString = text(&created, "/secret").into();
        let key_path = format!("{keys}/{key_id}");

        let stored = (|| -> Outcome<kaeso_setup::Plan> {
            if tool.runs_a_key_command() {
                let _lock = ctx.vault.lock()?;
                ctx.vault.put_key(instance.id, tool.id(), &secret)?;
            } else {
                target.key = Some(Secret::new(secret.expose_secret()));
            }
            kaeso_setup::plan(tool, &scope, &layout, &target).map_err(|e| setup_failure(e, &layout))
        })();
        let applied = stored.and_then(|plan| {
            record::apply(&state, &plan, instance.id, Some(key_path.clone()))
                .map_err(|e| setup_failure(e, &layout))
        });
        let applied = match applied {
            Ok(applied) => applied,
            Err(e) => {
                let _ = api
                    .send::<Value>(Method::POST, &format!("{key_path}/archive"), &[], None)
                    .await;
                return Err(e);
            }
        };
        // The key of an earlier setup of this tool has nothing left that uses it.
        if let Some(old) = earlier
            .iter()
            .find(|s| s.tool == tool && s.scope == scope)
            .and_then(|s| s.key.clone())
            .filter(|old| *old != key_path)
        {
            let _ = api
                .send::<Value>(Method::POST, &format!("{old}/archive"), &[], None)
                .await;
        }
        texts.push(done_text(
            tool,
            &applied,
            &layout,
            &instance,
            &project_name,
            Some((&name, &redacted)),
        ));
        data.push(json!({
            "tool": tool.id(),
            "key": { "id": key_id, "name": name, "redacted": redacted },
            "files": applied.setup.files.iter().map(|w| w.path.display().to_string()).collect::<Vec<_>>(),
        }));
    }
    let mut text = texts.join("\n\n");
    if !dry_run {
        text.push_str("\n\n");
        text.push_str(&tr!(
            "Undo it with `kaeso setup --undo`.",
            "Rückgängig machen mit `kaeso setup --undo`.",
            "用 `kaeso setup --undo` 可撤销。"
        ));
    }
    Ok(Reply {
        data: json!({ "instance": instance.origin(), "project": project, "tools": data }),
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
    for s in setups {
        let undone =
            record::undo(state, s.tool, &s.scope, force).map_err(|e| setup_failure(e, layout))?;
        if undone.is_none() {
            continue;
        }
        if s.tool.runs_a_key_command() {
            let _lock = ctx.vault.lock()?;
            ctx.vault.remove_key(s.instance, s.tool.id())?;
        }
        let archived = match (&s.key, list.instances.iter().find(|i| i.id == s.instance)) {
            (Some(key), Some(instance)) => {
                let api = Api::new(ctx.http.clone(), instance.clone(), ctx.vault.clone());
                api.send::<Value>(Method::POST, &format!("{key}/archive"), &[], None)
                    .await
                    .is_ok()
            }
            _ => false,
        };
        let name = s.tool.name();
        texts.push(if archived || s.key.is_none() {
            tr!(
                "{name}'s settings are back as they were.",
                "Die Einstellungen von {name} sind wieder wie vorher.",
                "{name} 的设置已恢复原样。"
            )
        } else {
            tr!(
                "{name}'s settings are back as they were; archive its key in the console, as kaeso couldn't.",
                "Die Einstellungen von {name} sind wieder wie vorher; archivieren Sie seinen Schlüssel in der Konsole, kaeso konnte es nicht.",
                "{name} 的设置已恢复原样；kaeso 无法归档其密钥，请在控制台中归档。"
            )
        });
        data.push(json!({ "tool": s.tool.id(), "key_archived": archived }));
    }
    Ok(Reply {
        data: json!({ "undone": data }),
        text: texts.join("\n"),
    })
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
    let instance = ctx.target(&ctx.store.load()?)?;
    let Some(key) = ctx.vault.get_key(instance.id, tool.id())? else {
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
