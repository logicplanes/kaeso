#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod batches;
mod clickhouse;
mod evals;
mod jobs;
mod limits;
mod media;
mod postgres;
mod streams;
mod usage;
mod valkey;

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use crate::common::{self, App};
use common::v1::Env;
use kaeso_testkit::faults::FaultProxy;
use kaeso_testkit::services::TestServices;
use secrecy::ExposeSecret;

pub(crate) struct Stores {
    pub(crate) postgres: FaultProxy,
    pub(crate) clickhouse: FaultProxy,
    pub(crate) valkey: FaultProxy,
}

impl Stores {
    pub(crate) async fn start() -> Stores {
        Stores {
            postgres: FaultProxy::start(&kaeso_testkit::services::postgres_url()).await,
            clickhouse: FaultProxy::start(&kaeso_testkit::services::clickhouse_url()).await,
            valkey: FaultProxy::start(&kaeso_testkit::services::valkey_url()).await,
        }
    }

    fn settings(&self, s: &TestServices) -> Vec<(String, String)> {
        vec![
            (
                "KAESO_POSTGRES_URL".into(),
                self.postgres.url(s.pg_url.expose_secret()),
            ),
            (
                "KAESO_CLICKHOUSE_URL".into(),
                self.clickhouse.url(s.clickhouse_url.expose_secret()),
            ),
            (
                "KAESO_VALKEY_URL".into(),
                self.valkey.url(s.valkey_url.expose_secret()),
            ),
        ]
    }
}

pub(crate) async fn env_through(stores: &Stores, extra: &[(&str, &str)]) -> Env {
    let s = TestServices::start().await;
    let wiring = stores.settings(&s);
    let mut settings: Vec<(&str, &str)> = wiring
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    // What a real pool does in an outage: opens new connections beside the ones in use.
    settings.push(common::RACING);
    settings.extend_from_slice(extra);
    let env = common::v1::env_on(s, None, None, None, Some(&settings), false).await;
    env.app
        .state
        .clickhouse
        .as_ref()
        .unwrap()
        .migrate(&env.app.state.pg)
        .await
        .unwrap();
    env
}

pub(crate) async fn env(extra: &[(&str, &str)]) -> Env {
    let extra = [&[common::RACING][..], extra].concat();
    let env = common::v1::env(None, Some(&extra)).await;
    env.app
        .state
        .clickhouse
        .as_ref()
        .unwrap()
        .migrate(&env.app.state.pg)
        .await
        .unwrap();
    env
}

// A crash must stop every task the gateway spawned, which only shutting down a runtime of its
// own does; a gateway on the test's runtime would keep its background work running.
pub(crate) struct Isolated {
    runtime: Option<tokio::runtime::Runtime>,
    pub(crate) app: Arc<App>,
}

impl Isolated {
    pub(crate) async fn beside(env: &Env) -> Isolated {
        let extra: Vec<(&str, &str)> = env
            .extra
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        let config = common::config(&env.services, &extra);
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        let (mail, clock, dns, accounts) = (
            env.app.mail.clone(),
            env.app.clock.clone(),
            env.app.dns.clone(),
            env.app.accounts.clone(),
        );
        let app = runtime
            .spawn(async move {
                let state = kaeso_server::serve::prepare_with(
                    config,
                    kaeso_server::serve::Overrides {
                        clock: Some(Arc::new(clock.clone())),
                        mail: Some(kaeso_mail::Transport::Memory(mail.clone())),
                        dns: Some(Arc::new(dns.clone())),
                        accounts: accounts.clone(),
                        kpmr: Some(crate::common::kpmr::snapshot()),
                        ..kaeso_server::serve::Overrides::default()
                    },
                )
                .await
                .unwrap();
                App::from_state(state, mail, clock, dns, accounts, true).await
            })
            .await
            .unwrap();
        Isolated {
            runtime: Some(runtime),
            app: Arc::new(app),
        }
    }

    pub(crate) fn spawn<F>(&self, work: F) -> tokio::task::JoinHandle<F::Output>
    where
        F: Future + Send + 'static,
        F::Output: Send + 'static,
    {
        self.runtime.as_ref().unwrap().spawn(work)
    }

    pub(crate) fn crash(&mut self) {
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_background();
        }
        // Its state belonged to the runtime that is gone; nothing of it may run again, not even
        // its destructors.
        std::mem::forget(self.app.clone());
    }
}

impl Drop for Isolated {
    fn drop(&mut self) {
        self.crash();
    }
}

pub(crate) async fn clickhouse_count(env: &Env, sql: &str) -> u64 {
    env.services
        .clickhouse
        .client()
        .query(sql)
        .fetch_one::<u64>()
        .await
        .unwrap()
}

pub(crate) async fn postgres_count(env: &Env, sql: &'static str) -> i64 {
    sqlx::query_scalar::<_, i64>(sql)
        .fetch_one(&env.services.pg)
        .await
        .unwrap()
}

pub(crate) async fn usage_requests(env: &Env) -> i64 {
    postgres_count(
        env,
        "SELECT COALESCE(sum(requests), 0)::bigint FROM usage_daily",
    )
    .await
}

pub(crate) async fn usage_failed_and_cost(env: &Env) -> (i64, i64) {
    (
        postgres_count(
            env,
            "SELECT COALESCE(sum(errors), 0)::bigint FROM usage_daily",
        )
        .await,
        postgres_count(
            env,
            "SELECT COALESCE(sum(cost) * 1000000000, 0)::bigint FROM usage_daily",
        )
        .await,
    )
}

pub(crate) async fn within<T>(bound: Duration, what: &str, work: impl Future<Output = T>) -> T {
    match tokio::time::timeout(bound, work).await {
        Ok(v) => v,
        Err(_) => panic!("{what} did not end within {bound:?}"),
    }
}

pub(crate) async fn settle(env: &Env) {
    settle_app(&env.app).await;
}

pub(crate) async fn settle_app(app: &App) {
    // A step only starts an eval's calls; they run on until their results are written.
    app.state.evals.idle().await;
    app.state.in_flight.settled().await;
    kaeso_server::services::usage::flush(&app.state)
        .await
        .unwrap();
    kaeso_server::services::logs::flush_all(&app.state, Duration::from_secs(10)).await;
}
