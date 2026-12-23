use std::collections::{HashSet, VecDeque};
use std::io::Write;
use std::time::Duration;

use futures::StreamExt;
use reqwest::Method;
use serde_json::Value;

use super::render;
use crate::api::{Api, unreachable};
use crate::error::{Code, Failure, Outcome};
use crate::i18n::tr;
use crate::output::{Out, json_text, raw_stdout, visible};

// A stream or an export has no end the client can plan for; the instance closes it.
const OPEN: Duration = Duration::from_secs(24 * 60 * 60);
const AGAIN: Duration = Duration::from_secs(1);

pub async fn download(
    api: &Api,
    path: &str,
    query: &[(&str, String)],
    to: Option<&str>,
) -> Outcome<u64> {
    let reply = api.open(Method::GET, path, query, None, Some(OPEN)).await?;
    let mut sink: Box<dyn Write> = match to {
        Some(file) => {
            let path = std::path::Path::new(file);
            Box::new(std::fs::File::create(path).map_err(|e| Failure::file(path, &e))?)
        }
        None => raw_stdout(),
    };
    let mut bytes = 0_u64;
    let mut body = reply.bytes_stream();
    while let Some(chunk) = body.next().await {
        let chunk = chunk.map_err(|e| unreachable(&api.instance().url, &e))?;
        sink.write_all(&chunk)
            .map_err(|e| Failure::failed(e.to_string()))?;
        bytes += chunk.len() as u64;
    }
    sink.flush().map_err(|e| Failure::failed(e.to_string()))?;
    Ok(bytes)
}

// One server-sent event's `data` lines, joined; comments and other fields carry nothing here.
fn data(block: &str) -> Option<String> {
    let lines: Vec<&str> = block
        .lines()
        .filter_map(|line| line.strip_prefix("data:"))
        .map(|line| line.strip_prefix(' ').unwrap_or(line))
        .collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

// The live-requests feed names at most 100 requests per event, far below this; Kaeso's own reader of
// streamed events stops at the same size (`kaeso_codecs::sse::DEFAULT_MAX_FRAME_BYTES`).
const MAX_EVENT: usize = 16 * 1024 * 1024;

#[derive(Debug, PartialEq, Eq)]
struct TooLarge;

#[derive(Default)]
struct Events {
    pending: Vec<u8>,
    searched: usize,
    after_cr: bool,
    #[cfg(test)]
    examined: usize,
    #[cfg(test)]
    moved: usize,
}

impl Events {
    fn push(&mut self, chunk: &[u8]) -> Result<Vec<String>, TooLarge> {
        self.append(chunk);
        let mut blocks = Vec::new();
        let mut start = 0;
        while let Some(end) = self.blank_line() {
            let block = self.pending.get(start..end).unwrap_or_default();
            blocks.push(String::from_utf8_lossy(block).into_owned());
            start = end + 2;
            self.searched = start;
        }
        #[cfg(test)]
        {
            self.moved += self.pending.len() - start;
        }
        self.pending.drain(..start);
        self.searched = self.pending.len().saturating_sub(1);
        if self.pending.len() > MAX_EVENT {
            return Err(TooLarge);
        }
        Ok(blocks)
    }

    // Server-sent events end a line with CRLF, LF or CR alone, and a CRLF may span two chunks.
    fn append(&mut self, chunk: &[u8]) {
        if chunk.is_empty() {
            return;
        }
        let mut rest = chunk;
        if std::mem::take(&mut self.after_cr)
            && let Some((b'\n', tail)) = rest.split_first()
        {
            rest = tail;
        }
        while let Some(cr) = memchr::memchr(b'\r', rest) {
            let (line, tail) = rest.split_at(cr);
            self.pending.extend_from_slice(line);
            self.pending.push(b'\n');
            rest = tail.get(1..).unwrap_or_default();
            match rest.split_first() {
                Some((b'\n', tail)) => rest = tail,
                Some(_) => {}
                None => self.after_cr = true,
            }
        }
        self.pending.extend_from_slice(rest);
    }

    fn blank_line(&mut self) -> Option<usize> {
        let tail = self.pending.get(self.searched..)?;
        let found = memchr::memmem::find(tail, b"\n\n");
        #[cfg(test)]
        {
            self.examined += found.map_or(tail.len(), |at| at + 2);
        }
        found.map(|at| self.searched + at)
    }
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

const ENDS_KEPT: usize = 1000;

#[derive(Default)]
pub struct Told {
    running: HashSet<String>,
    ended: VecDeque<String>,
}

impl Told {
    // The lines a person reads for one event: a request once when it starts and once when it
    // ends. A snapshot after a reconnect names requests already told. One that ran between two
    // events is only told as ended, with its status; one that left the list has none.
    pub fn lines(&mut self, event: &Value) -> Vec<String> {
        let list = |key: &str| {
            event
                .get(key)
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
        };
        let mut lines = Vec::new();
        let mut started = list("running");
        started.reverse();
        for request in started {
            let id = text(&request, "id");
            if !self.running.insert(id.to_owned()) {
                continue;
            }
            let model = match text(&request, "model") {
                "" => text(&request, "requested_model"),
                model => model,
            };
            let state = tr!("started", "gestartet", "已开始");
            lines.push(format!(
                "{id}  {state}  {}  {model}  {}",
                text(&request, "endpoint"),
                text(&request, "provider")
            ));
        }
        for request in list("ended") {
            let id = text(&request, "id");
            self.running.remove(id);
            let Some(status) = request.get("status").and_then(Value::as_u64) else {
                continue;
            };
            // Another gateway, reached after a reconnect, tells its last ends again.
            if self.ended.iter().any(|told| told == id) {
                continue;
            }
            if self.ended.len() == ENDS_KEPT {
                self.ended.pop_front();
            }
            self.ended.push_back(id.to_owned());
            let state = tr!("ended", "beendet", "已结束");
            let took = request
                .get("duration_ms")
                .filter(|v| !v.is_null())
                .map(|ms| format!("  {} ms", render::plain(ms)))
                .unwrap_or_default();
            lines.push(format!("{id}  {state}  {status}{took}"));
        }
        lines
    }
}

fn emit(out: &Out, told: &mut Told, block: &str) {
    let Some(event) = data(block).and_then(|d| serde_json::from_str::<Value>(&d).ok()) else {
        return;
    };
    let mut stdout = std::io::stdout();
    if out.json {
        let _ = writeln!(stdout, "{}", json_text(&event.to_string()));
    } else {
        for line in told.lines(&event) {
            let _ = writeln!(stdout, "{}", visible(&line));
        }
    }
    let _ = stdout.flush();
}

fn too_large(api: &Api) -> Failure {
    let host = api.instance().host();
    let limit = MAX_EVENT >> 20;
    Failure::new(
        Code::InstanceError,
        tr!(
            "{host} sent an event larger than {limit} MiB; kaeso stopped reading it.",
            "{host} hat ein Ereignis über {limit} MiB gesendet; kaeso liest es nicht weiter.",
            "{host} 发送的事件超过 {limit} MiB；kaeso 已停止读取。"
        ),
    )
    .hint(tr!(
        "Check that this address is a Kaeso instance, or tell its operator.",
        "Prüfen Sie, ob diese Adresse eine Kaeso-Instanz ist, oder wenden Sie sich an ihren Betreiber.",
        "请确认此地址是否为 Kaeso 实例，或联系其运维人员。"
    ))
}

// Runs until the person stops it. The instance ends each stream after a while and names the
// wait before the next one (`retry: 1000`); a refusal ends the command.
pub async fn follow(out: &Out, api: &Api, path: &str, query: &[(&str, String)]) -> Outcome<()> {
    out.progress(&tr!(
        "Following the requests that run now; Ctrl+C stops.",
        "Folge den Anfragen, die jetzt laufen; Strg+C beendet.",
        "正在跟踪当前运行的请求；按 Ctrl+C 停止。"
    ));
    let mut told = Told::default();
    loop {
        let reply = api.open(Method::GET, path, query, None, Some(OPEN)).await?;
        let mut body = reply.bytes_stream();
        let mut events = Events::default();
        while let Some(Ok(chunk)) = body.next().await {
            let blocks = events.push(&chunk).map_err(|TooLarge| too_large(api))?;
            for block in blocks {
                emit(out, &mut told, &block);
            }
        }
        tokio::time::sleep(AGAIN).await;
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn an_event_block_gives_its_data() {
        assert_eq!(
            data("event: update\ndata: {\"a\":1}").as_deref(),
            Some("{\"a\":1}")
        );
        assert_eq!(data("retry: 1000"), None);
        assert_eq!(data(": keep-alive"), None);
    }

    fn events(chunks: &[&[u8]]) -> Vec<String> {
        let mut events = Events::default();
        chunks
            .iter()
            .flat_map(|c| events.push(c).unwrap())
            .collect()
    }

    #[test]
    fn events_end_at_a_blank_line_whatever_ends_its_lines() {
        assert_eq!(
            events(&[b"data: 1\n\ndata: 2\r\n\r\ndata: 3\r\rdata: 4\n"]),
            ["data: 1", "data: 2", "data: 3"]
        );
        assert_eq!(
            events(&[b"data: 1\r", b"\n\r", b"\ndata: 2\n", b"\n"]),
            ["data: 1", "data: 2"]
        );
        assert_eq!(events(&[b"data: 1\r", b"\r"]), ["data: 1"]);
        assert_eq!(events(&[b"data: 1\r", b"", b"\n", b"\n"]), ["data: 1"]);
    }

    #[test]
    fn a_character_split_between_chunks_stays_whole() {
        let text = "data: {\"model\":\"模型\"}\n\n".as_bytes();
        let (a, b) = text.split_at(17);
        assert_eq!(events(&[a, b]), ["data: {\"model\":\"模型\"}"]);
    }

    #[test]
    fn each_byte_is_searched_once_and_only_the_unfinished_event_is_kept() {
        let mut events = Events::default();
        let piece = [b'x'; 1024];
        events.push(b"data: ").unwrap();
        for _ in 0..1024 {
            assert!(events.push(&piece).unwrap().is_empty());
        }
        let done = events.push(b"\n\ndata: next").unwrap();
        assert_eq!(done.len(), 1);
        assert_eq!(done[0].len(), 6 + 1024 * 1024);
        let sent = 6 + 1024 * 1024 + 12;
        assert!(events.examined < 2 * sent, "{}", events.examined);
        assert_eq!(events.pending, b"data: next");
    }

    #[test]
    fn many_events_in_one_chunk_are_searched_and_moved_once() {
        let mut events = Events::default();
        let chunk = "data: {}\n\n".repeat(100_000) + "data: next";
        let done = events.push(chunk.as_bytes()).unwrap();
        assert_eq!(done.len(), 100_000);
        assert!(events.examined <= chunk.len(), "{}", events.examined);
        assert_eq!(events.moved, "data: next".len());
        assert_eq!(events.pending, b"data: next");
    }

    #[test]
    fn an_unfinished_event_over_the_gateways_limit_is_refused() {
        let mut events = Events::default();
        let piece = vec![b'x'; 1 << 20];
        events.push(b"data: ").unwrap();
        for _ in 0..15 {
            events.push(&piece).unwrap();
        }
        assert_eq!(events.push(&piece[..(1 << 20) - 6]), Ok(Vec::new()));
        assert_eq!(events.pending.len(), MAX_EVENT);
        assert_eq!(events.push(b"x"), Err(TooLarge));
    }

    #[test]
    fn a_request_is_told_once_when_it_starts_and_once_when_it_ends() {
        let mut told = Told::default();
        let snapshot = json!({"kind": "snapshot", "running": [
            {"id": "req_2", "endpoint": "chat", "model": "", "requested_model": "fast", "provider": ""},
            {"id": "req_1", "endpoint": "responses", "model": "gpt-5", "provider": "openai"}
        ], "progress": [], "ended": [], "total": 2});
        assert_eq!(
            told.lines(&snapshot),
            [
                "req_1  started  responses  gpt-5  openai",
                "req_2  started  chat  fast  "
            ]
        );
        assert!(told.lines(&snapshot).is_empty());
        let update = json!({"kind": "update", "running": [], "progress": [], "ended": [
            {"id": "req_1", "status": 200, "duration_ms": 1200},
            {"id": "req_2", "status": null, "duration_ms": null},
            {"id": "req_9", "status": 200, "duration_ms": 5}
        ], "total": 0});
        assert_eq!(
            told.lines(&update),
            ["req_1  ended  200  1200 ms", "req_9  ended  200  5 ms"],
            "req_9 ran between two events, so its end is all there is to tell"
        );
        assert!(told.lines(&update).is_empty(), "an end is told once");
    }
}
