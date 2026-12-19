//! Yanıtların dili. Arayüz seçili dili `Accept-Language` başlığıyla bildirir;
//! isteği işleyen görev boyunca `t!` metinleri o dilde üretilir.

use axum::{extract::Request, http::header::ACCEPT_LANGUAGE, middleware::Next, response::Response};

tokio::task_local! {
    static ENGLISH: bool;
}

pub fn init() {
    shared::i18n::set_source(|| ENGLISH.try_with(|v| *v).unwrap_or(false));
}

pub async fn from_request(req: Request, next: Next) -> Response {
    let english = req.headers().get(ACCEPT_LANGUAGE).is_some_and(|v| v.as_bytes().starts_with(b"en"));
    ENGLISH.scope(english, next.run(req)).await
}
