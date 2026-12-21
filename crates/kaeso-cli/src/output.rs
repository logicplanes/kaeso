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
    // The terminal's width, for tables; `None` when the output goes to a pipe or a file, which
    // get every value whole.
    width: Option<usize>,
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
            width: stdout.then(terminal_width).flatten(),
        }
    }

    #[cfg(test)]
    pub fn plain() -> Out {
        Out {
            json: false,
            color: false,
            color_err: false,
            interactive: false,
            width: None,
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

    // Columns line up by what a terminal shows: a Chinese character is two cells wide. On a
    // terminal narrower than the table, the widest columns of names and words are cut with an
    // ellipsis; ids are never cut, since they are what people copy.
    pub fn table(&self, headers: &[String], rows: &[Vec<String>]) -> String {
        let cell = |row: &[String], i: usize| row.get(i).map_or("", String::as_str).to_owned();
        let natural: Vec<usize> = (0..headers.len())
            .map(|i| {
                rows.iter()
                    .map(|row| cell(row, i).width())
                    .chain([cell(headers, i).width()])
                    .max()
                    .unwrap_or(0)
            })
            .collect();
        let every = |i: usize, test: fn(&str) -> bool| {
            !rows.is_empty() && rows.iter().all(|row| test(&cell(row, i)))
        };
        let order: Vec<Cut> = (0..headers.len())
            .map(|i| {
                if every(i, is_id) {
                    Cut::Never
                } else if every(i, |t| t.contains('…') || t == "-") {
                    Cut::Last
                } else {
                    Cut::First
                }
            })
            .collect();
        let widths = match self.width {
            Some(width) => fit(&natural, &order, width),
            None => natural,
        };
        let cell = |row: &[String], i: usize| {
            let text = row.get(i).map_or("", String::as_str);
            let width = widths.get(i).copied().unwrap_or(0);
            cut(text, width)
        };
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

fn terminal_width() -> Option<usize> {
    terminal_size::terminal_size()
        .map(|(w, _)| usize::from(w.0))
        .or_else(|| std::env::var("COLUMNS").ok()?.trim().parse().ok())
        .filter(|w| *w > 0)
}

// An id the API gives, such as `key_01mabzyn64ef6b8t8f5pts6dht`: a word, an underscore and its
// Crockford base32 tail.
fn is_id(text: &str) -> bool {
    text == "-"
        || text.split_once('_').is_some_and(|(kind, tail)| {
            !kind.is_empty()
                && kind.chars().all(|c| c.is_ascii_lowercase())
                && tail.len() >= 20
                && tail
                    .chars()
                    .all(|c| c.is_ascii_digit() || c.is_ascii_lowercase())
        })
}

const GAP: usize = 2;
const NARROWEST: usize = 8;

// Which columns give way first: names and words, then values already shortened such as a
// key's redacted form, never ids.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Cut {
    First,
    Last,
    Never,
}

// Column widths that fit `width`: the widest column that may shrink loses a cell at a time,
// none below `NARROWEST`; a table that still doesn't fit runs over, as before.
fn fit(natural: &[usize], order: &[Cut], width: usize) -> Vec<usize> {
    let mut widths = natural.to_vec();
    let total = |w: &[usize]| w.iter().sum::<usize>() + GAP * w.len().saturating_sub(1);
    while total(&widths) > width {
        let widest = |kind: Cut| {
            widths
                .iter()
                .enumerate()
                .filter(|(i, w)| order.get(*i) == Some(&kind) && **w > NARROWEST)
                .max_by_key(|(_, w)| **w)
                .map(|(i, _)| i)
        };
        let Some(i) = widest(Cut::First).or_else(|| widest(Cut::Last)) else {
            break;
        };
        if let Some(w) = widths.get_mut(i) {
            *w -= 1;
        }
    }
    widths
}

// `text` in at most `width` cells, its end replaced by an ellipsis when it is longer.
fn cut(text: &str, width: usize) -> String {
    if text.width() <= width {
        return text.to_owned();
    }
    let mut out = String::new();
    let mut used = 0;
    for c in text.chars() {
        let w = unicode_width::UnicodeWidthChar::width(c).unwrap_or(0);
        if used + w + 1 > width {
            break;
        }
        out.push(c);
        used += w;
    }
    out.push('…');
    out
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
    fn a_table_wider_than_the_terminal_cuts_names_and_never_ids() {
        let mut out = Out::plain();
        out.width = Some(80);
        let table = out.table(
            &["NAME".into(), "KEY".into(), "STATE".into(), "ID".into()],
            &[
                vec![
                    "A very long key name for the release pipeline of the checkout service".into(),
                    "sk-kso-YZzkpW…5Qld".into(),
                    "active".into(),
                    "key_01mabzyn64ef6b8t8f5pts6dht".into(),
                ],
                vec![
                    "结账助手的一个很长的钥匙名称".into(),
                    "sk-kso-xfz2qK…L1kt".into(),
                    "active".into(),
                    "key_01mabzyn7qees9tnyfjxhb2rxr".into(),
                ],
            ],
        );
        for line in table.lines() {
            assert!(line.width() <= 80, "{line:?} is {} wide", line.width());
        }
        assert!(table.contains("key_01mabzyn64ef6b8t8f5pts6dht"));
        assert!(table.contains("A very long key nam…"), "{table}");
        assert!(
            table.contains("sk-kso-YZzkpW…5Qld"),
            "a redacted key gives way last"
        );
        let lines: Vec<&str> = table.lines().collect();
        let at = |l: &str| l.find("sk-kso").map(|b| l[..b].width());
        assert_eq!(
            at(lines[1]),
            at(lines[2]),
            "columns still line up:\n{table}"
        );

        out.width = None;
        let whole = out.table(&["NAME".into()], &[vec!["x".repeat(200)]]);
        assert!(
            whole.contains(&"x".repeat(200)),
            "a pipe gets every value whole"
        );
    }

    #[test]
    fn a_cut_never_splits_a_wide_character() {
        assert_eq!(cut("结账助手", 5), "结账…");
        assert_eq!(cut("abc", 3), "abc");
        assert_eq!(cut("abcdef", 4), "abc…");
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
