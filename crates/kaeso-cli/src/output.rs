use std::io::{IsTerminal, Write};

use serde_json::Value;
use unicode_width::UnicodeWidthStr;

use crate::error::Failure;
use crate::i18n::tr;

#[derive(Clone, Copy, Debug)]
pub struct Out {
    pub json: bool,
    color: bool,
    color_err: bool,
    pub interactive: bool,
}

pub struct Reply {
    pub data: Value,
    pub text: String,
}

impl Reply {
    // For a command whose output already went to the terminal as it ran.
    pub fn nothing() -> Reply {
        Reply {
            data: Value::Null,
            text: String::new(),
        }
    }
}

// Whether a person watches standard error, so a call that takes a while can say what it waits
// for; set once at start, never with `--json`.
static WATCHED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static SAID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn watched(on: bool) {
    WATCHED.store(on, std::sync::atomic::Ordering::Relaxed);
}

// Once per command, however many calls it makes.
pub fn still_waiting(host: &str) {
    use std::sync::atomic::Ordering;
    if WATCHED.load(Ordering::Relaxed) && !SAID.swap(true, Ordering::Relaxed) {
        let _ = writeln!(
            std::io::stderr(),
            "{}",
            tr!(
                "Waiting for {host}…",
                "Warte auf {host}…",
                "正在等待 {host}…"
            )
        );
    }
}

// no-color.org: any non-empty NO_COLOR turns colors off; a pipe or a file never gets them.
pub fn colors(terminal: bool) -> bool {
    terminal
        && std::env::var_os("NO_COLOR").is_none_or(|v| v.is_empty())
        && std::env::var_os("TERM").is_none_or(|v| v != "dumb")
}

fn paint(on: bool, code: &str, text: &str) -> String {
    if on {
        format!("\x1b[{code}m{text}\x1b[0m")
    } else {
        text.to_owned()
    }
}

impl Out {
    pub fn detect(json: bool) -> Out {
        let (stdin, stdout, stderr) = (
            std::io::stdin().is_terminal(),
            std::io::stdout().is_terminal(),
            std::io::stderr().is_terminal(),
        );
        Out {
            json,
            color: !json && colors(stdout),
            color_err: !json && colors(stderr),
            interactive: !json && stdin && stderr,
        }
    }

    #[cfg(test)]
    pub fn plain() -> Out {
        Out {
            json: false,
            color: false,
            color_err: false,
            interactive: false,
        }
    }

    pub fn bold(&self, text: &str) -> String {
        paint(self.color, "1", text)
    }

    pub fn dim(&self, text: &str) -> String {
        paint(self.color, "2", text)
    }

    pub fn good(&self, text: &str) -> String {
        paint(self.color, "32", text)
    }

    pub fn done(&self, text: &str) -> String {
        format!("{} {text}", self.good("✓"))
    }

    // Columns line up by what a terminal shows: a Chinese character is two cells wide.
    pub fn table(&self, headers: &[String], rows: &[Vec<String>]) -> String {
        let cell = |row: &[String], i: usize| row.get(i).map_or("", String::as_str).to_owned();
        let widths: Vec<usize> = (0..headers.len())
            .map(|i| {
                rows.iter()
                    .map(|row| cell(row, i).width())
                    .chain([cell(headers, i).width()])
                    .max()
                    .unwrap_or(0)
            })
            .collect();
        let line = |row: &[String], style: &dyn Fn(&str) -> String| {
            let mut out = String::new();
            for (i, width) in widths.iter().enumerate() {
                let text = cell(row, i);
                let last = i + 1 == widths.len();
                let pad = if last { 0 } else { width - text.width() + 2 };
                out.push_str(&style(&text));
                out.push_str(&" ".repeat(pad));
            }
            out.trim_end().to_owned()
        };
        let mut lines = vec![line(headers, &|t| self.dim(t))];
        lines.extend(rows.iter().map(|row| line(row, &str::to_owned)));
        lines.join("\n")
    }

    // What a person follows while a command runs; never on standard output, which carries
    // only the result.
    pub fn progress(&self, text: &str) {
        if !self.json {
            let _ = writeln!(std::io::stderr(), "{text}");
        }
    }

    pub fn event(&self, event: &Value) {
        if self.json {
            let _ = writeln!(std::io::stderr(), "{event}");
        }
    }

    pub fn print(&self, reply: &Reply) {
        if self.json {
            if !(reply.data.is_null() && reply.text.is_empty()) {
                let _ = writeln!(std::io::stdout(), "{:#}", reply.data);
            }
        } else if !reply.text.is_empty() {
            let _ = writeln!(std::io::stdout(), "{}", reply.text);
        }
    }

    pub fn fail(&self, failure: &Failure) {
        if self.json {
            let _ = writeln!(std::io::stderr(), "{:#}", failure.to_json());
            return;
        }
        let _ = writeln!(std::io::stderr(), "{}", self.failure_text(failure));
    }

    pub fn failure_text(&self, failure: &Failure) -> String {
        let label = tr!("Error: ", "Fehler: ", "错误：");
        let mut text = format!(
            "{}{}",
            paint(self.color_err, "1;31", &label),
            failure.message
        );
        if let Some(hint) = &failure.hint {
            text.push('\n');
            text.push_str(hint);
        }
        if let Some(id) = &failure.request_id {
            text.push('\n');
            text.push_str(&paint(
                self.color_err,
                "2",
                &tr!("Request id: {id}", "Anfrage-ID: {id}", "请求 ID：{id}"),
            ));
        }
        text
    }
}

pub fn ago(then: time::OffsetDateTime, now: time::OffsetDateTime) -> String {
    let seconds = (now - then).whole_seconds().max(0);
    let (minutes, hours, days) = (seconds / 60, seconds / 3600, seconds / 86400);
    if minutes < 1 {
        tr!("just now", "gerade eben", "刚刚")
    } else if hours < 1 {
        tr!(
            "{minutes} min ago",
            "vor {minutes} Min.",
            "{minutes} 分钟前"
        )
    } else if days < 1 {
        tr!("{hours} h ago", "vor {hours} Std.", "{hours} 小时前")
    } else if days < 60 {
        tr!("{days} d ago", "vor {days} T.", "{days} 天前")
    } else {
        then.date().to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_table_lines_up_by_display_width_without_trailing_spaces() {
        let out = Out::plain();
        let table = out.table(
            &["NAME".into(), "ADDRESS".into()],
            &[
                vec!["Acme".into(), "kaeso.example.com".into()],
                vec!["示例公司".into(), "localhost:8080".into()],
            ],
        );
        assert_eq!(
            table,
            "NAME      ADDRESS\nAcme      kaeso.example.com\n示例公司  localhost:8080"
        );
    }

    #[test]
    fn a_failure_reads_as_message_then_what_to_do_then_the_request() {
        let mut failure = Failure::failed("It broke.").hint("Try again.");
        failure.request_id = Some("req_1".into());
        assert_eq!(
            Out::plain().failure_text(&failure),
            "Error: It broke.\nTry again.\nRequest id: req_1"
        );
    }

    #[test]
    fn times_are_told_from_now() {
        let now = time::macros::datetime!(2026-12-07 12:00:00 UTC);
        let back = |s: i64| ago(now - time::Duration::seconds(s), now);
        assert_eq!(back(5), "just now");
        assert_eq!(back(125), "2 min ago");
        assert_eq!(back(7300), "2 h ago");
        assert_eq!(back(3 * 86400), "3 d ago");
        assert_eq!(back(90 * 86400), "2026-09-08");
    }
}
