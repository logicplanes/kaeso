#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use kaeso_store::StoreError;
use kaeso_store::clickhouse::ClickHouse;
use kaeso_store::clickhouse::parts::{self, PartRow};
use kaeso_testkit::services::TestServices;
use secrecy::{ExposeSecret, SecretString};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const PASSWORD: &str = "correct-horse";

struct Said {
    status: &'static str,
    headers: &'static str,
    body: String,
}

fn said(status: &'static str, headers: &'static str, body: &str) -> Said {
    Said {
        status,
        headers,
        body: body.to_owned(),
    }
}

/// Something at ClickHouse's address that answers each request, counted from 0, as `answer` says.
async fn answering(answer: impl Fn(usize, &str) -> Said + Send + Sync + 'static) -> ClickHouse {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        let mut n = 0;
        loop {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = vec![0; 16 * 1024];
            let read = socket.read(&mut request).await.unwrap();
            request.truncate(read);
            let Said {
                status,
                headers,
                body,
            } = answer(n, &String::from_utf8_lossy(&request));
            let answer = format!(
                "HTTP/1.1 {status}\r\n{headers}content-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = socket.write_all(answer.as_bytes()).await;
            n += 1;
        }
    });
    let url = format!("http://kaeso:{PASSWORD}@127.0.0.1:{port}");
    ClickHouse::new(&SecretString::from(url), "kaeso").unwrap()
}

async fn proxy(status: &'static str, headers: &'static str, body: &'static str) -> ClickHouse {
    answering(move |_, _| said(status, headers, body)).await
}

#[tokio::test]
async fn a_proxy_that_answers_for_clickhouse_is_named_with_what_it_said() {
    let s = TestServices::start().await;
    let mesh = proxy(
        "403 Forbidden",
        "server: istio-envoy\r\ncontent-type: text/plain\r\n",
        "RBAC: access denied",
    )
    .await;
    let err = mesh.migrate(&s.pg).await.unwrap_err();
    assert_eq!(
        err.to_string(),
        "ClickHouse: something between Kaeso and ClickHouse answered in its place: 403 Forbidden \
         from the server `istio-envoy`, \"RBAC: access denied\". Check that KAESO_CLICKHOUSE_URL is \
         the address of ClickHouse's HTTP interface, and that every proxy and service mesh policy \
         on the way lets Kaeso through: \
         https://docs.kaeso.app/self-hosting/troubleshooting#something-else-answers-for-clickhouse"
    );
    assert!(!err.is_unavailable(), "a refusal stays one");
    let ping = mesh.ping().await.unwrap_err();
    assert_eq!(ping.to_string(), err.to_string());
    s.cleanup().await;
}

#[tokio::test]
async fn a_page_in_clickhouses_place_is_named_without_its_markup() {
    let s = TestServices::start().await;
    let page = proxy(
        "200 OK",
        "Server: nginx\r\n",
        "<!doctype html>\n<title>Sign in</title>",
    )
    .await;
    let err = page.migrate(&s.pg).await.unwrap_err().to_string();
    assert!(
        err.contains("in its place: 200 OK from the server `nginx`. Check"),
        "{err}"
    );
    let moved = proxy("302 Found", "location: https://example.com/sign-in\r\n", "").await;
    let err = moved.migrate(&s.pg).await.unwrap_err().to_string();
    assert!(err.contains("in its place: 302 Found. Check"), "{err}");
    s.cleanup().await;
}

#[tokio::test]
async fn a_proxy_that_shows_the_request_it_got_puts_no_password_into_the_error() {
    let s = TestServices::start().await;
    let shows: [fn(&str) -> String; 3] = [
        |request| format!("refused {}", request.replace("\r\n", " ")),
        |request| {
            let (_, key) = request.split_once("key: ").unwrap_or_default();
            format!("refused {}", key.lines().next().unwrap_or_default())
        },
        |request| format!("refused {:?}", request.replace(PASSWORD, "cor\\u0072ect")),
    ];
    for show in shows {
        let echo = answering(move |_, request| said("403 Forbidden", "", &show(request))).await;
        let err = echo.migrate(&s.pg).await.unwrap_err();
        let shown = format!("{err} {err:?}");
        assert!(shown.contains("answered in its place. Check"), "{shown}");
        assert!(!shown.contains("refused"), "{shown}");
        assert!(!shown.contains(PASSWORD), "{shown}");
    }
    s.cleanup().await;
}

#[tokio::test]
async fn a_long_answer_is_cut_to_its_first_words() {
    let s = TestServices::start().await;
    let long =
        answering(|_, _| said("403 Forbidden", "", &format!("\n {}", "é".repeat(200)))).await;
    let err = long.migrate(&s.pg).await.unwrap_err().to_string();
    assert!(
        err.contains(&format!("403 Forbidden, \"{}…\". Check", "é".repeat(120))),
        "{err}"
    );
    s.cleanup().await;
}

// Such as a proxy with users of its own, which takes a request without one for another user.
#[tokio::test]
async fn a_proxy_that_answers_the_second_look_otherwise_is_quoted_with_its_first_answer() {
    let s = TestServices::start().await;
    let own_users = answering(|_, request| {
        if request.to_lowercase().contains("x-clickhouse-user: kaeso") {
            said(
                "429 Too Many Requests",
                "server: gate\r\n",
                "too many queries of kaeso",
            )
        } else {
            said(
                "401 Unauthorized",
                "server: gate\r\n",
                "invalid user \"default\"",
            )
        }
    })
    .await;
    let err = own_users.migrate(&s.pg).await.unwrap_err();
    let message = err.to_string();
    assert!(
        message.contains("in its place: the server `gate`, \"too many queries of kaeso\". Check"),
        "{message}"
    );
    assert!(err.is_unavailable(), "it may pass, so the migration waits");
    s.cleanup().await;
}

#[tokio::test]
async fn a_proxy_that_reaches_clickhouse_a_moment_later_is_an_outage_to_wait_for() {
    let s = TestServices::start().await;
    let starting = answering(|n, _| {
        if n == 0 {
            said(
                "503 Service Unavailable",
                "server: envoy\r\n",
                "no healthy upstream",
            )
        } else {
            said(
                "403 Forbidden",
                "X-ClickHouse-Exception-Code: 516\r\n",
                "Code: 516. DB::Exception: default: Authentication failed",
            )
        }
    })
    .await;
    let err = starting.migrate(&s.pg).await.unwrap_err();
    assert!(
        err.to_string()
            .contains("in its place, \"no healthy upstream\". Check"),
        "{err}"
    );
    assert!(err.is_unavailable(), "{err}");
    s.cleanup().await;
}

#[tokio::test]
async fn a_sign_in_page_in_clickhouses_place_is_no_ping() {
    let page = proxy("200 OK", "server: nginx\r\n", "<title>Sign in</title>").await;
    let err = page.ping().await.unwrap_err().to_string();
    assert!(err.contains("200 OK from the server `nginx`"), "{err}");
}

#[tokio::test]
async fn a_proxy_without_clickhouse_behind_it_is_an_outage_to_wait_for() {
    let s = TestServices::start().await;
    for status in [
        "502 Bad Gateway",
        "503 Service Unavailable",
        "504 Gateway Timeout",
    ] {
        let starting = proxy(status, "server: envoy\r\n", "no healthy upstream").await;
        let err = starting.migrate(&s.pg).await.unwrap_err();
        assert!(matches!(err, StoreError::ClickHouseIntercepted(_)), "{err}");
        assert!(err.is_unavailable(), "{err}");
    }
    s.cleanup().await;
}

#[tokio::test]
async fn clickhouses_own_refusals_stay_as_it_words_them() {
    let s = TestServices::start().await;
    let mut url = url::Url::parse(s.clickhouse_url.expose_secret()).unwrap();
    url.set_password(Some("wrong")).unwrap();
    let wrong = ClickHouse::new(&SecretString::from(url.to_string()), "kaeso").unwrap();
    let err = wrong.migrate(&s.pg).await.unwrap_err();
    assert!(matches!(err, StoreError::ClickHouse(_)), "{err:?}");
    assert!(err.to_string().contains("Code: 516."), "{err}");
    // From behind a proxy that takes ClickHouse's headers off, and without a code.
    for (headers, words) in [
        (
            "server: nginx\r\n",
            "Code: 241. DB::Exception: Memory limit exceeded. (MEMORY_LIMIT_EXCEEDED)",
        ),
        (
            "server: nginx\r\n",
            "Poco::Exception. Code: 1000, e.code() = 104, Connection reset by peer",
        ),
        (
            "x-clickhouse-summary: {}\r\n",
            "There is no handle /clickhouse?database=default",
        ),
    ] {
        let own = proxy("500 Internal Server Error", headers, words).await;
        let err = own.migrate(&s.pg).await.unwrap_err();
        assert!(err.to_string().contains(words), "{err}");
        assert!(matches!(err, StoreError::ClickHouse(_)), "{err:?}");
        assert!(!err.is_unavailable(), "{err}");
    }
    s.cleanup().await;
}

/// A ClickHouse user of its own beside the test's, with no rights, and a client that signs in as it.
struct Limited {
    name: String,
    admin: clickhouse::Client,
    url: SecretString,
    client: ClickHouse,
}

impl Limited {
    async fn new(s: &TestServices, database: &str) -> Limited {
        let name = format!("{}_limited", s.clickhouse_database);
        let admin = s.clickhouse.client().clone().with_database("default");
        let mut url = url::Url::parse(s.clickhouse_url.expose_secret()).unwrap();
        url.set_username(&name).unwrap();
        url.set_password(Some(PASSWORD)).unwrap();
        let url = SecretString::from(url.to_string());
        let limited = Limited {
            client: ClickHouse::new(&url, database).unwrap(),
            url,
            name,
            admin,
        };
        limited
            .run(&format!(
                "CREATE USER {} IDENTIFIED BY '{PASSWORD}'",
                limited.name
            ))
            .await;
        limited
    }

    // What the gateway holds after a start: no connection, and nothing learned.
    fn again(&self) -> ClickHouse {
        ClickHouse::new(&self.url, self.client.database()).unwrap()
    }

    async fn run(&self, sql: &str) {
        self.admin.query(sql).execute().await.expect(sql);
    }

    async fn drop(self, databases: &[&str]) {
        self.run(&format!("DROP USER {}", self.name)).await;
        for database in databases {
            self.run(&format!("DROP DATABASE IF EXISTS {database}"))
                .await;
        }
    }
}

#[tokio::test]
async fn a_missing_right_comes_with_the_statement_that_grants_all_kaeso_needs() {
    let s = TestServices::start().await;
    let database = format!("{}_new", s.clickhouse_database);
    let limited = Limited::new(&s, &database).await;
    let err = limited.client.migrate(&s.pg).await.unwrap_err();
    assert!(!err.is_unavailable());
    let message = err.to_string();
    let (says, grant) = message.split_once(" Run as a ClickHouse admin: ").unwrap();
    assert_eq!(
        says,
        format!(
            "ClickHouse: its user {} lacks a right Kaeso needs: CREATE DATABASE ON {database}.*.",
            limited.name
        )
    );
    limited.run(grant).await;
    limited.client.migrate(&s.pg).await.unwrap();
    limited.client.ping().await.unwrap();
    let client = limited.client.client();
    for sql in [
        "INSERT INTO request_log (project_id) VALUES (generateUUIDv4())",
        "DELETE FROM request_log WHERE org_id = generateUUIDv4()",
        "ALTER TABLE request_log DELETE WHERE org_id = generateUUIDv4()",
    ] {
        client.query(sql).execute().await.expect(sql);
    }
    let rows: u64 = client
        .query("SELECT count() FROM request_log")
        .fetch_one()
        .await
        .unwrap();
    assert_eq!(rows, 1);
    limited.drop(&[&database]).await;
    s.cleanup().await;
}

#[tokio::test]
async fn a_user_who_may_not_create_databases_migrates_one_its_admin_made() {
    let s = TestServices::start().await;
    let limited = Limited::new(&s, &s.clickhouse_database).await;
    let name = &limited.name;
    limited
        .run(&format!(
            "GRANT SELECT, INSERT, ALTER, CREATE TABLE, CREATE VIEW, DROP TABLE, DROP VIEW ON {}.* TO {name}",
            s.clickhouse_database
        ))
        .await;
    limited.client.migrate(&s.pg).await.unwrap();
    limited.drop(&[]).await;
    s.cleanup().await;
}

#[tokio::test]
async fn a_right_missing_halfway_through_the_migrations_is_named_too() {
    let s = TestServices::start().await;
    let limited = Limited::new(&s, &s.clickhouse_database).await;
    limited
        .run(&format!(
            "GRANT SELECT, INSERT, CREATE TABLE ON {}.* TO {}",
            s.clickhouse_database, limited.name
        ))
        .await;
    let err = limited.client.migrate(&s.pg).await.unwrap_err();
    assert!(matches!(err, StoreError::ClickHouseRight(_)), "{err}");
    assert!(err.to_string().contains("ALTER ADD COLUMN"), "{err}");
    limited.drop(&[]).await;
    s.cleanup().await;
}

fn part(hash: u8) -> PartRow {
    let now = time::OffsetDateTime::now_utc()
        .replace_nanosecond(0)
        .unwrap();
    PartRow {
        org_id: uuid::Uuid::now_v7(),
        project_id: uuid::Uuid::now_v7(),
        hash: [hash; 16],
        body: "part".into(),
        first_at: now,
        last_at: now,
        expires_at: now + time::Duration::days(1),
    }
}

async fn parts_written(limited: &Limited) -> u64 {
    limited
        .client
        .client()
        .query("SELECT count() FROM request_content_part")
        .fetch_one()
        .await
        .unwrap()
}

// A queue that takes three seconds to empty: what went through it shows in the time.
#[tokio::test]
async fn migrations_and_the_gateways_batches_dont_wait_in_clickhouses_queue() {
    let s = TestServices::start().await;
    let limited = Limited::new(&s, &s.clickhouse_database).await;
    limited
        .run(&format!(
            "ALTER USER {} SETTINGS async_insert = 1, wait_for_async_insert = 1, \
             async_insert_use_adaptive_busy_timeout = 0, async_insert_busy_timeout_max_ms = 3000",
            limited.name
        ))
        .await;
    limited
        .run(&format!(
            "GRANT ALL ON {}.* TO {}",
            s.clickhouse_database, limited.name
        ))
        .await;
    let started = std::time::Instant::now();
    limited.client.migrate(&s.pg).await.unwrap();
    let batches = 10;
    for i in 0..batches {
        parts::insert(&limited.client, [&part(i)]).await.unwrap();
    }
    let took = started.elapsed().as_secs();
    let migrations: u64 = limited
        .client
        .client()
        .query("SELECT count() FROM kaeso_migrations")
        .fetch_one()
        .await
        .unwrap();
    let queued = 3 * (migrations + u64::from(batches));
    assert!(
        took < queued / 2,
        "{took} s; in the queue it would be {queued} s"
    );
    assert_eq!(parts_written(&limited).await, u64::from(batches));
    limited.drop(&[]).await;
    s.cleanup().await;
}

#[tokio::test]
async fn a_user_whose_admin_fixed_the_queue_still_migrates_and_writes() {
    let s = TestServices::start().await;
    let limited = Limited::new(&s, &s.clickhouse_database).await;
    limited
        .run(&format!(
            "ALTER USER {} SETTINGS async_insert = 1 CONST",
            limited.name
        ))
        .await;
    limited
        .run(&format!(
            "GRANT ALL ON {}.* TO {}",
            s.clickhouse_database, limited.name
        ))
        .await;
    limited.client.migrate(&s.pg).await.unwrap();
    for i in 0..2 {
        parts::insert(&limited.client, [&part(i)]).await.unwrap();
    }
    assert_eq!(parts_written(&limited).await, 2);
    limited.drop(&[]).await;
    s.cleanup().await;
}

// Text that compression leaves about as long as it is, as a real batch of many conversations.
fn long_parts(count: u8, bytes: usize) -> Vec<PartRow> {
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    let mut letter = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        char::from(b' ' + (state % 95) as u8)
    };
    (0..count)
        .map(|i| {
            let mut row = part(i);
            row.body = (0..bytes).map(|_| letter()).collect::<String>().into();
            row
        })
        .collect()
}

// Migrated before, a gateway learns that the queue is fixed from a full batch, whose refusal
// may come while the rows are still on their way.
#[tokio::test]
async fn a_first_batch_of_any_size_learns_that_an_admin_fixed_the_queue() {
    let s = TestServices::start().await;
    s.clickhouse.migrate(&s.pg).await.unwrap();
    let limited = Limited::new(&s, &s.clickhouse_database).await;
    limited
        .run(&format!(
            "ALTER USER {} SETTINGS async_insert = 1 CONST",
            limited.name
        ))
        .await;
    limited
        .run(&format!(
            "GRANT ALL ON {}.* TO {}",
            s.clickhouse_database, limited.name
        ))
        .await;
    let rows = long_parts(8, 1_000_000);
    for has_a_connection in [false, true] {
        let gateway = limited.again();
        if has_a_connection {
            gateway.ping().await.unwrap();
        }
        parts::insert(&gateway, &rows).await.unwrap();
    }
    assert_eq!(parts_written(&limited).await, 2 * rows.len() as u64);
    limited.drop(&[]).await;
    s.cleanup().await;
}

#[path = "../src/clickhouse/encode/made.rs"]
mod made;

async fn count(ch: &ClickHouse, sql: &str) -> u64 {
    ch.client().query(sql).fetch_one().await.unwrap()
}

// The client crate's own insert writes the same rows once more, and every column of both has to
// read the same.
async fn stored_alike<T>(ch: &ClickHouse, table: &str, made: made::Made, rows: &[T])
where
    T: clickhouse::RowOwned + clickhouse::RowWrite + Sync,
{
    let stored =
        format!("SELECT groupBitXor(cityHash64(toString(tuple(*)))), count() FROM {table}");
    let fetch = || async {
        ch.client()
            .query(&stored)
            .fetch_one::<(u64, u64)>()
            .await
            .unwrap()
    };
    let ours = fetch().await;
    assert_eq!(ours.1, rows.len() as u64, "{table} {made:?}");
    ch.client()
        .query(&format!("TRUNCATE TABLE {table}"))
        .execute()
        .await
        .unwrap();
    let mut insert = ch.client().insert::<T>(table).await.unwrap();
    for row in rows {
        insert.write(row).await.unwrap();
    }
    insert.end().await.unwrap();
    assert_eq!(fetch().await, ours, "{table} {made:?}");
    ch.client()
        .query(&format!("TRUNCATE TABLE {table}"))
        .execute()
        .await
        .unwrap();
}

#[tokio::test]
async fn every_table_stores_what_the_clients_own_insert_stores() {
    use kaeso_store::clickhouse::logs::{ContentRow, LogRow, insert_contents, insert_logs};
    use kaeso_store::clickhouse::tool_calls::{self, ToolCallContentRow, ToolCallRow};
    use made::{Made, Maker};
    let s = TestServices::start().await;
    let ch = &s.clickhouse;
    ch.migrate(&s.pg).await.unwrap();
    for table in [
        "request_log",
        "request_content",
        "tool_calls",
        "tool_call_content",
    ] {
        // Made-up times lie in the past, and ClickHouse may drop expired rows at any time.
        ch.client()
            .query(&format!("ALTER TABLE {table} REMOVE TTL"))
            .execute()
            .await
            .unwrap();
    }
    for (made, rows) in [(Made::Empty, 1), (Made::Full, 1), (Made::Random, 40)] {
        let mut maker = Maker::new(made);
        let logs: Vec<LogRow> = (0..rows).map(|_| maker.row()).collect();
        insert_logs(ch, &logs).await.unwrap();
        stored_alike(ch, "request_log", made, &logs).await;
        let contents: Vec<ContentRow> = (0..rows).map(|_| maker.row()).collect();
        insert_contents(ch, &contents).await.unwrap();
        stored_alike(ch, "request_content", made, &contents).await;
        let calls: Vec<ToolCallRow> = (0..rows).map(|_| maker.row()).collect();
        tool_calls::insert_calls(ch, &calls).await.unwrap();
        stored_alike(ch, "tool_calls", made, &calls).await;
        let contents: Vec<ToolCallContentRow> = (0..rows).map(|_| maker.row()).collect();
        tool_calls::insert_contents(ch, &contents).await.unwrap();
        stored_alike(ch, "tool_call_content", made, &contents).await;
    }
    let parts = long_parts(3, 300_000);
    parts::insert(ch, &parts).await.unwrap();
    stored_alike(ch, "request_content_part", Made::Full, &parts).await;
    s.cleanup().await;
}

// An older gateway still runs while a newer one migrates, and it read the columns before.
#[tokio::test]
async fn a_column_whose_type_changed_stores_no_wrong_value() {
    use kaeso_store::clickhouse::logs::{LogRow, insert_logs};
    let s = TestServices::start().await;
    let ch = &s.clickhouse;
    ch.migrate(&s.pg).await.unwrap();
    let mut row: LogRow = made::Maker::new(made::Made::Empty).row();
    row.expires_at = time::OffsetDateTime::now_utc()
        .replace_nanosecond(0)
        .unwrap()
        + time::Duration::days(1);
    let to = |type_name: &'static str| async move {
        ch.client()
            .query(&format!(
                "ALTER TABLE request_log MODIFY COLUMN stream_keepalives {type_name}"
            ))
            .execute()
            .await
            .unwrap();
    };
    let rows = "SELECT count() FROM request_log";
    insert_logs(ch, [&row]).await.unwrap();
    for type_name in ["UInt64", "Int32", "String", "Nullable(UInt32)"] {
        to(type_name).await;
        let refused = insert_logs(ch, [&row]).await.unwrap_err();
        assert!(
            matches!(&refused, StoreError::ClickHouse(clickhouse::error::Error::BadResponse(said))
                if said.contains("stream_keepalives")),
            "ClickHouse refuses {type_name}: {refused}"
        );
        ch.forget_columns().await;
        let refused = insert_logs(ch, [&row]).await.unwrap_err();
        assert!(
            matches!(&refused, StoreError::ClickHouse(clickhouse::error::Error::SchemaMismatch(said))
                if said.contains("stream_keepalives")),
            "Kaeso refuses {type_name}: {refused}"
        );
        assert_eq!(count(ch, rows).await, 1, "{type_name}");
        to("UInt32").await;
        ch.forget_columns().await;
        insert_logs(ch, [&row]).await.unwrap();
        ch.client()
            .query("TRUNCATE TABLE request_log")
            .execute()
            .await
            .unwrap();
        insert_logs(ch, [&row]).await.unwrap();
    }
    s.cleanup().await;
}
