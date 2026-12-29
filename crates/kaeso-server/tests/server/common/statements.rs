use std::sync::{Arc, Mutex};

use sqlx::PgPool;

/// The statements about some tables that sqlx sends from this thread, which is where a test's
/// requests run. Whatever else it sends, such as a session's look-up or a cache's refresh in the
/// background, comes and goes between two requests that ask the same.
#[derive(Clone)]
pub struct Statements {
    about: &'static [&'static str],
    sent: Arc<Mutex<Vec<String>>>,
}

impl Statements {
    pub fn about(tables: &'static [&'static str]) -> Statements {
        Statements {
            about: tables,
            sent: Arc::default(),
        }
    }

    /// What was sent since the last time, also beside the requests. A statement is noted once its
    /// answer is read, so another connection can see what it wrote before it is counted here:
    /// whoever has every connection of the pool once knows that none is still on its way.
    pub async fn taken(&self, pg: &PgPool) -> Vec<String> {
        // What was only just spawned gets in line for a connection first.
        tokio::task::yield_now().await;
        let all = (0..pg.options().get_max_connections()).map(|_| pg.acquire());
        drop(futures::future::try_join_all(all).await.unwrap());
        std::mem::take(&mut *self.sent.lock().unwrap())
    }
}

/// What asking the same again comes to, once it is the same twice in a row: a cached row that comes
/// due is read again beside one request, and only the clock says beside which.
pub async fn twice_alike<T: PartialEq + std::fmt::Debug>(ask: impl AsyncFn() -> T) -> T {
    let mut last = ask().await;
    for _ in 0..4 {
        let next = ask().await;
        if next == last {
            return next;
        }
        last = next;
    }
    panic!("never the same twice, at last {last:#?}");
}

impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for Statements {
    fn on_event(&self, event: &tracing::Event<'_>, _: tracing_subscriber::layer::Context<'_, S>) {
        // sqlx puts a statement's first words in one field and, when there is more, all of it in
        // another.
        #[derive(Default)]
        struct Text(String);
        impl tracing::field::Visit for Text {
            fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
                if matches!(field.name(), "summary" | "db.statement") && value.len() > self.0.len()
                {
                    self.0 = value.trim().to_owned();
                }
            }
            fn record_debug(&mut self, _: &tracing::field::Field, _: &dyn std::fmt::Debug) {}
        }
        if event.metadata().target() != "sqlx::query" {
            return;
        }
        let mut text = Text::default();
        event.record(&mut text);
        if self.about.iter().any(|table| text.0.contains(table)) {
            self.sent.lock().unwrap().push(text.0);
        }
    }
}
