use std::time::Duration;

use kaeso_update::Version;
use kaeso_update::manifest::Migrations;

use crate::api;
use crate::commands::Ctx;
use crate::error::{Code, Failure, Outcome};
use crate::i18n::tr;

use super::docker;
use super::install::Install;
use super::manage;
use super::release::{self, Release};
use super::updater::Job;

const POSTGRES: &str = "SELECT max(version) FROM _sqlx_migrations";
const CLICKHOUSE: &str = r#"clickhouse-client --user "$CLICKHOUSE_USER" --password "$CLICKHOUSE_PASSWORD" --database "$CLICKHOUSE_DB" --query "SELECT max(version) FROM kaeso_migrations""#;
const ANSWERS_WITHIN: u32 = 60;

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

async fn migrated_past(install: &Install, known: &Migrations) -> Outcome<bool> {
    let past = |last: Option<u64>, known: &str| last > number(known);
    let postgres = ["psql", "-U", "postgres", "-d", "kaeso", "-tAc", POSTGRES];
    if past(
        last_migration(install, "postgres", &postgres).await?,
        &known.postgres,
    ) {
        return Ok(true);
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

// The release this install went on to after `than`, which can't run on its data any more. A
// gateway that runs says it by itself. One that ended, or an update that broke off, may have
// been undone with a backup since, so the databases decide.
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
    let recorded = job
        .filter(|job| job.may_have_migrated())
        .and_then(|job| Version::parse(&job.to).ok());
    let Some(later) = started
        .into_iter()
        .chain(recorded)
        .filter(|v| v > than)
        .max()
    else {
        return Ok(None);
    };
    let known = release::fetch(Some(than)).await?.manifest.migrations;
    Ok(migrated_past(install, &known).await?.then_some(later))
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
    let release = release::fetch(Some(&to)).await.map_err(unsure)?;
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
        )));
    }
    ctx.out.progress(&tr!(
        "Kaeso \"{name}\" went on to {to} already, and {named} can't take over its data any more, so it goes on with {to}.",
        "Kaeso „{name}“ war schon auf {to}, und {named} kann dessen Daten nicht mehr übernehmen; es geht daher mit {to} weiter.",
        "Kaeso“{name}”已切换到 {to}，{named} 无法再使用其数据，因此继续使用 {to}。"
    ));
    Ok(Some(release))
}

// Containers can all be healthy while Caddy still sends everyone away. Only an install that
// answers on this machine can be asked; a domain of your own may lead past it.
pub(super) async fn answers(install: &Install, tries: u32) -> Outcome<()> {
    let Some(url) = install.url() else {
        return Ok(());
    };
    let (Some("localhost"), "http", Some(port)) = (url.host_str(), url.scheme(), install.port())
    else {
        return Ok(());
    };
    let http = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(5))
        .build()
        .map_err(|e| Failure::failed(e.to_string()))?;
    let asked = format!("http://127.0.0.1:{port}/{}", api::PROBE_PATH);
    let mut said = String::new();
    for attempt in 0..tries {
        if attempt > 0 {
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        match http.get(&asked).send().await {
            Ok(answer) if answer.status().is_success() => return Ok(()),
            Ok(answer) => said = format!(" ({})", answer.status().as_u16()),
            Err(_) => said.clear(),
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
    )))
}

pub(super) async fn answers_after_start(install: &Install) -> Outcome<()> {
    answers(install, ANSWERS_WITHIN).await
}

#[cfg(test)]
mod tests {
    use super::*;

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
