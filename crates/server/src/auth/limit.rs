//! Hatalı şifre denemelerini sınırlar: aynı hesaba kısa sürede çok deneme yapılırsa
//! bir süre giriş kabul edilmez. Bellekte tutulur; sunucu yeniden başlarsa sıfırlanır.

use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use axum::http::StatusCode;
use shared::{LOGIN_ATTEMPTS, LOGIN_WINDOW_MINUTES, t};

use crate::error::AppError;

static FAILS: Mutex<Option<HashMap<String, Vec<Instant>>>> = Mutex::new(None);

fn window() -> Duration {
    Duration::from_secs(LOGIN_WINDOW_MINUTES as u64 * 60)
}

/// Kilitliyse hata döner. `key`: küçük harfli kullanıcı adı ya da e-posta.
pub fn check(key: &str) -> Result<(), AppError> {
    let mut guard = FAILS.lock().unwrap();
    let map = guard.get_or_insert_with(HashMap::new);
    let now = Instant::now();
    // Eski kayıtları temizle.
    map.retain(|_, list| {
        list.retain(|t| now.duration_since(*t) < window());
        !list.is_empty()
    });
    let Some(list) = map.get(key).filter(|l| l.len() >= LOGIN_ATTEMPTS) else { return Ok(()) };
    let wait = window().saturating_sub(now.duration_since(list[list.len() - LOGIN_ATTEMPTS]));
    let minutes = wait.as_secs().div_ceil(60).max(1);
    Err(AppError::new(
        StatusCode::TOO_MANY_REQUESTS,
        "too_many_attempts",
        t!("Çok fazla hatalı deneme. {minutes} dakika sonra tekrar dene.", "Too many failed attempts. Try again in {minutes} minutes."),
    ))
}

pub fn failed(key: &str) {
    FAILS.lock().unwrap().get_or_insert_with(HashMap::new).entry(key.to_string()).or_default().push(Instant::now());
}

pub fn succeeded(key: &str) {
    if let Some(map) = FAILS.lock().unwrap().as_mut() {
        map.remove(key);
    }
}
