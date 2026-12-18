-- Kullanıcılar ve oturumlar

CREATE TABLE users (
    id                 UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    username           TEXT NOT NULL,
    email              TEXT NOT NULL,
    password_hash      TEXT NOT NULL,
    display_name       TEXT,
    avatar_url         TEXT,
    about              TEXT NOT NULL DEFAULT '',

    status             TEXT NOT NULL DEFAULT 'online'
                       CHECK (status IN ('online', 'idle', 'dnd', 'invisible')),
    custom_status      TEXT,

    -- Arayüz tercihleri
    layout             TEXT NOT NULL DEFAULT 'server'
                       CHECK (layout IN ('chat', 'server', 'workspace')),
    theme              TEXT NOT NULL DEFAULT 'dark'
                       CHECK (theme IN ('light', 'dark')),
    font_scale         REAL NOT NULL DEFAULT 1.0,
    density            TEXT NOT NULL DEFAULT 'cozy'
                       CHECK (density IN ('compact', 'cozy')),
    locale             TEXT NOT NULL DEFAULT 'tr',

    -- Gizlilik: varsayılan kapalı
    show_typing        BOOLEAN NOT NULL DEFAULT FALSE,
    send_read_receipts BOOLEAN NOT NULL DEFAULT FALSE,

    created_at         TIMESTAMPTZ NOT NULL DEFAULT now(),
    deleted_at         TIMESTAMPTZ
);

-- Kullanıcı adı ve e-posta büyük/küçük harf duyarsız benzersiz
CREATE UNIQUE INDEX users_username_key ON users (lower(username));
CREATE UNIQUE INDEX users_email_key    ON users (lower(email));

CREATE TABLE sessions (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id     UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash  TEXT NOT NULL UNIQUE,
    device      TEXT,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_seen   TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at  TIMESTAMPTZ NOT NULL
);

CREATE INDEX sessions_user_id_idx ON sessions (user_id);
