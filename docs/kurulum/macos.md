# macOS'ta kurulum

Hem Apple Silicon (M serisi) hem Intel Mac'ler için. Komutları **Terminal**'de çalıştır.

## 1. Geliştirici araçları

Git ve C derleyicisi bu paketle gelir:

```bash
xcode-select --install
```

## 2. Docker ve Node.js

[Homebrew](https://brew.sh) kuruluysa:

```bash
brew install --cask docker-desktop
brew install node
```

Homebrew kullanmıyorsan [Docker Desktop](https://www.docker.com/products/docker-desktop/) ve [Node.js](https://nodejs.org) sitelerinden indirebilirsin. Node.js yalnızca örnek veriyi yüklemek için gerekiyor.

Docker Desktop'ı bir kez aç ve kurulumunu tamamla.

## 3. Rust

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

Terminali kapatıp yeniden aç, sonra tarayıcı hedefini ekle:

```bash
rustup target add wasm32-unknown-unknown
```

## 4. Dioxus CLI

```bash
cargo install dioxus-cli@0.7.10 --locked
```

Kaynaktan derlendiği için uzun sürebilir.

## 5. Kontrol et

```bash
docker compose version
cargo --version
dx --version
node --version
```

Dördü de sürüm numarası yazıyorsa hazırsın: **[Çalıştırma](../calistirma.md)**

## macOS'a özgü sorunlar

| Sorun | Çözüm |
|---|---|
| `xcrun: error` ya da `linker cc not found` | 1. adımı tekrarla. |
| `cargo` ya da `dx` bulunamadı | Terminali kapatıp yeniden aç. |
| Docker'a bağlanılamıyor | Docker Desktop'ın açık olduğundan emin ol. |
| Homebrew'in Rust'ı da kurulu ve wasm hedefi bulunamıyor | `brew uninstall rust` ile kaldır, rustup'ınkini kullan. |
