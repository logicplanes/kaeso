-- Every write of counted usage carries an id, recorded in the write's own transaction: a write
-- sent again (after an answer that never came, or from the spool of a gateway that stopped while
-- PostgreSQL was unreachable) adds nothing once its id is here.
CREATE TABLE usage_writes (
    id uuid PRIMARY KEY,
    written_at timestamptz NOT NULL
);

CREATE INDEX usage_writes_written_at ON usage_writes (written_at);
