# Dediko: Durum özeti

> Son güncelleme: 19 Aralık 2026, 4. günün sonu.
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
| **5** | **sıradaki** | **DM, arkadaşlık sistemi, kullanıcı arama** |
| 6-8 | | Üç düzenin kendi tasarımları (Sunucu, Sohbet, Çalışma alanı) |
| 9 | | Mesaj düzenleme/silme/yanıt/tepki/mention/Markdown, dosya, okunmamış sayaçları |
| 10 | | Roller, izinler, moderasyon |
| 11 | | Arama, sabitleme, yer imleri, grup DM, iletme, anket, bağlantı önizlemesi |
| 12 | | Bildirimler, sessize alma, gizlilik, i18n, kısayollar, hesap silme |
| 13 | | P2: birebir sesli ve görüntülü arama |
| 14 | | Hata düzeltme, demo verisi, prova |

Ayrıntılı özellik listesi ve öncelikler (P0/P1/P2) [PROJE.md](PROJE.md)'nin 4. bölümünde.

## Çalıştırma

```bash
docker compose up -d --wait                              # PostgreSQL
cargo run -p server                                      # http://localhost:3000
cd crates/app && dx serve --platform web --port 8080     # http://localhost:8080
```

- Docker'ı `sudo`'suz kullanmak için kullanıcı `docker` grubuna eklendi. Oturum yeniden açılmadıysa komutları `newgrp docker` içinde çalıştır.
- Sunucu açılışta migration'ları kendisi uyguluyor. Ayarlar `.env`'de (örnek `.env.example`).
- Geliştirme veritabanında testlerden kalan deneme kullanıcıları var; 14. günde demo verisiyle temizlenecek.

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
- **Yeniden bağlanma** ([crates/app/src/realtime.rs](crates/app/src/realtime.rs)): 500 ms'den 10 sn'ye kadar artan bekleme. Oturum bitmişse giriş ekranına dönüyor.
- **Yetki:** Üye olmayan kullanıcı sunucuyu hiç göremiyor (404). Yönetim işleri şimdilik sadece sunucu sahibinde (403); roller 10. günde.
- **Türkçe:** Kök elemana `lang` atanıyor, böylece CSS büyük harf dönüşümü "SESLİ" doğru çıkıyor. Kanal adları "Genel Sohbet" → "genel-sohbet" (I→ı, İ→i kuralıyla).

### Veritabanı (migration'lar)

| Dosya | Tablolar |
|---|---|
| `0001_users.sql` | `users` (düzen, tema, gizlilik ayarları dahil), `sessions` |
| `0002_servers.sql` | `servers`, `server_members`, `categories`, `channels`, `invites` |
| `0003_messages.sql` | `messages` |

### Kodda bırakılan TODO'lar

- `hub.rs`: 5. günde arkadaşlar ve DM'deki kişiler de çevrimiçi bilgisini alacak (`send_to_related`).
- 10. gün (roller): `db/servers.rs` (yönetim izni), `routes/invites.rs` (davet izni, yasaklı kullanıcılar), `routes/messages.rs` (özel kanallar, duyuru izni), `app/src/pages/server.rs` (arayüzde rol izinleri).

## Bilinen tuzaklar

- **`dx serve` bazen yeniden derlemeyi bırakıyor**, özellikle `Cargo.toml` değişince. Ekranda eski bir "build failed" sayfası kalırsa `dx serve`'ü yeniden başlat.
- **SQLx 0.9 dinamik SQL kabul etmiyor.** Sorgu metinleri sabit olmalı. Ortak SELECT için `concat!` kullanan `select_messages!` makrosu var ([crates/server/src/db/messages.rs](crates/server/src/db/messages.rs)).
- **gloo-net'in WebSocket'i drop edilince kapanmıyor.** `realtime.rs`'deki `Socket` sarmalayıcısı bunu çözüyor.
- **`cargo add` workspace bağımlılıklarına özellik ekleyemiyor.** Kök `Cargo.toml`'u elle düzenle.
- **WASM'da `getrandom` RUSTFLAGS istiyor.** Arayüzde rastgelelik için `js-sys` kullanılıyor.
- Sistemdeki Rust Arch paketinden geliyor (rustup yok). WASM hedefi `rust-wasm` paketiyle.

## Testler

Şimdilik depoda değil, geçici klasörde (`/tmp/claude-1000/s/146735133823/scratchpad/`, bilgisayar yeniden başlayınca silinebilir):

- `test_auth.sh`, `test_servers.sh`: API testleri (curl)
- `test_ws.mjs`: WebSocket testleri (Node)
- `e2e.mjs`, `e2e_day3.mjs`, `e2e_day4.mjs` + `cdp.mjs`: Chromium üzerinde uçtan uca testler

4. günün sonunda hepsi geçti. **Açık öneri:** testleri depoya `tests/e2e/` altına taşımak. Kullanıcı henüz cevap vermedi; onaysız yapma.

## Bilgi grafı (graphify)

`graphify-out/` klasöründe kodun ve PROJE.md'nin bilgi grafı var (`graph.html`, `GRAPH_REPORT.md`, `graph.json`). Depoya gönderilmiyor (`.gitignore`). Kod değişince `/graphify . --update` ile güncellenebilir.
