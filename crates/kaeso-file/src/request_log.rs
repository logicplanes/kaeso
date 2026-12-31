use std::path::PathBuf;

use crate::problem::Notes;
use crate::reader::Table;
use crate::{LogTarget, RequestLog};

const STDOUT: &str = "stdout";

// The longest an instance may keep metadata unless it allows more.
const MAX_DAYS: i64 = 3650;

pub(crate) fn read(gateway: &mut Table<'_, '_>, notes: &mut Notes) -> Option<RequestLog> {
    let mut table = Table::of(gateway.get("request_log")?, "the request log", notes)?;
    table.refuse(
        "content_logging",
        "The request log of a file never holds what requests and replies say; leave this out.",
        notes,
    );
    let to = table.needed(
        "to",
        "give `stdout` or the path of a file, such as `/var/log/kaeso/requests.jsonl`.",
        notes,
    );
    let days = table.number("metadata_retention_days", 1..=MAX_DAYS, notes);
    let to = to.and_then(|to| match to.value {
        STDOUT => Some(LogTarget::Stdout),
        path if !path.contains(['/', '\\']) => {
            notes.error(&to.at, "`to` takes `stdout` or the path of a file, such as `/var/log/kaeso/requests.jsonl`.");
            None
        }
        path => Some(LogTarget::File(PathBuf::from(path))),
    });
    if days.is_some() && to == Some(LogTarget::Stdout) {
        notes.error(
            &table.place("metadata_retention_days"),
            "Kaeso keeps nothing it writes to `stdout`; leave this out, or log to a file.",
        );
    }
    table.finish(notes);
    Some(RequestLog {
        to: to?,
        metadata_retention_days: days,
    })
}
