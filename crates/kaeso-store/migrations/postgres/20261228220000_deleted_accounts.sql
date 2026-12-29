-- Deleting an account keeps its row without a name or an address, so nothing cascades from it. What
-- earlier deletions left behind: the identity provider's entry, which kept the person's id there
-- taken, their place in the groups it pushes, their own limits, what they chose to be told, and
-- keys that wait for them or that they provisioned, which nobody can claim.
DELETE FROM scim_users s USING users u WHERE u.id = s.user_id AND u.state = 'deleted';
DELETE FROM org_group_members m USING users u WHERE u.id = m.user_id AND u.state = 'deleted';
DELETE FROM limits l USING users u WHERE u.id = l.user_id AND u.state = 'deleted';
DELETE FROM notification_settings n USING users u WHERE u.id = n.user_id AND u.state = 'deleted';
DELETE FROM notification_mutes n USING users u WHERE u.id = n.user_id AND u.state = 'deleted';
DELETE FROM notification_digest n USING users u WHERE u.id = n.user_id AND u.state = 'deleted';
DELETE FROM notifications_sent n USING users u WHERE u.id = n.user_id AND u.state = 'deleted';
UPDATE key_provisions k SET revoked_at = now() FROM users u
    WHERE u.id IN (k.user_id, k.issued_by) AND u.state = 'deleted'
    AND k.claimed_at IS NULL AND k.revoked_at IS NULL AND k.expires_at > now();
