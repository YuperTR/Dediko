-- Bildirim tercihleri (12. gün)

ALTER TABLE users
    ADD COLUMN notify_level TEXT NOT NULL DEFAULT 'all' CHECK (notify_level IN ('all', 'mentions', 'none'));

-- Bir sunucu, kanal ya da sohbet için ayrı tercih. 'none': sessize alındı.
CREATE TABLE notification_overrides (
    user_id    UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    target_id  UUID NOT NULL,
    level      TEXT NOT NULL CHECK (level IN ('all', 'mentions', 'none')),
    PRIMARY KEY (user_id, target_id)
);
