//! Giriş ve kayıt ekranları. Henüz kimin hangi düzeni seçtiği bilinmediği
//! için bu ekranlar düzenden bağımsız, sade bir tasarımda.

use shared::ts;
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
        AuthCard { title: ts!("Tekrar hoş geldin", "Welcome back"),
            form { onsubmit: submit,
                label { {ts!("Kullanıcı adı ya da e-posta", "Username or email")}
                    input { value: "{login}", autocomplete: "username", autofocus: true, required: true,
                        oninput: move |e| login.set(e.value()) }
                }
                label { {ts!("Şifre", "Password")}
                    input { r#type: "password", value: "{password}", autocomplete: "current-password", required: true,
                        oninput: move |e| password.set(e.value()) }
                }
                ErrorBox { message: error() }
                button { class: "primary", r#type: "submit", disabled: busy(),
                    if busy() { {ts!("Giriş yapılıyor...", "Logging in...")} } else { {ts!("Giriş yap", "Log in")} }
                }
            }
            p { class: "muted", {ts!("Hesabın yok mu? ", "Don't have an account? ")}
                Link { to: Route::Register {}, {ts!("Kayıt ol", "Sign up")} }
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
            .and_then(|_| if mismatch() { Err(ts!("Şifreler eşleşmiyor.", "Passwords don't match.")) } else { Ok(()) });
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
        AuthCard { title: ts!("Hesap oluştur", "Create account"),
            form { onsubmit: submit,
                label { {ts!("Kullanıcı adı", "Username")}
                    input { value: "{username}", autocomplete: "username", autofocus: true, required: true,
                        oninput: move |e| username.set(e.value()) }
                    if let Some(hint) = username_hint() { small { class: "hint", "{hint}" } }
                }
                label { {ts!("E-posta", "Email")}
                    input { r#type: "email", value: "{email}", autocomplete: "email", required: true,
                        oninput: move |e| email.set(e.value()) }
                }
                label { {ts!("Şifre", "Password")}
                    input { r#type: "password", value: "{password}", autocomplete: "new-password", required: true,
                        oninput: move |e| password.set(e.value()) }
                    small { class: "muted", {ts!("En az 8 karakter", "At least 8 characters")} }
                }
                label { {ts!("Şifre (tekrar)", "Password (again)")}
                    input { r#type: "password", value: "{password2}", autocomplete: "new-password", required: true,
                        oninput: move |e| password2.set(e.value()) }
                    if mismatch() { small { class: "hint", {ts!("Şifreler eşleşmiyor.", "Passwords don't match.")} } }
                }
                fieldset {
                    legend { {ts!("Hangi arayüze alışkınsın?", "Which interface are you used to?")} }
                    LayoutPicker { value: layout(), on_select: move |l| layout.set(l) }
                    small { class: "muted", {ts!("Sonra ayarlardan değiştirebilirsin.", "You can change it later in settings.")} }
                }
                ErrorBox { message: error() }
                button { class: "primary", r#type: "submit", disabled: busy(),
                    if busy() { {ts!("Hesap oluşturuluyor...", "Creating account...")} } else { {ts!("Kayıt ol", "Sign up")} }
                }
            }
            p { class: "muted", {ts!("Zaten hesabın var mı? ", "Already have an account? ")}
                Link { to: Route::Login {}, {ts!("Giriş yap", "Log in")} }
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
