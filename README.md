# Dediko

**Tek sohbet uygulaması, üç tanıdık düzen.**

Yeni bir mesajlaşma uygulamasına geçmenin zor yanı, arayüze yeniden alışmaktır. Dediko'da herkes aynı sunucularda ve sohbetlerde buluşur, ama arayüzü kendi alışkanlığına göre seçer:

| Düzen | Kime tanıdık gelir |
|---|---|
| **Sohbet düzeni** | WhatsApp kullananlara |
| **Sunucu düzeni** | Discord kullananlara |
| **Çalışma alanı düzeni** | Slack kullananlara |

Sunucusu da arayüzü de Rust ile yazılıyor.

Aynı kanal, üç farklı kullanıcının ekranında:

**Sunucu düzeni**

![Sunucu düzeninde genel kanalı, kanal listesi ve üyeler](docs/sunucu.png)

**Sohbet düzeni**

![Sohbet düzeninde aynı kanal, mesajlar balon olarak](docs/sohbet.png)

**Çalışma alanı düzeni**

![Çalışma alanı düzeninde aynı kanal, kanallar ve direkt mesajlar aynı kenar çubuğunda](docs/calisma-alani.png)

> **İlk sürüm hazır.** Şimdilik web'de ve kendi bilgisayarında çalışıyor. Masaüstü ve mobil sürümler sırada.

## Özellikler

**Çalışanlar**

- Kayıt, giriş, profil fotoğrafı, çevrimiçi durumu ve özel durum mesajı
- Sunucular, kategoriler, metin ve duyuru kanalları
- Süreli ya da kullanım sınırlı davet bağlantıları
- Gerçek zamanlı mesajlaşma ve mesaj geçmişi; bağlantı koparsa kendiliğinden yeniden bağlanma
- Mesaj düzenleme, silme, yanıt, emoji tepkileri, @anma ve Markdown
- Yanıt dizileri (thread): bir mesajın altında, yan panelde ayrı konuşma; takip etme, okunmamış sayısı ve bildirim
- Denetim kaydı (kim ne yaptı) ve otomatik moderasyon: yasaklı kelime, bağlantı, anma sınırı ve spam engelleme
- Keşfet: herkese açık sunuculara davetsiz katılma; hazır çıkartmalar
- Yönetici paneli: uygulama geneli istatistikler, hesap askıya alma, geçici şifre verme, sunucu silme (`ADMIN_USERS` ayarı)
- Hesap güvenliği: şifre değiştirme, açık oturumlar ve diğer cihazlardan çıkış, hatalı giriş denemesi sınırı
- Erişilebilirlik: yüksek kontrast tema, klavyeyle içeriğe atlama, ekran okuyucu desteği; üç düzen de telefona uyar
- Sesli mesaj: kaydetme, göndermeden dinleme, hızlı oynatma
- Resim, video ve dosya gönderme; sürükleyip bırakarak da eklenir
- Mesaj arama, sabitleme, kaydetme ve iletme, anket, bağlantı önizlemesi
- Grup sohbetleri
- Renkli roller, rol ve kanal izinleri, özel kanallar
- Moderasyon: atma, yasaklama, susturma ve zaman aşımı
- Okunmamış mesaj sayaçları ve "Yeni mesajlar" çizgisi
- Birebir mesajlar (DM), arkadaşlık istekleri, engelleme ve kullanıcı arama
- Sunucu düzeni: sunucu şeridi, katlanan kategoriler, üye listesi ve tam ekran ayarlar
- Sohbet düzeni: tek sohbet listesi, mesaj balonları, topluluklar ve telefon genişliğine uyan görünüm
- Çalışma alanı düzeni: kanallar ve DM'ler tek kenar çubuğunda, kanal ayrıntıları paneli
- Düzeni kayıtta seçme, ayarlardan istediğin an değiştirme
- Tarayıcı bildirimleri, sessize alma, "yazıyor" ve okundu bilgisi
- Birebir sesli ve görüntülü arama; ekran paylaşımı, mikrofon ve kamera seçme
- Sesli kanallar ve grup sohbetinde sesli oda (8 kişiye kadar): kimin içeride olduğu, konuşanın işareti, kamera, ekran paylaşımı ve bas-konuş (V)
- Sesli odada yetkililer: susturma ve odadan çıkarma; atılan ya da gruptan çıkarılan kişi odadan düşer. Herkes için kişi bazında ses seviyesi, gürültü engelleme ayarı ve kulaklığı kapatma (odada ve aramada)
- Türkçe ve İngilizce arayüz, klavye kısayolları, hızlı geçiş (Ctrl+K)
- Açık ve koyu tema, yazı boyutu ve sıkışık görünüm

**Sırada**

- Masaüstü ve mobil uygulamalar

## Kurulum

Önce işletim sistemine göre gerekli programları kur, sonra projeyi çalıştır:

1. **Programları kur:** [Windows](docs/kurulum/windows.md) · [macOS](docs/kurulum/macos.md) · [Linux](docs/kurulum/linux.md)
2. **[Çalıştır](docs/calistirma.md):** veritabanı, sunucu, arayüz ve örnek veri

## Belgeler

| Belge | İçerik |
|---|---|
| [Çalıştırma](docs/calistirma.md) | Başlatma, demo hesapları, durdurma, sık sorunlar |
| [Demo](docs/demo.md) | Uygulamayı baştan sona gösterme adımları |
| [Nasıl çalışıyor?](docs/mimari.md) | Kod yapısı, teknolojiler, gizlilik |
| [Proje planı](PROJE.md) | Bütün özellikler ve öncelikleri |
| [Durum](DURUM.md) | Güncel ilerleme ve teknik kararlar |
| [Testler](tests/e2e/README.md) | Uçtan uca testler |

## Proje hakkında

Dediko bir üniversite dönem projesidir. WhatsApp, Discord ve Slack kendi sahiplerinin markalarıdır; Dediko'nun bu şirketlerle bir bağlantısı yoktur.
