-- Every update installs by itself in the update window now. The column stays for gateways of earlier
-- versions while a rolling update still runs one. An install that took updates by hand starts with the
-- next window, not one that is already open, since it was just updated.
UPDATE update_settings SET mode = 'automatic', auto_window_at = now() WHERE mode = 'manual';
ALTER TABLE update_settings ALTER COLUMN mode SET DEFAULT 'automatic';
