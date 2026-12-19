# Nasıl çalışıyor?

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

Arayüz verileri REST ile yükler, sonraki değişiklikleri WebSocket'ten alır. Sesli ve görüntülü arama WebRTC ile yapılır. İki taraf da aynı Rust tiplerini kullandığı için biri değişip diğeri unutulursa proje derlenmez.

Arayüzün verisi ve mantığı tek yerde (`crates/app/src/pages/`) durur; düzenler (`crates/app/src/layouts/`) yalnızca görünümü değiştirir.

## Gizlilik ve güvenlik

- "Yazıyor..." göstergesi ve okundu bilgisi varsayılan olarak kapalı. Okundu bilgisi ancak iki taraf da açtıysa görünür.
- Aramalarda ses ve görüntü tarayıcılar arasında doğrudan akar; sunucudan geçmez ve kaydedilmez.
- Görünmez durumdaki kullanıcı herkese çevrimdışı görünür.
- Şifreler Argon2 ile saklanır. Oturum anahtarlarının veritabanında yalnızca özeti bulunur.
- Mesajlara eklenen dosyaları yalnızca o mesajı görebilenler açabilir. HTML ve SVG gibi dosyalar sayfada açılmaz, sadece indirilir.
- Silinen mesajın metni ve dosyaları sunucudan da silinir.
- Mesajlar uçtan uca şifreli değildir.

## Testler

Uçtan uca testler ve nasıl çalıştırıldıkları [tests/e2e](../tests/e2e/README.md) klasöründe.
