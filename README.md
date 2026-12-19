# Dediko

**Tek sohbet uygulaması, üç tanıdık düzen.**

Yeni bir mesajlaşma uygulamasına geçmenin zor yanı, arayüze yeniden alışmaktır. Dediko'da herkes aynı sunucularda ve sohbetlerde buluşur, ama arayüzü kendi alışkanlığına göre seçer:

| Düzen | Kime tanıdık gelir |
|---|---|
| **Sohbet düzeni** | WhatsApp kullananlara |
| **Sunucu düzeni** | Discord kullananlara |
| **Çalışma alanı düzeni** | Slack kullananlara |

Sunucusu da arayüzü de Rust ile yazılıyor.

![Bir sunucudaki genel kanalı, kanal listesi ve üyeler](docs/sunucu.png)

> **Geliştirme aşamasında.** Mesajlaşma altyapısı çalışıyor. Üç düzenden ilki, Sunucu düzeni hazır. Diğer ikisi seçilebiliyor, ama kendi tasarımları gelene kadar Sunucu düzeninin farklı vurgu rengiyle görünüyor.

## Özellikler

**Çalışanlar**

- Kayıt, giriş, profil fotoğrafı, çevrimiçi durumu ve özel durum mesajı
- Sunucular, kategoriler, metin ve duyuru kanalları
- Süreli ya da kullanım sınırlı davet bağlantıları
- Gerçek zamanlı mesajlaşma ve mesaj geçmişi; bağlantı koparsa kendiliğinden yeniden bağlanma
- Birebir mesajlar (DM), arkadaşlık istekleri, engelleme ve kullanıcı arama
- Sunucu düzeni: sunucu şeridi, katlanan kategoriler, üye listesi ve tam ekran ayarlar
- Açık ve koyu tema, yazı boyutu ve sıkışık görünüm

**Sırada**

- Sohbet düzeni ve Çalışma alanı düzeni
- Mesaj düzenleme, yanıt, emoji tepkileri, mention, Markdown ve dosya gönderme
- Roller, izinler ve moderasyon
- Mesaj arama, bildirimler ve İngilizce arayüz
- Sesli ve görüntülü arama
- Masaüstü ve mobil uygulamalar

Özelliklerin tamamı ve öncelikleri [PROJE.md](PROJE.md) dosyasında.

## Kurulum

Gerekenler:

- WebAssembly hedefiyle birlikte güncel bir Rust (1.100 ile geliştiriliyor)
- Docker ve Docker Compose
- Dioxus CLI

```bash
# rustup kullanıyorsan
rustup target add wasm32-unknown-unknown
# Arch Linux'ta Rust'ı pacman ile kurduysan
sudo pacman -S rust-wasm

cargo install dioxus-cli@0.7.10 --locked
```

Projeyi indir ve veritabanını başlat:

```bash
git clone https://github.com/YuperTR/Dediko.git
cd Dediko
cp .env.example .env
docker compose up -d --wait
```

Sunucuyu ve arayüzü iki ayrı terminalde çalıştır:

```bash
cargo run -p server
```

```bash
cd crates/app
dx serve --platform web --port 8080
```

Ardından http://localhost:8080 adresini aç. Veritabanı tabloları sunucu ilk açıldığında kendiliğinden oluşur.

### Örnek veriyle dene

Sunucu çalışırken (Node.js 18 ya da üstü gerekir):

```bash
node demo/seed.mjs
```

Bu komut üç kullanıcı, ortak bir sunucu ve birkaç mesaj oluşturur. Giriş bilgileri [demo/hesaplar.json](demo/hesaplar.json) dosyasında. Gerçek zamanlı mesajlaşmayı görmek için iki farklı tarayıcıda iki ayrı hesapla giriş yap.

Demo hesaplarının ve `.env.example` içindeki veritabanının şifreleri herkese açıktır; sadece kendi bilgisayarında kullan.

## Nasıl çalışıyor?

```
crates/
  shared/   Sunucu ve arayüzün ortak tipleri, doğrulama kuralları
  server/   REST API, WebSocket ve veritabanı
  app/      Web arayüzü (WebAssembly)
```

| Katman | Teknoloji |
|---|---|
| Arayüz | [Dioxus](https://dioxuslabs.com) 0.7 |
| Sunucu | [Axum](https://github.com/tokio-rs/axum) 0.8, Tokio |
| Veritabanı | PostgreSQL 17, [SQLx](https://github.com/launchbadge/sqlx) 0.9 |

Arayüz verileri REST ile yükler, sonraki değişiklikleri WebSocket'ten alır. İki taraf da aynı Rust tiplerini kullandığı için biri değişip diğeri unutulursa proje derlenmez. Arayüzün verisi ve mantığı tek yerde durur; düzenler yalnızca görünümü değiştirir.

## Gizlilik

- "Yazıyor..." göstergesi ve okundu bilgisi ayarları varsayılan olarak kapalı. Göstergelerin kendisi henüz eklenmedi.
- Görünmez durumdaki kullanıcı herkese çevrimdışı görünür.
- Şifreler Argon2 ile saklanır. Oturum anahtarlarının veritabanında yalnızca özeti bulunur.
- Mesajlar uçtan uca şifreli değildir.

## Proje hakkında

Dediko bir üniversite dönem projesidir. WhatsApp, Discord ve Slack kendi sahiplerinin markalarıdır; Dediko'nun bu şirketlerle bir bağlantısı yoktur.
