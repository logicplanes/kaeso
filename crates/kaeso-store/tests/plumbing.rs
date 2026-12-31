#![allow(clippy::unwrap_used)]

use std::time::Duration;

use kaeso_store::StoreError;
use kaeso_store::valkey::Invalidation;
use kaeso_testkit::services::TestServices;

const TCP: kaeso_store::pg::Tcp = kaeso_store::pg::Tcp {
    keepalive: Some(Duration::from_secs(10)),
    user_timeout: Some(Duration::from_secs(30)),
};

#[tokio::test]
async fn postgres_migrations_are_idempotent_and_refuse_newer_databases() {
    let s = TestServices::start().await;
    kaeso_store::pg::migrate(&s.pg).await.unwrap();
    let (count,): (i64,) = sqlx::query_as("SELECT count(*) FROM users")
        .fetch_one(&s.pg)
        .await
        .unwrap();
    assert_eq!(count, 0);
    sqlx::query(
        "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time) \
         VALUES (99991231000000, 'from the future', true, '\\x00', 0)",
    )
    .execute(&s.pg)
    .await
    .unwrap();
    let err = kaeso_store::pg::migrate(&s.pg).await.unwrap_err();
    assert!(err.to_string().contains("newer version of Kaeso"), "{err}");
    s.cleanup().await;
}

#[tokio::test]
async fn migrating_an_unreachable_postgres_is_an_outage_to_retry() {
    let url = secrecy::SecretString::from("postgres://kaeso:kaeso@127.0.0.1:1/kaeso");
    let pool = kaeso_store::pg::connect(&url, 1, TCP).unwrap();
    let err = kaeso_store::pg::migrate(&pool).await.unwrap_err();
    assert!(matches!(err, StoreError::Postgres(_)), "{err:?}");
    assert!(err.is_unavailable(), "{err:?}");
}

#[tokio::test]
async fn provider_columns_accept_exactly_the_provider_id_rule() {
    let s = TestServices::start().await;
    kaeso_store::pg::migrate(&s.pg).await.unwrap();
    let checks: Vec<(String, String)> = sqlx::query_as(
        "SELECT conrelid::regclass::text, pg_get_constraintdef(oid) FROM pg_constraint \
         WHERE contype = 'c' AND pg_get_constraintdef(oid) LIKE '%provider ~%' ORDER BY 1",
    )
    .fetch_all(&s.pg)
    .await
    .unwrap();
    let pattern = kaeso_core::provider::ID_PATTERN;
    assert_eq!(
        checks
            .iter()
            .map(|(table, _)| table.as_str())
            .collect::<Vec<_>>(),
        [
            "catalogue_models",
            "custom_providers",
            "image_generations",
            "limit_scopes",
            "project_prices",
            "provider_credentials",
            "usage_daily",
            "usage_zone_days",
            "videos"
        ]
    );
    for (table, check) in &checks {
        assert!(
            check.contains(&format!("provider ~ '{pattern}'::text")),
            "{table}: {check}"
        );
    }
    for id in [
        "openai",
        "azure-openai",
        "302ai",
        "",
        "-",
        "azure_openai",
        "azure--openai",
        "open.ai",
        "OpenAI",
        "openai-",
        "ö",
    ] {
        let (matches,): (bool,) = sqlx::query_as("SELECT $1 ~ $2")
            .bind(id)
            .bind(pattern)
            .fetch_one(&s.pg)
            .await
            .unwrap();
        assert_eq!(
            matches,
            kaeso_core::provider::ProviderId::is_valid(id),
            "{id:?}"
        );
    }
    s.cleanup().await;
}

#[tokio::test]
async fn clickhouse_migrations_create_the_log_tables_once() {
    let s = TestServices::start().await;
    s.clickhouse.migrate(&s.pg).await.unwrap();
    s.clickhouse.migrate(&s.pg).await.unwrap();
    #[derive(clickhouse::Row, serde::Deserialize)]
    struct Name {
        name: String,
    }
    let tables: Vec<String> = s
        .clickhouse
        .client()
        .query("SELECT name FROM system.tables WHERE database = currentDatabase() ORDER BY name")
        .fetch_all::<Name>()
        .await
        .unwrap()
        .into_iter()
        .map(|n| n.name)
        .collect();
    assert_eq!(
        tables,
        [
            "kaeso_migrations",
            "request_content",
            "request_content_part",
            "request_feedback",
            "request_log",
            "tool_call_content",
            "tool_calls"
        ]
    );
    s.clickhouse
        .client()
        .query("INSERT INTO kaeso_migrations (version, name) VALUES (999, 'future')")
        .execute()
        .await
        .unwrap();
    let err = s.clickhouse.migrate(&s.pg).await.unwrap_err();
    assert!(matches!(err, StoreError::ClickHouseMigrate(_)), "{err}");
    s.cleanup().await;
}

#[tokio::test]
async fn request_content_compresses_runs_of_bodies_in_large_blocks() {
    let s = TestServices::start().await;
    s.clickhouse.migrate(&s.pg).await.unwrap();
    #[derive(clickhouse::Row, serde::Deserialize)]
    struct Create {
        create_table_query: String,
    }
    let create = s
        .clickhouse
        .client()
        .query(
            "SELECT create_table_query FROM system.tables \
             WHERE database = currentDatabase() AND name = 'request_content'",
        )
        .fetch_one::<Create>()
        .await
        .unwrap()
        .create_table_query;
    assert!(
        create.contains("min_compress_block_size = 16777216")
            && create.contains("max_compress_block_size = 33554432"),
        "{create}"
    );
    s.cleanup().await;
}

#[tokio::test]
async fn a_part_whose_hash_ends_in_zeros_is_found_like_any_other() {
    use kaeso_store::clickhouse::parts::{self, PartRow};
    let s = TestServices::start().await;
    let ch = &s.clickhouse;
    ch.migrate(&s.pg).await.unwrap();
    let (org, project) = (uuid::Uuid::now_v7(), uuid::Uuid::now_v7());
    let now = time::OffsetDateTime::now_utc()
        .replace_nanosecond(0)
        .unwrap();
    let ends = |zeros: usize| std::array::from_fn(|i| if i < 16 - zeros { 7 } else { 0 });
    let hashes: Vec<parts::Hash> = (0..=2).map(ends).collect();
    let rows: Vec<PartRow> = hashes
        .iter()
        .enumerate()
        .map(|(i, hash)| PartRow {
            org_id: org,
            project_id: project,
            hash: *hash,
            body: i.to_string().into(),
            first_at: now,
            last_at: now,
            expires_at: now + time::Duration::days(1),
        })
        .collect();
    parts::insert(ch, &rows).await.unwrap();
    let found = parts::bodies(ch, org, project, &hashes).await.unwrap();
    for (i, hash) in hashes.iter().enumerate() {
        assert_eq!(
            found.get(hash),
            Some(&i.to_string()),
            "{i} zeros at its end"
        );
    }
    s.cleanup().await;
}

#[tokio::test]
async fn timings_logged_in_whole_milliseconds_read_as_microseconds_without_rewriting_them() {
    let s = TestServices::start().await;
    let ch = &s.clickhouse;
    ch.migrate(&s.pg).await.unwrap();
    for sql in [
        "ALTER TABLE request_log DROP COLUMN overhead_us, DROP COLUMN stream_processing_us, DROP COLUMN request_upload_us",
        "DELETE FROM kaeso_migrations WHERE version = 13",
    ] {
        ch.client().query(sql).execute().await.unwrap();
    }
    let (org, project) = (uuid::Uuid::now_v7(), uuid::Uuid::now_v7());
    let ids = [uuid::Uuid::now_v7(), uuid::Uuid::now_v7()];
    for (id, timings) in ids.iter().zip(["3, 0, 2", "0, NULL, 0"]) {
        ch.client()
            .query(&format!(
                "INSERT INTO request_log (request_id, org_id, project_id, started_at, finished_at, \
                 expires_at, overhead_ms, request_upload_ms, stream_processing_ms) \
                 VALUES (?, ?, ?, now64(3), now64(3), now() + INTERVAL 1 DAY, {timings})"
            ))
            .bind(*id)
            .bind(org)
            .bind(project)
            .execute()
            .await
            .unwrap();
    }
    let mutations = || async {
        #[derive(clickhouse::Row, serde::Deserialize)]
        struct Count {
            n: u64,
        }
        ch.client()
            .query("SELECT count() AS n FROM system.mutations WHERE database = currentDatabase() AND table = 'request_log'")
            .fetch_one::<Count>()
            .await
            .unwrap()
            .n
    };
    let before = mutations().await;
    ch.migrate(&s.pg).await.unwrap();
    assert_eq!(
        mutations().await,
        before,
        "the old rows are read as they are"
    );

    let read = |id| kaeso_store::clickhouse::logs::get(ch, org, project, id);
    let measured = read(ids[0]).await.unwrap().unwrap();
    assert_eq!(measured.overhead_us, Some(3000));
    assert_eq!(measured.stream_processing_us, Some(2000));
    assert_eq!(
        measured.request_upload_us, None,
        "0 ms meant under a millisecond, which is unknown in microseconds"
    );
    let under_a_millisecond = read(ids[1]).await.unwrap().unwrap();
    assert_eq!(under_a_millisecond.overhead_us, None);
    assert_eq!(under_a_millisecond.request_upload_us, None);
    assert_eq!(under_a_millisecond.stream_processing_us, None);
    s.cleanup().await;
}

#[tokio::test]
async fn a_request_is_read_by_its_id_wherever_its_row_was_logged() {
    let s = TestServices::start().await;
    let ch = &s.clickhouse;
    ch.migrate(&s.pg).await.unwrap();
    let (org, project) = (uuid::Uuid::now_v7(), uuid::Uuid::now_v7());
    let id_time = |id: uuid::Uuid| {
        let (seconds, nanos) = id.get_timestamp().unwrap().to_unix();
        i64::try_from(seconds).unwrap() * 1000 + i64::from(nanos / 1_000_000)
    };
    let at_start = uuid::Uuid::now_v7();
    let days_later = uuid::Uuid::now_v7();
    let other_version = uuid::Uuid::from_u128(0x0193_2c4f_8a1e_4b3d_9c2a_5e6f_7a8b_9c0d);
    let elsewhere = uuid::Uuid::now_v7();
    let day = 24 * 60 * 60 * 1000;
    for (id, project, started) in [
        (at_start, project, id_time(at_start)),
        (days_later, project, id_time(days_later) + 3 * day),
        (other_version, project, id_time(at_start) - 2 * day),
        (elsewhere, uuid::Uuid::now_v7(), id_time(elsewhere)),
    ] {
        ch.client()
            .query(
                "INSERT INTO request_log (request_id, org_id, project_id, started_at, finished_at, expires_at, status) \
                 VALUES (?, ?, ?, fromUnixTimestamp64Milli(?), fromUnixTimestamp64Milli(?), now() + INTERVAL 7 DAY, 200)",
            )
            .bind(id)
            .bind(org)
            .bind(project)
            .bind(started)
            .bind(started)
            .execute()
            .await
            .unwrap();
    }
    let read = |id| kaeso_store::clickhouse::logs::get(ch, org, project, id);
    for id in [at_start, days_later, other_version] {
        assert_eq!(read(id).await.unwrap().map(|r| r.request_id), Some(id));
    }
    assert!(
        read(elsewhere).await.unwrap().is_none(),
        "another project's request"
    );
    assert!(read(uuid::Uuid::now_v7()).await.unwrap().is_none());
    s.cleanup().await;
}

#[tokio::test]
async fn a_requests_content_is_read_at_its_log_rows_time() {
    use kaeso_store::clickhouse::logs::{ContentRow, contents, insert_contents};
    let s = TestServices::start().await;
    let ch = &s.clickhouse;
    ch.migrate(&s.pg).await.unwrap();
    let (org, project) = (uuid::Uuid::now_v7(), uuid::Uuid::now_v7());
    let logged_at = time::OffsetDateTime::from_unix_timestamp(1_765_000_000).unwrap();
    let row = |id, project, started_at, body: &str| ContentRow {
        request_id: id,
        org_id: org,
        project_id: project,
        started_at,
        request_body: body.to_owned(),
        reply: String::new(),
        expires_at: time::OffsetDateTime::now_utc() + time::Duration::days(7),
        request_parts: 0,
        prompt_variables: String::new(),
    };
    let (at_its_time, elsewhen, elsewhere, missing) = (
        uuid::Uuid::now_v7(),
        uuid::Uuid::now_v7(),
        uuid::Uuid::now_v7(),
        uuid::Uuid::now_v7(),
    );
    let rows = [
        row(at_its_time, project, logged_at, "at its time"),
        row(
            elsewhen,
            project,
            logged_at + time::Duration::days(3),
            "three days later",
        ),
        row(
            elsewhere,
            uuid::Uuid::now_v7(),
            logged_at,
            "another project",
        ),
    ];
    insert_contents(ch, &rows).await.unwrap();
    let asked = [
        (at_its_time, logged_at),
        (elsewhen, logged_at),
        (elsewhere, logged_at),
        (missing, logged_at),
    ];
    let read: Vec<(uuid::Uuid, String)> = contents(ch, org, project, &asked)
        .await
        .unwrap()
        .into_iter()
        .map(|r| (r.request_id, r.request_body))
        .collect();
    assert_eq!(
        read,
        [(at_its_time, "at its time".to_owned())],
        "only the row at the time asked about, in this project"
    );
    assert!(contents(ch, org, project, &[]).await.unwrap().is_empty());
    s.cleanup().await;
}

#[tokio::test]
async fn an_abandoned_lock_holder_releases_the_lock() {
    let s = TestServices::start().await;
    let pool = kaeso_store::pg::connect(&s.pg_url, 1, TCP).unwrap();
    let id = kaeso_store::pg::locks::JOBS_BASE + 99;
    let entered = std::sync::Arc::new(tokio::sync::Notify::new());
    let signal = entered.clone();
    let mut held = Box::pin(kaeso_store::pg::with_advisory_lock(&pool, id, move || {
        signal.notify_one();
        std::future::pending::<Result<(), StoreError>>()
    }));
    tokio::select! {
        _ = &mut held => panic!("the lock holder finished"),
        () = entered.notified() => {}
    }
    let busy = kaeso_store::pg::try_with_advisory_lock(&s.pg, id, || async { Ok(()) })
        .await
        .unwrap();
    assert_eq!(busy, None);
    drop(held);
    tokio::time::timeout(
        Duration::from_secs(10),
        kaeso_store::pg::with_advisory_lock(&s.pg, id, || async { Ok(()) }),
    )
    .await
    .unwrap()
    .unwrap();
    let failed = kaeso_store::pg::with_advisory_lock(&pool, id, || async {
        Err::<(), _>(StoreError::Config("work failed".into()))
    })
    .await;
    assert!(
        matches!(&failed, Err(StoreError::Config(m)) if m == "work failed"),
        "{failed:?}"
    );
    kaeso_store::pg::ping(&pool).await.unwrap();
    let after_failure = kaeso_store::pg::try_with_advisory_lock(&s.pg, id, || async { Ok(()) })
        .await
        .unwrap();
    assert_eq!(after_failure, Some(()));
    pool.close().await;
    s.cleanup().await;
}

#[tokio::test]
async fn locks_taken_one_after_another_sign_in_once() {
    let s = TestServices::start().await;
    let id = kaeso_store::pg::locks::JOBS_BASE + 96;
    let held_by = |granted: &'static str| {
        let pg = s.pg.clone();
        async move {
            sqlx::query_as::<_, (i32,)>(sqlx::AssertSqlSafe(format!(
                "SELECT pid FROM pg_locks WHERE locktype = 'advisory' AND {granted} \
                 AND database = (SELECT oid FROM pg_database WHERE datname = current_database()) \
                 AND ((classid::bigint << 32) | objid::bigint) = $1"
            )))
            .bind(id)
            .fetch_all(&pg)
            .await
            .map(|rows| rows.into_iter().map(|(pid,)| pid).collect::<Vec<_>>())
            .map_err(StoreError::from)
        }
    };
    let holder = || async {
        Ok(held_by("granted")
            .await?
            .first()
            .copied()
            .unwrap_or_default())
    };
    let first = kaeso_store::pg::try_with_advisory_lock(&s.pg, id, holder)
        .await
        .unwrap()
        .unwrap();
    let second = kaeso_store::pg::with_advisory_lock(&s.pg, id, holder)
        .await
        .unwrap();
    let third = kaeso_store::pg::try_with_advisory_lock(&s.pg, id, holder)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (first, second),
        (third, third),
        "one connection held each lock"
    );
    assert_eq!(
        held_by("true").await.unwrap(),
        Vec::<i32>::new(),
        "the connection that waits for the next lock holds none"
    );
    sqlx::query("SELECT pg_terminate_backend($1)")
        .bind(third)
        .execute(&s.pg)
        .await
        .unwrap();
    let after = kaeso_store::pg::try_with_advisory_lock(&s.pg, id, holder)
        .await
        .unwrap()
        .unwrap();
    assert!(
        after != 0 && after != third,
        "a new connection took the lock"
    );
    s.cleanup().await;
}

// The sessions of this test's database that hold a lock or have held one.
async fn lock_sessions(admin: &mut sqlx::PgConnection, database: &str) -> Vec<i32> {
    sqlx::query_scalar(
        "SELECT pid FROM pg_stat_activity WHERE datname = $1 AND query LIKE '%advisory%' \
         AND pid <> pg_backend_pid() ORDER BY pid",
    )
    .bind(database)
    .fetch_all(admin)
    .await
    .unwrap()
}

#[tokio::test]
async fn locks_held_at_once_share_one_connection() {
    let s = TestServices::start().await;
    let (mut admin, database) = database_of(&s).await;
    let id = kaeso_store::pg::locks::JOBS_BASE + 90;
    let (open, opened) = tokio::sync::watch::channel(false);
    let held = |n: i64| {
        let (pg, mut opened) = (s.pg.clone(), opened.clone());
        tokio::spawn(async move {
            kaeso_store::pg::try_with_advisory_lock(&pg, id + n, || async move {
                opened.wait_for(|o| *o).await.unwrap();
                Ok(())
            })
            .await
        })
    };
    let jobs = [held(0), held(1), held(2)];
    let locks = async |admin: &mut sqlx::PgConnection| {
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM pg_locks WHERE locktype = 'advisory' AND granted \
             AND database = (SELECT oid FROM pg_database WHERE datname = $1)",
        )
        .bind(&database)
        .fetch_one(admin)
        .await
        .unwrap()
    };
    tokio::time::timeout(Duration::from_secs(10), async {
        while locks(&mut admin).await < 3 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(lock_sessions(&mut admin, &database).await.len(), 1);
    let again = kaeso_store::pg::try_with_advisory_lock(&s.pg, id, || async { Ok(()) }).await;
    assert_eq!(again.unwrap(), None, "the session has it, but not twice");
    let waits = {
        let pg = s.pg.clone();
        tokio::spawn(async move {
            kaeso_store::pg::with_advisory_lock(&pg, id, || async { Ok(()) }).await
        })
    };
    let other = kaeso_store::pg::try_with_advisory_lock(&s.pg, id + 3, || async { Ok(()) }).await;
    assert_eq!(other.unwrap(), Some(()), "one that waits holds nobody up");
    assert!(!waits.is_finished());
    open.send_replace(true);
    for job in jobs {
        assert_eq!(job.await.unwrap().unwrap(), Some(()));
    }
    tokio::time::timeout(Duration::from_secs(10), waits)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert_eq!(locks(&mut admin).await, 0);
    assert_eq!(lock_sessions(&mut admin, &database).await.len(), 1);
    kaeso_store::pg::close_lock_connections().await;
    tokio::time::timeout(Duration::from_secs(10), async {
        while !lock_sessions(&mut admin, &database).await.is_empty() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    s.cleanup().await;
}

#[tokio::test]
async fn a_lock_given_up_is_free_while_others_stay_on_its_connection() {
    let s = TestServices::start().await;
    let (mut admin, database) = database_of(&s).await;
    let id = kaeso_store::pg::locks::JOBS_BASE + 70;
    let held = async |n: i64| {
        let entered = std::sync::Arc::new(tokio::sync::Notify::new());
        let (pg, signal) = (s.pg.clone(), entered.clone());
        let job = tokio::spawn(async move {
            kaeso_store::pg::with_advisory_lock(&pg, id + n, || {
                signal.notify_one();
                std::future::pending::<Result<(), StoreError>>()
            })
            .await
        });
        entered.notified().await;
        job
    };
    let given_up = held(0).await;
    let stays = held(1).await;
    given_up.abort();
    given_up.await.unwrap_err();
    // Another session, as another gateway has.
    let free = tokio::time::timeout(Duration::from_secs(10), async {
        while !sqlx::query_scalar::<_, bool>("SELECT pg_try_advisory_lock($1)")
            .bind(id)
            .fetch_one(&mut admin)
            .await
            .unwrap()
        {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    });
    free.await.unwrap();
    assert!(!stays.is_finished());
    assert_eq!(lock_sessions(&mut admin, &database).await.len(), 1);
    let taken = kaeso_store::pg::try_with_advisory_lock(&s.pg, id, || async { Ok(()) }).await;
    assert_eq!(taken.unwrap(), None, "the other gateway has it now");
    stays.abort();
    s.cleanup().await;
}

#[tokio::test]
async fn a_new_connection_takes_the_locks_once_theirs_broke() {
    let s = TestServices::start().await;
    let (mut admin, database) = database_of(&s).await;
    let id = kaeso_store::pg::locks::JOBS_BASE + 80;
    let (open, mut opened) = tokio::sync::watch::channel(false);
    let entered = std::sync::Arc::new(tokio::sync::Notify::new());
    let first = {
        let (pg, entered) = (s.pg.clone(), entered.clone());
        tokio::spawn(async move {
            kaeso_store::pg::try_with_advisory_lock(&pg, id, || async move {
                entered.notify_one();
                opened.wait_for(|o| *o).await.unwrap();
                Ok(())
            })
            .await
        })
    };
    entered.notified().await;
    let broken = lock_sessions(&mut admin, &database).await;
    assert_eq!(broken.len(), 1);
    sqlx::query("SELECT pg_terminate_backend($1, 5000)")
        .bind(broken[0])
        .execute(&mut admin)
        .await
        .unwrap();
    for n in [1, 0] {
        let ran = kaeso_store::pg::try_with_advisory_lock(&s.pg, id + n, || async { Ok(()) }).await;
        assert_eq!(ran.unwrap(), Some(()));
    }
    open.send_replace(true);
    first
        .await
        .unwrap()
        .expect_err("its lock was gone before it ended");
    let after = kaeso_store::pg::try_with_advisory_lock(&s.pg, id, || async { Ok(()) }).await;
    assert_eq!(after.unwrap(), Some(()));
    assert_eq!(lock_sessions(&mut admin, &database).await.len(), 1);
    s.cleanup().await;
}

#[tokio::test]
async fn a_pool_closes_the_connections_a_burst_needed_and_keeps_a_few() {
    let s = TestServices::start().await;
    let pool = kaeso_store::pg::connect(&s.pg_url, 8, TCP).unwrap();
    let mut held = Vec::new();
    for _ in 0..8 {
        held.push(pool.acquire().await.unwrap());
    }
    let look = Duration::from_millis(10);
    let closing = tokio::spawn(kaeso_store::pg::close_unused(pool.clone(), look));
    // The two that aren't in use go, and then all but a few, although a ping every few
    // milliseconds goes round all of them.
    held.truncate(6);
    let wait = Duration::from_secs(20);
    tokio::time::timeout(wait, async {
        while pool.size() > 6 {
            tokio::time::sleep(look).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(pool.size(), 6);
    drop(held);
    tokio::time::timeout(wait, async {
        while pool.size() > 3 {
            kaeso_store::pg::ping(&pool).await.unwrap();
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
    })
    .await
    .unwrap();
    tokio::time::sleep(look * 100).await;
    assert_eq!(pool.size(), 3, "a request finds one open");
    pool.close().await;
    tokio::time::timeout(Duration::from_secs(5), closing)
        .await
        .unwrap()
        .unwrap();
    s.cleanup().await;
}

#[tokio::test]
async fn work_under_a_lock_can_use_the_whole_pool() {
    let s = TestServices::start().await;
    let pool = kaeso_store::pg::connect(&s.pg_url, 1, TCP).unwrap();
    let id = kaeso_store::pg::locks::JOBS_BASE + 98;
    kaeso_store::pg::with_advisory_lock(&pool, id, || kaeso_store::pg::ping(&pool))
        .await
        .unwrap();
    let ran = kaeso_store::pg::try_with_advisory_lock(&pool, id, || kaeso_store::pg::ping(&pool))
        .await
        .unwrap();
    assert_eq!(ran, Some(()));
    pool.close().await;
    s.cleanup().await;
}

#[tokio::test]
async fn concurrent_migrations_serialize_on_the_lock() {
    let s = TestServices::start().await;
    let (a, b) = tokio::join!(s.clickhouse.migrate(&s.pg), s.clickhouse.migrate(&s.pg));
    a.unwrap();
    b.unwrap();
    #[derive(clickhouse::Row, serde::Deserialize)]
    struct Count {
        n: u64,
    }
    let applied = s
        .clickhouse
        .client()
        .query("SELECT count() AS n FROM kaeso_migrations")
        .fetch_one::<Count>()
        .await
        .unwrap();
    let files = std::fs::read_dir(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/migrations/clickhouse"
    ))
    .unwrap()
    .filter(|e| {
        e.as_ref()
            .is_ok_and(|e| e.path().extension().is_some_and(|x| x == "sql"))
    })
    .count();
    assert_eq!(
        applied.n, files as u64,
        "each migration is applied exactly once"
    );
    s.cleanup().await;
}

#[tokio::test]
async fn invalidations_reach_every_subscriber() {
    let s = TestServices::start().await;
    s.valkey.ping().await.unwrap();
    let mut a = s.valkey.subscribe_invalidations();
    let mut b = s.valkey.subscribe_invalidations();
    assert_eq!(a.recv().await, Some(Invalidation::Connected));
    assert_eq!(b.recv().await, Some(Invalidation::Connected));
    s.valkey.publish_invalidation("key:abc").await.unwrap();
    let wait = Duration::from_secs(5);
    let message = Some(Invalidation::Message("key:abc".into()));
    assert_eq!(tokio::time::timeout(wait, a.recv()).await.unwrap(), message);
    assert_eq!(tokio::time::timeout(wait, b.recv()).await.unwrap(), message);
    s.cleanup().await;
}

async fn client_id(mut conn: redis::aio::ConnectionManager) -> redis::RedisResult<i64> {
    redis::cmd("CLIENT").arg("ID").query_async(&mut conn).await
}

#[tokio::test]
async fn bulk_traffic_takes_turns_on_its_own_connections() {
    let s = TestServices::start().await;
    let latency = client_id(s.valkey.conn()).await.unwrap();
    assert_eq!(client_id(s.valkey.conn()).await.unwrap(), latency);
    let first = client_id(s.valkey.bulk()).await.unwrap();
    let second = client_id(s.valkey.bulk()).await.unwrap();
    assert_ne!(first, second);
    assert!(![first, second].contains(&latency));
    assert_eq!(client_id(s.valkey.bulk()).await.unwrap(), first);
    assert_eq!(client_id(s.valkey.bulk()).await.unwrap(), second);
    s.cleanup().await;
}

#[tokio::test]
async fn a_command_is_answered_while_a_bulk_connection_is_busy() {
    let s = TestServices::start().await;
    let list = s.valkey.key("busy");
    let mut bulk = s.valkey.bulk();
    let busy_id = client_id(bulk.clone()).await.unwrap();
    let waiting = {
        let list = list.clone();
        tokio::spawn(async move {
            redis::cmd("BLPOP")
                .arg(&list)
                .arg(0.9)
                .query_async::<Option<(String, String)>>(&mut bulk)
                .await
        })
    };
    let mut conn = s.valkey.conn();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        let clients: String = redis::cmd("CLIENT")
            .arg("LIST")
            .arg("ID")
            .arg(busy_id)
            .query_async(&mut conn)
            .await
            .unwrap();
        if clients.contains("cmd=blpop") {
            break;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "BLPOP never started"
        );
        tokio::task::yield_now().await;
    }
    let _: i64 = redis::cmd("RPUSH")
        .arg(&list)
        .arg("done")
        .query_async(&mut conn)
        .await
        .unwrap();
    assert!(waiting.await.unwrap().is_ok());
    let _: i64 = redis::cmd("DEL")
        .arg(&list)
        .query_async(&mut conn)
        .await
        .unwrap();
    s.cleanup().await;
}

#[tokio::test]
async fn an_sso_connection_keeps_the_shared_redirect_url_only_while_it_stays_as_it_was() {
    use kaeso_store::pg::oidc;
    let s = TestServices::start().await;
    let orgs: Vec<uuid::Uuid> = (0..4).map(|_| uuid::Uuid::now_v7()).collect();
    for org in &orgs {
        kaeso_store::pg::orgs::insert(&s.pg, *org, "Acme", 30, 30)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO org_oidc (org_id, issuer, client_id, secret_ciphertext, secret_nonce, \
             wrapped_key, key_id, verification_token) VALUES ($1, 'https://idp.example.com', \
             'kaeso', '\\x01', '\\x02', '\\x03', 'k1', 'token')",
        )
        .bind(org)
        .execute(&s.pg)
        .await
        .unwrap();
    }
    let [same, issuer, client, saml] = orgs[..] else {
        unreachable!()
    };
    sqlx::query("UPDATE org_oidc SET protocol = 'saml' WHERE org_id = $1")
        .bind(saml)
        .execute(&s.pg)
        .await
        .unwrap();
    let mut conn = s.pg.acquire().await.unwrap();
    let mut stored = oidc::get(&mut *conn, same).await.unwrap().unwrap();
    assert!(
        !stored.own_redirect,
        "a connection from before keeps the shared address"
    );
    let pool = s.pg.clone();
    let own = move |org| {
        let pool = pool.clone();
        async move { oidc::get(&pool, org).await.unwrap().unwrap().own_redirect }
    };

    stored.secret_ciphertext = vec![9];
    stored.display_name = Some("Acme ID".into());
    oidc::upsert(&mut conn, &stored).await.unwrap();
    assert!(!own(same).await, "a new secret or name keeps the address");
    stored.org_id = issuer;
    stored.issuer = "https://other.example.com".into();
    oidc::upsert(&mut conn, &stored).await.unwrap();
    assert!(own(issuer).await, "another issuer moves it");
    stored.org_id = client;
    stored.issuer = "https://idp.example.com".into();
    stored.client_id = "other".into();
    oidc::upsert(&mut conn, &stored).await.unwrap();
    assert!(own(client).await, "another client id moves it");
    stored.org_id = saml;
    stored.client_id = "kaeso".into();
    oidc::upsert(&mut conn, &stored).await.unwrap();
    assert!(
        own(saml).await,
        "a SAML connection replaced by OpenID Connect moves it"
    );

    assert!(oidc::set_own_redirect(&mut *conn, same).await.unwrap());
    assert!(!oidc::set_own_redirect(&mut *conn, same).await.unwrap());
    assert!(own(same).await);

    let new = uuid::Uuid::now_v7();
    kaeso_store::pg::orgs::insert(&s.pg, new, "Beta", 30, 30)
        .await
        .unwrap();
    stored.org_id = new;
    stored.own_redirect = true;
    oidc::upsert(&mut conn, &stored).await.unwrap();
    assert!(own(new).await);
    drop(conn);
    s.cleanup().await;
}

#[tokio::test]
async fn an_sso_domain_signs_in_through_one_organization() {
    use kaeso_store::pg::oidc::{self, Upserted};
    let s = TestServices::start().await;
    let (first, second) = (uuid::Uuid::now_v7(), uuid::Uuid::now_v7());
    for org in [first, second] {
        kaeso_store::pg::orgs::insert(&s.pg, org, "Acme", 30, 30)
            .await
            .unwrap();
    }
    let connection = |org_id| oidc::Connection {
        org_id,
        protocol: oidc::OIDC.to_owned(),
        issuer: "https://idp.example.com".into(),
        client_id: "kaeso".into(),
        secret_ciphertext: vec![1],
        secret_nonce: vec![2],
        wrapped_key: vec![3],
        key_id: "k1".into(),
        domains: vec!["acme.example".into()],
        verified_domains: Vec::new(),
        verification_token: "token".into(),
        display_name: Some("Acme ID".into()),
        auto_redirect: true,
        require_email_verified: true,
        confirms_sign_in: None,
        own_redirect: false,
    };
    let mut conn = s.pg.acquire().await.unwrap();
    assert_eq!(
        oidc::upsert(&mut conn, &connection(first)).await.unwrap(),
        Upserted::Saved
    );
    let stored = oidc::get(&mut *conn, first).await.unwrap().unwrap();
    assert_eq!(stored.display_name.as_deref(), Some("Acme ID"));
    assert!(stored.auto_redirect);
    assert_eq!(
        oidc::upsert(&mut conn, &connection(second)).await.unwrap(),
        Upserted::Saved,
        "an unverified domain blocks no other organization"
    );
    assert_eq!(
        oidc::org_for_domain(&mut *conn, "acme.example")
            .await
            .unwrap(),
        None
    );
    assert!(
        oidc::mark_verified(
            &mut *conn,
            first,
            "acme.example",
            time::OffsetDateTime::now_utc()
        )
        .await
        .unwrap()
    );
    assert_eq!(
        oidc::org_for_domain(&mut *conn, "ACME.example")
            .await
            .unwrap(),
        Some(first)
    );
    assert!(
        oidc::verified_elsewhere(&mut *conn, second, "acme.example")
            .await
            .unwrap()
    );
    assert_eq!(
        oidc::upsert(&mut conn, &connection(second)).await.unwrap(),
        Upserted::DomainTaken("acme.example".into())
    );
    assert_eq!(
        oidc::upsert(&mut conn, &connection(first)).await.unwrap(),
        Upserted::Saved
    );
    assert_eq!(
        oidc::get(&mut *conn, first)
            .await
            .unwrap()
            .unwrap()
            .verified_domains,
        ["acme.example"],
        "saving the connection again keeps its verified domains"
    );
    drop(conn);
    s.cleanup().await;
}

#[tokio::test]
async fn an_account_credential_refreshes_in_place_until_it_is_signed_out() {
    use kaeso_store::pg::credentials::{self, NewCredential, Sealed};
    let s = TestServices::start().await;
    let org = uuid::Uuid::now_v7();
    kaeso_store::pg::orgs::insert(&s.pg, org, "Acme", 30, 30)
        .await
        .unwrap();
    let now = time::OffsetDateTime::now_utc()
        .replace_nanosecond(0)
        .unwrap();
    let new = |id, auth_method, expires_at, account_label| NewCredential {
        id,
        org_id: org,
        provider: "openai",
        name: "Plan",
        ciphertext: &[1],
        nonce: &[2],
        wrapped_key: &[3],
        key_id: "k1",
        last4: "",
        created_by_kind: "system",
        created_by_id: None,
        auth_method,
        expires_at,
        account_label,
        project: None,
        location: None,
        account_id: None,
        gateway_id: None,
        endpoint: None,
    };
    let account = uuid::Uuid::now_v7();
    credentials::insert(
        &s.pg,
        &new(account, "chatgpt", Some(now), Some("ada@example.com")),
    )
    .await
    .unwrap();
    let no_expiry = new(
        uuid::Uuid::now_v7(),
        "chatgpt",
        None,
        Some("ada@example.com"),
    );
    assert!(
        credentials::insert(&s.pg, &no_expiry).await.is_err(),
        "an account always has an expiry"
    );
    let expiring_key = new(uuid::Uuid::now_v7(), "api_key", Some(now), None);
    assert!(
        credentials::insert(&s.pg, &expiring_key).await.is_err(),
        "an API key never expires"
    );
    let email = "kaeso@kaeso-example.iam.gserviceaccount.com";
    let service_account = |id, project, location, expires_at| NewCredential {
        provider: "gemini-agent-platform",
        project,
        location,
        ..new(id, "google_service_account", expires_at, Some(email))
    };
    let sa = uuid::Uuid::now_v7();
    credentials::insert(
        &s.pg,
        &service_account(sa, Some("kaeso-example"), Some("us-east5"), None),
    )
    .await
    .unwrap();
    for (project, location, expires_at, why) in [
        (
            None,
            Some("global"),
            None,
            "a service account key names its project",
        ),
        (
            Some("kaeso-example"),
            None,
            None,
            "a service account key names its location",
        ),
        (
            Some("kaeso-example"),
            Some("global"),
            Some(now),
            "a service account key stores no expiry of its own",
        ),
        (
            Some("Not A Project"),
            Some("global"),
            None,
            "projects follow Google's rule",
        ),
        (
            Some("kaeso-example"),
            Some("us-central1.example.com"),
            None,
            "locations follow the platform's rule",
        ),
    ] {
        assert!(
            credentials::insert(
                &s.pg,
                &service_account(uuid::Uuid::now_v7(), project, location, expires_at)
            )
            .await
            .is_err(),
            "{why}"
        );
    }
    let row = credentials::sealed(&s.pg, org, sa).await.unwrap().unwrap();
    assert_eq!(row.location.as_deref(), Some("us-east5"));
    assert!(
        credentials::set_location(&s.pg, org, sa, "eu")
            .await
            .unwrap()
    );
    let moved = credentials::sealed(&s.pg, org, sa).await.unwrap().unwrap();
    assert_eq!(
        (moved.location.as_deref(), moved.revision),
        (Some("eu"), row.revision + 1),
        "a new location is a new revision, so its token is fetched again"
    );
    assert!(
        !credentials::set_location(&s.pg, org, account, "eu")
            .await
            .unwrap(),
        "an account has no location"
    );
    let regional = |id, location: Option<&'static str>| NewCredential {
        provider: "amazon-bedrock",
        last4: "0001",
        location,
        ..new(id, "api_key", None, None)
    };
    let bedrock = uuid::Uuid::now_v7();
    credentials::insert(&s.pg, &regional(bedrock, Some("eu-central-1")))
        .await
        .unwrap();
    assert!(
        credentials::insert(&s.pg, &regional(uuid::Uuid::now_v7(), Some("EU-CENTRAL-1")))
            .await
            .is_err(),
        "regions follow AWS's codes"
    );
    assert!(
        credentials::set_location(&s.pg, org, bedrock, "us-gov-west-1")
            .await
            .unwrap()
    );
    let moved = credentials::sealed(&s.pg, org, bedrock)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(moved.location.as_deref(), Some("us-gov-west-1"));
    let plain = uuid::Uuid::now_v7();
    credentials::insert(&s.pg, &regional(plain, None))
        .await
        .unwrap();
    assert!(
        !credentials::set_location(&s.pg, org, plain, "eu-central-1")
            .await
            .unwrap(),
        "an API key without a region gets none"
    );

    let account_id = "0123456789abcdef0123456789abcdef";
    let scoped = |id, account: Option<&'static str>, gateway: Option<&'static str>| NewCredential {
        provider: "cloudflare-ai-gateway",
        last4: "beef",
        account_id: account,
        gateway_id: gateway,
        ..new(id, "api_key", None, None)
    };
    let cf = uuid::Uuid::now_v7();
    credentials::insert(&s.pg, &scoped(cf, Some(account_id), Some("prod-eu")))
        .await
        .unwrap();
    for (account, gateway, why) in [
        (
            Some("0123456789ABCDEF0123456789ABCDEF"),
            None,
            "an account id is lowercase hex",
        ),
        (Some("1234"), None, "an account id is 32 characters"),
        (
            Some(account_id),
            Some("no spaces"),
            "a gateway id has no spaces",
        ),
        (None, Some("prod-eu"), "a gateway belongs to an account"),
    ] {
        assert!(
            credentials::insert(&s.pg, &scoped(uuid::Uuid::now_v7(), account, gateway))
                .await
                .is_err(),
            "{why}"
        );
    }
    let before = credentials::sealed(&s.pg, org, cf).await.unwrap().unwrap();
    assert_eq!(
        (before.account_id.as_deref(), before.gateway_id.as_deref()),
        (Some(account_id), Some("prod-eu"))
    );
    assert!(
        credentials::set_scope(&s.pg, org, cf, account_id, None)
            .await
            .unwrap()
    );
    let after = credentials::sealed(&s.pg, org, cf).await.unwrap().unwrap();
    assert_eq!(
        (after.gateway_id, after.revision),
        (None, before.revision + 1),
        "a new gateway is a new revision, so cached keys are read again"
    );
    assert!(
        !credentials::set_scope(&s.pg, org, account, account_id, None)
            .await
            .unwrap(),
        "only a key that names an account moves to another"
    );

    let endpoint = "https://example.openai.azure.com";
    let keyed = |id, endpoint: Option<&'static str>| NewCredential {
        provider: "azure",
        last4: "beef",
        endpoint,
        ..new(id, "api_key", None, None)
    };
    let azure = uuid::Uuid::now_v7();
    credentials::insert(&s.pg, &keyed(azure, Some(endpoint)))
        .await
        .unwrap();
    for (bad, why) in [
        (
            "https://Example.openai.azure.com",
            "an endpoint is kept lowercase",
        ),
        ("http://example.openai.azure.com", "an endpoint is https"),
        (
            "https://example.openai.azure.com/openai",
            "an endpoint has no path",
        ),
    ] {
        assert!(
            credentials::insert(&s.pg, &keyed(uuid::Uuid::now_v7(), Some(bad)))
                .await
                .is_err(),
            "{why}"
        );
    }
    assert!(
        credentials::insert(
            &s.pg,
            &NewCredential {
                endpoint: Some(endpoint),
                ..scoped(uuid::Uuid::now_v7(), Some(account_id), None)
            }
        )
        .await
        .is_err(),
        "a key names an account or an endpoint, not both"
    );
    let before = credentials::sealed(&s.pg, org, azure)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(before.endpoint.as_deref(), Some(endpoint));
    let other = "https://other.services.ai.azure.com";
    assert!(
        credentials::set_endpoint(&s.pg, org, azure, other)
            .await
            .unwrap()
    );
    let after = credentials::sealed(&s.pg, org, azure)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (after.endpoint.as_deref(), after.revision),
        (Some(other), before.revision + 1),
        "a new endpoint is a new revision, so cached keys are read again"
    );
    assert!(
        !credentials::set_endpoint(&s.pg, org, cf, other)
            .await
            .unwrap(),
        "only a key that names an endpoint moves to another"
    );

    let later = now + time::Duration::hours(1);
    let sealed = Sealed {
        ciphertext: &[4],
        nonce: &[5],
        wrapped_key: &[6],
        key_id: "k2",
    };
    let mut tx = s.pg.begin().await.unwrap();
    credentials::lock_refresh(&mut tx, account).await.unwrap();
    assert!(
        credentials::refreshed(&mut *tx, account, &sealed, later)
            .await
            .unwrap()
    );
    tx.commit().await.unwrap();
    let row = credentials::sealed(&s.pg, org, account)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (
            row.ciphertext,
            row.key_id.as_str(),
            row.expires_at,
            row.revision
        ),
        (vec![4], "k2", Some(later), 1),
        "a refresh keeps the revision, so what Kaeso learnt about the key stays"
    );

    credentials::sign_out(&s.pg, account, "signed_out")
        .await
        .unwrap();
    let row = credentials::sealed(&s.pg, org, account)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(row.auth_error.as_deref(), Some("signed_out"));
    assert!(
        !credentials::refreshed(&s.pg, account, &sealed, later)
            .await
            .unwrap(),
        "a signed-out account takes no refreshed tokens"
    );
    let listed = credentials::list(&s.pg, org).await.unwrap();
    let plan = listed.iter().find(|c| c.id == account).unwrap();
    assert_eq!(plan.account_label.as_deref(), Some("ada@example.com"));
    assert_eq!(plan.auth_method, "chatgpt");
    let key = listed.iter().find(|c| c.id == sa).unwrap();
    assert_eq!(
        (key.project.as_deref(), key.location.as_deref()),
        (Some("kaeso-example"), Some("eu"))
    );

    let again = new(account, "chatgpt", Some(later), Some("ada@example.com"));
    assert!(credentials::replace(&s.pg, &again).await.unwrap());
    let row = credentials::sealed(&s.pg, org, account)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (row.auth_error, row.revision),
        (None, 2),
        "signing in again clears the error"
    );
    s.cleanup().await;
}

#[tokio::test]
async fn the_agent_host_id_is_chosen_once_per_install() {
    let s = TestServices::start().await;
    sqlx::query(
        "INSERT INTO instance_settings (org_creation, metadata_retention_days, content_retention_days, \
         max_metadata_retention_days, max_content_retention_days) VALUES ('everyone', 30, 30, 30, 30)",
    )
    .execute(&s.pg)
    .await
    .unwrap();
    let first = "urn:uuid:5f0c6f42-8f0e-4d2b-9a57-1e7c2d9b3a10";
    let second = "urn:uuid:0e2b4c6d-1a3f-4b5c-8d7e-9f0a1b2c3d4e";
    let chosen = kaeso_store::pg::instance::agent_host_id(&s.pg, first)
        .await
        .unwrap();
    assert_eq!(chosen, first);
    let again = kaeso_store::pg::instance::agent_host_id(&s.pg, second)
        .await
        .unwrap();
    assert_eq!(again, first);
    s.cleanup().await;
}

#[tokio::test]
async fn a_device_attempt_is_locked_kept_and_used_up_by_its_id() {
    use kaeso_store::pg::tokens::{self, NewToken, TokenKind};
    let s = TestServices::start().await;
    let now = time::OffsetDateTime::now_utc()
        .replace_nanosecond(0)
        .unwrap();
    let token = |kind, hash: &'static [u8]| NewToken {
        kind,
        hash,
        user_id: None,
        email: None,
        data: serde_json::json!({ "interval": 5 }),
        expires_at: now + time::Duration::minutes(10),
    };
    let device = tokens::insert(&s.pg, token(TokenKind::ProviderDevice, b"device"))
        .await
        .unwrap();
    let link = tokens::insert(&s.pg, token(TokenKind::MagicLink, b"link"))
        .await
        .unwrap();

    let mut tx = s.pg.begin().await.unwrap();
    let found = tokens::lock_attempt(&mut tx, device, now)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(found.kind, "provider_device");
    assert_eq!(found.token.data["interval"], 5);
    tokens::keep_data(&mut *tx, device, &serde_json::json!({ "interval": 10 }))
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let mut conn = s.pg.acquire().await.unwrap();
    assert!(
        tokens::lock_attempt(&mut conn, link, now)
            .await
            .unwrap()
            .is_none(),
        "only sign-in attempts of provider accounts are found by id"
    );
    let kept = tokens::lock_attempt(&mut conn, device, now)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(kept.token.data["interval"], 10);
    assert!(
        tokens::lock_attempt(&mut conn, device, now + time::Duration::minutes(10))
            .await
            .unwrap()
            .is_none(),
        "an expired attempt is gone"
    );
    assert!(tokens::use_up(&mut *conn, device, now).await.unwrap());
    assert!(!tokens::use_up(&mut *conn, device, now).await.unwrap());
    assert!(
        tokens::lock_attempt(&mut conn, device, now)
            .await
            .unwrap()
            .is_none()
    );
    drop(conn);
    s.cleanup().await;
}

#[tokio::test]
async fn a_grok_account_can_lose_its_api_access() {
    use kaeso_store::pg::credentials::{self, NewCredential};
    let s = TestServices::start().await;
    let org = uuid::Uuid::now_v7();
    kaeso_store::pg::orgs::insert(&s.pg, org, "Acme", 30, 30)
        .await
        .unwrap();
    let now = time::OffsetDateTime::now_utc();
    let new = |id, auth_method| NewCredential {
        id,
        org_id: org,
        provider: "xai",
        name: "Grok",
        ciphertext: &[1],
        nonce: &[2],
        wrapped_key: &[3],
        key_id: "k1",
        last4: "",
        created_by_kind: "system",
        created_by_id: None,
        auth_method,
        expires_at: Some(now),
        account_label: Some("ada@example.com"),
        project: None,
        location: None,
        account_id: None,
        gateway_id: None,
        endpoint: None,
    };
    let grok = uuid::Uuid::now_v7();
    credentials::insert(&s.pg, &new(grok, "grok"))
        .await
        .unwrap();
    assert!(
        credentials::insert(&s.pg, &new(uuid::Uuid::now_v7(), "password"))
            .await
            .is_err()
    );
    credentials::sign_out(&s.pg, grok, "no_api_access")
        .await
        .unwrap();
    let row = credentials::sealed(&s.pg, org, grok)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (row.auth_method.as_str(), row.auth_error.as_deref()),
        ("grok", Some("no_api_access"))
    );
    assert!(
        credentials::sign_out(&s.pg, grok, "forgotten")
            .await
            .is_err(),
        "an account stops only for a known reason"
    );
    s.cleanup().await;
}

async fn database_of(s: &TestServices) -> (sqlx::PgConnection, String) {
    use secrecy::ExposeSecret;
    use sqlx::Connection;
    let mut admin = sqlx::PgConnection::connect(s.pg_url.expose_secret())
        .await
        .unwrap();
    let database = sqlx::query_scalar("SELECT current_database()")
        .fetch_one(&mut admin)
        .await
        .unwrap();
    (admin, database)
}

async fn new_sessions_read_only(admin: &mut sqlx::PgConnection, database: &str, read_only: bool) {
    let change = if read_only {
        "SET default_transaction_read_only = on"
    } else {
        "RESET default_transaction_read_only"
    };
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        "ALTER DATABASE \"{database}\" {change}"
    )))
    .execute(admin)
    .await
    .unwrap();
}

// A refused write, or a new connection that finds its server read-only, makes every pool in the
// process check its older connections. A test that expects its own first write to be refused can't
// overlap either in another test, so each test that causes one holds this.
static REFUSALS: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

// A standby still answers, and would serve reads, until a write is refused on it.
#[tokio::test]
async fn a_pool_and_its_locks_keep_no_connection_to_a_server_that_takes_no_writes() {
    let _alone = REFUSALS.lock().await;
    let s = TestServices::start().await;
    let (mut admin, database) = database_of(&s).await;
    new_sessions_read_only(&mut admin, &database, true).await;
    let pool = kaeso_store::pg::connect(&s.pg_url, 2, TCP).unwrap();
    let err = kaeso_store::pg::ping(&pool).await.unwrap_err();
    assert!(
        matches!(err, StoreError::Postgres(sqlx::Error::PoolTimedOut)),
        "{err:?}"
    );
    let id = kaeso_store::pg::locks::JOBS_BASE + 97;
    let locked = kaeso_store::pg::try_with_advisory_lock(&pool, id, || async { Ok(()) })
        .await
        .unwrap_err();
    assert!(locked.is_unavailable(), "{locked:?}");
    new_sessions_read_only(&mut admin, &database, false).await;
    sqlx::raw_sql("CREATE TABLE written (x int)")
        .execute(&pool)
        .await
        .unwrap();
    pool.close().await;
    s.cleanup().await;
}

#[tokio::test]
async fn a_write_refused_as_read_only_replaces_every_connection_opened_before_it() {
    let _alone = REFUSALS.lock().await;
    let s = TestServices::start().await;
    let pool = kaeso_store::pg::connect(&s.pg_url, 3, TCP).unwrap();
    let mut held = Vec::new();
    for _ in 0..3 {
        held.push(pool.acquire().await.unwrap());
    }
    for conn in &mut held {
        sqlx::raw_sql("SET default_transaction_read_only = on")
            .execute(&mut **conn)
            .await
            .unwrap();
    }
    drop(held);
    let refused: StoreError = sqlx::raw_sql("CREATE TABLE refused (x int)")
        .execute(&pool)
        .await
        .unwrap_err()
        .into();
    assert!(refused.is_unavailable(), "{refused:?}");
    assert!(!refused.lost_connection(), "the server carried out nothing");
    for n in 1..=3 {
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "CREATE TABLE written_{n} (x int)"
        )))
        .execute(&pool)
        .await
        .unwrap_or_else(|e| panic!("write {n} reached a read-only connection: {e}"));
    }
    pool.close().await;
    s.cleanup().await;
}

async fn idle_reaches(pool: &sqlx::PgPool, n: usize) {
    let back = tokio::time::timeout(Duration::from_secs(5), async {
        while pool.num_idle() < n {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await;
    assert!(back.is_ok(), "{n} connections back in the pool");
}

// Older connections may reach different servers, as when the address already led some of them
// to the new primary before the old one came back as a standby: a writable one passing the check
// must not leave a read-only one in the pool.
#[tokio::test]
async fn a_writable_older_connection_leaves_no_read_only_one_in_the_pool() {
    let _alone = REFUSALS.lock().await;
    let s = TestServices::start().await;
    let pool = kaeso_store::pg::connect(&s.pg_url, 3, kaeso_store::pg::Tcp::default()).unwrap();
    let mut standby = pool.acquire().await.unwrap();
    let primary = pool.acquire().await.unwrap();
    let mut also_standby = pool.acquire().await.unwrap();
    for conn in [&mut standby, &mut also_standby] {
        sqlx::raw_sql("SET default_transaction_read_only = on")
            .execute(&mut **conn)
            .await
            .unwrap();
    }
    // The idle queue hands connections out in the order they came back.
    for (n, conn) in [standby, primary, also_standby].into_iter().enumerate() {
        drop(conn);
        idle_reaches(&pool, n + 1).await;
    }
    let refused = StoreError::from(
        sqlx::raw_sql("CREATE TABLE refused (x int)")
            .execute(&pool)
            .await
            .unwrap_err(),
    );
    assert!(refused.is_unavailable(), "{refused:?}");
    idle_reaches(&pool, 3).await;
    let read: i32 = sqlx::query_scalar("SELECT 1")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(read, 1);
    idle_reaches(&pool, 3).await;
    sqlx::raw_sql("CREATE TABLE written (x int)")
        .execute(&pool)
        .await
        .unwrap_or_else(|e| panic!("the write reached the other read-only connection: {e}"));
    pool.close().await;
    s.cleanup().await;
}

// A server that stops reading what it is sent, so the statement can't be sent whole; the kernel
// keeps it waiting for good unless the user timeout bounds it.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_statement_its_server_stops_taking_in_fails_within_the_tcp_user_timeout() {
    use secrecy::ExposeSecret;
    let s = TestServices::start().await;
    let proxy =
        kaeso_testkit::faults::FaultProxy::start(&kaeso_testkit::services::postgres_url()).await;
    let url = secrecy::SecretString::from(proxy.url(s.pg_url.expose_secret()));
    let tcp = kaeso_store::pg::Tcp {
        keepalive: Some(Duration::from_secs(1)),
        user_timeout: Some(Duration::from_secs(2)),
    };
    let pool = kaeso_store::pg::connect(&url, 1, tcp).unwrap();
    let mut conn = pool.acquire().await.unwrap();
    proxy.pause();
    // Larger than what the kernels and the pool's socket buffer between them.
    let long = "x".repeat(32 * 1024 * 1024);
    let started = std::time::Instant::now();
    let sent = tokio::time::timeout(
        Duration::from_secs(20),
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!("SELECT length('{long}')"))).execute(&mut *conn),
    )
    .await
    .expect("the statement its server stopped taking in ended");
    drop(conn);
    let err = StoreError::from(sent.unwrap_err());
    assert!(err.lost_connection() && err.is_unavailable(), "{err:?}");
    assert!(
        started.elapsed() < Duration::from_secs(8),
        "took {:?}",
        started.elapsed()
    );
    proxy.pass();
    kaeso_store::pg::ping(&pool).await.unwrap();
    pool.close().await;
    s.cleanup().await;
}
