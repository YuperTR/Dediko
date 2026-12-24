use crate::ts;
use serde::{Deserialize, Serialize};

pub const USERNAME_MIN: usize = 3;
pub const USERNAME_MAX: usize = 32;
pub const PASSWORD_MIN: usize = 8;
pub const PASSWORD_MAX: usize = 128;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisterRequest {
    pub username: String,
    pub email: String,
    pub password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginRequest {
    /// Kullanıcı adı ya da e-posta
    pub login: String,
    pub password: String,
}

/// Kullanıcı adı kurallarını kontrol eder. Hem arayüz (anlık uyarı) hem
/// sunucu (asıl kontrol) aynı fonksiyonu kullanır.
pub fn validate_username(username: &str) -> Result<(), &'static str> {
    let len = username.chars().count();
    if len < USERNAME_MIN {
        return Err(ts!("Kullanıcı adı en az 3 karakter olmalı.", "Username must be at least 3 characters."));
    }
    if len > USERNAME_MAX {
        return Err(ts!("Kullanıcı adı en fazla 32 karakter olabilir.", "Username can be at most 32 characters."));
    }
    if !username
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.')
    {
        return Err(ts!("Kullanıcı adında sadece harf (a-z), rakam, _ ve . kullanılabilir.", "Username can only contain letters (a-z), digits, _ and ."));
    }
    Ok(())
}

pub fn validate_email(email: &str) -> Result<(), &'static str> {
    let valid = match email.split_once('@') {
        Some((local, domain)) => {
            !local.is_empty() && domain.contains('.') && !domain.starts_with('.') && !domain.ends_with('.')
        }
        None => false,
    };
    if !valid || email.len() > 254 || email.contains(char::is_whitespace) {
        return Err(ts!("Geçerli bir e-posta adresi girin.", "Enter a valid email address."));
    }
    Ok(())
}

pub fn validate_password(password: &str) -> Result<(), &'static str> {
    let len = password.chars().count();
    if len < PASSWORD_MIN {
        return Err(ts!("Şifre en az 8 karakter olmalı.", "Password must be at least 8 characters."));
    }
    if len > PASSWORD_MAX {
        return Err(ts!("Şifre en fazla 128 karakter olabilir.", "Password can be at most 128 characters."));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usernames() {
        assert!(validate_username("yusuf_42").is_ok());
        assert!(validate_username("ab").is_err());
        assert!(validate_username("boşluk var").is_err());
        assert!(validate_username("türkçe").is_err());
    }

    #[test]
    fn emails() {
        assert!(validate_email("a@b.co").is_ok());
        assert!(validate_email("ab.co").is_err());
        assert!(validate_email("a@b").is_err());
        assert!(validate_email("a b@c.de").is_err());
    }
}

/// Bu kadar hatalı girişten sonra hesap kısa süre kilitlenir.
pub const LOGIN_ATTEMPTS: usize = 5;
/// Hatalı denemelerin sayıldığı süre (dakika); kilit de bu kadar sürer.
pub const LOGIN_WINDOW_MINUTES: i64 = 10;

/// `PUT /api/users/me/password`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChangePassword {
    pub current: String,
    pub new: String,
}

/// Yöneticinin sıfırladığı şifre: bir kez gösterilir.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TempPassword {
    pub password: String,
}

/// Açık oturum (bir cihaz ya da tarayıcı).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionInfo {
    pub id: uuid::Uuid,
    /// Tarayıcının kendini tanıttığı metin.
    pub device: Option<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub last_seen: chrono::DateTime<chrono::Utc>,
    /// Bu isteği gönderen oturum.
    pub current: bool,
}

impl SessionInfo {
    /// "Firefox · Linux" gibi kısa ad.
    pub fn label(&self) -> String {
        device_label(self.device.as_deref().unwrap_or(""))
    }
}

/// Tarayıcı kimlik metninden tarayıcı ve işletim sistemi adı.
pub fn device_label(ua: &str) -> String {
    let browser = [("Edg/", "Edge"), ("OPR/", "Opera"), ("Firefox/", "Firefox"), ("Chrome/", "Chrome"), ("Safari/", "Safari")]
        .iter()
        .find(|(k, _)| ua.contains(k))
        .map(|(_, v)| *v);
    let os = [("Android", "Android"), ("iPhone", "iOS"), ("iPad", "iOS"), ("Windows", "Windows"), ("Mac OS X", "macOS"), ("Linux", "Linux")]
        .iter()
        .find(|(k, _)| ua.contains(k))
        .map(|(_, v)| *v);
    match (browser, os) {
        (Some(b), Some(o)) => format!("{b} · {o}"),
        (Some(x), None) | (None, Some(x)) => x.to_string(),
        (None, None) => ts!("Bilinmeyen cihaz", "Unknown device").to_string(),
    }
}

#[cfg(test)]
mod device_tests {
    use super::device_label;

    #[test]
    fn tarayici_ve_sistem() {
        assert_eq!(device_label("Mozilla/5.0 (X11; Linux x86_64; rv:140.0) Gecko/20100101 Firefox/140.0"), "Firefox · Linux");
        assert_eq!(device_label("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0 Safari/537.36 Edg/140.0"), "Edge · Windows");
        assert_eq!(device_label("Mozilla/5.0 (Linux; Android 14) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0 Mobile Safari/537.36"), "Chrome · Android");
        assert_eq!(device_label("Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1"), "Safari · iOS");
        assert_eq!(device_label("curl/8.0"), "Bilinmeyen cihaz");
    }
}
