# Windows'ta kurulum

Windows 10 ve 11 için. Komutları **PowerShell**'de çalıştır.

## 1. Git, Node.js ve Docker

```powershell
winget install --id Git.Git
winget install --id OpenJS.NodeJS.LTS
winget install --id Docker.DockerDesktop
```

Node.js yalnızca örnek veriyi yüklemek için gerekiyor.

Kurulumdan sonra bilgisayarı yeniden başlat ve Docker Desktop'ı aç. Docker WSL 2'yi kurmanı ya da güncellemeni isterse:

```powershell
wsl --install
```

## 2. Rust

```powershell
winget install --id Rustlang.Rustup
```

Rust'ın Windows'ta Microsoft'un C++ derleme araçlarına ihtiyacı var. Yüklü değilse [Visual Studio Community](https://visualstudio.microsoft.com/tr/downloads/) kurucusunu indir ve **C++ ile masaüstü geliştirme** (Desktop development with C++) seçeneğini işaretle.

PowerShell'i kapatıp yeniden aç, sonra tarayıcı hedefini ekle:

```powershell
rustup default stable
rustup target add wasm32-unknown-unknown
```

## 3. Dioxus CLI

```powershell
cargo install dioxus-cli@0.7.10 --locked
```

Kaynaktan derlendiği için uzun sürebilir.

## 4. Kontrol et

```powershell
docker compose version
cargo --version
dx --version
node --version
```

Dördü de sürüm numarası yazıyorsa hazırsın: **[Çalıştırma](../calistirma.md)**

## Windows'a özgü sorunlar

| Sorun | Çözüm |
|---|---|
| `link.exe` not found | C++ derleme araçları eksik. 2. adımdaki Visual Studio seçeneğini kur. |
| `cargo` ya da `dx` tanınmıyor | PowerShell'i kapatıp yeniden aç. |
| Docker'a bağlanılamıyor | Docker Desktop'ın açık olduğundan ve başlamasını tamamladığından emin ol. |
