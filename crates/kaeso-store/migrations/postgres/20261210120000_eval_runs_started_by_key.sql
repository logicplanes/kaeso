-- The key an eval was started with, so its model calls keep that key's model access, limits and
-- budgets instead of its owner's. Keys are archived, never deleted, so the run outlives no key.
ALTER TABLE eval_runs
    ADD COLUMN started_by_key uuid REFERENCES api_keys (id) ON DELETE CASCADE;
