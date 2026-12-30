#![forbid(unsafe_code)]

pub mod address;
pub mod api;
pub mod browser;
pub mod cli;
pub mod commands;
pub mod credentials;
pub mod error;
pub mod examples;
pub mod files;
pub mod i18n;
pub mod instances;
pub mod local;
pub mod oauth;
pub mod output;
pub mod paths;
pub mod programs;
pub mod release;
pub mod resources;
pub mod setup;
pub mod status;
pub mod stop;
pub mod upgrade;
pub mod zone;

use std::io::{IsTerminal, Write};
use std::process::ExitCode;

use clap::error::ErrorKind;

use crate::commands::Ctx;
use crate::error::{Code, Failure, Outcome};
use crate::output::{Out, Reply};

async fn run(out: Out, matches: &clap::ArgMatches) -> Outcome<Reply> {
    // Needs no settings, so it works for an account without a home folder, such as a job's.
    if matches.subcommand_name() == Some("version") {
        return release::version(&out);
    }
    let dir = paths::config_dir()?;
    let ctx = Ctx {
        out,
        store: instances::Store::at(dir.clone()),
        vault: credentials::Vault::open(dir, out.json)?,
        http: api::http()?,
        chosen: matches
            .get_one::<String>(cli::INSTANCE)
            .filter(|chosen| !chosen.trim().is_empty())
            .cloned(),
        stop: stop::Stop::default(),
        steps: local::Steps::default(),
    };
    let mut ends = stop::Ends::listen(
        local::changes_an_install(matches) || local::shows_logs(matches),
        out.events,
    );
    let mut command = std::pin::pin!(commands::run(&ctx, matches));
    tokio::select! {
        reply = &mut command => return reply,
        () = ends.next() => {}
    }
    if local::shows_logs(matches) {
        local::cancel_docker();
        tokio::select! {
            _ = &mut command => {}
            () = local::docker_is_quiet() => {}
        }
    }
    if local::ends_with_interrupt(matches) {
        return Ok(output::Reply::nothing());
    }
    let ends_by_itself = ctx.stop.ask();
    let on_an_install = local::changes_an_install(matches);
    if on_an_install {
        ctx.steps.cut();
        local::cancel_docker();
    }
    if !ends_by_itself {
        // An app may start the next command at once, which would meet what this one began.
        if out.events {
            tokio::select! {
                _ = &mut command => {}
                () = local::docker_is_quiet() => {}
            }
        }
        return Err(stop::stopped());
    }
    // The command finishes or takes back the step it is in; a second Ctrl+C doesn't wait.
    if let Some(notice) = ctx.stop.notice().filter(|_| !out.json) {
        let _ = writeln!(std::io::stderr(), "{notice}");
    }
    // Not on another of the other signals: a terminal that closes sends SIGHUP twice, once from
    // the shell and once from the system.
    tokio::select! {
        // What broke because it was cut short isn't why the command ended.
        reply = &mut command => reply.map_err(|failure| {
            if on_an_install && failure.code != Code::Cancelled {
                stop::stopped()
            } else {
                failure
            }
        }),
        _ = tokio::signal::ctrl_c() => Err(ctx.stop.cut_off()),
    }
}

pub fn main() -> ExitCode {
    let matches = match cli::build().try_get_matches() {
        Ok(matches) => matches,
        Err(e) if matches!(e.kind(), ErrorKind::DisplayHelp | ErrorKind::DisplayVersion) => {
            let colors = output::colors(std::io::stdout().is_terminal());
            let _ = write!(std::io::stdout(), "{}", cli::help(&e, colors));
            return ExitCode::SUCCESS;
        }
        Err(e)
            if e.kind() == ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
                && !std::env::args().any(|arg| arg == "--json") =>
        {
            let colors = output::colors(std::io::stderr().is_terminal());
            let _ = write!(std::io::stderr(), "{}", cli::help(&e, colors));
            return ExitCode::from(Code::Usage.exit());
        }
        Err(e) => {
            let args: Vec<String> = std::env::args().collect();
            let json = args.iter().any(|arg| arg == "--json");
            Out::detect(json, cli::asks_for_events(&args)).fail(&cli::refused(&e));
            return ExitCode::from(Code::Usage.exit());
        }
    };
    let out = Out::detect(matches.get_flag(cli::JSON), cli::wants_events(&matches));
    if let Err(failure) = cli::events_fit(&matches) {
        out.fail(&failure);
        return ExitCode::from(failure.code.exit());
    }
    output::watched(!out.json && std::io::stderr().is_terminal());
    status::remember_local_offset();
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(e) => {
            out.fail(&Failure::failed(e.to_string()));
            return ExitCode::from(Code::Failed.exit());
        }
    };
    match runtime.block_on(run(out, &matches)) {
        Ok(reply) => {
            out.print(&reply);
            ExitCode::SUCCESS
        }
        Err(failure) => {
            out.fail(&failure);
            ExitCode::from(failure.code.exit())
        }
    }
}
