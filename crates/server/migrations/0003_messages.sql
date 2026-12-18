-- Mesajlar. id UUID v7 (zamana göre sıralı), sunucu tarafında üretilir.

CREATE TABLE messages (
    id          UUID PRIMARY KEY,
    channel_id  UUID NOT NULL REFERENCES channels(id) ON DELETE CASCADE,
    author_id   UUID NOT NULL REFERENCES users(id),
    content     TEXT NOT NULL,
    -- Aynı mesajın iki kez kaydedilmesini önler (istemci tekrar denerse)
    nonce       UUID,
    edited_at   TIMESTAMPTZ,
    deleted_at  TIMESTAMPTZ,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Kanal geçmişi: en yeniden eskiye sayfalama
CREATE INDEX messages_channel_idx ON messages (channel_id, id DESC);
CREATE UNIQUE INDEX messages_nonce_key ON messages (author_id, nonce) WHERE nonce IS NOT NULL;
