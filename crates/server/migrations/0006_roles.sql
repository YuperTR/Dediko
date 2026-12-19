-- Roller, kanala özel izinler, susturma ve yasaklama (10. gün)

CREATE TABLE roles (
    -- Varsayılan rolün (@herkes) id'si sunucununkiyle aynıdır
    id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    server_id    UUID NOT NULL REFERENCES servers(id) ON DELETE CASCADE,
    name         TEXT NOT NULL,
    color        TEXT,
    -- shared::roles::Perm bitleri
    permissions  BIGINT NOT NULL DEFAULT 0,
    -- Büyük olan üstte; varsayılan rol 0
    position     INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX roles_server_idx ON roles (server_id);

-- Var olan sunuculara varsayılan rol (8064 = Permissions::default_role())
INSERT INTO roles (id, server_id, name, permissions) SELECT id, id, 'herkes', 8064 FROM servers;

CREATE TABLE member_roles (
    server_id  UUID NOT NULL,
    user_id    UUID NOT NULL,
    role_id    UUID NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
    PRIMARY KEY (role_id, user_id),
    -- Sunucudan ayrılanın rolleri de gider
    FOREIGN KEY (server_id, user_id) REFERENCES server_members(server_id, user_id) ON DELETE CASCADE
);

CREATE INDEX member_roles_member_idx ON member_roles (server_id, user_id);

CREATE TABLE channel_overrides (
    channel_id  UUID NOT NULL REFERENCES channels(id) ON DELETE CASCADE,
    role_id     UUID NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
    allow       BIGINT NOT NULL DEFAULT 0,
    deny        BIGINT NOT NULL DEFAULT 0,
    PRIMARY KEY (channel_id, role_id)
);

-- Üyelikten ayrı tutulur: sunucudan çıkıp girmek susturmayı kaldırmasın.
CREATE TABLE server_mutes (
    server_id  UUID NOT NULL REFERENCES servers(id) ON DELETE CASCADE,
    user_id    UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    -- Zaman aşımının bitişi. NULL: süresiz susturma
    until      TIMESTAMPTZ,
    PRIMARY KEY (server_id, user_id)
);

ALTER TABLE server_members DROP COLUMN timeout_until;

CREATE TABLE bans (
    server_id   UUID NOT NULL REFERENCES servers(id) ON DELETE CASCADE,
    user_id     UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    reason      TEXT NOT NULL DEFAULT '',
    banned_by   UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (server_id, user_id)
);

-- Anılan roller; silinen rolün id'si kalabilir, okurken atlanır.
ALTER TABLE messages ADD COLUMN mention_roles UUID[] NOT NULL DEFAULT '{}';
