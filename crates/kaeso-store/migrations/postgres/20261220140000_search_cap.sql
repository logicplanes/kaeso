-- How many searches Kaeso lets a web search run when a spend budget applies and the app sent no
-- cap (`max_uses`, `max_tool_calls`): Kaeso sets it on the request and holds that worst case.
-- 0 sets none, and such a request is refused as before.
ALTER TABLE projects ADD COLUMN search_cap smallint NOT NULL DEFAULT 5
    CONSTRAINT projects_search_cap_range CHECK (search_cap BETWEEN 0 AND 50);
