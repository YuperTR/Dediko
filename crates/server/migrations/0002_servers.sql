-- Sunucular, üyelik, kategoriler, kanallar ve davetler

CREATE TABLE servers (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name        TEXT NOT NULL,
    icon_url    TEXT,
    owner_id    UUID NOT NULL REFERENCES users(id),
    -- Sunucu keşfetme (#21, P2) için
    is_public   BOOLEAN NOT NULL DEFAULT FALSE,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE server_members (
    server_id      UUID NOT NULL REFERENCES servers(id) ON DELETE CASCADE,
    user_id        UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    nickname       TEXT,
    joined_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    -- Moderasyon (#26, P1) için
    timeout_until  TIMESTAMPTZ,
    PRIMARY KEY (server_id, user_id)
);

CREATE INDEX server_members_user_idx ON server_members (user_id);

CREATE TABLE categories (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    server_id   UUID NOT NULL REFERENCES servers(id) ON DELETE CASCADE,
    name        TEXT NOT NULL,
    position    INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX categories_server_idx ON categories (server_id);

CREATE TABLE channels (
    id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    server_id    UUID NOT NULL REFERENCES servers(id) ON DELETE CASCADE,
    -- Kategori silinirse kanal kategorisiz kalır
    category_id  UUID REFERENCES categories(id) ON DELETE SET NULL,
    name         TEXT NOT NULL,
    kind         TEXT NOT NULL DEFAULT 'text'
                 CHECK (kind IN ('text', 'announcement', 'voice')),
    topic        TEXT,
    -- Özel kanallar (#17, P1): erişim kuralları rollerle (10. gün) gelecek
    is_private   BOOLEAN NOT NULL DEFAULT FALSE,
    position     INTEGER NOT NULL DEFAULT 0,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX channels_server_idx ON channels (server_id);

CREATE TABLE invites (
    code        TEXT PRIMARY KEY,
    server_id   UUID NOT NULL REFERENCES servers(id) ON DELETE CASCADE,
    created_by  UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    -- NULL: sınırsız
    max_uses    INTEGER CHECK (max_uses IS NULL OR max_uses > 0),
    uses        INTEGER NOT NULL DEFAULT 0,
    -- NULL: süresiz
    expires_at  TIMESTAMPTZ,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX invites_server_idx ON invites (server_id);
