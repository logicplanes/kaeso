use serde::de::DeserializeOwned;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};

use super::made::{Made, Maker};
use super::*;
use crate::clickhouse::logs::{ContentRow, LogRow};
use crate::clickhouse::parts::PartRow;
use crate::clickhouse::tool_calls::{ToolCallContentRow, ToolCallRow};

fn described(name: &str, type_name: &str, default_type: &str) -> Described {
    Described {
        name: name.to_owned(),
        r#type: type_name.to_owned(),
        default_type: default_type.to_owned(),
        default_expression: String::new(),
        comment: String::new(),
        codec_expression: String::new(),
        ttl_expression: String::new(),
    }
}

// The body of the one insert sent to `listener`.
async fn inserted(listener: tokio::net::TcpListener) -> Vec<u8> {
    let (socket, _) = listener.accept().await.unwrap();
    let mut socket = BufReader::new(socket);
    let mut line = String::new();
    while line != "\r\n" {
        line.clear();
        socket.read_line(&mut line).await.unwrap();
    }
    let mut body = Vec::new();
    loop {
        line.clear();
        socket.read_line(&mut line).await.unwrap();
        let len = usize::from_str_radix(line.trim(), 16).unwrap();
        let mut chunk = vec![0; len + 2];
        socket.read_exact(&mut chunk).await.unwrap();
        if len == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..len]);
    }
    socket
        .write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 0\r\nconnection: close\r\n\r\n")
        .await
        .unwrap();
    body
}

// What the client crate itself writes for `rows`.
async fn by_the_client<T>(rows: &[T]) -> Vec<u8>
where
    T: clickhouse::RowOwned + clickhouse::RowWrite + Sync,
{
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let client = clickhouse::Client::default()
        .with_url(format!("http://{}", listener.local_addr().unwrap()))
        .with_compression(clickhouse::Compression::None)
        .with_validation(false);
    let body = tokio::spawn(inserted(listener));
    let mut insert = client.insert::<T>("rows").await.unwrap();
    for row in rows {
        insert.write(row).await.unwrap();
    }
    insert.end().await.unwrap();
    body.await.unwrap()
}

async fn same_bytes<T>()
where
    T: clickhouse::RowOwned + clickhouse::RowWrite + Serialize + DeserializeOwned + Sync,
{
    for (made, count) in [(Made::Empty, 1), (Made::Full, 1), (Made::Random, 300)] {
        let mut maker = Maker::new(made);
        let (mut rows, mut ours) = (Vec::new(), Vec::new());
        for _ in 0..count {
            let row: T = maker.row();
            let columns: Vec<Described> = T::COLUMN_NAMES
                .iter()
                .zip(&maker.types)
                .map(|(name, type_name)| described(name, type_name, ""))
                .collect();
            assert_eq!(columns.len(), maker.types.len(), "{}", T::NAME);
            let table = Table::of::<T>("rows", &columns).unwrap();
            table.encode(&row, &mut ours).unwrap();
            rows.push(row);
        }
        assert!(ours == by_the_client(&rows).await, "{} {made:?}", T::NAME);
    }
}

#[tokio::test]
async fn every_row_is_written_in_the_bytes_the_client_writes() {
    same_bytes::<LogRow>().await;
    same_bytes::<ContentRow>().await;
    same_bytes::<PartRow>().await;
    same_bytes::<ToolCallRow>().await;
    same_bytes::<ToolCallContentRow>().await;
}

#[derive(clickhouse::Row, Serialize)]
struct Small {
    count: u32,
    name: &'static str,
    first: Option<u32>,
    tags: Vec<&'static str>,
}

const SMALL: Small = Small {
    count: 7,
    name: "seven",
    first: None,
    tags: Vec::new(),
};

fn small() -> Vec<Described> {
    vec![
        described("tags", "Array(LowCardinality(String))", "DEFAULT"),
        described("first", "Nullable(UInt32)", ""),
        described("count", "SimpleAggregateFunction(max, UInt32)", ""),
        described("name", "LowCardinality(String)", ""),
        described("added_later", "String", "DEFAULT"),
        described("computed", "String", "MATERIALIZED"),
    ]
}

#[test]
fn the_header_names_the_tables_own_types_in_the_order_of_the_row() {
    let table = Table::of::<Small>("t", &small()).unwrap();
    assert_eq!(
        table.insert,
        "INSERT INTO `t`(`count`,`name`,`first`,`tags`) FORMAT RowBinaryWithNamesAndTypes"
    );
    let mut header = vec![4];
    for text in [
        "count",
        "name",
        "first",
        "tags",
        "SimpleAggregateFunction(max, UInt32)",
        "LowCardinality(String)",
        "Nullable(UInt32)",
        "Array(LowCardinality(String))",
    ] {
        header.push(u8::try_from(text.len()).unwrap());
        header.extend_from_slice(text.as_bytes());
    }
    assert_eq!(table.header, header);
    let mut row = Vec::new();
    table.encode(&SMALL, &mut row).unwrap();
    assert_eq!(row, b"\x07\0\0\0\x05seven\x01\0");
}

#[test]
fn a_value_is_never_written_to_a_column_of_another_type() {
    for (column, type_name) in [
        ("count", "UInt64"),
        ("count", "UInt16"),
        ("count", "Int32"),
        ("count", "Nullable(UInt32)"),
        ("count", "String"),
        ("count", "Decimal(9, 2)"),
        ("name", "FixedString(5)"),
        ("name", "UUID"),
        ("name", "Array(String)"),
        ("first", "UInt32"),
        ("tags", "String"),
        ("tags", "Map(String, String)"),
    ] {
        let mut columns = small();
        let at = columns.iter().position(|c| c.name == column).unwrap();
        columns[at].r#type = type_name.to_owned();
        let table = Table::of::<Small>("t", &columns).unwrap();
        let error = table.encode(&SMALL, &mut Vec::new()).unwrap_err();
        assert!(matches!(error, Error::SchemaMismatch(_)), "{error}");
        let said = error.to_string();
        assert!(said.contains(column) && said.contains(type_name), "{said}");
    }
    // What is in a list or behind a null is checked as well.
    let mut columns = small();
    columns[0].r#type = "Array(UInt32)".to_owned();
    columns[1].r#type = "Nullable(String)".to_owned();
    let table = Table::of::<Small>("t", &columns).unwrap();
    let listed = Small {
        tags: vec!["a"],
        ..SMALL
    };
    assert!(table.encode(&listed, &mut Vec::new()).is_err());
    let filled = Small {
        first: Some(1),
        ..SMALL
    };
    assert!(table.encode(&filled, &mut Vec::new()).is_err());
}

#[test]
fn a_table_without_a_column_or_with_one_nothing_fills_is_refused() {
    let refused = |columns: &[Described]| {
        let error = Table::of::<Small>("t", columns).err().unwrap();
        assert!(matches!(error, Error::SchemaMismatch(_)), "{error}");
        error.to_string()
    };
    let mut columns = small();
    columns.remove(0);
    assert!(refused(&columns).contains("has no column tags"));
    let mut columns = small();
    columns[0].default_type = "ALIAS".to_owned();
    assert!(refused(&columns).contains("computes its column tags"));
    let mut columns = small();
    columns[4].default_type = String::new();
    assert!(refused(&columns).contains("added_later"));
}
