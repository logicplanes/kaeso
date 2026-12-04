-- Feedback people send from the console to Kaeso's maintainers, through the release server. One row:
-- the instance admins' switch and the install's signing key, which is all the release server knows
-- the install by. The key is made at the first feedback; its seed is sealed with the master key like
-- other secrets.
CREATE TABLE kaeso_feedback (
    id smallint PRIMARY KEY DEFAULT 1 CHECK (id = 1),
    enabled boolean NOT NULL DEFAULT true,
    public_key bytea CHECK (octet_length(public_key) = 32),
    ciphertext bytea,
    nonce bytea,
    wrapped_key bytea,
    key_id text,
    registered_at timestamptz,
    closed_until timestamptz,
    last_sent_at timestamptz,
    updated_at timestamptz NOT NULL DEFAULT now(),
    CHECK (
        (public_key IS NULL AND ciphertext IS NULL AND nonce IS NULL AND wrapped_key IS NULL
            AND key_id IS NULL AND registered_at IS NULL)
        OR (public_key IS NOT NULL AND ciphertext IS NOT NULL AND nonce IS NOT NULL
            AND wrapped_key IS NOT NULL AND key_id IS NOT NULL)
    )
);

INSERT INTO kaeso_feedback (id) VALUES (1);
