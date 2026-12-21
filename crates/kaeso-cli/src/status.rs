use std::io::{IsTerminal, Read, Write};
use std::path::PathBuf;
use std::process::{Command as Process, Stdio};
use std::str::FromStr;
use std::time::{Duration, Instant, SystemTime};

use clap::{Arg, ArgMatches, Command};
use kaeso_setup::{Tool, record};
use rust_decimal::Decimal;
use serde_json::{Value, json};
use time::{OffsetDateTime, UtcOffset};

use crate::cli::{command, options};
use crate::commands::Ctx;
use crate::error::{Failure, Outcome};
use crate::i18n::tr;
use crate::output::Reply;

// Claude Code reruns its status line as the session goes on; the instance is asked at most
// this often, and never for longer than a status line may take.
const FRESH: Duration = Duration::from_secs(30);
// How long the last line stands in while the sign-in renews or the instance is slow.
const KEEP: Duration = Duration::from_secs(300);
const ASK_FOR: Duration = Duration::from_secs(3);
const THEIRS_FOR: Duration = Duration::from_secs(5);
const STDIN_MAX: u64 = 1 << 20;

const WARN: Decimal = Decimal::from_parts(75, 0, 0, false, 0);
const ALERT: Decimal = Decimal::from_parts(95, 0, 0, false, 0);

pub(crate) fn command_tree() -> Command {
    command(
        "status",
        tr!(
            "Show how much of its budget each coding tool kaeso set up on this machine has used",
            "Zeigen, wie viel ihres Budgets die Coding-Tools verbraucht haben, die kaeso auf diesem Rechner eingerichtet hat",
            "显示 kaeso 在本机设置的各编程工具已用掉多少预算"
        ),
    )
    .arg(
        Arg::new("line")
            .long("line")
            .value_name(tr!("TOOL", "TOOL", "工具"))
            .value_parser(["claude-code", "codex", "opencode", "gemini-cli"])
            .help_heading(options())
            .help(tr!(
                "One short line for a tool's status line, or nothing when no budget applies",
                "Eine kurze Zeile für die Statuszeile eines Tools, oder nichts, wenn kein Budget gilt",
                "为工具状态栏输出一行简短信息；没有适用的预算时不输出"
            )),
    )
    .arg(crate::setup::slot_arg())
    .arg(
        Arg::new("then")
            .long("then")
            .value_name(tr!("COMMAND", "BEFEHL", "命令"))
            .requires("line")
            .help_heading(options())
            .help(tr!(
                "Run this status line command first and show Kaeso's part after its output",
                "Zuerst diesen Befehl für die Statuszeile ausführen und den Teil von Kaeso hinter seiner Ausgabe zeigen",
                "先运行此状态栏命令，并在其输出之后显示 Kaeso 的部分"
            )),
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Binding {
    pub kind: String,
    pub period: String,
    pub used: Decimal,
    pub amount: Decimal,
    pub currency: Option<String>,
    pub resets_at: Option<OffsetDateTime>,
}

impl Binding {
    fn percent(&self) -> Decimal {
        (self.used * Decimal::ONE_HUNDRED / self.amount).floor()
    }
}

// Budgets only: a rate refills within the minute, which a status line can't follow. A budget
// for some models only doesn't bind every request, so it isn't the one shown.
pub(crate) fn binding(limits: &[Value], me: &str, key: &str) -> Option<Binding> {
    let s = |v: &Value, p: &str| v.pointer(p).and_then(Value::as_str).map(str::to_owned);
    limits
        .iter()
        .filter(|l| s(l, "/kind").is_some_and(|k| k.ends_with("_budget")))
        .filter(|l| {
            let empty = |p: &str| {
                l.pointer(p)
                    .and_then(Value::as_array)
                    .is_none_or(Vec::is_empty)
            };
            empty("/models") && empty("/providers")
        })
        .filter(
            |l| match (s(l, "/subject/type").as_deref(), s(l, "/subject/id")) {
                (Some("project" | "organization"), _) => true,
                (Some("user"), Some(id)) => id == me,
                (Some("key"), Some(id)) => id == key,
                _ => false,
            },
        )
        .filter_map(|l| {
            let amount = Decimal::from_str(&s(l, "/amount")?).ok()?;
            let used = Decimal::from_str(&s(l, "/used")?).ok()?;
            (amount > Decimal::ZERO).then(|| Binding {
                kind: s(l, "/kind").unwrap_or_default(),
                period: s(l, "/period").unwrap_or_default(),
                used,
                amount,
                currency: s(l, "/currency"),
                resets_at: s(l, "/resets_at").and_then(|r| {
                    OffsetDateTime::parse(&r, &time::format_description::well_known::Rfc3339).ok()
                }),
            })
        })
        .max_by_key(Binding::percent)
}

fn amount_text(b: &Binding) -> String {
    let n = b.amount.normalize();
    match (b.kind.as_str(), b.currency.as_deref()) {
        ("spend_budget", Some("USD")) => format!("${n}"),
        ("spend_budget", Some("EUR")) => format!("€{n}"),
        ("spend_budget", Some("GBP")) => format!("£{n}"),
        ("spend_budget", Some(code)) => format!("{n} {code}"),
        ("request_budget", _) => tr!("{n} requests", "{n} Anfragen", "{n} 次请求"),
        _ => {
            let (scaled, unit) = if n >= Decimal::from(1_000_000) {
                ((n / Decimal::from(1_000_000)).round_dp(1).normalize(), "M")
            } else if n >= Decimal::from(1_000) {
                ((n / Decimal::from(1_000)).round_dp(1).normalize(), "K")
            } else {
                (n, "")
            };
            tr!(
                "{scaled}{unit} tokens",
                "{scaled}{unit} Token",
                "{scaled}{unit} token"
            )
        }
    }
}

pub(crate) fn text(b: &Binding, now: OffsetDateTime, offset: UtcOffset) -> String {
    let pct = b.percent().min(Decimal::from(999));
    let amount = amount_text(b);
    let part = match b.period.as_str() {
        "day" => tr!(
            "{pct} % of today's {amount}",
            "{pct} % von {amount} heute",
            "今日 {amount} 已用 {pct}%"
        ),
        "week" => tr!(
            "{pct} % of this week's {amount}",
            "{pct} % von {amount} diese Woche",
            "本周 {amount} 已用 {pct}%"
        ),
        "month" => tr!(
            "{pct} % of this month's {amount}",
            "{pct} % von {amount} diesen Monat",
            "本月 {amount} 已用 {pct}%"
        ),
        "hour" => tr!(
            "{pct} % of this hour's {amount}",
            "{pct} % von {amount} diese Stunde",
            "本小时 {amount} 已用 {pct}%"
        ),
        _ => tr!(
            "{pct} % of {amount} in total",
            "{pct} % von {amount} insgesamt",
            "共 {amount} 已用 {pct}%"
        ),
    };
    let reset = b.resets_at.map(|at| {
        let at = at.to_offset(offset);
        let when = if at - now < time::Duration::days(1) {
            format!("{:02}:{:02}", at.hour(), at.minute())
        } else {
            format!("{}-{:02}-{:02}", at.year(), u8::from(at.month()), at.day())
        };
        tr!(" · resets {when}", " · neu ab {when}", " · {when} 重置")
    });
    format!("Kaeso · {part}{}", reset.unwrap_or_default())
}

fn coloured(b: &Binding, line: &str) -> String {
    let pct = b.percent();
    let colour = if pct >= ALERT {
        "\x1b[1;31m"
    } else if pct >= WARN {
        "\x1b[33m"
    } else {
        "\x1b[2m"
    };
    format!("{colour}{line}\x1b[0m")
}

pub(crate) async fn run(ctx: &Ctx, m: &ArgMatches) -> Outcome<Reply> {
    match m.get_one::<String>("line").and_then(|t| Tool::parse(t)) {
        Some(tool) => {
            let slot = m
                .get_one::<String>("slot")
                .cloned()
                .unwrap_or_else(|| tool.id().to_owned());
            print_line(ctx, tool, &slot, m.get_one::<String>("then")).await;
            Ok(Reply::nothing())
        }
        None => overview(ctx).await,
    }
}

// A status line prints one line or nothing, and never an error: offline, signed out or
// without the right to see limits, Kaeso's part is left out.
async fn print_line(ctx: &Ctx, tool: Tool, slot: &str, then: Option<&String>) {
    let mut stdin = Vec::new();
    if !std::io::stdin().is_terminal() {
        let _ = std::io::stdin().take(STDIN_MAX).read_to_end(&mut stdin);
    }
    let theirs = then.and_then(|command| run_theirs(command, &stdin));
    let ours = cached(ctx, tool, slot).await;
    let line = match (theirs, ours) {
        (Some(t), Some(o)) => format!("{t} · {o}"),
        (Some(t), None) => t,
        (None, Some(o)) => o,
        (None, None) => return,
    };
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{line}");
}

// In the shell Claude Code runs it in: `sh`, on Windows the Git Bash Claude Code uses.
fn run_theirs(command: &str, stdin: &[u8]) -> Option<String> {
    let shell = if cfg!(windows) {
        std::env::var_os("CLAUDE_CODE_GIT_BASH_PATH").unwrap_or_else(|| "bash".into())
    } else {
        "sh".into()
    };
    let mut child = Process::new(shell)
        .args(["-c", command])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    if let Some(mut input) = child.stdin.take() {
        let _ = input.write_all(stdin);
    }
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if started.elapsed() < THEIRS_FOR => {
                std::thread::sleep(Duration::from_millis(20))
            }
            _ => {
                let _ = child.kill();
                return None;
            }
        }
    }
    let mut output = String::new();
    child.stdout.take()?.read_to_string(&mut output).ok()?;
    output
        .lines()
        .next()
        .map(str::to_owned)
        .filter(|l| !l.trim().is_empty())
}

fn cache_file(instance: uuid::Uuid, slot: &str) -> Option<PathBuf> {
    let name: String = slot
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    crate::paths::config_dir().ok().map(|d| {
        d.join("cache")
            .join(format!("status-{instance}-{name}.txt"))
    })
}

// Several Claude Code sessions share the file: the first to find it stale marks it before asking,
// so the others show the last line meanwhile, and the new line replaces it whole.
async fn cached(ctx: &Ctx, tool: Tool, slot: &str) -> Option<String> {
    let instance = ctx.target(&ctx.store.load().ok()?).ok()?;
    let file = cache_file(instance.id, slot)?;
    let age = std::fs::metadata(&file)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|at| SystemTime::now().duration_since(at).ok());
    let last = std::fs::read_to_string(&file)
        .ok()
        .filter(|l| !l.is_empty());
    if age.is_some_and(|age| age < FRESH) {
        return last;
    }
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    mark(&file);
    let line = match tokio::time::timeout(ASK_FOR, current(ctx, tool, slot)).await {
        Ok(Asked::Line(line)) => Some(line),
        Ok(Asked::Nothing) => None,
        Ok(Asked::Later) | Err(_) => return last.filter(|_| age.is_some_and(|age| age < KEEP)),
    };
    replace(&file, line.as_deref().unwrap_or_default());
    line
}

fn mark(file: &std::path::Path) {
    let _ = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)
        .and_then(|f| f.set_modified(SystemTime::now()));
}

fn replace(file: &std::path::Path, line: &str) {
    let temp = file.with_extension(format!("{}.tmp", uuid::Uuid::now_v7()));
    let written = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .and_then(|mut f| f.write_all(line.as_bytes()));
    if written.and_then(|()| std::fs::rename(&temp, file)).is_err() {
        let _ = std::fs::remove_file(&temp);
    }
}

enum Asked {
    Line(String),
    Nothing,
    // The sign-in's access token has run out; a process of its own renews it.
    Later,
}

async fn current(ctx: &Ctx, tool: Tool, slot: &str) -> Asked {
    let Some(setup) = crate::paths::config_dir()
        .ok()
        .and_then(|dir| record::setups(&dir.join("setup")).ok())
        .and_then(|setups| {
            setups
                .into_iter()
                .find(|s| s.tool == tool && crate::setup::slot(s.tool, &s.scope) == slot)
        })
    else {
        return Asked::Nothing;
    };
    match binding_of(ctx, &setup).await {
        Ok(Some(b)) => Asked::Line(coloured(
            &b,
            &text(&b, OffsetDateTime::now_utc(), local_offset()),
        )),
        Err(e)
            if e.code == crate::error::Code::SignInNeeded
                && ctx.vault.get(setup.instance).is_ok_and(|c| c.is_some()) =>
        {
            renew_apart(setup.instance);
            Asked::Later
        }
        _ => Asked::Nothing,
    }
}

// Claude Code stops a status line that runs when the next update comes; a renewal stopped between
// using the refresh token and saving the new one would end the sign-in. So the line never renews:
// `kaeso whoami` does, in a process of its own that outlives this one.
fn renew_apart(instance: uuid::Uuid) {
    let Ok(program) = std::env::current_exe() else {
        return;
    };
    let mut command = Process::new(program);
    command
        .args(["--instance", &instance.to_string(), "whoami"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0000_0200 | 0x0000_0008);
    let _ = command.spawn();
}

static LOCAL_OFFSET: std::sync::OnceLock<UtcOffset> = std::sync::OnceLock::new();

// The offset can only be read while the process has one thread, before the runtime starts.
pub(crate) fn remember_local_offset() {
    let _ = LOCAL_OFFSET.set(UtcOffset::current_local_offset().unwrap_or(UtcOffset::UTC));
}

fn local_offset() -> UtcOffset {
    LOCAL_OFFSET.get().copied().unwrap_or(UtcOffset::UTC)
}

async fn binding_of(ctx: &Ctx, setup: &record::Setup) -> Outcome<Option<Binding>> {
    let Some(path) = &setup.key else {
        return Ok(None);
    };
    let parts: Vec<&str> = path.split('/').collect();
    let (Some(org), Some(project), Some(key)) = (parts.get(1), parts.get(3), parts.get(5)) else {
        return Ok(None);
    };
    let list = ctx.store.load()?;
    let Some(instance) = list.instances.iter().find(|i| i.id == setup.instance) else {
        return Ok(None);
    };
    let api = crate::api::Api::unrenewed(ctx.http.clone(), instance.clone(), ctx.vault.clone());
    let me: Value = api.get("me").await?;
    let me = me
        .pointer("/id")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let mut limits = api
        .list(&format!("orgs/{org}/projects/{project}/limits"), &[], None)
        .await?;
    // The organization's budgets that count the project refuse its requests too; a member who
    // may not see them gets the project's alone.
    if let Ok(org_limits) = api
        .list(
            &format!("orgs/{org}/limits"),
            &[("project", (*project).to_owned())],
            None,
        )
        .await
    {
        let groups = api
            .list(
                &format!("orgs/{org}/groups"),
                &[("member", me.to_owned())],
                None,
            )
            .await
            .ok()
            .map(|g| {
                g.iter()
                    .filter_map(|g| g.pointer("/id").and_then(Value::as_str).map(str::to_owned))
                    .collect::<Vec<_>>()
            });
        limits.extend(counting_me(org_limits, groups.as_deref()));
    }
    Ok(binding(&limits, me, key))
}

/// The organization's limits that count this person, as organization budgets: its own, and a
/// group's that counts the group's members together, when the person is in the group. A group's
/// limit for each member apart lists the whole group's use, which isn't theirs, so it is left out,
/// as is every group's limit when the person's groups can't be read.
fn counting_me(org_limits: Vec<Value>, groups: Option<&[String]>) -> Vec<Value> {
    org_limits
        .into_iter()
        .filter(|l| match l.pointer("/group").and_then(Value::as_str) {
            None => true,
            Some(group) => {
                l.pointer("/each_member").and_then(Value::as_bool) != Some(true)
                    && groups.is_some_and(|mine| mine.iter().any(|g| g == group))
            }
        })
        .map(|mut l| {
            if let Some(o) = l.as_object_mut() {
                o.insert("subject".into(), json!({ "type": "organization" }));
            }
            l
        })
        .collect()
}

async fn overview(ctx: &Ctx) -> Outcome<Reply> {
    let setups = record::setups(&crate::paths::config_dir()?.join("setup"))
        .map_err(|e| Failure::failed(e.to_string()))?;
    if setups.is_empty() {
        return Ok(Reply {
            data: json!({ "tools": [] }),
            text: tr!(
                "kaeso set up no coding tool on this machine; `kaeso setup` does.",
                "kaeso hat auf diesem Rechner kein Coding-Tool eingerichtet; das macht `kaeso setup`.",
                "kaeso 尚未在本机设置任何编程工具；请运行 `kaeso setup`。"
            ),
        });
    }
    let now = OffsetDateTime::now_utc();
    let offset = local_offset();
    let mut lines = Vec::new();
    let mut data = Vec::new();
    for s in &setups {
        let name = s.tool.name();
        let found = binding_of(ctx, s).await;
        let shown = match &found {
            Ok(Some(b)) => text(b, now, offset),
            Ok(None) => tr!("no budget applies", "es gilt kein Budget", "没有适用的预算"),
            Err(e) => e.message.clone(),
        };
        lines.push(format!("{name}: {shown}"));
        data.push(json!({
            "tool": s.tool.id(),
            "key": s.key.as_deref().and_then(|k| k.rsplit('/').next()),
            "budget": found.ok().flatten().map(|b| json!({
                "kind": b.kind,
                "period": b.period,
                "used": b.used.to_string(),
                "amount": b.amount.to_string(),
                "currency": b.currency,
                "percent": b.percent().to_string(),
                "resets_at": b.resets_at.and_then(|r| r.format(&time::format_description::well_known::Rfc3339).ok()),
            })),
        }));
    }
    Ok(Reply {
        data: json!({ "tools": data }),
        text: lines.join("\n"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limit(kind: &str, period: &str, subject: (&str, &str), used: &str, amount: &str) -> Value {
        json!({
            "kind": kind, "period": period, "subject": {"type": subject.0, "id": subject.1},
            "used": used, "amount": amount, "currency": if kind == "spend_budget" { json!("USD") } else { Value::Null },
            "models": [], "providers": [], "resets_at": "2026-12-21T00:00:00Z",
        })
    }

    #[test]
    fn the_budget_closest_to_used_up_binds_of_those_that_count_the_key() {
        let limits = [
            limit("spend_budget", "day", ("project", "proj_1"), "10", "50"),
            limit("request_budget", "day", ("key", "key_mine"), "16", "20"),
            limit("request_budget", "day", ("key", "key_other"), "19", "20"),
            limit("token_budget", "month", ("user", "user_other"), "99", "100"),
            limit("request_rate", "minute", ("key", "key_mine"), "59", "60"),
            json!({"kind": "spend_budget", "period": "day", "subject": {"type": "project", "id": "p"}, "used": "49", "amount": "50", "models": ["model_1"], "providers": []}),
        ];
        let b = binding(&limits, "user_me", "key_mine").unwrap();
        assert_eq!(
            (b.kind.as_str(), b.percent()),
            ("request_budget", Decimal::from(80))
        );
        assert_eq!(
            binding(&limits[..1], "user_me", "key_mine")
                .unwrap()
                .percent(),
            Decimal::from(20)
        );
        assert_eq!(
            binding(&limits[4..5], "user_me", "key_mine"),
            None,
            "a rate"
        );
        assert_eq!(binding(&[], "user_me", "key_mine"), None);
        let org = limit("spend_budget", "month", ("organization", ""), "90", "100");
        let mut with_org = limits.to_vec();
        with_org.push(org);
        assert_eq!(
            binding(&with_org, "user_me", "key_mine").unwrap().percent(),
            Decimal::from(90),
            "an organization's budget that counts the project"
        );
    }

    #[test]
    fn a_groups_limit_counts_only_its_members_and_never_for_each_member_apart() {
        let group = |id: &str, each: bool, used: &str| {
            let mut l = limit("spend_budget", "day", ("organization", ""), used, "100");
            l["subject"] = Value::Null;
            l["group"] = json!(id);
            l["each_member"] = json!(each);
            l
        };
        let org = limit("spend_budget", "month", ("organization", ""), "10", "100");
        let all = vec![
            org.clone(),
            group("grp_mine", false, "40"),
            group("grp_other", false, "95"),
            group("grp_mine_each", true, "99"),
        ];
        let mine = ["grp_mine".to_owned(), "grp_mine_each".to_owned()];
        let kept = counting_me(all.clone(), Some(&mine));
        assert_eq!(kept.len(), 2, "{kept:?}");
        assert!(kept.iter().all(|l| l["subject"]["type"] == "organization"));
        assert_eq!(
            binding(&kept, "user_me", "key_mine").unwrap().percent(),
            Decimal::from(40),
            "the person's own group, not another group's or a per-member one's whole use"
        );
        let unread = counting_me(all, None);
        assert_eq!(unread.len(), 1, "only the organization's own: {unread:?}");
    }

    #[test]
    fn the_line_names_the_share_the_budget_and_when_it_resets() {
        let now = OffsetDateTime::parse(
            "2026-12-20T14:00:00Z",
            &time::format_description::well_known::Rfc3339,
        )
        .unwrap();
        let b = |kind: &str, period: &str, used: &str, amount: &str| {
            binding(
                &[limit(kind, period, ("project", "p"), used, amount)],
                "u",
                "k",
            )
            .unwrap()
        };
        let cases = [
            (
                b("spend_budget", "day", "25", "50"),
                "Kaeso · 50 % of today's $50 · resets 00:00",
            ),
            (
                b("spend_budget", "day", "40", "50"),
                "Kaeso · 80 % of today's $50 · resets 00:00",
            ),
            (
                b("spend_budget", "day", "48.10", "50.00"),
                "Kaeso · 96 % of today's $50 · resets 00:00",
            ),
            (
                b("request_budget", "month", "20", "20"),
                "Kaeso · 100 % of this month's 20 requests · resets 00:00",
            ),
            (
                b("token_budget", "week", "300000", "1500000"),
                "Kaeso · 20 % of this week's 1.5M tokens · resets 00:00",
            ),
        ];
        for (binding, want) in cases {
            assert_eq!(text(&binding, now, UtcOffset::UTC), want);
        }
        let later = Binding {
            resets_at: Some(now + time::Duration::days(3)),
            ..b("spend_budget", "month", "1", "4")
        };
        assert_eq!(
            text(&later, now, UtcOffset::UTC),
            "Kaeso · 25 % of this month's $4 · resets 2026-12-23"
        );
        let total = Binding {
            resets_at: None,
            ..b("spend_budget", "total", "1", "4")
        };
        assert_eq!(
            text(&total, now, UtcOffset::UTC),
            "Kaeso · 25 % of $4 in total"
        );
    }

    #[test]
    fn the_line_turns_yellow_at_75_and_red_at_95() {
        let b = |used: &str| {
            binding(
                &[limit("spend_budget", "day", ("project", "p"), used, "100")],
                "u",
                "k",
            )
            .unwrap()
        };
        assert!(coloured(&b("74"), "x").starts_with("\x1b[2m"));
        assert!(coloured(&b("75"), "x").starts_with("\x1b[33m"));
        assert!(coloured(&b("95"), "x").starts_with("\x1b[1;31m"));
    }

    #[test]
    fn a_chained_status_line_gets_the_session_on_stdin_and_shows_first() {
        if cfg!(windows) {
            return;
        }
        assert_eq!(
            run_theirs("read -r x; echo \"mine $x\"", b"{\"model\":\"opus\"}\n").as_deref(),
            Some("mine {\"model\":\"opus\"}")
        );
        assert_eq!(run_theirs("exit 0", b""), None);
    }
}
