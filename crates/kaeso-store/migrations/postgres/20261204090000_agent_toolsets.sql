-- The toolsets an agent turned on with Kaeso's MCP server's `enable_toolsets`, beyond the core
-- tools every agent gets. They stay on for that agent, in every session of its client.
CREATE TABLE agent_toolsets (
    agent_id uuid PRIMARY KEY REFERENCES agents (id) ON DELETE CASCADE,
    toolsets text[] NOT NULL DEFAULT '{}',
    updated_at timestamptz NOT NULL
);
