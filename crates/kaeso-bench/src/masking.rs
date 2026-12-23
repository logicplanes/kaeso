use bytes::Bytes;
use serde::Serialize;

use crate::baseline;
use crate::harness::{Install, MODEL};
use crate::stats::percentile;
use crate::streams::PATH;
use crate::{Result, fail};

#[derive(Clone, Debug, Serialize)]
pub(crate) struct MaskingResult {
    pub(crate) megabytes: usize,
    pub(crate) seconds: f64,
    pub(crate) megabytes_per_second: f64,
    pub(crate) found: u64,
    pub(crate) planted: u64,
}

const REQUESTS: usize = 3;
const PLANTED: [&str; 4] = [
    "ada@example.com",
    "+4930123456",
    "sk-kso-0123456789abcdef0123456789abcdef",
    "192.0.2.7",
];

#[derive(Serialize)]
struct Body {
    model: &'static str,
    messages: Vec<Message>,
}

#[derive(Serialize)]
struct Message {
    role: &'static str,
    content: String,
}

// A conversation of about `megabytes` MB of agent-like text with a value to mask every few
// hundred bytes, and how many values it holds: four a line.
fn conversation(megabytes: usize) -> (Bytes, u64) {
    let [email, phone, token, ip] = PLANTED;
    let line = format!(
        "The build failed on ci-runner-7 again; mail {email} or call {phone}, \
         and use the token {token} from {ip} today.\n"
    );
    let lines_per_message = 64 * 1024 / line.len();
    let text = line.repeat(lines_per_message);
    let count = (megabytes * 1024 * 1024) / text.len();
    let mut messages: Vec<Message> = (0..count)
        .map(|i| Message {
            role: if i % 2 == 0 { "user" } else { "assistant" },
            content: text.clone(),
        })
        .collect();
    messages.push(Message {
        role: "user",
        content: "Go on. [mock:gen=16]".to_owned(),
    });
    let body = Body {
        model: MODEL,
        messages,
    };
    (
        Bytes::from(serde_json::to_vec(&body).unwrap_or_default()),
        (count * lines_per_message * PLANTED.len()) as u64,
    )
}

// The time the rules take is what a project with them adds to Kaeso's own time for a request,
// over a project without any.
pub(crate) async fn run(install: &Install, megabytes: usize) -> Result<MaskingResult> {
    let (body, planted) = conversation(megabytes);
    let _ = overhead_ms(install, &install.slow_key, &body).await?;
    let _ = overhead_ms(install, &install.masked_key, &body).await?;
    let (mut without, mut with) = (Vec::new(), Vec::new());
    let mut found = u64::MAX;
    for _ in 0..REQUESTS {
        without.push(overhead_ms(install, &install.slow_key, &body).await?);
        with.push(overhead_ms(install, &install.masked_key, &body).await?);
        found = found.min(masked(install)?);
    }
    let median = |mut values: Vec<f64>| {
        values.sort_by(f64::total_cmp);
        percentile(&values, 50.0).unwrap_or(f64::NAN)
    };
    let seconds = (median(with) - median(without)) / 1000.0;
    if seconds.is_nan() || seconds <= 0.0 {
        return Err(fail("the rules took no measurable time"));
    }
    Ok(MaskingResult {
        megabytes,
        seconds,
        megabytes_per_second: megabytes as f64 / seconds,
        found,
        planted,
    })
}

async fn overhead_ms(install: &Install, key: &str, body: &Bytes) -> Result<f64> {
    install.mock.clear();
    let (status, timing, answer) =
        baseline::call(install.gateway.addr, (key, PATH, body), &mut None).await?;
    if status != 200 {
        let shown: String = String::from_utf8_lossy(&answer).chars().take(300).collect();
        return Err(fail(&format!("status {status}: {shown}")));
    }
    timing
        .kaeso_ms
        .ok_or_else(|| fail("the answer names no time of Kaeso's own"))
}

// How many values the provider got as placeholders; none may have reached it as it was.
fn masked(install: &Install) -> Result<u64> {
    let sent = install
        .mock
        .last()
        .ok_or_else(|| fail("nothing reached the provider"))?;
    let sent = String::from_utf8_lossy(&sent.body);
    if PLANTED.iter().any(|value| sent.contains(value)) {
        return Ok(0);
    }
    Ok(sent.matches("_1]").count() as u64)
}
