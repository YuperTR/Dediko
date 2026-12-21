-- Yanıt dizileri (17. gün)

-- Doluysa mesaj, kanalın kendisinde değil bu mesajın altındaki dizide görünür.
-- Dizinin ayrı bir kaydı yoktur: kimliği kök mesajınkidir, ilk yanıtla başlar.
-- `read_states.place_id` dizilerde kök mesajın kimliğidir.
ALTER TABLE messages ADD COLUMN thread_root UUID REFERENCES messages(id) ON DELETE CASCADE;
CREATE INDEX messages_thread_idx ON messages (thread_root, id DESC) WHERE thread_root IS NOT NULL;
