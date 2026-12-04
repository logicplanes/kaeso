-- The usage report needs an instance admin's consent (§ 25 TDDDG): nothing is sent until one
-- agrees or the configuration turns it on, and a choice holds only for the report schema it was
-- given for (`consent_schema`). The report carries no install id, and the week's wait before the
-- first report went with the opt-out, so every earlier choice starts over as undecided.
ALTER TABLE usage_report
    DROP COLUMN install_id,
    DROP COLUMN started_at,
    DROP COLUMN notice_closed_at,
    ADD COLUMN consent_schema smallint,
    ALTER COLUMN enabled SET DEFAULT false;
UPDATE usage_report SET enabled = false, consent_schema = NULL, last_report = last_report - 'install_id';
ALTER TABLE usage_report
    ADD CONSTRAINT usage_report_consent_has_schema CHECK (NOT enabled OR consent_schema IS NOT NULL);
