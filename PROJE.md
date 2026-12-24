# Dediko — Proje Dokümanı

> Tek platform, üç alışık düzen. Herkes alıştığı arayüzde, herkes aynı sohbette.

## 1. Özet

Dediko, Discord'un temel özelliklerini taşıyan bir mesajlaşma uygulamasıdır. Kullanıcı arayüzü üç düzenden biriyle kullanabilir:

| Düzen | Benzediği uygulama | Özellik |
|---|---|---|
| **Sohbet düzeni** | WhatsApp | Solda sohbet listesi, sağda mesajlar, mobil tarzı balonlar |
| **Sunucu düzeni** | Discord | Sunucu şeridi, kanal listesi, mesaj alanı, üye listesi |
| **Çalışma alanı düzeni** | Slack | Çalışma alanı kenar çubuğu, kanallar ve DM'ler, düz mesaj akışı |

- Düzen **kullanıcı başına** seçilir. Aynı sunucuda biri Sohbet düzeninde, biri Sunucu düzeninde olabilir ve aynı mesajları görürler.
- Düzen ayarlardan istendiği an değiştirilebilir.
- **Her ekran** seçilen düzenin tarzında olur: ayarlar, profil, sunucu ayarları, modallar dahil.
- Amaç, insanları yeni bir uygulamaya alışmak zorunda bırakmamaktır.

> **Marka notu:** Düzenler bu uygulamaların yerleşimine ve kullanım alışkanlıklarına benzer. Ama logolarını, isimlerini ve birebir görsellerini kullanmayız. Renkler, ikonlar ve düzen isimleri Dediko'ya özgüdür.

## 2. Bağlam

| | |
|---|---|
| **Amaç** | Dönem sonu proje ödevi |
| **Teslim** | 2 hafta (yaklaşık 2027-01-01) |
| **Ekip** | Tek kişi, yapay zeka asistanıyla birlikte |
| **Kullanıcı** | Sadece hocaya demo |
| **Değerlendirme** | Uygulamanın çalışması yeterli, rapor veya sunum yok |
| **Çalışma ortamı** | Yerel bilgisayar, yayın yok |
| **1. dönem** | Web uygulaması |
| **2. dönem** | Aynı koddan masaüstü ve mobil uygulama, internette yayın |

## 3. Teknoloji

Proje **tamamen Rust** ile yazılır. Discord'un masaüstü uygulamasını Rust ile yeniden yazma yaklaşımı (Kasım 2026, GPUI) örnek alınmıştır. GPUI web'de çalışmadığı için arayüzde web, masaüstü ve mobili aynı kodla destekleyen **Dioxus** kullanılır.

| Katman | Teknoloji |
|---|---|
| Arayüz | **Dioxus**: 1. dönemde web (WASM), 2. dönemde masaüstü ve mobil |
| Sunucu | **Axum** + **Tokio** |
| Gerçek zamanlı iletişim | WebSocket (Axum) |
| Veritabanı | **PostgreSQL** (Docker) + **SQLx** |
| Kimlik doğrulama | E-posta + şifre, **Argon2** ile hash. Oturum token'ı web'de HttpOnly çerezde, 2. dönemde masaüstü ve mobilde `Authorization: Bearer` başlığında. Veritabanında token'ın sadece SHA-256 hash'i tutulur |
| Dosya depolama | Yerel disk (`uploads/`). 2. dönemde S3 uyumlu depolamaya geçilebilir |
| Ses ve görüntü | Tarayıcı WebRTC (eşler arası), sinyalleşme sunucunun WebSocket'i üzerinden |
| Ortak tipler | `shared` crate'i: istemci ve sunucu aynı veri tiplerini kullanır |

### Proje yapısı (Cargo workspace)

```
Dediko/
├── Cargo.toml            # workspace
├── docker-compose.yml    # PostgreSQL
├── crates/
│   ├── shared/           # ortak tipler: modeller, API istek/yanıtları, WS olayları
│   ├── server/           # Axum sunucusu
│   │   ├── migrations/   # SQLx migration'ları
│   │   └── src/
│   │       ├── routes/   # REST uç noktaları
│   │       ├── ws/       # WebSocket bağlantıları ve olay dağıtımı
│   │       ├── auth/
│   │       └── db/
│   └── app/              # Dioxus arayüzü
│       └── src/
│           ├── state/    # uygulama durumu, API ve WS istemcisi (düzenlerden bağımsız)
│           ├── layouts/
│           │   ├── chat/       # Sohbet düzeni (WhatsApp tarzı)
│           │   ├── server/     # Sunucu düzeni (Discord tarzı)
│           │   └── workspace/  # Çalışma alanı düzeni (Slack tarzı)
│           └── components/     # düzenler arası ortak parçalar (markdown, emoji seçici vb.)
└── PROJE.md
```

### Düzen sistemi

- **Mantık tek, görünüm üç.** Veri, API çağrıları ve gerçek zamanlı olaylar `state/` içinde bir kez yazılır. Her düzen aynı state'i okuyup kendi bileşenleriyle çizer.
- Düzenler aynı **ekran listesini** uygular: giriş, ana ekran, sohbet, ayarlar, profil, sunucu ayarları vb. Yeni bir ekran eklenince üç düzende de karşılığı yazılır.
- Kullanıcının düzen tercihi veritabanında saklanır. Böylece hangi cihazdan girerse girsin aynı düzeni görür.
- Kavramlar düzene göre adlandırılır. Örneğin "sunucu", Sohbet düzeninde *topluluk*, Çalışma alanı düzeninde *çalışma alanı* olarak görünür.

## 4. Özellikler ve öncelikler

Tek kişi ve 2 hafta olduğu için özellikler önceliğe göre ayrıldı:

- **P0:** Demo için şart. İlk önce bunlar yapılır.
- **P1:** P0 bitince yapılır.
- **P2:** Süre kalırsa. Kalmazsa 2. döneme kalır.

Numaralar özellik listesindeki sıradır.

### A. Hesap ve profil
| # | Özellik | Öncelik |
|---|---|---|
| 1 | E-posta ve şifreyle kayıt ve giriş | P0 |
| 5 | Profil fotoğrafı, kullanıcı adı, hakkında | P0 |
| 6 | Durum: çevrimiçi, boşta, rahatsız etmeyin, görünmez | P0 |
| 7 | Özel durum mesajı | P1 |
| 8 | Birden fazla cihazda oturum | P1 |

### B. Arkadaşlık ve kişiler
| # | Özellik | Öncelik |
|---|---|---|
| 9 | Arkadaş ekleme, kabul ve red | P0 |
| 11 | Kişi listesi ve çevrimiçi olanlar | P0 |
| 12 | Kullanıcı adıyla arama | P0 |
| 10 | Engelleme | P1 |

### C. Sunucular ve kanallar
| # | Özellik | Öncelik |
|---|---|---|
| 13 | Sunucu oluşturma, düzenleme, silme | P0 |
| 14 | Davet bağlantısı (süreli veya kullanım sınırlı) | P0 |
| 15 | Metin kanalları | P0 |
| 16 | Kanal kategorileri | P0 |
| 17 | Özel kanallar | P1 |
| 18 | Duyuru kanalı | P1 |
| 19 | Thread'ler | P2 |
| 21 | Herkese açık sunucuları keşfetme | P2 |

### D. Roller ve izinler
| # | Özellik | Öncelik |
|---|---|---|
| 25 | Sunucu sahibi ve yönetici yetkileri | P0 |
| 22 | Rol oluşturma (isim ve renk) | P1 |
| 23 | Rol bazlı izinler | P1 |
| 24 | Kanala özel izinler | P1 |
| 26 | Moderasyon: atma, yasaklama, susturma, zaman aşımı | P1 |
| 27 | Denetim kaydı | P2 |
| 28 | Otomatik moderasyon (küfür filtresi, spam) | P2 |

### E. Mesajlaşma
| # | Özellik | Öncelik |
|---|---|---|
| 29 | Gerçek zamanlı mesajlaşma | P0 |
| 30 | Birebir mesaj (DM) | P0 |
| 32 | Mesaj düzenleme ve silme | P0 |
| 33 | Mesaja yanıt verme | P0 |
| 35 | Emoji tepkileri | P0 |
| 37 | Mention (@kullanıcı, @rol, @herkes) | P0 |
| 38 | Markdown (kalın, italik, kod bloğu, spoiler) | P0 |
| 31 | Grup DM | P1 |
| 34 | Mesaj iletme | P1 |
| 39 | Yazıyor göstergesi: **ayara bağlı, varsayılan kapalı** | P1 |
| 40 | Okundu bilgisi: **ayara bağlı, varsayılan kapalı** | P1 |
| 41 | Mesaj sabitleme | P1 |
| 42 | Mesajı kaydetme veya yer imi | P1 |
| 43 | Mesaj arama (kişi, tarih, kanal filtresi). PostgreSQL tam metin arama | P1 |
| 44 | Bağlantı önizlemesi | P1 |
| 46 | Anket | P1 |
| 45 | GIF ve çıkartma | P2 |

### F. Medya ve dosyalar
| # | Özellik | Öncelik |
|---|---|---|
| 49 | Resim, video ve dosya gönderme | P0 |
| 51 | Sürükle-bırak ile yükleme | P0 |
| 52 | Medya galerisi | P1 |
| 50 | Sesli mesaj | P2 |

### G. Ses ve görüntü
| # | Özellik | Öncelik |
|---|---|---|
| 54 | Birebir sesli arama | P2 |
| 55 | Birebir görüntülü arama | P2 |
| 53 | Sesli kanallar | P2 |
| 56 | Grup görüntülü arama | P2 |
| 57 | Ekran paylaşımı | P2 |
| 58 | Bas-konuş, gürültü engelleme, ses ayarları | P2 |

> Bu gruptaki özelliklerin hepsi istendi ama WebRTC en riskli kısım. P0 ve P1 bittikten sonra, önce birebir aramayla başlanır.

### H. Bildirimler
| # | Özellik | Öncelik |
|---|---|---|
| 63 | Okunmamış sayacı ve rozetler | P0 |
| 60 | Tarayıcı bildirimleri | P1 |
| 62 | Kanal veya sunucu sessize alma | P1 |
| 64 | Sadece mention'da bildirim | P1 |

### I. Arayüz ve kişiselleştirme
| # | Özellik | Öncelik |
|---|---|---|
| 65 | Üç düzen arasında geçiş | P0 |
| 66 | Ayarlar dahil her ekranın düzene uyması | P0 |
| 67 | Açık ve koyu tema | P0 |
| 68 | Yazı boyutu, sıkışık veya rahat görünüm | P1 |
| 69 | Türkçe ve İngilizce | P1 |
| 70 | Klavye kısayolları | P1 |
| 71 | Erişilebilirlik (ekran okuyucu, yüksek kontrast) | P2 |

### J. Platformlar
| # | Özellik | Dönem |
|---|---|---|
| 72 | Web uygulaması | 1. dönem |
| 73 | Masaüstü uygulaması (Dioxus desktop) | 2. dönem |
| 74 | Mobil uygulama (Dioxus mobile) | 2. dönem |

### K. Ekstra
| # | Özellik | Öncelik |
|---|---|---|
| 80 | Hesap silme | P1 |
| 81 | Yönetici paneli (uygulama geneli istatistik, kullanıcı yönetimi) | P2 |

### İleride eklenebilir (kapsam dışı)
| # | Özellik |
|---|---|
| 2 | Telefon numarasıyla giriş |
| 3 | Google veya GitHub ile giriş |
| 4 | İki adımlı doğrulama |
| 20 | Forum kanalı |
| 36 | Özel sunucu emojileri |
| 47 | Zamanlanmış mesaj |
| 48 | Süreli veya kaybolan mesajlar |
| 59 | Sahne kanalı |
| 61 | Mobil push bildirimleri (2. dönemde mobil uygulamayla birlikte) |
| 75 | Bot desteği ve bot API'si |
| 76 | Webhook'lar |
| 77 | Slash komutları |
| 78 | Uçtan uca şifreleme |
| 79 | Veri dışa aktarma |
| 82 | Yapay zeka özellikleri |

## 5. Gizlilik

- **Yazıyor göstergesi** ve **okundu bilgisi** varsayılan olarak **kapalı**. Kullanıcı ayarlardan açabilir.
- Karşılıklılık kuralı: Okundu bilgisini kapatan kullanıcı, başkalarının okundu bilgisini de göremez.
- Görünmez durumdaki kullanıcı herkese çevrimdışı görünür.
- Engellenen kullanıcı DM gönderemez, arkadaşlık isteği atamaz.

## 6. Veri modeli (taslak)

```
users            id, username, email, password_hash, avatar_url, about,
                 status, custom_status, layout (chat|server|workspace),
                 theme, font_scale, density, locale,
                 show_typing, send_read_receipts, created_at
sessions         id, user_id, token_hash, device, created_at, expires_at
friendships      user_a, user_b, state (pending|accepted), requested_by
blocks           blocker_id, blocked_id

servers          id, name, icon_url, owner_id, is_public, created_at
server_members   server_id, user_id, nickname, joined_at, timeout_until
invites          code, server_id, created_by, max_uses, uses, expires_at
categories       id, server_id, name, position
channels         id, server_id, category_id, name, kind (text|announcement|voice),
                 is_private, position

roles            id, server_id, name, color, permissions (bitmask), position
member_roles     server_id, user_id, role_id
channel_overrides channel_id, role_id | user_id, allow (bitmask), deny (bitmask)
bans             server_id, user_id, reason, banned_by, created_at

conversations    id, kind (dm|group_dm), name          -- sunucu dışı sohbetler
conversation_members conversation_id, user_id

messages         id, channel_id | conversation_id, author_id, content,
                 reply_to_id, forwarded_from_id, edited_at, deleted_at,
                 pinned, created_at, search_vector (tsvector)
attachments      id, message_id, file_name, mime, size, path
reactions        message_id, user_id, emoji
mentions         message_id, user_id | role_id | everyone
polls / poll_options / poll_votes
bookmarks        user_id, message_id
read_states      user_id, channel_id | conversation_id, last_read_message_id, mention_count
mute_settings    user_id, server_id | channel_id, level (all|mentions|none)
```

İzinler Discord'daki gibi **bitmask** olarak tutulur: `SEND_MESSAGES`, `MANAGE_MESSAGES`, `MANAGE_CHANNELS`, `KICK`, `BAN`, `MENTION_EVERYONE` vb.

## 7. Sunucu ve istemci iletişimi

- **REST (Axum):** Kayıt, giriş, sunucu, kanal ve rol işlemleri, mesaj geçmişi (sayfalı), dosya yükleme, arama.
- **WebSocket:** Kullanıcı giriş yapınca tek bir bağlantı açılır. Sunucu, kullanıcının üye olduğu yerlerdeki olayları bu bağlantıdan gönderir.

Örnek WebSocket olayları (`shared` crate'inde tek bir `enum` olarak tanımlanır):

```
MessageCreated / MessageUpdated / MessageDeleted
ReactionAdded / ReactionRemoved
TypingStarted                 (sadece ayarı açık olanlar)
ReadStateUpdated
PresenceUpdated               (durum değişiklikleri)
ChannelCreated / ChannelUpdated / ChannelDeleted
MemberJoined / MemberLeft / MemberUpdated
FriendRequest / FriendAccepted
CallSignal                    (WebRTC offer/answer/ICE, P2)
```

## 8. İş planı (14 gün)

| Gün | İş |
|---|---|
| 1 ✅ | Workspace kurulumu, Docker + PostgreSQL, ilk migration'lar, Axum iskeleti, Dioxus web iskeleti |
| 2 ✅ | Kayıt, giriş, oturum. Profil ve durum |
| 3 ✅ | Sunucu, kategori ve kanal CRUD. Davet bağlantıları |
| 4 ✅ | WebSocket altyapısı, gerçek zamanlı mesajlaşma, mesaj geçmişi |
| 5 ✅ | DM, arkadaşlık sistemi, engelleme, kullanıcı arama |
| 6 ✅ | **Sunucu düzeni** (Discord tarzı): tüm P0 ekranları |
| 7 ✅ | **Sohbet düzeni** (WhatsApp tarzı): tüm P0 ekranları |
| 8 ✅ | **Çalışma alanı düzeni** (Slack tarzı): tüm P0 ekranları. Düzen geçişi, tema |
| 9 ✅ | Mesaj düzenleme, silme, yanıt, tepki, mention, Markdown. Dosya yükleme. Okunmamış sayaçları |
| 10 ✅ | Roller, izinler, kanal izinleri, moderasyon |
| 11 ✅ | Arama, sabitleme, yer imleri, grup DM, iletme, anket, bağlantı önizlemesi |
| 12 ✅ | Bildirimler, sessize alma, gizlilik ayarları, i18n, kısayollar, hesap silme |
| 13 ✅ | P2'den başla: önce birebir sesli ve görüntülü arama |
| 14 ✅ | Hata düzeltme, demo verisi, demo provası |

### Ek günler: kalan P2 özellikleri

| Gün | İş | Özellik |
|---|---|---|
| 15 ✅ | **Sesli mesaj:** mikrofon düğmesiyle kayıt, göndermeden dinleme, dalga biçimli oynatıcı | 50 |
| 16 ✅ | **Ekran paylaşımı:** aramada ekran ya da pencere gösterme; mikrofon ve kamera seçme | 57, 58'in bir kısmı |
| 17 ✅ | **Thread'ler, altyapı:** veritabanı, API, canlı olaylar, yan panelde konuşma | 19 |
| 18 ✅ | **Thread'ler, arayüz:** üç düzende görünüm, yanıt sayısı, okunmamış, bildirim, arama | 19 |
| 19 ✅ | **Denetim kaydı ve otomatik moderasyon:** kim ne yaptı listesi; yasaklı kelime ve spam engelleme | 27, 28 |
| 20 ✅ | **Keşfet ve çıkartma:** herkese açık sunucular sayfası; hazır çıkartmalar (GIF araması yok, dış servis gerekir) | 21, 45 |
| 21 ✅ | **Yönetici paneli:** istatistikler, kullanıcı ve sunucu yönetimi | 81 |
| 22 ✅ | **Erişilebilirlik:** ekran okuyucu, klavye, yüksek kontrast; Sunucu düzeninin telefona uyması | 71 |
| 23 ✅ | **Sesli kanallar:** kanala girip çıkma, içeride kimler var, konuşan kişi | 53 |
| 24 ✅ | **Grup araması:** sesli kanalda ve grup sohbetinde kamera ve ekran; bas-konuş | 56, 58 |
| 25 ✅ | **Kapanış:** hata düzeltme, demo verisi ve adımlarına yeni özellikler, prova | |
| 26 ✅ | **Hesap güvenliği:** şifre değiştirme; yönetici panelinden şifre sıfırlama ("şifremi unuttum" e-posta servisi gerektirdiği için onun yerine); açık oturumlar listesi ve diğer cihazlardan çıkış; giriş denemesi sınırı | 8 |
| 27 ✅ | **Sesli oda yetkileri:** sunucudan atılan, yasaklanan ya da gruptan çıkarılan kişi odadan düşer; yetkili odadakini susturur ve odadan çıkarır; kişi bazında ses seviyesi; gürültü engellemeyi açıp kapatma | 53, 58 |

- **15-18 öncelikli.** Düzenleri en çok bunlar güçlendirir. 19-24 süre kalırsa yapılır, sırası değişebilir.
- **26-27 teslimden sonra değil önce yapılır** (25. günün kullanıcı testinden çıkan eksikler). Yetişmezse 27 kısılır, 26 kısılmaz.
- **25. gün atlanmaz.** Teslimden en az iki gün önce, o ana kadar ne bittiyse onunla yapılır.
- **23 ve 24 ayrı dalda (branch) geliştirilir.** Çalışan birebir aramayı bozarsa `main`'e alınmaz.

> Her gün sonunda uygulama çalışır durumda olmalı. Bir gün uzarsa P1 ve P2 kısılır, P0 kısılmaz.

## 9. Demo senaryosu

1. `docker compose up` ve sunucuyu başlat. Demo verisi hazır olsun: kullanıcılar, bir sunucu, kanallar, mesaj geçmişi.
2. İki tarayıcı penceresi aç, iki farklı kullanıcıyla giriş yap.
3. Birinci kullanıcı **Sunucu düzeninde**, ikinci kullanıcı **Sohbet düzeninde**.
4. Aynı kanala mesaj yaz. Mesaj diğer pencereye anında, farklı bir arayüzde düşer.
5. İkinci kullanıcı ayarlardan **Çalışma alanı düzenine** geçer. Ayarlar ekranının da düzene göre değiştiğini göster.
6. Tepki, yanıt, mention, dosya gönderme, roller ve moderasyonu göster.
7. Hangi P2 özellikleri yapıldıysa (sesli arama vb.) onları göster.

## 10. Çalıştırma

Proje klasöründe üç ayrı terminalde:

```bash
docker compose up -d --wait                         # PostgreSQL
cargo run -p server                                 # sunucu: http://localhost:3000
cd crates/app && dx serve --platform web --port 8080   # arayüz: http://localhost:8080
```

Sunucu açılışta migration'ları kendisi uygular. Ayarlar `.env` dosyasında (örnek: `.env.example`).

Gereksinimler (Arch Linux):
- `sudo pacman -S rust rust-wasm docker docker-compose`
- `cargo install dioxus-cli@0.7.10 --locked`
- `cargo install sqlx-cli --locked --no-default-features --features rustls,postgres`

Sürümler: Rust 1.100, Dioxus 0.7.10, Axum 0.8, SQLx 0.9, PostgreSQL 17.

## 11. 2. dönem yol haritası

- Dioxus ile **masaüstü** (Windows, Linux, macOS) ve **mobil** (Android, iOS) derlemeleri. `state/` ve `shared` aynen kullanılır.
- Mobil push bildirimleri (#61)
- Sunucuyu internette yayınlama, dosyaları S3 uyumlu depolamaya taşıma, HTTPS
- 1. dönemde yetişmeyen P2 özellikleri
- "İleride eklenebilir" listesinden seçilenler

## 12. Riskler

| Risk | Önlem |
|---|---|
| Rust deneyimi yok | Kod asistanla birlikte yazılır. Basit ve okunur kod tercih edilir |
| Üç düzen = üç kat arayüz işi | Mantık `state/` içinde tek yerde. Düzenler sadece görünüm. Ortak bileşenler `components/` içinde |
| WebRTC zorluğu | P2'de ve en sona bırakıldı. Önce birebir arama, sonra grup |
| Dioxus ekosistemi küçük | Hazır bileşen beklenmiyor, CSS ile sade bileşenler yazılır |
| 2 hafta kısa | P0 → P1 → P2 sırası korunur. Her gün sonunda çalışan sürüm |

---

*Bu proje bir yapay zeka asistanıyla birlikte geliştirilmektedir.*
