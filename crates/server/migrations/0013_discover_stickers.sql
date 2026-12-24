-- 20. gün: herkese açık sunucuları keşfetme ve hazır çıkartmalar.
ALTER TABLE servers ADD COLUMN description TEXT NOT NULL DEFAULT '';
CREATE INDEX servers_public_idx ON servers (created_at) WHERE is_public;

-- Hazır çıkartmanın adı (ör. "selam"); doluysa mesajın metni boştur.
ALTER TABLE messages ADD COLUMN sticker TEXT;
