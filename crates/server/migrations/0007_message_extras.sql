-- Arama, sabitleme, kayıtlı mesajlar, iletme, anket, bağlantı önizlemesi ve gruplar (11. gün)

ALTER TABLE messages
    ADD COLUMN pinned_at  TIMESTAMPTZ,
    ADD COLUMN forwarded  BOOLEAN NOT NULL DEFAULT false,
    -- ı/I/İ/i aynı sayılır (shared::search_key gibi). Kelime başından eşleşir: "topl" → "toplantı"
    ADD COLUMN search     TSVECTOR GENERATED ALWAYS AS (to_tsvector('simple', translate(content, 'Iıİ', 'iii'))) STORED;
CREATE INDEX messages_search_idx ON messages USING GIN (search);
CREATE INDEX messages_pinned_idx ON messages (COALESCE(channel_id, conversation_id), pinned_at) WHERE pinned_at IS NOT NULL;

CREATE TABLE bookmarks (
    user_id     UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    message_id  UUID NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, message_id)
);

-- Anketin sorusu mesajın metnidir.
CREATE TABLE polls (
    message_id  UUID PRIMARY KEY REFERENCES messages(id) ON DELETE CASCADE,
    multiple    BOOLEAN NOT NULL DEFAULT false,
    closes_at   TIMESTAMPTZ
);
CREATE TABLE poll_options (
    message_id  UUID NOT NULL REFERENCES polls(message_id) ON DELETE CASCADE,
    position    INTEGER NOT NULL,
    text        TEXT NOT NULL,
    PRIMARY KEY (message_id, position)
);
CREATE TABLE poll_votes (
    message_id  UUID NOT NULL,
    position    INTEGER NOT NULL,
    user_id     UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (message_id, position, user_id),
    FOREIGN KEY (message_id, position) REFERENCES poll_options(message_id, position) ON DELETE CASCADE
);

CREATE TABLE link_previews (
    message_id   UUID NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
    position     INTEGER NOT NULL,
    url          TEXT NOT NULL,
    title        TEXT NOT NULL,
    description  TEXT,
    site_name    TEXT,
    -- /uploads/previews/...
    image_url    TEXT,
    PRIMARY KEY (message_id, position)
);

-- Gruba sonradan eklenen kişi için önceki mesajlar okunmamış sayılmasın.
ALTER TABLE conversation_members ADD COLUMN joined_at TIMESTAMPTZ NOT NULL DEFAULT '-infinity';
ALTER TABLE conversation_members ALTER COLUMN joined_at SET DEFAULT now();
