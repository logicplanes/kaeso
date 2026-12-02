-- A Message Batch (`/v1/messages/batches`) carries its requests in the call that creates it, so
-- it has no input file.
ALTER TABLE batches ALTER COLUMN input_file_id DROP NOT NULL;
