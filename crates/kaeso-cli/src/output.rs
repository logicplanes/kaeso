use std::borrow::Cow;
use std::io::{IsTerminal, Write};

use serde_json::{Value, json};
use unicode_width::UnicodeWidthStr;

use crate::error::{Failure, Reason};
use crate::i18n::tr;

#[derive(Clone, Copy, Debug)]
pub struct Out {
    pub json: bool,
    // One JSON object per line on standard output for each thing that happens, the result last.
    pub events: bool,
    color: bool,
    color_err: bool,
    pub interactive: bool,
    // Standard error is a terminal that can draw a line again.
    live: bool,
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

// Whether a person watches standard error, so a call that takes a while can say what it waits
// for; set once at start, never with `--json`.
static WATCHED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static SAID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn watched(on: bool) {
    WATCHED.store(on, std::sync::atomic::Ordering::Relaxed);
}

// The version of what `--events` prints. Additions keep it.
const PROTOCOL: u32 = 1;
static GREETED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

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

// The codes `paint` and a status line use.
const PAINTED: [&str; 6] = [
    "\x1b[0m",
    "\x1b[1m",
    "\x1b[2m",
    "\x1b[32m",
    "\x1b[33m",
    "\x1b[1;31m",
];

// What an instance answers names things other people chose, such as the model an app asked for,
// and a terminal obeys control characters: they move the cursor, retitle the window or fill the
// clipboard. A person sees each of them as `\u{FFFD}`; only line breaks, tabs and kaeso's own
// colors stay.
pub fn visible(text: &str) -> Cow<'_, str> {
    if !text.contains(steers) {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(steers) {
        let (plain, tail) = rest.split_at(at);
        out.push_str(plain);
        let painted = PAINTED
            .iter()
            .find_map(|code| Some((code, tail.strip_prefix(code)?)));
        rest = if let Some((code, after)) = painted {
            out.push_str(code);
            after
        } else {
            let mut chars = tail.chars();
            let ends_a_line = chars.next() == Some('\r') && chars.as_str().starts_with('\n');
            if !ends_a_line {
                out.push('\u{FFFD}');
            }
            chars.as_str()
        };
    }
    out.push_str(rest);
    Cow::Owned(out)
}

// Control characters, and those that make a terminal show the text after them in another order.
fn steers(c: char) -> bool {
    (c.is_control() && !matches!(c, '\n' | '\t'))
        || matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

// JSON escapes the control characters below U+0020 itself, and none of the others.
pub fn json_text(json: &str) -> Cow<'_, str> {
    if !json.contains(|c: char| c != '\n' && steers(c)) {
        return Cow::Borrowed(json);
    }
    Cow::Owned(json.chars().fold(String::new(), |mut out, c| {
        if c != '\n' && steers(c) {
            out.push_str(&format!("\\u{:04x}", u32::from(c)));
        } else {
            out.push(c);
        }
        out
    }))
}

// Standard output for an answer that goes out as it came: byte for byte into a file or another
// program, as `visible` shows it on a terminal.
pub fn raw_stdout() -> Box<dyn Write> {
    let stdout = std::io::stdout();
    if stdout.is_terminal() {
        Box::new(Visible {
            to: stdout,
            held: Vec::new(),
        })
    } else {
        Box::new(stdout)
    }
}

struct Visible<W: Write> {
    to: W,
    // The start of a character, or a line break's CR, whose rest the next write brings.
    held: Vec<u8>,
}

impl<W: Write> Visible<W> {
    fn show(&mut self, whole: usize) -> std::io::Result<()> {
        let text: Vec<u8> = self.held.drain(..whole).collect();
        self.to
            .write_all(visible(&String::from_utf8_lossy(&text)).as_bytes())
    }
}

impl<W: Write> Write for Visible<W> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.held.extend_from_slice(bytes);
        let whole = match std::str::from_utf8(&self.held) {
            Ok(_) => self.held.len(),
            Err(e) if e.error_len().is_none() => e.valid_up_to(),
            Err(_) => self.held.len(),
        };
        let whole = match self.held.get(..whole) {
            Some([.., b'\r']) => whole - 1,
            _ => whole,
        };
        self.show(whole)?;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.show(self.held.len())?;
        self.to.flush()
    }
}

fn paint(on: bool, code: &str, text: &str) -> String {
    if on {
        format!("\x1b[{code}m{text}\x1b[0m")
    } else {
        text.to_owned()
    }
}

impl Out {
    pub fn detect(json: bool, events: bool) -> Out {
        let (stdin, stdout, stderr) = (
            std::io::stdin().is_terminal(),
            std::io::stdout().is_terminal(),
            std::io::stderr().is_terminal(),
        );
        Out {
            json,
            events: json && events,
            color: !json && colors(stdout),
            color_err: !json && colors(stderr),
            interactive: !json && stdin && stderr,
            live: !json && stderr && std::env::var_os("TERM").is_none_or(|v| v != "dumb"),
            width: stdout.then(terminal_width).flatten(),
        }
    }

    #[cfg(test)]
    pub fn plain() -> Out {
        Out {
            json: false,
            events: false,
            color: false,
            color_err: false,
            interactive: false,
            live: false,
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
    // terminal narrower than the table, the columns `cuts` lets give way are shortened with an
    // ellipsis: names at their end, values such as a redacted key in their middle. Every other
    // column, such as ids, model names and dates people copy, stays whole.
    pub fn table(&self, headers: &[String], rows: &[Vec<String>], cuts: &[Cut]) -> String {
        // Measured as shown, on one line.
        let shown = |rows: &[Vec<String>]| -> Vec<Vec<String>> {
            let line = |text: &String| visible(text).replace(['\n', '\t'], " ");
            rows.iter()
                .map(|row| row.iter().map(line).collect())
                .collect()
        };
        let rows = &shown(rows);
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
        let widths = match self.width {
            Some(width) => fit(&natural, cuts, width),
            None => natural,
        };
        let cell = |row: &[String], i: usize| {
            let text = row.get(i).map_or("", String::as_str);
            let width = widths.get(i).copied().unwrap_or(0);
            cut(text, width, cuts.get(i).copied().unwrap_or(Cut::Never))
        };
        let line = |row: &[String], style: &dyn Fn(&str) -> String| {
            let mut out = String::new();
            for (i, width) in widths.iter().enumerate() {
                let text = cell(row, i);
                let last = i + 1 == widths.len();
                let pad = if last {
                    0
                } else {
                    width.saturating_sub(text.width()) + GAP
                };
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
            let _ = writeln!(std::io::stderr(), "{}", visible(text));
        }
    }

    // Whether anybody follows numbers that go up while a command runs.
    pub fn is_followed(&self) -> bool {
        self.events || self.live
    }

    // A line that the next one replaces, for numbers that go up; empty takes it away again.
    pub fn passing(&self, text: &str) {
        if self.live {
            let mut stderr = std::io::stderr();
            let _ = write!(stderr, "\r\x1b[2K{}", visible(text));
            let _ = stderr.flush();
        }
    }

    // What a program reads that watches the command with `--events`.
    pub fn tell(&self, event: &Value) {
        if self.events {
            let mut stdout = std::io::stdout();
            let _ = writeln!(stdout, "{}", json_text(&event.to_string()));
            let _ = stdout.flush();
        }
    }

    // The first line, with the steps this run is expected to take. A command that fails before it
    // knows them has none.
    pub fn greet(&self, steps: &[&str]) {
        if self.events && !GREETED.swap(true, std::sync::atomic::Ordering::Relaxed) {
            self.tell(&json!({
                "event": "hello",
                "protocol": PROTOCOL,
                "version": env!("CARGO_PKG_VERSION"),
                "steps": steps,
            }));
        }
    }

    // Something worth knowing that doesn't end the command.
    pub fn note(&self, reason: Option<Reason>, message: &str, hint: Option<&str>, details: &Value) {
        match hint {
            Some(hint) => self.progress(&format!("{message} {hint}")),
            None => self.progress(message),
        }
        self.tell_note(reason, message, hint, details);
    }

    // For a note that people read in other words, or in more lines than one.
    pub fn tell_note(
        &self,
        reason: Option<Reason>,
        message: &str,
        hint: Option<&str>,
        details: &Value,
    ) {
        self.tell(&json!({
            "event": "note",
            "reason": reason.map(Reason::name),
            "message": message,
            "hint": hint,
            "details": details,
        }));
    }

    pub fn event(&self, event: &Value) {
        if self.json && !self.events {
            let _ = writeln!(std::io::stderr(), "{}", json_text(&event.to_string()));
        }
    }

    pub fn print(&self, reply: &Reply) {
        if self.events {
            self.greet(&[]);
            self.tell(&json!({ "event": "done", "data": reply.data }));
            return;
        }
        if self.json {
            if !(reply.data.is_null() && reply.text.is_empty()) {
                let data = format!("{:#}", reply.data);
                let _ = writeln!(std::io::stdout(), "{}", json_text(&data));
            }
        } else if !reply.text.is_empty() {
            let _ = writeln!(std::io::stdout(), "{}", visible(&reply.text));
        }
    }

    pub fn fail(&self, failure: &Failure) {
        if self.events {
            self.greet(&[]);
            self.tell(&failure.to_event());
            return;
        }
        if self.json {
            let failure = format!("{:#}", failure.to_json());
            let _ = writeln!(std::io::stderr(), "{}", json_text(&failure));
            return;
        }
        let _ = writeln!(
            std::io::stderr(),
            "{}",
            visible(&self.failure_text(failure))
        );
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

// `COLUMNS` first, as clap reads it for help.
fn terminal_width() -> Option<usize> {
    std::env::var("COLUMNS")
        .ok()
        .and_then(|c| c.trim().parse().ok())
        .or_else(|| terminal_size::terminal_size().map(|(w, _)| usize::from(w.0)))
        .filter(|w| *w > 0)
}

const GAP: usize = 2;
const NARROWEST: usize = 8;

// How a column gives way on a narrow terminal: a name loses its end, a value already
// shortened such as a redacted key its middle, so its last characters still tell it apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cut {
    End,
    Middle,
    Never,
}

impl Cut {
    // A table whose only free text is its name, in column `at`.
    pub fn name_at(at: usize, columns: usize) -> Vec<Cut> {
        (0..columns)
            .map(|i| if i == at { Cut::End } else { Cut::Never })
            .collect()
    }
}

// Column widths that fit `width`: the widest name gives way a cell at a time, then the widest
// shortened value, none below `NARROWEST`; a table that still doesn't fit runs over.
fn fit(natural: &[usize], cuts: &[Cut], width: usize) -> Vec<usize> {
    let mut widths = natural.to_vec();
    let total = |w: &[usize]| w.iter().sum::<usize>() + GAP * w.len().saturating_sub(1);
    while total(&widths) > width {
        let widest = |kind: Cut| {
            widths
                .iter()
                .enumerate()
                .filter(|(i, w)| cuts.get(*i) == Some(&kind) && **w > NARROWEST)
                .max_by_key(|(_, w)| **w)
                .map(|(i, _)| i)
        };
        let Some(i) = widest(Cut::End).or_else(|| widest(Cut::Middle)) else {
            break;
        };
        if let Some(w) = widths.get_mut(i) {
            *w -= 1;
        }
    }
    widths
}

// `text` in at most `width` cells. Widths are measured on the text as a whole, since a
// character and the emoji selector after it are less wide together than apart.
fn cut(text: &str, width: usize, how: Cut) -> String {
    if text.width() <= width || how == Cut::Never || width == 0 {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let start = |n: usize| chars.iter().take(n).collect::<String>();
    let end = |n: usize| {
        chars
            .iter()
            .skip(chars.len().saturating_sub(n))
            .collect::<String>()
    };
    let fits = |s: &str| s.width() < width;
    match how {
        Cut::Middle => {
            // The last four characters, as a redacted key shows them, stay.
            let tail = end(4.min(chars.len()));
            let mut head = 0;
            while head < chars.len() && fits(&format!("{}{tail}", start(head + 1))) {
                head += 1;
            }
            format!("{}…{tail}", start(head))
        }
        _ => {
            let mut head = 0;
            while head < chars.len() && fits(&start(head + 1)) {
                head += 1;
            }
            format!("{}…", start(head))
        }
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

    // Retitles the window, fills the clipboard, clears the screen, and hides what follows.
    const STEERING: &str = "gpt\x1b]0;mine\x07\x1b]52;c;cm0=\x07\x1b[2J\u{9b}8m\u{202e}x";

    #[test]
    fn a_person_sees_control_characters_instead_of_the_terminal_obeying_them() {
        assert_eq!(
            visible(STEERING),
            "gpt\u{fffd}]0;mine\u{fffd}\u{fffd}]52;c;cm0=\u{fffd}\u{fffd}[2J\u{fffd}8m\u{fffd}x"
        );
        assert_eq!(visible("a\r\nb\tc\rd"), "a\nb\tc\u{fffd}d");
        for kept in ["", "Größe 平台 👩‍💻\n\tx", "\u{200f}שלום"] {
            assert_eq!(visible(kept), kept);
        }
        let on = |code: &str| paint(true, code, "x");
        for painted in ["1", "2", "32", "1;31"].map(on) {
            assert_eq!(visible(&painted), painted);
        }
        assert_eq!(visible("\x1b[8mx"), "\u{fffd}[8mx");
    }

    #[test]
    fn a_table_row_stays_one_line_whatever_a_name_holds() {
        let rows = [
            vec!["a\nb".to_owned(), "1".to_owned()],
            vec!["\x1b[2Jc".to_owned(), "2".to_owned()],
        ];
        assert_eq!(
            Out::plain().table(&["Name".into(), "N".into()], &rows, &[]),
            "Name   N\na b    1\n\u{fffd}[2Jc  2"
        );
    }

    #[test]
    fn json_holds_the_same_text_with_every_control_character_escaped() {
        let value = serde_json::json!({ "model": STEERING });
        let shown = json_text(&format!("{value:#}")).into_owned();
        assert!(!shown.contains(|c: char| c != '\n' && steers(c)), "{shown}");
        assert_eq!(serde_json::from_str::<Value>(&shown).unwrap(), value);
    }

    #[test]
    fn a_raw_answer_reads_the_same_in_any_pieces() {
        let text = format!("é\r\n{STEERING}\r");
        for size in 1..5 {
            let mut shown = Visible {
                to: Vec::new(),
                held: Vec::new(),
            };
            for piece in text.as_bytes().chunks(size) {
                shown.write_all(piece).unwrap();
            }
            shown.flush().unwrap();
            assert_eq!(String::from_utf8(shown.to).unwrap(), visible(&text));
        }
    }

    #[test]
    fn a_table_lines_up_by_display_width_without_trailing_spaces() {
        let out = Out::plain();
        let table = out.table(
            &["NAME".into(), "ADDRESS".into()],
            &[
                vec!["Acme".into(), "kaeso.example.com".into()],
                vec!["示例公司".into(), "localhost:8080".into()],
            ],
            &[],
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
        let cuts = [Cut::End, Cut::Middle, Cut::Never, Cut::Never];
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
            &cuts,
        );
        for line in table.lines() {
            assert!(line.width() <= 80, "{line:?} is {} wide", line.width());
        }
        assert!(table.contains("key_01mabzyn64ef6b8t8f5pts6dht"));
        assert!(table.contains("A very long key nam…"), "{table}");
        assert!(
            table.contains("sk-kso-YZzkpW…5Qld"),
            "a redacted key gives way last:\n{table}"
        );
        let lines: Vec<&str> = table.lines().collect();
        let at = |l: &str| l.find("sk-kso").map(|b| l[..b].width());
        assert_eq!(
            at(lines[1]),
            at(lines[2]),
            "columns still line up:\n{table}"
        );

        out.width = Some(40);
        let narrow = out.table(
            &["NAME".into(), "KEY".into(), "ID".into()],
            &[vec![
                "Release pipeline".into(),
                "sk-kso-YZzkpW…5Qld".into(),
                "key_01mabzyn64ef6b8t8f5pts6dht".into(),
            ]],
            &[Cut::End, Cut::Middle, Cut::Never],
        );
        assert!(
            narrow.contains("…5Qld"),
            "a cut key keeps its tail:\n{narrow}"
        );

        out.width = None;
        let whole = out.table(&["NAME".into()], &[vec!["x".repeat(200)]], &[Cut::End]);
        assert!(
            whole.contains(&"x".repeat(200)),
            "a pipe gets every value whole"
        );
    }

    #[test]
    fn a_cut_measures_the_whole_text_so_emoji_and_wide_characters_fit() {
        assert_eq!(cut("结账助手", 5, Cut::End), "结账…");
        assert_eq!(cut("abc", 3, Cut::End), "abc");
        assert_eq!(cut("abcdef", 4, Cut::End), "abc…");
        assert_eq!(cut("abcdef", 4, Cut::Never), "abcdef");
        for text in [
            "❤️❤️❤️❤️❤️❤️❤️❤️",
            "⚙️⚙️⚙️ ops team",
            "tab\tseparated\tname",
        ] {
            for width in 1..12 {
                let shown = cut(text, width, Cut::End);
                assert!(
                    shown.width() <= width.max(1),
                    "{text:?} at {width}: {shown:?}"
                );
            }
        }
        let mut out = Out::plain();
        out.width = Some(20);
        let table = out.table(
            &["NAME".into(), "ID".into()],
            &[vec!["❤️❤️❤️❤️❤️❤️❤️❤️ team".into(), "x".into()]],
            &[Cut::End, Cut::Never],
        );
        assert!(table.lines().all(|l| l.width() <= 20), "{table}");
        assert_eq!(cut("sk-kso-YZzkpW…5Qld", 11, Cut::Middle), "sk-kso…5Qld");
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
