use std::sync::{Arc, Mutex};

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

    pub fn taken(&self) -> Vec<String> {
        std::mem::take(&mut *self.sent.lock().unwrap())
    }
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
