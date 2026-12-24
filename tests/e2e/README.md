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

Demo açık kalsın istiyorsan testler için ikinci bir sunucu ve arayüz aç, adreslerini testlere ver:

```bash
cargo build -p server && tests/e2e/test_server.sh   # 3001, dediko_test; kapatmak için: tests/e2e/test_server.sh stop
cd crates/app && CARGO_TARGET_DIR=~/.cache/dediko-test-target DEDIKO_API=http://localhost:3001 \
  DEDIKO_APP=http://localhost:8081 dx serve --platform web --port 8081
API=http://localhost:3001/api APP=http://localhost:8081 tests/e2e/run.sh
```

- `DEDIKO_APP` unutulursa davet bağlantıları 8080'i, yani demoyu gösterir; testler bunu görünce durur.
- Bu kurulumda `--restart` kullanacaksan `STOP_SERVER` ve `START_SERVER` ile test sunucusunun komutlarını ver; yoksa demo sunucusu kapanır:
  `STOP_SERVER="pkill -f '^$HOME/.cache/dediko-test/server$'" START_SERVER="exec tests/e2e/test_server.sh"`
- API testleri birlikte, arayüz testleri dörderli gruplar halinde çalışır.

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
| `ui_a11y.mjs` | Sunucu düzeni telefonda tek panel, geri düğmesi; klavyeyle içeriğe atlama; yüksek kontrast tema üç düzende |
| `api_rooms.mjs`, `ui_rooms.mjs` | Sesli odalar: sesli kanal ve grup odası, kim görür, bağlantı numarası, oda değiştirme, bağlantı kopunca çıkma; üç kişi gerçek WebRTC ile, konuşan işareti, kamera, ekran (CANLI), bas-konuş, gezinirken odada kalma. Sahte mikrofon `fixtures/konusma.wav` çalar |
| `api_room_mod.mjs` | Sesli oda yetkileri: susturma ve odadan çıkarma (kim yapabilir, sunucuda ve grupta), susturulan mikrofonunu açamaz; atılan, yasaklanan, ayrılan, gruptan çıkarılan odadan düşer; silinen kanalın odası kapanır. `ui_rooms.mjs` de kişi bazında ses, susturma ve odadan çıkarmayı, `ui_calls.mjs` gürültü engelleme ayarını dener; ikisi de kulaklığı kapatmayı ve kendi önizlemede ses olmadığını denetler |
| `api_account.mjs`, `ui_security.mjs` | Hesap güvenliği: şifre değiştirme (diğer oturumlar ve bağlantıları kapanır), açık oturumlar ve çıkış, 5 hatalı girişte bekleme (ad ve e-posta aynı sayılır), yöneticinin geçici şifresi |
| `api_admin.mjs`, `ui_admin.mjs` | Yönetici paneli: yetki, istatistik, arama, askıya alma (oturum ve bağlantı kapanır), sunucu silme. Test sunucusu `ADMIN_USERS=yonetici` ile açılır |
| `api_discover.mjs`, `ui_discover.mjs` | Keşfet (herkese açma, tanıtım, arama, davetsiz katılma, yasak) ve çıkartmalar (gönderme kuralları, yanıt özeti, iletme, seçici) |
| `api_audit.mjs`, `ui_audit.mjs` | Denetim kaydı (yazılan işlemler, yetki, sayfalama, süzgeç) ve otomatik moderasyon (kelime, bağlantı, anma, spam, muafiyet) |
| `api_threads.mjs`, `ui_threads.mjs` | Yanıt dizileri: yanıt, sayı, silme, yetki, yan panel, takip, okunmamış, bildirim, yazıyor |
| `api_voice.mjs`, `ui_voice.mjs` | Sesli mesaj: kayıt, dinleme, oynatma |
| `ui_layout_server.mjs` | Sunucu düzeninin kendi parçaları |
| `ui_layout_chat.mjs` | Sohbet düzeni: liste, balonlar, topluluk, ayarlar, dar ekran |
| `ui_layout_workspace.mjs` | Çalışma alanı düzeni, kayıtta düzen seçimi, üç düzen ve iki tema arasında geçiş |

`cdp.mjs` Chromium'u yönetir, `api.mjs` API testlerinin ortak parçalarını tutar. Bir test yarıda kesilirse açık kalan test tarayıcısı sonrakileri bekletir; `pkill -f remote-debugging-port` ile kapat.
