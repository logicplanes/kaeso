use std::path::Path;
use std::process::ExitCode;

use kaeso_updater::config::{Config, DEFAULT_DOCKER, healthcheck_address};
use kaeso_updater::docker::Docker;
use kaeso_updater::{compose_cli, docker_filter};
use url::Url;

fn log() {
    tracing_subscriber::fmt()
        .json()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_env("KAESO_UPDATER_LOG")
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();
}

async fn shutdown() {
    match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
        Ok(mut term) => {
            tokio::select! {
                _ = term.recv() => {}
                _ = tokio::signal::ctrl_c() => {}
            }
        }
        Err(_) => {
            let _ = tokio::signal::ctrl_c().await;
        }
    }
}

async fn docker_filter(args: &[String]) -> ExitCode {
    let listen = Path::new(docker_filter::LISTEN);
    match args {
        [] => {
            log();
            let dir = std::env::var("KAESO_DIR").ok();
            let edge = std::env::var("EDGE_SUBNET").unwrap_or_default();
            let docker = Path::new(docker_filter::DOCKER);
            match docker_filter::run(listen, docker, dir.as_deref(), &[&edge], shutdown()).await {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    tracing::error!(error = %e, "the Docker filter cannot start");
                    ExitCode::FAILURE
                }
            }
        }
        [check] if check == "healthcheck" => {
            if docker_filter::healthy(listen).await {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        _ => ExitCode::from(2),
    }
}

fn main() -> ExitCode {
    kaeso_crypto::tls::install();
    let args: Vec<String> = std::env::args().skip(1).collect();
    // docker-filter runs under a small process limit, which one worker thread per CPU would
    // exceed on a large host.
    let runtime = match args.first().map(String::as_str) {
        Some("docker-filter") => tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build(),
        _ => tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build(),
    };
    match runtime {
        Ok(runtime) => runtime.block_on(run(args)),
        Err(_) => ExitCode::FAILURE,
    }
}

async fn compose(args: &[String]) -> ExitCode {
    let docker = Url::parse(DEFAULT_DOCKER)
        .map_err(|e| e.to_string())
        .and_then(|proxy| Docker::new(&proxy).map_err(|e| e.to_string()));
    let docker = match docker {
        Ok(docker) => docker,
        Err(e) => {
            compose_cli::say(&format!("the compose runner cannot start: {e}"));
            return ExitCode::FAILURE;
        }
    };
    let project = std::env::var("COMPOSE_PROJECT_NAME").unwrap_or_default();
    let bin = Path::new(compose_cli::COMPOSE_BIN);
    ExitCode::from(compose_cli::run(bin, args, &docker, &project).await)
}

async fn run(args: Vec<String>) -> ExitCode {
    match args.first().map(String::as_str) {
        Some("compose") => {
            return compose(args.get(1..).unwrap_or_default()).await;
        }
        Some("docker-filter") => return docker_filter(args.get(1..).unwrap_or_default()).await,
        Some("healthcheck") => {
            let listen = std::env::var("KAESO_UPDATER_LISTEN").ok();
            return if kaeso_updater::healthcheck(&healthcheck_address(listen.as_deref())).await {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            };
        }
        _ => {}
    }
    log();
    let config = match Config::load(
        |name| std::env::var(name).ok(),
        |path| std::fs::read_to_string(path),
    ) {
        Ok(c) => c,
        Err(e) => {
            tracing::error!(error = %e, "the updater cannot start");
            return ExitCode::FAILURE;
        }
    };
    match kaeso_updater::serve(config, shutdown()).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            tracing::error!(error = %e, "the updater stopped");
            ExitCode::FAILURE
        }
    }
}
