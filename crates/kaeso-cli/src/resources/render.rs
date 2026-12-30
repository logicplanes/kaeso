use serde_json::Value;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use unicode_width::UnicodeWidthStr;

use super::spec::{Col, Fmt};
use crate::i18n::tr;
use crate::output::{Cut, Out, ago};

const NONE: &str = "-";
// Decimal places of an amount of money: a request often costs less than a cent.
const SHOWN: usize = 4;

fn moment(value: &Value) -> Option<OffsetDateTime> {
    OffsetDateTime::parse(value.as_str()?, &Rfc3339).ok()
}

fn digits(n: &str) -> String {
    let (sign, n) = n.strip_prefix('-').map_or(("", n), |rest| ("-", rest));
    let (whole, rest) = n
        .split_once('.')
        .map_or((n, ""), |(w, _)| (w, &n[w.len()..]));
    let mut out = String::new();
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    format!("{sign}{out}{rest}")
}

pub fn grouped(n: u64) -> String {
    digits(&n.to_string())
}

pub fn plain(value: &Value) -> String {
    match value {
        Value::Null => NONE.to_owned(),
        Value::String(text) if text.is_empty() => NONE.to_owned(),
        Value::String(text) => text.clone(),
        Value::Bool(true) => tr!("yes", "ja", "是"),
        Value::Bool(false) => tr!("no", "nein", "否"),
        Value::Number(n) => n.to_string(),
        Value::Array(items) if items.is_empty() => NONE.to_owned(),
        Value::Array(items) => items.iter().map(plain).collect::<Vec<_>>().join(", "),
        Value::Object(map) => ["name", "label", "email", "id", "kind"]
            .iter()
            .find_map(|key| map.get(*key).and_then(Value::as_str))
            .map_or_else(|| value.to_string(), str::to_owned),
    }
}

pub fn cell(col: &Col, item: &Value) -> String {
    let value = item.pointer(col.at).unwrap_or(&Value::Null);
    if let Fmt::With(f) = col.fmt {
        let text = f(if col.at.is_empty() { item } else { value });
        return if text.is_empty() {
            NONE.to_owned()
        } else {
            text
        };
    }
    if value.is_null() {
        return NONE.to_owned();
    }
    match col.fmt {
        Fmt::Date => moment(value).map_or_else(
            || plain(value),
            |t| {
                let t = crate::zone::known().map_or(t, |zone| crate::zone::local(t, zone));
                format!("{:04}-{:02}-{:02}", t.year(), u8::from(t.month()), t.day())
            },
        ),
        Fmt::Time => moment(value).map_or_else(
            || plain(value),
            |t| {
                let t = t.to_offset(time::UtcOffset::UTC);
                format!(
                    "{:04}-{:02}-{:02} {:02}:{:02}:{:02}Z",
                    t.year(),
                    u8::from(t.month()),
                    t.day(),
                    t.hour(),
                    t.minute(),
                    t.second()
                )
            },
        ),
        Fmt::Ago => {
            moment(value).map_or_else(|| plain(value), |t| ago(t, OffsetDateTime::now_utc()))
        }
        Fmt::Count => digits(&plain(value)),
        Fmt::Ms => format!("{} ms", digits(&plain(value))),
        Fmt::Text | Fmt::With(_) => plain(value),
    }
}

pub fn table(out: &Out, columns: &[Col], items: &[Value]) -> String {
    let headers: Vec<String> = columns.iter().map(|c| c.head.clone()).collect();
    let rows: Vec<Vec<String>> = items
        .iter()
        .map(|item| columns.iter().map(|col| cell(col, item)).collect())
        .collect();
    let cuts: Vec<Cut> = columns
        .iter()
        .map(|c| match c.at.rsplit('/').next().unwrap_or(c.at) {
            "name" | "display_name" | "description" | "title" => Cut::End,
            "redacted" => Cut::Middle,
            _ => Cut::Never,
        })
        .collect();
    out.table(&headers, &rows, &cuts)
}

pub fn details(out: &Out, fields: &[Col], item: &Value) -> String {
    let width = fields.iter().map(|f| f.head.width()).max().unwrap_or(0);
    fields
        .iter()
        .map(|field| {
            let pad = " ".repeat(width - field.head.width() + 2);
            format!("{}{pad}{}", out.dim(&field.head), cell(field, item))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn counted(value: &Value) -> String {
    if value.is_null() {
        return String::new();
    }
    let text = plain(value);
    let (whole, rest) = text.split_once('.').unwrap_or((&text, ""));
    let rest = rest.trim_end_matches('0');
    if rest.is_empty() {
        digits(whole)
    } else {
        format!("{}.{rest}", digits(whole))
    }
}

pub fn money(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) if text.is_empty() => String::new(),
        other => {
            let text = match other {
                Value::String(text) => text.clone(),
                other => other.to_string(),
            };
            let (sign, text) = text
                .strip_prefix('-')
                .map_or(("", text.as_str()), |t| ("-", t));
            let (whole, rest) = text.split_once('.').unwrap_or((text, ""));
            let rest = rest.trim_end_matches('0');
            let rounded = rest
                .get(..SHOWN)
                .zip(rest.as_bytes().get(SHOWN))
                .and_then(|(kept, next)| {
                    let n = format!("{whole}{kept}").parse::<u128>().ok()?;
                    Some(n + u128::from(*next >= b'5'))
                })
                // An amount below what four places show stays as exact as the instance gave it.
                .filter(|n| *n > 0);
            let (whole, rest) = match rounded {
                Some(n) => {
                    let scale = 10_u128.pow(SHOWN as u32);
                    (
                        (n / scale).to_string(),
                        format!("{:0SHOWN$}", n % scale)
                            .trim_end_matches('0')
                            .to_owned(),
                    )
                }
                None => (whole.to_owned(), rest.to_owned()),
            };
            let places = if rest.len() > 2 {
                SHOWN.max(rest.len())
            } else {
                2
            };
            format!("{sign}{}.{rest:0<places$}", digits(&whole))
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::resources::spec::col;

    #[test]
    fn cells_read_like_a_person_writes_them() {
        let item = json!({
            "name": "Acme", "n": 1234567, "at": "2026-03-04T05:06:07Z",
            "tags": ["a", "b"], "none": null, "on": true, "cost": "1234.5", "tiny": "0.000120",
            "long": "7.573788705", "up": "0.99995", "dust": "0.0000201", "owed": "-12.345678"
        });
        let text = |c: Col| cell(&c, &item);
        assert_eq!(text(col("N".into(), "/name")), "Acme");
        assert_eq!(text(col("N".into(), "/n").count()), "1,234,567");
        assert_eq!(text(col("N".into(), "/at").date()), "2026-03-04");
        assert_eq!(text(col("N".into(), "/at").time()), "2026-03-04 05:06:07Z");
        assert_eq!(text(col("N".into(), "/tags")), "a, b");
        assert_eq!(text(col("N".into(), "/none")), "-");
        assert_eq!(text(col("N".into(), "/missing").count()), "-");
        assert_eq!(text(col("N".into(), "/on")), "yes");
        assert_eq!(text(col("N".into(), "/cost").with(money)), "1,234.50");
        assert_eq!(text(col("N".into(), "/tiny").with(money)), "0.0001");
        assert_eq!(text(col("N".into(), "/long").with(money)), "7.5738");
        assert_eq!(text(col("N".into(), "/up").with(money)), "1.00");
        assert_eq!(text(col("N".into(), "/dust").with(money)), "0.0000201");
        assert_eq!(text(col("N".into(), "/owed").with(money)), "-12.3457");
        assert_eq!(text(col("N".into(), "/none").with(money)), "-");
    }

    #[test]
    fn details_line_up_their_values() {
        let item = json!({"id": "org_1", "name": "Acme"});
        let fields = [col("Name".into(), "/name"), col("Id".into(), "/id")];
        assert_eq!(
            details(&Out::plain(), &fields, &item),
            "Name  Acme\nId    org_1"
        );
    }
}
