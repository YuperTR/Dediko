# Linux'ta kurulum

Ubuntu/Debian, Fedora ve Arch tabanlı dağıtımlar için. Kendi dağıtımının bölümünü uygula, sonra 2. adımdan devam et.

## 1. Sistem paketleri ve Rust

Node.js yalnızca örnek veriyi yüklemek için gerekiyor; 18 ya da üstü olmalı.

### Ubuntu / Debian

```bash
sudo apt update
sudo apt install git curl build-essential pkg-config libssl-dev nodejs
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

Docker için resmi adımları izle: [Ubuntu](https://docs.docker.com/engine/install/ubuntu/) · [Debian](https://docs.docker.com/engine/install/debian/)

### Fedora

```bash
sudo dnf install git curl gcc pkgconf-pkg-config openssl-devel nodejs
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

Docker için resmi adımları izle: [Fedora](https://docs.docker.com/engine/install/fedora/)

### Arch Linux (CachyOS, Manjaro...)

```bash
sudo pacman -S --needed git base-devel openssl nodejs docker docker-compose rust rust-wasm
```

Rust'ı zaten rustup ile kullanıyorsan `rust` ve `rust-wasm` paketlerini listeden çıkar.

## 2. Tarayıcı hedefi

Rust'ı **rustup** ile kurduysan terminali yeniden açıp çalıştır. Arch'ta `rust-wasm` kurduysan bu adımı atla.

```bash
rustup target add wasm32-unknown-unknown
```

## 3. Docker

```bash
sudo systemctl enable --now docker
sudo usermod -aG docker $USER
```

İkinci komut Docker'ı `sudo` yazmadan kullanmanı sağlar. Bu grubun üyeleri bilgisayarda yönetici (root) yetkisine denk bir erişim kazanır; istemiyorsan atla ve `docker` komutlarının başına `sudo` ekle.

Grubun etkin olması için oturumu kapatıp yeniden aç.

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

## Linux'a özgü sorunlar

| Sorun | Çözüm |
|---|---|
| `dx` bulunamadı | `~/.cargo/bin` klasörünü `PATH`'e ekle. |
| `permission denied ... docker.sock` | Oturumu kapatıp yeniden aç ya da komutu `sudo` ile çalıştır. |
| Dioxus CLI derlenirken OpenSSL hatası | 1. adımdaki OpenSSL ve pkg-config paketlerini kur. |
