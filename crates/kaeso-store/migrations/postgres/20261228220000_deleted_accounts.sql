-- Deleting an account keeps its row without a name or an address, so nothing cascades from it. What
-- earlier deletions left behind: the identity provider's entry, which kept the person's id there
-- taken, and the person's own limits.
DELETE FROM scim_users s USING users u WHERE u.id = s.user_id AND u.state = 'deleted';
DELETE FROM limits l USING users u WHERE u.id = l.user_id AND u.state = 'deleted';
