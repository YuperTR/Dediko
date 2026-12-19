-- Arkadaşlık, engelleme ve DM sohbetleri.

-- Her çift için tek satır: user_a her zaman küçük olan id.
CREATE TABLE friendships (
    user_a       UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    user_b       UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    state        TEXT NOT NULL DEFAULT 'pending' CHECK (state IN ('pending', 'accepted')),
    requested_by UUID NOT NULL,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_a, user_b),
    CHECK (user_a < user_b),
    CHECK (requested_by IN (user_a, user_b))
);
CREATE INDEX friendships_user_b_idx ON friendships (user_b);

CREATE TABLE blocks (
    blocker_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    blocked_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (blocker_id, blocked_id),
    CHECK (blocker_id <> blocked_id)
);
CREATE INDEX blocks_blocked_idx ON blocks (blocked_id);

CREATE TABLE conversations (
    id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    kind       TEXT NOT NULL CHECK (kind IN ('dm', 'group_dm')),
    name       TEXT,
    created_by UUID NOT NULL REFERENCES users(id),
    -- Sadece birebir sohbetlerde dolu: aynı iki kişi arasında tek sohbet olur.
    dm_a       UUID REFERENCES users(id),
    dm_b       UUID REFERENCES users(id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (dm_a, dm_b),
    CHECK ((kind = 'dm') = (dm_a IS NOT NULL AND dm_b IS NOT NULL)),
    CHECK (dm_a < dm_b)
);

CREATE TABLE conversation_members (
    conversation_id UUID NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
    user_id         UUID NOT NULL REFERENCES users(id),
    PRIMARY KEY (conversation_id, user_id)
);
CREATE INDEX conversation_members_user_idx ON conversation_members (user_id);

-- Mesaj ya bir kanala ya da bir sohbete aittir.
ALTER TABLE messages
    ALTER COLUMN channel_id DROP NOT NULL,
    ADD COLUMN conversation_id UUID REFERENCES conversations(id) ON DELETE CASCADE,
    ADD CHECK (num_nonnulls(channel_id, conversation_id) = 1);
CREATE INDEX messages_conversation_idx ON messages (conversation_id, id DESC) WHERE conversation_id IS NOT NULL;
