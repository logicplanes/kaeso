-- The project guardrails that checked an input file's lines when it was uploaded. A batch takes
-- the file only while the project's request guardrails are all among them; NULL for files
-- uploaded before Kaeso noted them, and for output files.
ALTER TABLE batch_files ADD COLUMN guarded_by uuid[];

-- A gateway that records a batch's results sets accounted_at as it takes the settling_until
-- lease, and clears the lease once every result is recorded: a batch is settled when accounted_at
-- is set and settling_until is not. Earlier gateways record a whole batch right after setting
-- accounted_at where it is NULL, so they leave a batch alone while it is being recorded.
CREATE INDEX batches_settling ON batches (created_at) WHERE settling_until IS NOT NULL;
