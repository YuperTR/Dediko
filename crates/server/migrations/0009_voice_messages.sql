-- Sesli mesaj: tarayıcıda kaydedilen ses. Süre ve dalga biçimi kayıt sırasında
-- ölçülür; oynatıcı bunları dosyayı indirmeden gösterir.
ALTER TABLE attachments
    ADD COLUMN voice_ms   INTEGER,
    ADD COLUMN voice_wave TEXT,
    ADD CONSTRAINT attachments_voice_check CHECK ((voice_ms IS NULL) = (voice_wave IS NULL));
