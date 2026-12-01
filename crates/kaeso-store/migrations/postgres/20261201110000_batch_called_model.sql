-- The model id a batch's catalogue entry called when its file was uploaded, which an organization's
-- limit names; `upstream_model` is the id the provider knows it by. Empty on files and batches
-- from before, which count under `upstream_model`.
ALTER TABLE batch_files ADD COLUMN called_model text;
ALTER TABLE batches ADD COLUMN called_model text;
