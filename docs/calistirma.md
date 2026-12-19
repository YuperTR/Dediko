# Çalıştırma

Komutlar Windows (PowerShell), macOS ve Linux'ta aynıdır. Gerekli programları henüz kurmadıysan: [Windows](kurulum/windows.md) · [macOS](kurulum/macos.md) · [Linux](kurulum/linux.md)

## İlk kurulum

Bir kez yapman yeterli:

```bash
git clone https://github.com/YuperTR/Dediko.git
cd Dediko
cp .env.example .env
```

## Başlat

**1. Veritabanı** (Docker açık olmalı):

```bash
docker compose up -d --wait
```

**2. Sunucu.** Bu terminal açık kalsın:

```bash
cargo run -p server
```

**3. Arayüz.** İkinci bir terminalde, yine `Dediko` klasöründen:

```bash
cd crates/app
dx serve --platform web --port 8080
```

Ardından http://localhost:8080 adresini aç. İlk derleme uzun sürer, sonrakiler hızlıdır. Veritabanı tabloları sunucu ilk açıldığında kendiliğinden oluşur.

## Örnek veriyle dene

Sunucu çalışırken üçüncü bir terminalde:

```bash
node demo/seed.mjs
```

Bu komut her biri farklı düzende üç kullanıcı, iki ortak sunucu ve örnek mesajlar oluşturur. Giriş bilgileri [demo/hesaplar.json](../demo/hesaplar.json) dosyasında. Gerçek zamanlı mesajlaşmayı görmek için iki farklı tarayıcıda iki ayrı hesapla giriş yap. Adım adım gösterim için: [Demo](demo.md).

Demo hesaplarının ve `.env.example` içindeki veritabanının şifreleri herkese açıktır; sadece kendi bilgisayarında kullan.

## Durdur

Sunucu ve arayüz terminallerinde `Ctrl+C`, sonra:

```bash
docker compose down
```

Veriler saklanır. Veritabanındaki **her şeyi silip** baştan başlamak için `docker compose down -v` kullan.

## Sık karşılaşılan sorunlar

| Sorun | Çözüm |
|---|---|
| 5432 portu kullanımda | Bilgisayarında başka bir PostgreSQL çalışıyor; onu durdur. |
| 3000 ya da 8080 portu kullanımda | Önceki sunucu ya da arayüz hâlâ açık olabilir; kapat. Arayüz bu iki porta göre ayarlı. |
| Sunucu veritabanına bağlanamıyor | Docker'ın çalıştığını ve `.env` dosyasını oluşturduğunu kontrol et. |
| Tarayıcıda eski bir derleme hatası kalıyor | `dx serve`'ü durdurup yeniden başlat. |
| Aramada kamera ya da mikrofon açılmıyor | Adres `localhost` olmalı; tarayıcının site izinlerinden kamera ve mikrofona izin ver. |
| wasm-bindgen ya da Dioxus sürüm uyuşmazlığı | `dx --version` 0.7.10 göstermeli. |
