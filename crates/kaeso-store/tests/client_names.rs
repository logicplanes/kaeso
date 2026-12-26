//! ClickHouse and Rust name the client of a request from one table, and must agree on every
//! user agent: the log's filter asks the one, and the entry shows the other.

use clickhouse::Row;
use kaeso_store::clickhouse::clients::{CLIENT_SQL, client_of};
use kaeso_testkit::services::TestServices;
use serde::Deserialize;

const CORPUS: &str = include_str!("../src/clickhouse/clients_corpus.tsv");

#[derive(Row, Deserialize)]
struct Named {
    user_agent: String,
    source: String,
    client: String,
}

#[tokio::test]
async fn clickhouse_names_every_client_as_rust_does() {
    let mut agents: Vec<String> = CORPUS
        .lines()
        .skip(1)
        .filter_map(|l| l.split('\t').next())
        .flat_map(|ua| {
            [
                ua.to_owned(),
                ua.to_uppercase(),
                format!(" {ua}"),
                format!("{ua} Studio/1.0"),
                format!("Studio/1.0 {ua}"),
                format!("Studio/1.0 ({ua})"),
                ua.replace('/', " "),
            ]
        })
        .collect();
    agents.extend(
        [
            "",
            " ",
            "/",
            "((()",
            "line\nbreak curl/8",
            "OpenCode/1.0\n",
            "Größe/1.0 Zed/2",
            "'); --",
            "K\u{212a}url/1",
        ]
        .map(str::to_owned),
    );
    let services = TestServices::start().await;
    let rows = services
        .clickhouse
        .client()
        .query(&format!(
            "SELECT user_agent, source, {} AS client FROM \
             (SELECT arrayJoin(?) AS user_agent, arrayJoin(['api', 'eval', 'route']) AS source)",
            CLIENT_SQL.as_str()
        ))
        .bind(&agents)
        .fetch_all::<Named>()
        .await
        .unwrap();
    assert_eq!(rows.len(), agents.len() * 3);
    let differ: Vec<String> = rows
        .iter()
        .filter(|r| r.client != client_of(&r.user_agent, &r.source))
        .map(|r| {
            format!(
                "{:?} from {}: ClickHouse says {:?}, Rust {:?}",
                r.user_agent,
                r.source,
                r.client,
                client_of(&r.user_agent, &r.source)
            )
        })
        .collect();
    assert!(differ.is_empty(), "{}", differ.join("\n"));
}
