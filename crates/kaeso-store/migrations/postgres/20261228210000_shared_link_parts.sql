-- What a shared link leaves out of its page, and whether whoever made or last changed it was shown
-- what the page has beyond sums: which project uses which model, and the days of each member and
-- key. A link from before was made without that, so it shows neither until somebody changes it.
ALTER TABLE shared_links
    ADD COLUMN leave_out text[] NOT NULL DEFAULT '{}',
    ADD COLUMN detailed boolean NOT NULL DEFAULT false;
