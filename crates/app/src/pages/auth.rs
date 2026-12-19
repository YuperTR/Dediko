//! Giriş ve kayıt ekranları. Henüz kimin hangi düzeni seçtiği bilinmediği
//! için bu ekranlar düzenden bağımsız, sade bir tasarımda.

use dioxus::prelude::*;
use shared::{Layout, LoginRequest, RegisterRequest, UpdateSettings, validate_email, validate_password, validate_username};

use crate::{
    Route, api,
    components::{ErrorBox, LayoutPicker},
    session::{Session, use_return_to, use_session},
};

/// Giriş yapılmışsa ana ekrana (ya da girişten önceki sayfaya) yönlendirir.
fn redirect_if_logged_in() {
    let session = use_session();
    let mut return_to = use_return_to();
    let nav = navigator();
    use_effect(move || {
        if matches!(*session.read(), Session::User(_)) {
            let target = return_to.write().take().unwrap_or(Route::Home {});
            nav.replace(target);
        }
    });
}

#[component]
pub fn Login() -> Element {
    redirect_if_logged_in();
    let mut session = use_session();
    let mut login = use_signal(String::new);
    let mut password = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);

    let submit = move |evt: FormEvent| {
        evt.prevent_default();
        if busy() {
            return;
        }
        busy.set(true);
        error.set(None);
        spawn(async move {
            let req = LoginRequest { login: login(), password: password() };
            match api::login(&req).await {
                Ok(me) => session.set(Session::User(me)),
                Err(e) => error.set(Some(e.message)),
            }
            busy.set(false);
        });
    };

    rsx! {
        AuthCard { title: "Tekrar hoş geldin",
            form { onsubmit: submit,
                label { "Kullanıcı adı ya da e-posta"
                    input { value: "{login}", autocomplete: "username", autofocus: true, required: true,
                        oninput: move |e| login.set(e.value()) }
                }
                label { "Şifre"
                    input { r#type: "password", value: "{password}", autocomplete: "current-password", required: true,
                        oninput: move |e| password.set(e.value()) }
                }
                ErrorBox { message: error() }
                button { class: "primary", r#type: "submit", disabled: busy(),
                    if busy() { "Giriş yapılıyor..." } else { "Giriş yap" }
                }
            }
            p { class: "muted", "Hesabın yok mu? "
                Link { to: Route::Register {}, "Kayıt ol" }
            }
        }
    }
}

#[component]
pub fn Register() -> Element {
    redirect_if_logged_in();
    let mut session = use_session();
    let mut username = use_signal(String::new);
    let mut email = use_signal(String::new);
    let mut password = use_signal(String::new);
    let mut password2 = use_signal(String::new);
    let mut layout = use_signal(Layout::default);
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);

    // Yazarken anında gösterilen uyarılar (asıl kontrol sunucuda).
    let username_hint = use_memo(move || {
        let u = username();
        (!u.is_empty()).then(|| validate_username(u.trim()).err()).flatten()
    });
    let mismatch = use_memo(move || !password2().is_empty() && password() != password2());

    let submit = move |evt: FormEvent| {
        evt.prevent_default();
        if busy() {
            return;
        }
        let check = validate_username(username().trim())
            .and_then(|_| validate_email(email().trim()))
            .and_then(|_| validate_password(&password()))
            .and_then(|_| if mismatch() { Err("Şifreler eşleşmiyor.") } else { Ok(()) });
        if let Err(msg) = check {
            error.set(Some(msg.into()));
            return;
        }
        busy.set(true);
        error.set(None);
        spawn(async move {
            let req = RegisterRequest { username: username(), email: email(), password: password() };
            match api::register(&req).await {
                Ok(mut me) => {
                    if me.settings.layout != layout() {
                        // Olmazsa hesap yine açılır; düzen ayarlardan değiştirilebilir.
                        let req = UpdateSettings { layout: Some(layout()), ..Default::default() };
                        if let Ok(updated) = api::update_settings(&req).await {
                            me = updated;
                        }
                    }
                    session.set(Session::User(me))
                }
                Err(e) => error.set(Some(e.message)),
            }
            busy.set(false);
        });
    };

    rsx! {
        AuthCard { title: "Hesap oluştur",
            form { onsubmit: submit,
                label { "Kullanıcı adı"
                    input { value: "{username}", autocomplete: "username", autofocus: true, required: true,
                        oninput: move |e| username.set(e.value()) }
                    if let Some(hint) = username_hint() { small { class: "hint", "{hint}" } }
                }
                label { "E-posta"
                    input { r#type: "email", value: "{email}", autocomplete: "email", required: true,
                        oninput: move |e| email.set(e.value()) }
                }
                label { "Şifre"
                    input { r#type: "password", value: "{password}", autocomplete: "new-password", required: true,
                        oninput: move |e| password.set(e.value()) }
                    small { class: "muted", "En az 8 karakter" }
                }
                label { "Şifre (tekrar)"
                    input { r#type: "password", value: "{password2}", autocomplete: "new-password", required: true,
                        oninput: move |e| password2.set(e.value()) }
                    if mismatch() { small { class: "hint", "Şifreler eşleşmiyor." } }
                }
                fieldset {
                    legend { "Hangi arayüze alışkınsın?" }
                    LayoutPicker { value: layout(), on_select: move |l| layout.set(l) }
                    small { class: "muted", "Sonra ayarlardan değiştirebilirsin." }
                }
                ErrorBox { message: error() }
                button { class: "primary", r#type: "submit", disabled: busy(),
                    if busy() { "Hesap oluşturuluyor..." } else { "Kayıt ol" }
                }
            }
            p { class: "muted", "Zaten hesabın var mı? "
                Link { to: Route::Login {}, "Giriş yap" }
            }
        }
    }
}

#[component]
fn AuthCard(title: String, children: Element) -> Element {
    rsx! {
        main { class: "auth-page",
            div { class: "auth-card",
                div { class: "brand", "Dediko" }
                h1 { "{title}" }
                {children}
            }
        }
    }
}
