-- A sign-in a device without a browser starts (RFC 8628): it holds the device code and polls,
-- while its user types the user code into the console and decides there. Such a request has no
-- redirect address and no PKCE challenge; `agent_id` is the agent the approval created.
ALTER TABLE agent_requests
    ALTER COLUMN redirect_uri DROP NOT NULL,
    ALTER COLUMN code_challenge DROP NOT NULL,
    ADD COLUMN device_hash bytea UNIQUE,
    ADD COLUMN user_code_hash bytea UNIQUE,
    ADD COLUMN agent_id uuid REFERENCES agents (id) ON DELETE CASCADE,
    ADD COLUMN denied_at timestamptz,
    ADD COLUMN polled_at timestamptz,
    ADD CONSTRAINT agent_requests_device CHECK (
        (device_hash IS NULL) = (user_code_hash IS NULL)
        AND (device_hash IS NULL) = (redirect_uri IS NOT NULL AND code_challenge IS NOT NULL)
    );
