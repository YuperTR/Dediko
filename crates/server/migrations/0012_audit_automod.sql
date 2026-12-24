-- Denetim kaydı ve otomatik moderasyon (19. gün)

CREATE TABLE audit_log (
    id         UUID PRIMARY KEY,
    server_id  UUID NOT NULL REFERENCES servers(id) ON DELETE CASCADE,
    -- Boşsa işlemi otomatik moderasyon yaptı.
    actor_id   UUID REFERENCES users(id) ON DELETE SET NULL,
    action     TEXT NOT NULL,
    -- Kanal, rol ya da davetin o anki adı; sonradan silinse de okunabilsin.
    target     TEXT,
    user_id    UUID REFERENCES users(id) ON DELETE SET NULL,
    extra      TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX audit_log_server_idx ON audit_log (server_id, id DESC);

CREATE TABLE automod_rules (
    server_id    UUID PRIMARY KEY REFERENCES servers(id) ON DELETE CASCADE,
    words        TEXT[] NOT NULL DEFAULT '{}',
    block_links  BOOLEAN NOT NULL DEFAULT false,
    spam         BOOLEAN NOT NULL DEFAULT false,
    max_mentions INT
);

-- Spam denetimi: kişinin son mesajları.
CREATE INDEX messages_author_recent_idx ON messages (author_id, created_at DESC);
