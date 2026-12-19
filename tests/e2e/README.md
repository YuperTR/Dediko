# Uçtan uca testler

Çalışan uygulamayı gerçek isteklerle (`api_*`) ve gerçek bir Chromium ile (`ui_*`) dener.

Gerekenler: Node.js 22 ya da üstü, `curl`, `python3`, `chromium`. Veritabanı, sunucu ve arayüz açık olmalı (bkz. [çalıştırma](../../docs/calistirma.md)).

```bash
tests/e2e/run.sh            # hepsi
tests/e2e/run.sh --restart  # ayrıca sunucuyu kapatıp açar, yeniden bağlanmayı dener
```

- Çıktılar ve ekran görüntüleri `tests/e2e/out/` klasörüne yazılır.
- `--restart`, çalışan `target/debug/server` sürecini kapatır ve yenisini arka planda başlatır.
- Testler veritabanında rastgele adlı deneme kullanıcıları bırakır. Sadece yerel veritabanında çalıştır.

Demo verisi bozulmasın diye sunucuyu testlerde ayrı bir veritabanıyla aç. `UPLOAD_DIR` de farklı olmalı; sunucu açılışta, veritabanında kaydı olmayan dosyaları siler:

```bash
docker exec dediko-db createdb -U dediko dediko_test    # bir kez
DATABASE_URL=postgres://dediko:dediko@localhost:5432/dediko_test UPLOAD_DIR=/tmp/dediko-test cargo run -p server
```

| Dosya | Denediği |
|---|---|
| `api_auth.sh`, `ui_account.mjs` | Kayıt, giriş, profil, durum, ayarlar |
| `api_servers.sh`, `ui_servers.mjs` | Sunucu, kanal, kategori, davet |
| `api_ws.mjs`, `ui_realtime.mjs` | WebSocket olayları, mesajlaşma, geçmiş |
| `api_social.mjs`, `ui_social.mjs` | Arkadaşlık, engelleme, arama, DM |
| `api_messages.mjs`, `ui_messages.mjs` | Düzenleme, silme, yanıt, tepki, anma, Markdown, dosya, okunmamış sayaçları |
| `api_roles.mjs`, `ui_roles.mjs` | Roller, izinler, özel kanallar, susturma, atma, yasaklama |
| `api_extras.mjs`, `ui_extras.mjs` | Arama, sabitleme, kayıtlılar, anket, iletme, gruplar, önizleme, dosyalar |
| `api_settings.mjs`, `ui_settings.mjs` | Bildirim tercihleri, yazıyor, okundu, kısayollar, İngilizce, hesap silme |
| `api_calls.mjs`, `ui_calls.mjs` | Sesli ve görüntülü arama, ekran paylaşımı, aygıt seçme (sahte kamera ve mikrofonla gerçek bağlantı) |
| `api_voice.mjs`, `ui_voice.mjs` | Sesli mesaj: kayıt, dinleme, oynatma |
| `ui_layout_server.mjs` | Sunucu düzeninin kendi parçaları |
| `ui_layout_chat.mjs` | Sohbet düzeni: liste, balonlar, topluluk, ayarlar, dar ekran |
| `ui_layout_workspace.mjs` | Çalışma alanı düzeni, kayıtta düzen seçimi, üç düzen ve iki tema arasında geçiş |

`cdp.mjs` Chromium'u yönetir, `api.mjs` API testlerinin ortak parçalarını tutar. Bir test yarıda kesilirse açık kalan test tarayıcısı sonrakileri bekletir; `pkill -f remote-debugging-port=9333` ile kapat.
