-- A shared link's address can be copied again: its token is kept sealed with the master key beside
-- the hash that opens it. Links from before keep only the hash, and a gateway from before writes
-- none of these columns.
ALTER TABLE shared_links
    ADD COLUMN token_ciphertext bytea,
    ADD COLUMN token_nonce bytea,
    ADD COLUMN token_wrapped_key bytea,
    ADD COLUMN token_key_id text,
    ADD COLUMN hide_organization boolean NOT NULL DEFAULT false,
    -- All a snapshot's maker could see when it was made. `snapshot` holds what the link shows of
    -- it, which every gateway reads, so what a link shows can change without its numbers changing.
    ADD COLUMN kept jsonb,
    ADD CONSTRAINT shared_links_token_sealed CHECK (
        (token_ciphertext IS NULL) = (token_key_id IS NULL)
        AND (token_nonce IS NULL) = (token_key_id IS NULL)
        AND (token_wrapped_key IS NULL) = (token_key_id IS NULL)
    );

-- A link to a person's usage took its title from their name, which can be their address.
UPDATE shared_links l SET title = 'A member''s usage'
FROM users u
WHERE u.id = l.member_id AND l.kind = 'member'
    AND (strpos(lower(l.title), lower(u.email)) > 0
        OR (strpos(u.name, '@') > 0 AND strpos(l.title, u.name) > 0));
