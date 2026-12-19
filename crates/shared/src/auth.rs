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
