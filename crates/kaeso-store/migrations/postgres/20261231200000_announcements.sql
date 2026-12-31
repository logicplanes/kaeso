-- What Kaeso's maintainers announce, as signed documents fetched beside the release list, and who has
-- seen which: each person sees one once, on all their devices. One row holds the instance admins'
-- switch and what was read last. An announcement goes on its last day, with its pictures and with who
-- saw it; one that was taken back leaves its id until then, so an older list can't bring it back.
CREATE TABLE announcement_settings (
    id smallint PRIMARY KEY DEFAULT 1 CHECK (id = 1),
    enabled boolean NOT NULL DEFAULT true,
    etag text,
    read_by text,
    updated_at timestamptz NOT NULL DEFAULT now()
);

INSERT INTO announcement_settings (id) VALUES (1);

CREATE TABLE announcements (
    id uuid PRIMARY KEY,
    ends_at timestamptz NOT NULL,
    withdrawn boolean NOT NULL DEFAULT false,
    listed boolean NOT NULL DEFAULT true,
    starts_at timestamptz,
    from_version text,
    picture text,
    words jsonb,
    CHECK (withdrawn = (starts_at IS NULL)),
    CHECK (withdrawn = (from_version IS NULL)),
    CHECK (withdrawn = (words IS NULL))
);

CREATE TABLE announcement_pictures (
    announcement_id uuid NOT NULL REFERENCES announcements (id) ON DELETE CASCADE,
    hash text NOT NULL CHECK (hash ~ '^[0-9a-f]{64}$'),
    content_type text NOT NULL CHECK (content_type IN ('image/png', 'image/jpeg', 'image/webp')),
    data bytea NOT NULL CHECK (octet_length(data) BETWEEN 1 AND 524288),
    PRIMARY KEY (announcement_id, hash)
);

CREATE TABLE announcement_seen (
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    announcement_id uuid NOT NULL REFERENCES announcements (id) ON DELETE CASCADE,
    PRIMARY KEY (user_id, announcement_id)
);
CREATE INDEX announcement_seen_announcement ON announcement_seen (announcement_id);
