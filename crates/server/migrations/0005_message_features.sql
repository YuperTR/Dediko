-- Yanıt, anma, tepki, dosya ve okunma durumu.

ALTER TABLE messages
    ADD COLUMN reply_to          UUID REFERENCES messages(id) ON DELETE SET NULL,
    -- Anılan kullanıcılar (yanıtlanan mesajın yazarı dahil)
    ADD COLUMN mentions          UUID[] NOT NULL DEFAULT '{}',
    ADD COLUMN mentions_everyone BOOLEAN NOT NULL DEFAULT false;
CREATE INDEX messages_reply_idx ON messages (reply_to) WHERE reply_to IS NOT NULL;

CREATE TABLE reactions (
    message_id UUID NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
    user_id    UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    emoji      TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (message_id, emoji, user_id)
);

-- Dosya önce yüklenir (message_id boş), mesaj gönderilince ona bağlanır.
-- Dosyanın kendisi: UPLOAD_DIR/files/{id}
CREATE TABLE attachments (
    id           UUID PRIMARY KEY,
    uploader_id  UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    message_id   UUID REFERENCES messages(id) ON DELETE CASCADE,
    position     INTEGER NOT NULL DEFAULT 0,
    name         TEXT NOT NULL,
    content_type TEXT NOT NULL,
    size         BIGINT NOT NULL,
    width        INTEGER,
    height       INTEGER,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX attachments_message_idx ON attachments (message_id);

-- Kullanıcının bir yerde (kanal ya da sohbet) en son okuduğu mesaj.
CREATE TABLE read_states (
    user_id      UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    place_id     UUID NOT NULL,
    last_read_id UUID NOT NULL,
    PRIMARY KEY (user_id, place_id)
);

-- Bu özellik gelmeden önceki mesajlar okunmuş sayılır.
INSERT INTO read_states (user_id, place_id, last_read_id)
SELECT DISTINCT ON (p.user_id, p.place_id) p.user_id, p.place_id, m.id
FROM (
    SELECT sm.user_id, c.id AS place_id FROM server_members sm JOIN channels c ON c.server_id = sm.server_id
    UNION ALL
    SELECT user_id, conversation_id FROM conversation_members
) p
JOIN messages m ON COALESCE(m.channel_id, m.conversation_id) = p.place_id
ORDER BY p.user_id, p.place_id, m.id DESC;
