use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::Duration;

use kaeso_update::Version;
use kaeso_update::manifest::Migrations;

use crate::api;
use crate::commands::Ctx;
use crate::error::{Code, Failure, Outcome, Reason};
use crate::i18n::tr;

use super::docker;
use super::install::Install;
use super::manage;
use super::release::{self, Release};
use super::steps::Step;
use super::updater::{self, Job};

const POSTGRES: &str = "SELECT max(version) FROM _sqlx_migrations";
const CLICKHOUSE: &str = r#"clickhouse-client --user "$CLICKHOUSE_USER" --password "$CLICKHOUSE_PASSWORD" --database "$CLICKHOUSE_DB" --query "SELECT max(version) FROM kaeso_migrations""#;
const ANSWERS_WITHIN: u32 = 60;
// What a gateway says that stops on data of a later release.
const NEWER_DATA: &str = "migrated by a newer version of Kaeso";

pub(super) async fn refuses_its_data(install: &Install) -> bool {
    let log = [
        "compose",
        "logs",
        "--no-log-prefix",
        "--tail",
        "15",
        manage::GATEWAY,
    ];
    docker::run(Some(&install.dir), log)
        .await
        .is_ok_and(|ran| ran.all().contains(NEWER_DATA))
}

fn parsed(version: Option<String>) -> Option<Version> {
    Version::parse(&version?).ok()
}

// `20261017140001_updates` and `0002_usage_rollups` are how a manifest names the last migration.
fn number(migration: &str) -> Option<u64> {
    migration.split('_').next()?.parse().ok()
}

// What the database's own table says; nothing before a gateway ever ran on it.
async fn last_migration(install: &Install, service: &str, query: &[&str]) -> Outcome<Option<u64>> {
    let up = [
        "compose",
        "up",
        "--detach",
        "--no-recreate",
        "--wait",
        "--wait-timeout",
        "300",
        service,
    ];
    let ran = docker::run(Some(&install.dir), up).await?;
    if !ran.ok() {
        return Err(docker::with_what_docker_said(untold(service), &ran.err));
    }
    let mut args = vec!["compose", "exec", "-T", service];
    args.extend(query);
    let ran = docker::run(Some(&install.dir), &args).await?;
    if ran.ok() {
        return Ok(ran.out.trim().parse().ok());
    }
    let said = ran.err.to_lowercase();
    if said.contains("does not exist") || said.contains("unknown_table") {
        return Ok(None);
    }
    Err(docker::with_what_docker_said(untold(service), &ran.err))
}

fn untold(service: &str) -> Failure {
    Failure::failed(tr!(
        "{service} didn't say which release its data belongs to.",
        "{service} hat nicht gesagt, zu welchem Release seine Daten gehören.",
        "{service} 未能说明其数据属于哪个版本。"
    ))
}

// PostgreSQL decides, since a gateway doesn't start on newer data there. On newer data in
// ClickHouse it runs without request logs, as after a backup of PostgreSQL alone was put back, so
// that counts only for a later release that changed nothing else.
async fn migrated_past(install: &Install, known: &Migrations, later: &Version) -> Outcome<bool> {
    let past = |last: Option<u64>, known: &str| last > number(known);
    let postgres = ["psql", "-U", "postgres", "-d", "kaeso", "-tAc", POSTGRES];
    if past(
        last_migration(install, "postgres", &postgres).await?,
        &known.postgres,
    ) {
        return Ok(true);
    }
    let later = release::fetch(Some(later)).await?.manifest.migrations;
    if number(&later.postgres) > number(&known.postgres)
        || number(&later.clickhouse) <= number(&known.clickhouse)
    {
        return Ok(false);
    }
    let services = manage::known_services(install).await?;
    if !services.iter().any(|name| name == "clickhouse") {
        return Ok(false);
    }
    let clickhouse = ["sh", "-c", CLICKHOUSE];
    Ok(past(
        last_migration(install, "clickhouse", &clickhouse).await?,
        &known.clickhouse,
    ))
}

// Whether the databases are past `named` while a gateway of the later release `runs` runs. None
// when that can't be told: with a migration between the two, it may be migrating right now,
// ClickHouse also once it is healthy, or have its databases elsewhere.
async fn migrated_beside(install: &Install, named: &Version, runs: &Version) -> Option<bool> {
    let known = release::fetch(Some(named)).await.ok()?.manifest.migrations;
    if migrated_past(install, &known, runs).await.ok()? {
        return Some(true);
    }
    let later = release::fetch(Some(runs)).await.ok()?.manifest.migrations;
    let same = number(&later.postgres) <= number(&known.postgres)
        && number(&later.clickhouse) <= number(&known.clickhouse);
    same.then_some(false)
}

// A person who put an older compose.yaml back beside a newer gateway gets that release, as long
// as it can run on the data. Returns whether to go on with the newer one, and what to say.
async fn stays_ahead(
    install: &Install,
    job: Option<&Job>,
    named: &Version,
    runs: &Version,
) -> (bool, String) {
    let name = &install.name;
    let migrated = migrated_beside(install, named, runs).await;
    if migrated == Some(true) {
        (true, went_on(name, named, runs))
    } else if job.is_some_and(|job| job.never_wrote(runs)) {
        (
            true,
            tr!(
                "The update of Kaeso \"{name}\" to {runs} didn't get into its compose.yaml, which still names {named}, so it goes on with {runs}.",
                "Das Update von Kaeso „{name}“ auf {runs} ist nicht in dessen compose.yaml angekommen, die noch {named} nennt; es geht daher mit {runs} weiter.",
                "Kaeso“{name}”更新到 {runs} 后未能写入 compose.yaml，其中仍是 {named}，因此继续使用 {runs}。"
            ),
        )
    } else if migrated == Some(false) {
        (
            false,
            tr!(
                "Kaeso \"{name}\" runs {runs}, but its compose.yaml names {named}. Its data still fits {named}, so it goes back to {named}. To return to {runs}, run `kaeso update -i {name} --version {runs}`.",
                "Kaeso „{name}“ läuft auf {runs}, aber seine compose.yaml nennt {named}. Die Daten passen noch zu {named}, daher geht es zurück auf {named}. Mit `kaeso update -i {name} --version {runs}` kommen Sie wieder auf {runs}.",
                "Kaeso“{name}”运行的是 {runs}，但其 compose.yaml 写的是 {named}。数据仍适用于 {named}，因此恢复为 {named}。如需回到 {runs}，请运行 `kaeso update -i {name} --version {runs}`。"
            ),
        )
    } else {
        (
            true,
            tr!(
                "Kaeso \"{name}\" runs {runs}, but its compose.yaml names {named}. It isn't certain that {named} can still use its data, so it goes on with {runs}.",
                "Kaeso „{name}“ läuft auf {runs}, aber seine compose.yaml nennt {named}. Es ist nicht sicher, dass {named} die Daten noch verwenden kann; es geht daher mit {runs} weiter.",
                "Kaeso“{name}”运行的是 {runs}，但其 compose.yaml 写的是 {named}。无法确定 {named} 是否仍能使用其数据，因此继续使用 {runs}。"
            ),
        )
    }
}

fn went_on(name: &str, named: &Version, to: &Version) -> String {
    tr!(
        "Kaeso \"{name}\" went on to {to} already, and {named} can't take over its data any more, so it goes on with {to}.",
        "Kaeso „{name}“ war schon auf {to}, und {named} kann dessen Daten nicht mehr übernehmen; es geht daher mit {to} weiter.",
        "Kaeso“{name}”已切换到 {to}，{named} 无法再使用其数据，因此继续使用 {to}。"
    )
}

// The release this install went on to after `than`: the one a gateway runs, also when `than`
// could still run on its data. One that ended, or an update that broke off, may have been undone
// with a backup since, so the databases decide.
pub(super) async fn beyond(
    install: &Install,
    job: Option<&Job>,
    than: &Version,
) -> Outcome<Option<Version>> {
    let services = manage::services(install).await?;
    if let Some(running) = parsed(manage::running_version(&services)).filter(|v| v > than) {
        return Ok(Some(running));
    }
    if manage::serves(&services) {
        return Ok(None);
    }
    let started = parsed(manage::started_version(&services));
    // An update that something cut short may have ended at a step before its gateway ran, while
    // the gateway that is left says that it did.
    let recorded = match job.and_then(|job| Some((job, Version::parse(&job.to).ok()?))) {
        Some((job, to))
            if to > *than
                && (job.may_have_migrated()
                    || (job.got_to_switch()
                        && started.is_some()
                        && refuses_its_data(install).await)) =>
        {
            Some(to)
        }
        _ => None,
    };
    let Some(later) = started
        .into_iter()
        .chain(recorded)
        .filter(|v| v > than)
        .max()
    else {
        return Ok(None);
    };
    let known = release::fetch(Some(than)).await?.manifest.migrations;
    if migrated_past(install, &known, &later).await? {
        return Ok(Some(later));
    }
    if job.is_some_and(Job::is_set_aside) {
        updater::clear_mark(install).await?;
    }
    Ok(None)
}

// The release to start instead of the one compose.yaml names, when that one can't run any more.
pub(super) async fn ahead(
    ctx: &Ctx,
    install: &Install,
    job: Option<&Job>,
) -> Outcome<Option<Release>> {
    let Some(named) = parsed(install.version()) else {
        return Ok(None);
    };
    let name = &install.name;
    let unsure = |failure: Failure| {
        let hint = tr!(
            "compose.yaml names {named}, but Kaeso \"{name}\" may have gone on to a newer release, so no release was started or changed. `kaeso update -i {name}` brings it to the newest one.",
            "Die compose.yaml nennt {named}, aber Kaeso „{name}“ war möglicherweise schon auf einem neueren Release; daher wurde kein Release gestartet oder geändert. `kaeso update -i {name}` bringt es auf das neueste.",
            "compose.yaml 写的是 {named}，但 Kaeso“{name}”可能已切换到更新的版本，因此未启动或更改任何版本。可用 `kaeso update -i {name}` 更新到最新版本。"
        );
        let hint = match &failure.hint {
            Some(first) => format!("{hint}\n{first}"),
            None => hint,
        };
        failure.hint(hint)
    };
    let Some(to) = beyond(install, job, &named).await.map_err(unsure)? else {
        return Ok(None);
    };
    let services = manage::services(install).await?;
    let runs = parsed(manage::running_version(&services)).as_ref() == Some(&to);
    let (stays, why) = if runs {
        stays_ahead(install, job, &named, &to).await
    } else {
        (true, went_on(name, &named, &to))
    };
    if !stays {
        ctx.out.note(None, &why, None, &serde_json::Value::Null);
        return Ok(None);
    }
    ctx.steps.enter(&ctx.out, Step::Release);
    let release = release::fetch(Some(&to)).await.map_err(unsure)?;
    ctx.steps.end(&ctx.out);
    if release.manifest.asks_for_steps_after(&named) {
        let notes = release::notes(&to);
        return Err(Failure::new(
            Code::Cancelled,
            tr!(
                "Kaeso \"{name}\" went on to {to}, which asks for steps by hand, so nothing was changed.",
                "Kaeso „{name}“ war schon auf {to}, das Handarbeit verlangt; daher wurde nichts geändert.",
                "Kaeso“{name}”已切换到 {to}，该版本需要手动步骤，因此未作任何更改。"
            ),
        )
        .hint(tr!(
            "Read {notes}, do what it lists, then run `kaeso update -i {name} --version {to}`.",
            "Lesen Sie {notes}, erledigen Sie, was dort steht, und führen Sie `kaeso update -i {name} --version {to}` aus.",
            "请阅读 {notes} 并完成其中列出的步骤，然后运行 `kaeso update -i {name} --version {to}`。"
        ))
        .because(Reason::StepsByHand)
        .details(serde_json::json!({ "version": to.to_string(), "notes": notes })));
    }
    ctx.out.note(None, &why, None, &serde_json::Value::Null);
    Ok(Some(release))
}

// Where Docker says it publishes a port, one per line: `127.0.0.1:8080`, `0.0.0.0:80`, `[::]:80`.
// Port 0 is one that Compose exposes and doesn't publish. One published on every address may be so
// for IPv4 or IPv6 alone, and earlier releases of Compose write the latter as `:::80`.
fn published(said: &str) -> Vec<SocketAddr> {
    said.lines()
        .filter_map(|line| {
            let line = line.trim();
            let bare = line.strip_prefix(":::").map(|port| format!("[::]:{port}"));
            bare.as_deref().unwrap_or(line).parse::<SocketAddr>().ok()
        })
        .filter(|at| at.port() != 0)
        .flat_map(|at| {
            if at.ip().is_unspecified() {
                vec![
                    SocketAddr::from((Ipv4Addr::LOCALHOST, at.port())),
                    SocketAddr::from((Ipv6Addr::LOCALHOST, at.port())),
                ]
            } else {
                vec![at]
            }
        })
        .collect()
}

// Containers can all be healthy while Caddy still sends everyone away. Only an install that
// serves plain HTTP can be asked, where Docker publishes it, whatever proxy stands before it.
pub(super) async fn answers(install: &Install, tries: u32) -> Outcome<()> {
    let Some(inside) = install
        .get("KAESO_DOMAIN")
        .and_then(|domain| domain.strip_prefix(':'))
    else {
        return Ok(());
    };
    let ran = docker::run(Some(&install.dir), ["compose", "port", "caddy", inside]).await?;
    let places = published(&ran.out);
    if !ran.ok() || places.is_empty() {
        return Ok(());
    }
    let http = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(5))
        .build()
        .map_err(|e| Failure::failed(e.to_string()))?;
    let mut said = String::new();
    for attempt in 0..tries {
        if attempt > 0 {
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        for place in &places {
            let asked = format!("http://{place}/{}", api::PROBE_PATH);
            match http.get(&asked).send().await {
                Ok(answer) if answer.status().is_success() => return Ok(()),
                Ok(answer) => said = format!(" ({})", answer.status().as_u16()),
                Err(_) => said.clear(),
            }
        }
    }
    let (name, address) = (&install.name, install.address());
    Err(Failure::new(
        Code::Unreachable,
        tr!(
            "The services of Kaeso \"{name}\" run, but it doesn't answer at {address}{said}.",
            "Die Dienste von Kaeso „{name}“ laufen, aber es antwortet nicht unter {address}{said}.",
            "Kaeso“{name}”的服务正在运行，但 {address} 没有正常响应{said}。"
        ),
    )
    .hint(tr!(
        "`kaeso logs -i {name} caddy gateway` shows why.",
        "`kaeso logs -i {name} caddy gateway` zeigt, warum.",
        "`kaeso logs -i {name} caddy gateway` 可查看原因。"
    ))
    .because(Reason::NoAnswer)
    .details(serde_json::json!({ "url": address })))
}

pub(super) async fn answers_after_start(install: &Install) -> Outcome<()> {
    answers(install, ANSWERS_WITHIN).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kaeso_is_asked_where_docker_publishes_it() {
        let places = |said: &str| -> Vec<String> {
            published(said).iter().map(SocketAddr::to_string).collect()
        };
        assert_eq!(places("127.0.0.1:8080\n"), ["127.0.0.1:8080"]);
        assert_eq!(
            places("192.0.2.10:80\n[2001:db8::1]:80\n"),
            ["192.0.2.10:80", "[2001:db8::1]:80"]
        );
        for everywhere in ["0.0.0.0:80\n", "[::]:80\n", ":::80\n"] {
            assert_eq!(places(everywhere), ["127.0.0.1:80", "[::1]:80"]);
        }
        assert!(places("0.0.0.0:0\n:0\nno port 80/tcp for container\n").is_empty());
    }

    #[test]
    fn a_manifest_names_its_last_migration_by_number() {
        assert_eq!(number("20261017140001_updates"), Some(20_261_017_140_001));
        assert_eq!(number("0002_usage_rollups"), Some(2));
        assert_eq!(number("none"), None);
        assert!(
            None < number("0001_first"),
            "a database nobody migrated yet"
        );
    }
}
