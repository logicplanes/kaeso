-- A Message Batch (`/v1/messages/batches`) carries its requests in the call that creates it, so
-- it has no input file.
ALTER TABLE batches ALTER COLUMN input_file_id DROP NOT NULL;

-- Until when one gateway reads an ended Message Batch's results to record them, so two gateways
-- don't read the same results at once.
ALTER TABLE batches ADD COLUMN settling_until timestamptz;

-- The results of a Message Batch already recorded as requests, so settling that stops halfway
-- records only the rest when it starts again. The hourly cleanup drops them once the batch is
-- settled, when no more are noted.
CREATE TABLE batch_results_recorded (
    batch_id uuid NOT NULL REFERENCES batches (id) ON DELETE CASCADE,
    custom_id text NOT NULL,
    PRIMARY KEY (batch_id, custom_id)
);
