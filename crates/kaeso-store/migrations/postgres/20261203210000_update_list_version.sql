-- The gateway version that read the release list `etag` belongs to. Another version reads the list whole
-- once, since an earlier one dropped what it couldn't read, such as a release's artwork in a newer style.
ALTER TABLE update_settings ADD COLUMN etag_version text;
