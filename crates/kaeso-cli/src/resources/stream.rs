use std::collections::HashSet;
use std::io::Write;
use std::time::Duration;

use futures::StreamExt;
use reqwest::Method;
use serde_json::Value;

use super::render;
use crate::api::{Api, unreachable};
use crate::error::{Failure, Outcome};
use crate::i18n::tr;
use crate::output::Out;

// A stream or an export has no end the client can plan for; the instance closes it.
const OPEN: Duration = Duration::from_secs(24 * 60 * 60);
const AGAIN: Duration = Duration::from_secs(1);

pub async fn download(
    api: &Api,
    path: &str,
    query: &[(&str, String)],
    to: Option<&str>,
) -> Outcome<u64> {
    let reply = api
        .open(Method::GET, path, query, None, Some(OPEN))
        .await?;
    let mut sink: Box<dyn Write> = match to {
        Some(file) => {
            let path = std::path::Path::new(file);
            Box::new(std::fs::File::create(path).map_err(|e| Failure::file(path, &e))?)
        }
        None => Box::new(std::io::stdout()),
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

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

pub struct Told {
    running: HashSet<String>,
}

impl Told {
    pub fn new() -> Told {
        Told {
            running: HashSet::new(),
        }
    }

    // The lines a person reads for one event: a request once when it starts and once when it
    // ends. A snapshot after a reconnect names requests already told.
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
            if !self.running.remove(id) {
                continue;
            }
            let Some(status) = request.get("status").and_then(Value::as_u64) else {
                continue;
            };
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
        let _ = writeln!(stdout, "{event}");
    } else {
        for line in told.lines(&event) {
            let _ = writeln!(stdout, "{line}");
        }
    }
    let _ = stdout.flush();
}

// Runs until the person stops it. The instance ends each stream after a while and names the
// wait before the next one (`retry: 1000`); a refusal ends the command.
pub async fn follow(out: &Out, api: &Api, path: &str, query: &[(&str, String)]) -> Outcome<()> {
    out.progress(&tr!(
        "Following the requests that run now; Ctrl+C stops.",
        "Folge den Anfragen, die jetzt laufen; Strg+C beendet.",
        "正在跟踪当前运行的请求；按 Ctrl+C 停止。"
    ));
    let mut told = Told::new();
    loop {
        let reply = api
            .open(Method::GET, path, query, None, Some(OPEN))
            .await?;
        let mut body = reply.bytes_stream();
        let mut pending = String::new();
        while let Some(Ok(chunk)) = body.next().await {
            pending.push_str(&String::from_utf8_lossy(&chunk).replace("\r\n", "\n"));
            while let Some((block, rest)) = pending.split_once("\n\n") {
                emit(out, &mut told, block);
                pending = rest.to_owned();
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

    #[test]
    fn a_request_is_told_once_when_it_starts_and_once_when_it_ends() {
        let mut told = Told::new();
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
        assert_eq!(told.lines(&update), ["req_1  ended  200  1200 ms"]);
    }
}
