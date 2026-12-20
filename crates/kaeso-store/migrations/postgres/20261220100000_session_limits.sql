-- Limits of each agent session: budgets over a session's life, the tool calls its models make and
-- how long it runs. An earlier gateway can't read the new period or kinds and refuses the
-- project's requests while a rolling update still runs it, rather than counting a session's
-- limit against the whole project.
ALTER TABLE limits
    DROP CONSTRAINT limits_kind_check,
    ADD CONSTRAINT limits_kind_check CHECK (kind IN
        ('request_rate', 'token_rate', 'token_budget', 'spend_budget', 'tool_call_rate', 'request_budget',
         'tool_call_budget', 'duration')),
    DROP CONSTRAINT limits_period_check,
    ADD CONSTRAINT limits_period_check CHECK (period IN ('minute', 'hour', 'day', 'week', 'month', 'total', 'session')),
    DROP CONSTRAINT limits_alerts_only_for_budgets,
    ADD CONSTRAINT limits_alerts_only_for_budgets CHECK
        (kind IN ('token_budget', 'spend_budget', 'request_budget', 'tool_call_budget', 'duration')
         OR cardinality(alert_thresholds) = 0),
    ADD CONSTRAINT limits_per_session_kinds CHECK
        (kind NOT IN ('tool_call_budget', 'duration') OR period = 'session');
