# Dediko: Durum özeti

> Son güncelleme: 27. günün sonu. Plandaki bütün günler bitti; sırada teslim.
> Yeni bir konuşmaya başlarken önce bu dosyayı, sonra [PROJE.md](PROJE.md)'yi oku.

## Kısaca

- **Proje:** Discord'un temel özelliklerine sahip bir sohbet uygulaması. Her kullanıcı üç arayüz düzeninden birini seçiyor: Sohbet düzeni (WhatsApp tarzı), Sunucu düzeni (Discord tarzı), Çalışma alanı düzeni (Slack tarzı). Ayarlar dahil her ekran seçilen düzene uyuyor.
- **Bağlam:** Dönem sonu proje ödevi. Tek kişi. Teslim yaklaşık 1 Ocak 2027 (kesin gün henüz söylenmedi). Sadece hocaya demo yapılacak, tek kriter "uygulama çalışsın". 1. dönem sadece web ve yerel bilgisayar. 2. dönemde aynı kodla masaüstü + mobil, ve yayın.
- **Teknoloji:** Tamamen Rust. Sunucu Axum + Tokio + SQLx + PostgreSQL 17. Arayüz Dioxus 0.7 (web/WASM).
- **Depo:** https://github.com/YuperTR/Dediko (herkese açık). Commit kimliği bu depoya özel: Muhammed Yusuf, GitHub noreply adresi.
- **Çalışma şekli:** Her günün sonunda commit ve push'tan önce kullanıcıya soruluyor. Kullanıcı Rust bilmiyor (biraz C#/Unity biliyor). Rust öğrenme planı istemiyor; projeyi yapay zekayla yaptığını kendisi belirtecek.

## Nerede kaldık

| Gün | Durum | İçerik |
|---|---|---|
| 1 | ✅ | Workspace, Docker + PostgreSQL, Axum ve Dioxus iskeleti |
| 2 | ✅ | Kayıt, giriş, oturum, profil, durum, ayarlar |
| 3 | ✅ | Sunucular, kategoriler, kanallar, davet bağlantıları |
| 4 | ✅ | WebSocket, gerçek zamanlı mesajlaşma, mesaj geçmişi, çevrimiçi bilgisi |
| 5 | ✅ | DM, arkadaşlık sistemi, engelleme, kullanıcı arama, profil penceresi |
| 6 | ✅ | Sunucu düzeni (Discord tarzı): tüm P0 ekranları |
| 7 | ✅ | Sohbet düzeni (WhatsApp tarzı): tüm P0 ekranları |
| 8 | ✅ | Çalışma alanı düzeni (Slack tarzı), düzen geçişi ve tema |
| 9 | ✅ | Mesaj düzenleme/silme/yanıt/tepki/mention/Markdown, dosya, okunmamış sayaçları |
| 10 | ✅ | Roller, izinler, özel kanallar, kanal izinleri, moderasyon, @rol anması |
| 11 | ✅ | Arama, sabitleme, kayıtlı mesajlar, grup sohbeti, iletme, anket, bağlantı önizlemesi, dosyalar sekmesi |
| 12 | ✅ | Bildirimler, sessize alma, yazıyor, okundu, İngilizce, kısayollar, hesap silme |
| 13 | ✅ | P2: birebir sesli ve görüntülü arama |
| 14 | ✅ | Hata düzeltme, ikinci demo sunucusu, demo adımları ([docs/demo.md](docs/demo.md)), temiz veritabanında prova |
| 15 | ✅ | Sesli mesaj |
| 16 | ✅ | Ekran paylaşımı, mikrofon ve kamera seçme |
| 17 | ✅ | Yanıt dizileri (thread): veritabanı, API, canlı olaylar, yan panelde konuşma |
| 18 | ✅ | Yanıt dizileri: takip, okunmamış, bildirim, dizi listesi, yazıyor, aramada etiket |
| 19 | ✅ | Denetim kaydı (kim ne yaptı) ve otomatik moderasyon (yasaklı kelime, bağlantı, anma sınırı, spam) |
| 20 | ✅ | Keşfet (herkese açık sunucular, davetsiz katılma) ve hazır çıkartmalar |
| 21 | ✅ | Yönetici paneli: istatistikler, hesap askıya alma, sunucu silme |
| 22 | ✅ | Erişilebilirlik (yüksek kontrast tema, içeriğe atlama, ekran okuyucu için mesaj akışı, azaltılmış hareket) ve Sunucu düzeninin telefona uyması |
| 23 | ✅ | Sesli kanallar: girip çıkma, içeride kimler var, konuşan kişi |
| 24 | ✅ | Grup araması: sesli kanalda ve grup sohbetinde kamera ve ekran, bas-konuş (V) |
| 25 | ✅ | Kapanış: Chromium'da gerçek kullanıcı gibi deneme (eklentiyle), orta genişlikte yazma kutusu düzeltmesi, boş veritabanında kurulum provası |
| 26 | ✅ | Hesap güvenliği: şifre değiştirme, yöneticinin şifre sıfırlaması, açık oturumlar, giriş denemesi sınırı |
| 27 | ✅ | Sesli oda yetkileri: atılan odadan düşer, susturma ve odadan çıkarma, kişi bazında ses, gürültü engelleme ayarı |

15-25. günlerin ayrıntısı [PROJE.md](PROJE.md)'nin 8. bölümünde. Üç düzen de telefon genişliğine uyuyor.

Ayrıntılı özellik listesi ve öncelikler (P0/P1/P2) [PROJE.md](PROJE.md)'nin 4. bölümünde.

## Çalıştırma

```bash
docker compose up -d --wait                              # PostgreSQL
cargo run -p server                                      # http://localhost:3000
cd crates/app && dx serve --platform web --port 8080     # http://localhost:8080
```

- Docker'ı `sudo`'suz kullanmak için kullanıcı `docker` grubuna eklendi. Oturum yeniden açılmadıysa komutları `newgrp docker` içinde çalıştır.
- Sunucu açılışta migration'ları kendisi uyguluyor. Ayarlar `.env`'de (örnek `.env.example`).
- Deneme hesapları ve örnek veri: `node demo/seed.mjs` (bilgiler `demo/hesaplar.json`). README görselleri: `docs/sunucu.png`, `docs/sohbet.png`, `docs/calisma-alani.png`.
- Windows, macOS ve Linux kurulumu `docs/kurulum/` altında, çalıştırma adımları `docs/calistirma.md`'de. README kısa tutuluyor ve bunlara bağlantı veriyor.
- Testler bağlı veritabanına sahte kullanıcı ekler. Demo verisi bozulmasın diye ayrı veritabanı kullan: [tests/e2e/README.md](tests/e2e/README.md).
- **Başka bir veritabanıyla sunucu açarken `UPLOAD_DIR`'i de değiştir.** Sunucu açılışta, bağlı olduğu veritabanında kaydı olmayan yüklenmiş dosyaları siler.

## Mimari

```
crates/
  shared/   Sunucu ve arayüzün ortak tipleri (serde). Doğrulama kuralları da burada.
  server/   Axum. REST (/api/...) + WebSocket (/api/ws). PostgreSQL, SQLx.
  app/      Dioxus. Tek Store + WebSocket olayları. Web; 2. dönemde masaüstü/mobil.
```

### Önemli kararlar

- **Oturum:** 32 bayt rastgele token, `dediko_session` HttpOnly çerezinde (SameSite=Lax, 30 gün). Veritabanında sadece SHA-256'sı var. 2. dönem için `Authorization: Bearer` de kabul ediliyor.
- **Şifre:** Argon2, `spawn_blocking` içinde.
- **Mesaj kimliği:** UUID v7 (zamana göre sıralı). Hem birincil anahtar hem sayfalama imleci. `nonce` ile aynı mesajın iki kez kaydedilmesi engelleniyor.
- **WebSocket hub'ı** ([crates/server/src/hub.rs](crates/server/src/hub.rs)): bellek içinde `kullanıcı → bağlantılar`. Bağlantı açılınca önce `Ready` gönderiliyor. Bir kullanıcının ilk bağlantısı açılınca / son bağlantısı kapanınca çevrimiçi bilgisi yayınlanıyor. Görünmez kullanıcı çevrimdışı görünüyor. Çıkış yapınca o oturumun bütün bağlantıları sunucu tarafından kapatılıyor.
- **Olay biçimi:** `{"type": "...", "data": {...}}` ([crates/shared/src/ws.rs](crates/shared/src/ws.rs)).
- **Arayüz durumu** ([crates/app/src/store.rs](crates/app/src/store.rs)): tek bir `Store`. Hem WebSocket olayları hem API sonuçları `Store::apply` ile işleniyor (aynı olay iki kez gelse de sorun olmuyor). Yeniden bağlanınca önbellek sıfırlanıyor; gönderilmeyi bekleyen mesajlar ayrı tutulduğu için kaybolmuyor.
- **Düzenler** ([crates/app/src/layouts/](crates/app/src/layouts/mod.rs)): `pages/` veriyi, mantığı ve pencereleri tutar; `layouts/` sadece çizer. Seçimi `Ui::of` yapar. Düzene göre değişen beş parça var: `Shell`, `HomeLayout`, `ServerView`, `MessageRow`, `SettingsFrame`. Ortak parçalar (sunucu menüsü, üye grupları) `layouts/parts.rs`'de. Düz mesaj satırı (`flat_message.rs`) Sunucu ve Çalışma alanı düzenlerinde ortak.
- **Sözcükler** ([crates/app/src/layouts/words.rs](crates/app/src/layouts/words.rs)): "sunucu" Sohbet düzeninde "topluluk", Çalışma alanı düzeninde "çalışma alanı" diye görünür. Ekler sözcüğe göre değiştiği için her hali ayrı yazılı; kullanıcıya görünen metinde "sunucu" yerine `use_words()` kullan. Sunucudan gelen hata mesajları hâlâ "sunucu" der.
- **Sohbet düzeninde topluluğa girince kanal kendiliğinden açılmaz** (`Ui::opens_first_channel`); dar ekranda kanal listesine dönülebilsin diye.
- **Düzene göre değişen yeni bir parça eklemek:** `layouts/mod.rs`'e bileşeni ekle, üç düzende karşılığını ver. Stiller `assets/{server,chat,workspace}.css` içinde ve tamamı `.ui-<ad>` altında. Pencereler, giriş ve davet ekranları ortak bileşendir, düzene göre CSS ile değişir. Çalışma alanı düzeni DM'deyken de son sunucuyu gösterir (`Store::current_server`).
- **Yeniden bağlanma** ([crates/app/src/realtime.rs](crates/app/src/realtime.rs)): 500 ms'den 10 sn'ye kadar artan bekleme. Oturum bitmişse giriş ekranına dönüyor.
- **DM'ler kanallarla aynı mesaj uç noktasını kullanıyor:** `/api/channels/{id}/messages` içindeki `id` bir kanal ya da sohbet olabilir (`Place` enum'u, [crates/server/src/routes/messages.rs](crates/server/src/routes/messages.rs)). Düzenleme, yanıt, tepki ve dosya bu yüzden DM'de de aynı kodla çalışıyor. Arayüzde ikisi de `ChatView` bileşenini kullanıyor.
- **Markdown** ([crates/shared/src/markdown.rs](crates/shared/src/markdown.rs)): metin bir ağaca çevriliyor, arayüz ağacı elemanlara çiziyor; HTML hiç üretilmiyor. Sunucu anmaları aynı ayrıştırıcıyla buluyor (kod bloğundakiler sayılmıyor). Önizlemelerde `plain` kullanılır; spoiler'ları gizler.
- **Mesaj parçaları** ([crates/app/src/pages/message_parts.rs](crates/app/src/pages/message_parts.rs)): alıntı, içerik, tepkiler ve işlemler bir kez yazılı, düzenler yerleştiriyor. Açık sohbetin geçici durumu (yanıtlanan, düzenlenen, yüklenen dosyalar) `Chat` context'inde ([crates/app/src/pages/chat.rs](crates/app/src/pages/chat.rs)).
- **Dosyalar:** önce `POST /api/attachments` ile yüklenir (en fazla 25 MB, mesaj başına 10), sonra mesaja bağlanır. `uploads/files/` herkese açık değil; indirirken mesajı görme yetkisi aranır. Gönderilmemiş ya da kaydı kalmamış dosyalar sunucu açılırken temizlenir.
- **Okunmamışlar:** `read_states` son okunan mesajı tutar, sayı sorguyla bulunur. Arayüz ilk listeyi `/api/unread`'den alır, sonra kendisi sayar. Sekme görünür ve liste en alttaysa mesaj okunmuş sayılır.
- **Silme:** içerik, tepki ve dosyalar gerçekten silinir; boş satır, yanıtlarda "Silinmiş mesaj" diyebilmek için kalır. "Mesajları yönet" izni olan başkalarının mesajını silebilir.
- **Arkadaşlık:** Çift başına tek satır (`user_a < user_b`). Karşılıklı istek kabul sayılıyor. Çevrimiçi bilgisi sadece arkadaşlara, ortak sunucudakilere ve DM'deki kişilere gidiyor.
- **Engelleme:** Arkadaşlığı siler, iki yönde de DM'i ve isteği kapatır. Karşı tarafa engellendiği söylenmez. Ortak sunucuda birbirlerini görmeye devam ederler.
- **Boş DM** sadece onu açanın listesinde görünür; karşı taraf ilk mesajla birlikte görür.
- **Yetki:** Üye olmayan kullanıcı sunucuyu, göremediği kişi özel kanalı hiç göremiyor (404). İzni olmayan işlem 403.
- **İzin hesabı tek yerde** ([crates/shared/src/roles.rs](crates/shared/src/roles.rs)): `Standing::permissions` ve `Standing::in_channel`. Sunucu kontrol ederken (`Access`, [crates/server/src/db/access.rs](crates/server/src/db/access.rs)), arayüz düğme gösterirken (`Store::rights`, `Store::channel_permissions`) aynı fonksiyonu kullanıyor. Sıra: roller birleşir → yönetici her şeyi yapar → kanalda @herkes, sonra diğer roller (çelişirse izin kazanır) → susturulan sadece okur.
- **Roller:** her sunucuda id'si sunucununkiyle aynı bir @herkes rolü var. Rol, altındakileri yönetir; kimse kendisinde olmayan izni veremez. Üye işlemlerinde (atma, yasaklama, susturma) hedeften üstte olmak gerekir; sahibine dokunulamaz. Sunucuyu sadece sahibi siler.
- **Özel kanal:** `is_private` ise görmek için rollerden birine o kanalda "gör" izni verilmiş olmalı. Kanal olayları ve mesajlar sadece görenlere gider (`access::viewers`). Rol ya da izin değişince her üyeye görebildiği kanalların tamamı gönderilir (`ChannelsSynced`).
- **Susturma** (`server_mutes`): süreliyse zaman aşımı, süresizse susturma. Üyelikten ayrı durur; çıkıp girmek kaldırmaz.
- **@rol:** boşluklar tire olur (`@takım-lideri`), büyük/küçük harf ve i/ı önemsizdir. İzni olmayanın yazdığı @herkes ve @rol düz yazı kalır.
- **Yan panel** ([crates/app/src/pages/panel.rs](crates/app/src/pages/panel.rs)): arama, sabitlenenler, dosyalar ve kayıtlılar tek panelde, üç düzende aynı. Açık olan kanal ya da sohbeti izler (`Store::panel`).
- **Mesaja gitme:** `Store::go_to` (ya da `store.jump`). Mesaj yüklü değilse çevresi yüklenir; o sırada listede `has_newer` açıktır, yeni gelen mesajlar araya girmesin diye eklenmez.
- **Arama:** PostgreSQL tam metin (`messages.search`, `simple` sözlük). ı/I/İ/i aynı sayılır, kelime başından eşleşir ("topl" → "toplantı"). Sadece görülebilen kanal ve sohbetler aranır.
- **Anket** bir mesajdır; sorusu mesajın metni. Düzenlenmez ve iletilmez.
- **Grup sohbeti** `conversations.kind = 'group_dm'`. Sadece arkadaşlar eklenir. Kuran yönetir; ayrılırsa en eski üyeye geçer, son kişi ayrılınca silinir.
- **Bağlantı önizlemesi** ([crates/server/src/previews.rs](crates/server/src/previews.rs)): sayfayı sunucu açar, yerel ağ adreslerine bağlanmaz, resmi `uploads/previews/` altına kopyalar. Mesaj beklemez; önizleme birkaç saniye sonra `MessageUpdated` ile gelir.
- **İki dil** ([crates/shared/src/i18n.rs](crates/shared/src/i18n.rs)): metinler kodda yan yana yazılır: `t!("{n} üye", "{n} members")` (String) ve `ts!("Kaydet", "Save")` (`&'static str`). Sabitlerde (`const`) kullanılamaz, fonksiyon yaz. Arayüz dili `ENGLISH` sinyalinden okur ve her istekte `Accept-Language` gönderir; sunucu yanıtını o dilde verir ([crates/server/src/lang.rs](crates/server/src/lang.rs)).
- **Bildirim tercihi:** önce kanal/sohbet, sonra sunucu, sonra genel ayar (`Store::notify_level`). Tarayıcı izni ve açık/kapalı seçimi tarayıcıya özeldir (`localStorage: dediko-notify`). Sessiz kanal sayaçta görünmez, anmalar görünür.
- **Okundu bilgisi** sadece DM ve gruplarda, iki taraf da açtıysa. **Yazıyor** en fazla 3 saniyede bir gönderilir, 6 saniye görünür.
- **Hesap silme:** kişi "Silinmiş kullanıcı" olur, mesajları kalır. Sunucu sahibiyse önce sunucuyu silmesi gerekir.
- **Arama** ([crates/app/src/pages/call.rs](crates/app/src/pages/call.rs), [crates/app/assets/call.js](crates/app/assets/call.js)): kararlar Rust'ta, WebRTC'ye dokunan küçük kısım JS'te. Ses ve görüntü tarayıcılar arasında doğrudan akar; sunucu sadece sinyalleri taşır (`POST /api/calls/{sohbet}`, `ServerEvent::Call`), hiçbir şey saklamaz. Sadece birebir sohbette. STUN/TURN sunucusu tanımlı değil: aynı bilgisayarda ve aynı yerel ağda çalışır, internet üzerinden çalışması 2. dönemde yayınla birlikte eklenecek. Tarayıcı kamera ve mikrofonu sadece `localhost` ya da HTTPS'te açar.
- **Ekran paylaşımı**: ses, kamera ve ekran için üç yol arama kurulurken baştan açılır; sonradan açıp kapatmak yeniden anlaşma gerektirmez. Kamera ve ekran birlikte açık kalabilir. Bilgisayarın sesi paylaşılmaz.
- **Sesli odalar** ([crates/server/src/routes/voice.rs](crates/server/src/routes/voice.rs), [crates/app/src/pages/rooms.rs](crates/app/src/pages/rooms.rs), [crates/app/assets/room.js](crates/app/assets/room.js)): oda ya bir sesli kanal ya da bir grup sohbetidir (birebir sohbette arama var). Kim hangi odada, sadece sunucunun belleğinde (`Hub::voice`) durur; veritabanında tablo yok, sunucu kapanınca odalar boşalır. Odadaki her kişi bir WebSocket bağlantısıdır: numarası `Ready { conn }` ile gelir, bağlantı kopunca kişi odadan çıkar (sayfayı yenileyen de çıkar). Her katılımcı diğerleriyle ayrı bağlantı kurar (en fazla 8 kişi, `VOICE_ROOM_MAX`); teklifi numarası büyük olan taraf gönderir. Konuşan kişi ses yüksekliğinden bulunur. Bas-konuş tercihi `localStorage`'da (`dediko-ptt`), tuşu V; yazı kutusundayken sayılmaz. Birebir aramadayken odaya girilmez, aramaya geçen odadan çıkar.
- **Sesli oda yetkileri** (`routes/voice.rs`: `evict`, `silence`, `disconnect`): sunucudan atılan, yasaklanan, ayrılan ya da gruptan çıkarılan kişi o yerin odalarından çıkarılır; silinen kanalın ve sunucunun odası kapanır. Susturma (`VoiceMember.silenced`) sunucuda "Üyeleri sustur" izniyle (rol sırası kuralı `moderation::check_target`), grupta yalnız grubu yöneten kişiyle yapılır; susturulanın mikrofonu sunucuda da kapalı tutulur, motor (`room.js`) da açmaz. Kulaklığı kapatma (`deafened`) odada ve birebir aramada: gelen sesler susar, mikrofon kapanır, açınca eski haline döner; mikrofonu açan kulaklığını da açar. Kendi kamera önizlemesine ses konmaz (yoksa kişi kendini duyar). Kişi bazında ses seviyesi ve gürültü engelleme yalnız o tarayıcıda (`localStorage`: `dediko-vol-<kullanıcı>`, `dediko-noise`).
- **Hesap güvenliği** ([crates/server/src/auth/limit.rs](crates/server/src/auth/limit.rs), `routes/users.rs`, `routes/admin.rs`): şifre değişince diğer oturumlar silinir ve açık sekmeleri kapanır. Açık oturumlar `sessions` tablosundan (cihaz bilgisi giriş anındaki tarayıcı kimliğinden, `shared::device_label`). Giriş denemesi sınırı hesaba göre sayılır (kullanıcı adı ve e-posta aynı sayaca gider): 10 dakikada 5 hata olunca 10 dakika beklenir; sayaç bellekte, sunucu yeniden başlarsa sıfırlanır. "Şifremi unuttum" e-posta servisi gerektirdiği için yok; yerine yönetici panelinden 12 karakterlik geçici şifre verilir (bir kez gösterilir, kişinin bütün oturumları kapanır).
- **Mikrofon ve kamera seçimi** ([crates/app/src/pages/devices.rs](crates/app/src/pages/devices.rs), [crates/app/assets/devices.js](crates/app/assets/devices.js)): bilgisayara özel olduğu için hesapta değil `localStorage`'da durur; arama ve sesli mesaj aynı seçimi okur.
- **Sesli mesaj** ([crates/app/src/pages/voice.rs](crates/app/src/pages/voice.rs), [crates/app/assets/voice.js](crates/app/assets/voice.js)): sıradan bir ses eki, ayrıca süresi ve dalga biçimi var (`Attachment.voice`). İkisini kaydeden tarayıcı ölçer; sunucu sadece biçimini denetler. En fazla 10 dakika. Kaydedilen dosyada konum dizini olmadığı için Firefox onu ileri saramaz; oynatırken WAV'a çevrilir ([crates/app/assets/voice-player.js](crates/app/assets/voice-player.js)).
- **Yanıt dizisi (thread)**: ayrı tablosu yok, kök mesajın id'siyle tanınır. Yanıtlar sıradan mesajdır, `messages.thread_root` kökü gösterir; kanal, DM ve grupta aynı çalışır, tek kattır. Yanıtlar kanal listesinde, son mesajda ve okunmamış sayısında görünmez. Yanıt sayısı değişince `ThreadUpdated` gider. Kök silinirse yanıtı kaldıkça "Bu mesaj silindi" diye durur. Arayüzde mesaj önbellekleri kanal id'siyle değil `Spot::key()` ile (kök ya da kanal) tutulur; dizi, yan panelde ikinci bir `ChatView`'dır.
- **Dizi takibi:** diziyi başlatan, yanıtlayan ya da orada anılan takip eder; başlıktaki zille elle değiştirilir (`notification_overrides`, hedef kök mesaj). Kural tek yerde, veritabanındaki `thread_followed` fonksiyonunda. Okunmamış yanıtlar kanalın sayısına girmez, `Unread.thread` dolu ayrı kayıttır ve "Diziler" düğmesinde görünür. Yeni yanıt herkese `MessageCreated`, takip edene ve anılana ayrıca `ThreadActivity` ile gider; sayaç ve bildirim yalnız ikincisinden beslenir. Dizilerde okundu bilgisi yoktur.
- **Denetim kaydı** ([crates/server/src/routes/audit.rs](crates/server/src/routes/audit.rs)): sunucu, kategori, kanal, rol, üye cezası, davet, sabitleme, başkasının mesajını silme ve kural değişikliği `audit::log` ile `audit_log`'a yazılır; yazılamazsa işlem yine yapılır. `extra` dilden bağımsızdır (değişen alan adları, dakika, ban sebebi, `word:x` gibi kural); cümleyi arayüz kurar ([crates/app/src/pages/audit.rs](crates/app/src/pages/audit.rs)). Kaydı da kuralları da **Sunucuyu yönet** izni olan görür.
- **Otomatik moderasyon:** kurallar `automod_rules`'ta; denetim `audit::check` ile `create_message` (gönderme, anket, iletme) ve düzenlemede çalışır. Kelimeler tam kelime eşleşir, büyük/küçük harf ve i/ı farkı yok, sondaki `*` uzun biçimleri de tutar. Spam: 5 sn'de 5 mesaj ya da 30 sn'de aynı metin 2 kez gönderilmişse sonraki engellenir. Kanalda **Mesajları yönet** izni olan muaftır, DM'de kural yoktur. Engellenen mesaj 400 `automod` döner ve kayda yazarı olmadan "Otomatik moderasyon" olarak düşer.
- **Keşfet** ([crates/app/src/pages/discover.rs](crates/app/src/pages/discover.rs)): genel ayarlardaki "Herkese açık" seçili sunucular `GET /api/discover?q=` ile listelenir (üyesi çok olan önce, adda ve tanıtımda arar, yasaklı olduğun görünmez). `POST /api/servers/{id}/join` davetsiz katılır; davetle katılma da aynı `servers::announce_join`'i kullanır. Sunucunun kısa tanıtımı `servers.description` (en fazla 300 karakter).
- **Çıkartmalar:** liste `shared::STICKERS`'ta, görseller `crates/app/assets/stickers/*.svg` (kendi çizimimiz). Mesajda `sticker` alanı; çıkartmalı mesajın metni, dosyası ve anketi olmaz, düzenlenemez, iletilebilir. Listelerde "Çıkartma: Selam" diye özetlenir.
- **Yönetici paneli** ([crates/server/src/routes/admin.rs](crates/server/src/routes/admin.rs), [crates/app/src/pages/admin.rs](crates/app/src/pages/admin.rs)): yöneticiler veritabanında değil `.env`'deki `ADMIN_USERS` (virgülle kullanıcı adları) ayarında; arayüzden kimse yönetici yapılamaz. Başkası `/api/admin/*` uçlarında 404 alır. Panele Ayarlar > Hesap'taki karttan girilir. Askıya alınan hesabın (`users.suspended_at`) oturumları silinir, açık bağlantısı kapanır, giriş yapamaz; verisi durur. Yönetici kendini ya da başka bir yöneticiyi askıya alamaz. Sunucu silme, sahibinin silmesiyle aynı yoldan (`servers::remove`) gider.
- **Erişilebilirlik:** "Yüksek kontrast" ayrı bir tema (`Theme::Contrast`); kökte `theme-dark theme-contrast` olur, koyu temanın kurallarının üstüne `.root.theme-dark.theme-contrast` değişkenleri yazılır (siyah zemin, beyaz çerçeve, sarı vurgu). İlk Tab'da "İçeriğe atla" düğmesi çıkar, yazma kutusuna götürür. Mesaj listesi `role="log"` ve `aria-live="polite"`: ekran okuyucu yeni mesajı okur. Mesaj işlemleri odakla da görünür. `prefers-reduced-motion` açıksa hareketler kapanır.
- **Sunucu düzeni telefonda** (720 px altı, [crates/app/assets/server.css](crates/app/assets/server.css) sonu): bir seferde tek panel. Kanal ya da sohbet açıkken yalnız o görünür, başlıktaki geri düğmesi listeye döner; telefonda sunucuya girince ilk kanala atlanmaz (`layouts::narrow_screen`).
- **Kısayollar** [crates/app/src/pages/shortcuts.rs](crates/app/src/pages/shortcuts.rs) içinde.
- **Türkçe:** Kök elemana `lang` atanıyor, böylece CSS büyük harf dönüşümü "SESLİ" doğru çıkıyor. Kanal adları "Genel Sohbet" → "genel-sohbet" (I→ı, İ→i kuralıyla).

### Veritabanı (migration'lar)

| Dosya | Tablolar |
|---|---|
| `0001_users.sql` | `users` (düzen, tema, gizlilik ayarları dahil), `sessions` |
| `0002_servers.sql` | `servers`, `server_members`, `categories`, `channels`, `invites` |
| `0003_messages.sql` | `messages` |
| `0004_social.sql` | `friendships`, `blocks`, `conversations`, `conversation_members`; `messages.conversation_id` |
| `0005_message_features.sql` | `reactions`, `attachments`, `read_states`; `messages` içinde yanıt ve anmalar |
| `0006_roles.sql` | `roles`, `member_roles`, `channel_overrides`, `server_mutes`, `bans`; `messages.mention_roles` |
| `0007_message_extras.sql` | `bookmarks`, `polls`, `poll_options`, `poll_votes`, `link_previews`; `messages` içinde sabitleme, iletme ve arama |
| `0008_settings.sql` | `notification_overrides`; `users.notify_level` |
| `0009_voice_messages.sql` | `attachments` içinde sesli mesajın süresi ve dalga biçimi |
| `0010_threads.sql` | `messages.thread_root` |
| `0011_thread_follow.sql` | `thread_followed` fonksiyonu (tablo yok) |
| `0012_audit_automod.sql` | `audit_log`, `automod_rules`, yazarın son mesajları dizini |
| `0013_discover_stickers.sql` | `servers.description`, `messages.sticker` |
| `0014_admin.sql` | `users.suspended_at` |
| `0015_contrast_theme.sql` | tema kısıtına `contrast` |

Sesli odalar ve hesap güvenliği için migration yok. Sıradaki migration: `0016_`.

## Bilinen tuzaklar

- **Store içindeki isteklerde `spawn` değil `spawn_forever` kullan.** `spawn`, isteği başlatan ekran kapanınca iptal eder; "yükleniyor" kaydı silinmez ve veri bir daha gelmez.
- **`dx serve` bazen yeniden derlemeyi bırakıyor**, özellikle `Cargo.toml` değişince. Ekranda eski bir "build failed" sayfası kalırsa `dx serve`'ü yeniden başlat.
- **Dosya okurken `FileData::read_bytes` kullanma**, okunamayan dosyada hiç yanıt vermiyor. `components::read_file` kullan.
- **SQLx 0.9 dinamik SQL kabul etmiyor.** Sorgu metinleri sabit olmalı. Ortak SELECT için `concat!` kullanan `select_messages!` makrosu var ([crates/server/src/db/messages.rs](crates/server/src/db/messages.rs)).
- **gloo-net'in WebSocket'i drop edilince kapanmıyor.** `realtime.rs`'deki `Socket` sarmalayıcısı bunu çözüyor.
- **`cargo add` workspace bağımlılıklarına özellik ekleyemiyor.** Kök `Cargo.toml`'u elle düzenle.
- **WASM'da `getrandom` RUSTFLAGS istiyor.** Arayüzde rastgelelik için `js-sys` kullanılıyor.
- **`pages/voice.rs` sesli mesaj, `pages/rooms.rs` sesli oda.** İsimleri karıştırma.
- **Demo verisi başka sunucuya da yüklenebilir:** `API=http://localhost:3001/api node demo/seed.mjs` (test ortamı). Varsayılan demo (3000).
- **Bilinen küçük kusur:** Çalışma alanı düzeninde `/settings` adresi doğrudan açılırsa (sayfa ayarlardayken yenilenirse) pencerenin arkası boş görünür.
- **Arayüz testinde `p.goto` sayfayı baştan yükler** ve sesli odadan çıkarır. Odada kalarak gezinmek için uygulamanın içindeki bir bağlantıya tıkla.
- Sistemdeki Rust Arch paketinden geliyor (rustup yok). WASM hedefi `rust-wasm` paketiyle.

## Testler

[tests/e2e/](tests/e2e/README.md) altında. Veritabanı, sunucu ve arayüz açıkken:

```bash
tests/e2e/run.sh            # hepsi
tests/e2e/run.sh --restart  # ayrıca sunucuyu kapatıp açar (kendi terminalindeki sunucu da kapanır)
```

Demoyu bozmadan test etmek için `tests/e2e/test_server.sh` 3001 portunda `dediko_test` veritabanıyla ayrı sunucu açar (ayrıntı [tests/e2e/README.md](tests/e2e/README.md)). Yeni bir gün bitince o günün testi `run.sh` dosyasına eklenir.

## Bilgi grafı (graphify)

`graphify-out/` klasöründe kodun ve PROJE.md'nin bilgi grafı var (`graph.html`, `GRAPH_REPORT.md`, `graph.json`). Depoya gönderilmiyor (`.gitignore`). Kod değişince `/graphify . --update` ile güncellenebilir.
