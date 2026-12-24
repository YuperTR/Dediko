-- 21. gün: yönetici paneli. Yöneticiler veritabanında değil, ADMIN_USERS ayarında tutulur.
-- Askıya alınan hesap giriş yapamaz, oturumları kapatılır; verisi silinmez.
ALTER TABLE users ADD COLUMN suspended_at TIMESTAMPTZ;
