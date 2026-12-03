use kaeso_store::StoreError;
use kaeso_store::clickhouse::ClickHouse;
use kaeso_store::clickhouse::feedback::{self as store, FeedbackRow};
use kaeso_store::clickhouse::logs as log_store;
use serde::Deserialize;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::state::AppState;

pub const DEFAULT_NAME: &str = "score";
pub const COMMENT_CHARS: usize = 2000;
pub const USER_CHARS: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, ToSchema)]
#[serde(untagged)]
#[schema(description = "A score: a number from 0 to 1, or `true` or `false`.")]
pub enum Score {
    #[doc = "`true` counts as 1 and `false` as 0."]
    Boolean(bool),
    #[doc = "A number from 0 to 1."]
    Number(f64),
}

impl Score {
    pub fn value(self) -> Option<f64> {
        match self {
            Score::Boolean(b) => Some(if b { 1.0 } else { 0.0 }),
            Score::Number(n) if (0.0..=1.0).contains(&n) => Some(n),
            Score::Number(_) => None,
        }
    }

    pub fn kind(self) -> &'static str {
        match self {
            Score::Boolean(_) => "boolean",
            Score::Number(_) => "number",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Author {
    Key(Uuid),
    User(Uuid),
    ServiceAccount(Uuid),
}

impl Author {
    fn parts(self) -> (&'static str, Uuid) {
        match self {
            Author::Key(id) => ("key", id),
            Author::User(id) => ("user", id),
            Author::ServiceAccount(id) => ("service_account", id),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Feedback {
    pub name: String,
    pub score: Score,
    pub comment: String,
    pub end_user: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Invalid {
    Score,
    Name,
    Comment,
    User,
}

impl Invalid {
    pub fn param(self) -> &'static str {
        match self {
            Invalid::Score => "score",
            Invalid::Name => "name",
            Invalid::Comment => "comment",
            Invalid::User => "user",
        }
    }

    pub fn message(self) -> &'static str {
        match self {
            Invalid::Score => "`score` must be a number from 0 to 1, `true` or `false`.",
            Invalid::Name => {
                "`name` must be 1 to 64 lowercase letters, digits, `.`, `_`, `:` or `-`."
            }
            Invalid::Comment => "`comment` must be a string of at most 2000 characters.",
            Invalid::User => "`user` must be a string of at most 256 characters.",
        }
    }
}

pub fn valid_name(name: &str) -> bool {
    crate::model_api::pipeline::valid_tag(name)
}

pub fn check(
    score: Score,
    name: Option<String>,
    comment: Option<String>,
    end_user: Option<String>,
) -> Result<Feedback, Invalid> {
    score.value().ok_or(Invalid::Score)?;
    let name = name.unwrap_or_else(|| DEFAULT_NAME.to_owned());
    if !valid_name(&name) {
        return Err(Invalid::Name);
    }
    let comment = comment.unwrap_or_default();
    if comment.chars().count() > COMMENT_CHARS {
        return Err(Invalid::Comment);
    }
    let end_user = end_user.unwrap_or_default();
    if end_user.chars().count() > USER_CHARS {
        return Err(Invalid::User);
    }
    Ok(Feedback {
        name,
        score,
        comment,
        end_user,
    })
}

/// A logged request a score can be given to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scored {
    pub request_id: Uuid,
    pub org_id: Uuid,
    pub project_id: Uuid,
    pub started_at: OffsetDateTime,
    pub expires_at: OffsetDateTime,
}

impl From<&log_store::LogRow> for Scored {
    fn from(r: &log_store::LogRow) -> Self {
        Scored {
            request_id: r.request_id,
            org_id: r.org_id,
            project_id: r.project_id,
            started_at: r.started_at,
            expires_at: r.expires_at,
        }
    }
}

/// The request in the project's log, or among the entries still waiting to be written to it,
/// so an app can score a request as soon as it has its reply.
pub async fn request(
    state: &AppState,
    ch: &ClickHouse,
    org: Uuid,
    project: Uuid,
    request: Uuid,
) -> Result<Option<Scored>, StoreError> {
    if let Some(row) = log_store::get(ch, org, project, request).await? {
        return Ok(Some(Scored::from(&row)));
    }
    if let Some(waiting) = state.logs.waiting(org, project, request) {
        return Ok(Some(waiting));
    }
    // An entry stops waiting only once its insert has returned, so one written since the first
    // read is there now.
    Ok(log_store::get(ch, org, project, request)
        .await?
        .map(|row| Scored::from(&row)))
}

fn row(
    of: &Scored,
    f: &Feedback,
    author: Author,
    now: OffsetDateTime,
    deleted: bool,
) -> FeedbackRow {
    let (author_kind, author_id) = author.parts();
    FeedbackRow {
        request_id: of.request_id,
        org_id: of.org_id,
        project_id: of.project_id,
        started_at: of.started_at,
        name: f.name.clone(),
        score: f.score.value().unwrap_or_default(),
        kind: f.score.kind().to_owned(),
        comment: f.comment.clone(),
        end_user: f.end_user.clone(),
        author_kind: author_kind.to_owned(),
        author_id,
        updated_at: now,
        deleted,
        expires_at: of.expires_at,
    }
}

// ClickHouse keeps `updated_at` to the microsecond, so an answer says the time a later read will.
fn now(state: &AppState) -> OffsetDateTime {
    let now = state.clock.now();
    now.replace_nanosecond(now.nanosecond() / 1_000 * 1_000)
        .unwrap_or(now)
}

pub async fn set(
    state: &AppState,
    ch: &ClickHouse,
    of: &Scored,
    f: &Feedback,
    author: Author,
) -> Result<FeedbackRow, StoreError> {
    let row = row(of, f, author, now(state), false);
    store::write(ch, &row).await?;
    Ok(row)
}

/// Removes a request's score of this name; `false` when it has none.
pub async fn remove(
    state: &AppState,
    ch: &ClickHouse,
    of: &Scored,
    name: &str,
    author: Author,
) -> Result<bool, StoreError> {
    let Some(old) = store::get(ch, of.org_id, of.project_id, of.request_id, name).await? else {
        return Ok(false);
    };
    let (author_kind, author_id) = author.parts();
    store::write(
        ch,
        &FeedbackRow {
            comment: String::new(),
            end_user: String::new(),
            author_kind: author_kind.to_owned(),
            author_id,
            updated_at: now(state),
            deleted: true,
            ..old
        },
    )
    .await?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::{Invalid, Score, check};

    #[test]
    fn a_score_is_a_number_from_0_to_1_or_a_boolean() {
        assert_eq!(Score::Boolean(true).value(), Some(1.0));
        assert_eq!(Score::Boolean(false).value(), Some(0.0));
        assert_eq!(Score::Number(0.25).value(), Some(0.25));
        for bad in [-0.1, 1.01, f64::NAN, f64::INFINITY] {
            assert_eq!(
                check(Score::Number(bad), None, None, None),
                Err(Invalid::Score)
            );
        }
        let read: Score = serde_json::from_str("true").unwrap();
        assert_eq!(read.kind(), "boolean");
        let read: Score = serde_json::from_str("1").unwrap();
        assert_eq!(read.kind(), "number");
    }

    #[test]
    fn a_name_defaults_to_score_and_long_text_is_refused() {
        let ok = check(Score::Number(1.0), None, None, None).unwrap();
        assert_eq!(ok.name, "score");
        assert_eq!(
            check(Score::Number(1.0), Some("Has Space".into()), None, None),
            Err(Invalid::Name)
        );
        assert_eq!(
            check(Score::Number(1.0), None, Some("x".repeat(2001)), None),
            Err(Invalid::Comment)
        );
        assert_eq!(
            check(Score::Number(1.0), None, None, Some("x".repeat(257))),
            Err(Invalid::User)
        );
    }
}
