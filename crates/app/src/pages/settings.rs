//! Kullanıcı ayarları. Çerçevesini seçili düzen çizer (`layouts::SettingsFrame`).

use dioxus::prelude::*;
use shared::{
    AVATAR_TYPES, Density, Me, Status, Theme, UpdateProfile,
    UpdateSettings, UpdateStatus, t, ts,
};

use crate::{
    Route, api,
    api::ApiResult,
    components::{Avatar, ErrorBox, Glyph, Icon, LayoutPicker, local_time, presence_of, read_image},
    layouts::{SettingsFrame, SettingsTab},
    pages::{devices::DeviceSettings, notifications::NotificationSettings, shortcuts::ShortcutList},
    session::{Session, use_session},
    store::use_store,
};

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Profile,
    Appearance,
    Notifications,
    Media,
    Privacy,
    Shortcuts,
    Account,
}

impl Tab {
    const ALL: [Tab; 7] = [Tab::Profile, Tab::Appearance, Tab::Notifications, Tab::Media, Tab::Privacy, Tab::Shortcuts, Tab::Account];
    fn info(self) -> SettingsTab {
        match self {
            Tab::Profile => SettingsTab::new(ts!("Profil", "Profile"), ts!("Ad, fotoğraf ve durum", "Name, photo and status"), Glyph::User),
            Tab::Appearance => SettingsTab::new(ts!("Görünüm", "Appearance"), ts!("Düzen, tema ve yazı boyutu", "Layout, theme and font size"), Glyph::Palette),
            Tab::Privacy => SettingsTab::new(ts!("Gizlilik", "Privacy"), ts!("Yazıyor ve okundu bilgisi", "Typing and read receipts"), Glyph::Lock),
            Tab::Notifications => SettingsTab::new(t!("Bildirimler", "Notifications"), ts!("Tarayıcı bildirimleri", "Browser notifications"), Glyph::Bell),
            Tab::Media => SettingsTab::new(ts!("Ses ve görüntü", "Voice and video"), ts!("Mikrofon ve kamera seçimi", "Microphone and camera"), Glyph::Mic),
            Tab::Shortcuts => SettingsTab::new(t!("Kısayollar", "Shortcuts"), ts!("Klavye kısayolları", "Keyboard shortcuts"), Glyph::Keyboard),
            Tab::Account => SettingsTab::new(ts!("Hesap", "Account"), ts!("Şifre, oturumlar ve çıkış", "Password, sessions and log out"), Glyph::Gear),
        }
    }
}

/// Sunucudan dönen güncel kullanıcıyı oturuma yazar, hatayı döndürür.
fn apply(mut session: Signal<Session>, result: ApiResult<Me>) -> Option<String> {
    match result {
        Ok(me) => {
            session.set(Session::User(me));
            None
        }
        Err(e) => Some(e.message),
    }
}

#[component]
pub fn Settings() -> Element {
    let session = use_session();
    let store = use_store();
    let nav = navigator();
    let mut tab = use_signal(|| Tab::Profile);
    let Some(me) = session.read().me().cloned() else { return rsx! {} };

    rsx! {
        SettingsFrame { title: ts!("Kullanıcı ayarları", "User settings"),
            hero: rsx! {
                Avatar { name: me.name().to_string(), url: me.avatar_url.clone(), size: 56, presence: presence_of(me.status) }
                div { h2 { "{me.name()}" } p { class: "muted", "@{me.username}" } }
            },
            tabs: Tab::ALL.map(Tab::info).to_vec(),
            active: Tab::ALL.iter().position(|t| *t == tab()).unwrap_or(0),
            on_select: move |i: usize| tab.set(Tab::ALL[i]),
            on_close: move |_| { nav.push(store.last_route.peek().clone().unwrap_or(Route::Home {})); },
            match tab() {
                Tab::Profile => rsx! { ProfileSettings {} },
                Tab::Appearance => rsx! { AppearanceSettings {} },
                Tab::Privacy => rsx! { PrivacySettings {} },
                Tab::Notifications => rsx! { NotificationSettings {} },
                Tab::Media => rsx! { DeviceSettings {} },
                Tab::Shortcuts => rsx! { section { class: "card", ShortcutList {} } },
                Tab::Account => rsx! { if me.is_admin { AdminCard {} } AccountSettings {} PasswordCard {} SessionsCard {} DeleteAccountCard {} },
            }
        }
    }
}

#[component]
fn ProfileSettings() -> Element {
    let session = use_session();
    let me = session.read().me().cloned().expect("oturum açık");
    let mut display_name = use_signal(|| me.display_name.clone().unwrap_or_default());
    let mut about = use_signal(|| me.about.clone());
    let mut error = use_signal(|| None::<String>);
    let mut saved = use_signal(|| false);

    let save = move |evt: FormEvent| {
        evt.prevent_default();
        saved.set(false);
        spawn(async move {
            let req = UpdateProfile { display_name: Some(display_name()), about: Some(about()) };
            let err = apply(session, api::update_profile(&req).await);
            saved.set(err.is_none());
            error.set(err);
        });
    };

    let upload = move |evt: FormEvent| {
        let files = evt.files();
        spawn(async move {
            let Some(file) = files.into_iter().next() else { return };
            match read_image(file).await {
                Ok((bytes, content_type)) => error.set(apply(session, api::upload_avatar(bytes, content_type).await)),
                Err(e) => error.set(Some(e)),
            }
        });
    };

    let remove_avatar = move |_| {
        spawn(async move { error.set(apply(session, api::delete_avatar().await)) });
    };

    rsx! {
        section { class: "card",
            h3 { {ts!("Profil fotoğrafı", "Profile photo")} }
            div { class: "avatar-row",
                Avatar { name: me.name().to_string(), url: me.avatar_url.clone(), size: 80 }
                label { class: "button",
                    {ts!("Fotoğraf yükle", "Upload photo")}
                    input { r#type: "file", accept: AVATAR_TYPES.join(","), class: "hidden", onchange: upload }
                }
                if me.avatar_url.is_some() {
                    button { onclick: remove_avatar, {ts!("Kaldır", "Remove")} }
                }
            }
        }
        form { class: "card", onsubmit: save,
            h3 { {ts!("Profil", "Profile")} }
            label { {ts!("Kullanıcı adı", "Username")}
                input { value: "{me.username}", disabled: true }
            }
            label { {ts!("Görünen ad", "Display name")}
                input { value: "{display_name}", placeholder: "{me.username}", maxlength: 32,
                    oninput: move |e| { display_name.set(e.value()); saved.set(false) } }
            }
            label { {ts!("Hakkında", "About")}
                textarea { value: "{about}", maxlength: 190, rows: 3,
                    oninput: move |e| { about.set(e.value()); saved.set(false) } }
            }
            ErrorBox { message: error() }
            div { class: "row",
                button { class: "primary", r#type: "submit", {ts!("Kaydet", "Save")} }
                if saved() { span { class: "ok", {ts!("Kaydedildi", "Saved")} } }
            }
        }
        section { class: "card",
            h3 { {ts!("Durum", "Status")} }
            StatusPicker {}
        }
    }
}

/// Durum seçici. `on_done`: durum kaydedilince çağrılır (ör. menüyü kapatmak için).
#[component]
pub fn StatusPicker(on_done: Option<EventHandler<()>>) -> Element {
    let session = use_session();
    let me = session.read().me().cloned().expect("oturum açık");
    let mut custom = use_signal(|| me.custom_status.clone().unwrap_or_default());
    let mut error = use_signal(|| None::<String>);

    let set_status = move |status: Status| {
        spawn(async move {
            let custom = custom();
            let req = UpdateStatus { status, custom_status: (!custom.trim().is_empty()).then_some(custom) };
            let err = apply(session, api::update_status(&req).await);
            if let (None, Some(done)) = (&err, on_done) {
                done.call(());
            }
            error.set(err);
        });
    };

    rsx! {
        div { class: "status-picker",
            for s in Status::ALL.iter().copied() {
                button { class: if me.status == s { "active" },
                    onclick: move |_| set_status(s),
                    span { class: "presence-dot inline presence-{presence_of(s).as_str()}" }
                    "{s.label()}"
                }
            }
        }
        form { class: "row",
            onsubmit: move |evt: FormEvent| { evt.prevent_default(); set_status(me.status) },
            input { value: "{custom}", placeholder: ts!("Özel durum (ör. Toplantıda)", "Custom status (e.g. In a meeting)"), maxlength: 128,
                oninput: move |e| custom.set(e.value()) }
            button { r#type: "submit", {ts!("Ayarla", "Set")} }
            if me.custom_status.is_some() {
                button { r#type: "button",
                    onclick: move |_| { custom.set(String::new()); set_status(me.status) },
                    {ts!("Temizle", "Clear")}
                }
            }
        }
        ErrorBox { message: error() }
    }
}

#[component]
fn AppearanceSettings() -> Element {
    let session = use_session();
    let settings = session.read().me().expect("oturum açık").settings.clone();
    let mut error = use_signal(|| None::<String>);

    let update = move |req: UpdateSettings| {
        spawn(async move { error.set(apply(session, api::update_settings(&req).await)) });
    };

    rsx! {
        section { class: "card",
            h3 { {ts!("Arayüz düzeni", "Interface layout")} }
            p { class: "muted", {ts!("Herkes aynı sohbetleri görür; sadece senin ekranının görünümü değişir.", "Everyone sees the same chats; only the look of your screen changes.")} }
            LayoutPicker { value: settings.layout, on_select: move |l| update(UpdateSettings { layout: Some(l), ..Default::default() }) }
        }
        section { class: "card",
            h3 { {ts!("Tema", "Theme")} }
            div { class: "segmented",
                for t in Theme::ALL.iter().copied() {
                    button { class: if settings.theme == t { "active" },
                        onclick: move |_| update(UpdateSettings { theme: Some(t), ..Default::default() }),
                        match t { Theme::Light => ts!("Açık", "Light"), Theme::Dark => ts!("Koyu", "Dark"), Theme::Contrast => ts!("Yüksek kontrast", "High contrast") }
                    }
                }
            }
        }
        section { class: "card",
            h3 { {ts!("Yazı boyutu", "Font size")} }
            div { class: "row",
                input { r#type: "range", min: "0.75", max: "1.5", step: "0.05",
                    value: "{settings.font_scale}",
                    onchange: move |e| {
                        if let Ok(v) = e.value().parse::<f32>() {
                            update(UpdateSettings { font_scale: Some(v), ..Default::default() })
                        }
                    }
                }
                span { "%{(settings.font_scale * 100.0).round()}" }
            }
            h3 { {ts!("Mesaj yoğunluğu", "Message density")} }
            div { class: "segmented",
                for d in Density::ALL.iter().copied() {
                    button { class: if settings.density == d { "active" },
                        onclick: move |_| update(UpdateSettings { density: Some(d), ..Default::default() }),
                        match d { Density::Compact => ts!("Sıkışık", "Compact"), Density::Cozy => ts!("Rahat", "Cozy") }
                    }
                }
            }
            h3 { {ts!("Dil", "Language")} }
            div { class: "segmented",
                for (code, name) in [("tr", "Türkçe"), ("en", "English")] {
                    button { class: if settings.locale == code { "active" },
                        onclick: move |_| update(UpdateSettings { locale: Some(code.into()), ..Default::default() }),
                        "{name}"
                    }
                }
            }
        }
        ErrorBox { message: error() }
    }
}

#[component]
fn PrivacySettings() -> Element {
    let session = use_session();
    let settings = session.read().me().expect("oturum açık").settings.clone();
    let mut error = use_signal(|| None::<String>);

    let update = move |req: UpdateSettings| {
        spawn(async move { error.set(apply(session, api::update_settings(&req).await)) });
    };

    rsx! {
        section { class: "card",
            h3 { {ts!("Gizlilik", "Privacy")} }
            label { class: "toggle",
                input { r#type: "checkbox", checked: settings.show_typing,
                    onchange: move |e| update(UpdateSettings { show_typing: Some(e.checked()), ..Default::default() }) }
                div {
                    strong { {ts!("Yazıyor göstergesi", "Typing indicator")} }
                    small { class: "muted", {ts!("Açıksa sen yazarken karşı taraf \"yazıyor...\" görür.", "When on, others see \"typing...\" while you type.")} }
                }
            }
            label { class: "toggle",
                input { r#type: "checkbox", checked: settings.send_read_receipts,
                    onchange: move |e| update(UpdateSettings { send_read_receipts: Some(e.checked()), ..Default::default() }) }
                div {
                    strong { {ts!("Okundu bilgisi", "Read receipts")} }
                    small { class: "muted", {ts!("Kapalıysa sen de başkalarının mesajlarını okuyup okumadığını göremezsin.", "When off, you can't see whether others have read your messages either.")} }
                }
            }
        }
        ErrorBox { message: error() }
    }
}

#[component]
fn AccountSettings() -> Element {
    let mut session = use_session();
    let store = use_store();
    let me = session.read().me().cloned().expect("oturum açık");
    let mut error = use_signal(|| None::<String>);

    let logout = move |_| {
        spawn(async move {
            match api::logout().await {
                Ok(()) => {
                    store.clear();
                    session.set(Session::Anonymous)
                }
                Err(e) => error.set(Some(e.message)),
            }
        });
    };

    rsx! {
        section { class: "card",
            h3 { {ts!("Hesap", "Account")} }
            p { {ts!("E-posta: ", "Email: ")} strong { "{me.email}" } }
            p { class: "muted", {t!("Hesap oluşturma: {0}", "Account created: {0}", local_time(me.created_at, "%d.%m.%Y"))} }
            button { class: "danger", onclick: logout, {ts!("Çıkış yap", "Log out")} }
            ErrorBox { message: error() }
        }
    }
}

/// Şifre değiştirme. Başarılı olunca diğer cihazlardaki oturumlar kapanır.
#[component]
fn PasswordCard() -> Element {
    let mut current = use_signal(String::new);
    let mut new = use_signal(String::new);
    let mut again = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let mut done = use_signal(|| false);
    let mut busy = use_signal(|| false);
    let submit = move |e: FormEvent| async move {
        e.prevent_default();
        if busy() {
            return;
        }
        done.set(false);
        if new() != again() {
            error.set(Some(ts!("Yeni şifreler aynı değil.", "The new passwords don't match.").into()));
            return;
        }
        if let Err(m) = shared::validate_password(&new()) {
            error.set(Some(m.into()));
            return;
        }
        busy.set(true);
        match api::change_password(current(), new()).await {
            Ok(()) => {
                error.set(None);
                done.set(true);
                for mut s in [current, new, again] {
                    s.set(String::new());
                }
            }
            Err(e) => error.set(Some(e.message)),
        }
        busy.set(false);
    };
    let ready = !current.read().is_empty() && !new.read().is_empty() && !again.read().is_empty();
    rsx! {
        section { class: "card password-card",
            h3 { {ts!("Şifre", "Password")} }
            form { class: "stack", onsubmit: submit,
                label { {ts!("Şimdiki şifre", "Current password")}
                    input { r#type: "password", value: "{current}", autocomplete: "current-password", oninput: move |e| current.set(e.value()) } }
                label { {ts!("Yeni şifre", "New password")}
                    input { r#type: "password", value: "{new}", autocomplete: "new-password", oninput: move |e| new.set(e.value()) } }
                label { {ts!("Yeni şifre (tekrar)", "New password (again)")}
                    input { r#type: "password", value: "{again}", autocomplete: "new-password", oninput: move |e| again.set(e.value()) } }
                ErrorBox { message: error() }
                if done() { p { class: "ok", role: "status", {ts!("Şifren değişti. Diğer cihazlardaki oturumların kapatıldı.", "Your password was changed. You were logged out on your other devices.")} } }
                div { class: "row",
                    button { class: "primary", r#type: "submit", disabled: busy() || !ready, {ts!("Şifreyi değiştir", "Change password")} }
                }
            }
        }
    }
}

/// Açık oturumlar: hangi cihazlarda giriş yapılmış; tek tek ya da topluca çıkış.
#[component]
fn SessionsCard() -> Element {
    let mut list = use_signal(Vec::<shared::SessionInfo>::new);
    let mut error = use_signal(|| None::<String>);
    use_future(move || async move {
        match api::sessions().await {
            Ok(l) => list.set(l),
            Err(e) => error.set(Some(e.message)),
        }
    });
    let end = move |id: uuid::Uuid| async move {
        match api::end_session(id).await {
            Ok(()) => list.write().retain(|s| s.id != id),
            Err(e) => error.set(Some(e.message)),
        }
    };
    let end_others = move |_| async move {
        match api::end_other_sessions().await {
            Ok(()) => list.write().retain(|s| s.current),
            Err(e) => error.set(Some(e.message)),
        }
    };
    let others = list.read().iter().filter(|s| !s.current).count();
    rsx! {
        section { class: "card sessions-card",
            h3 { {ts!("Açık oturumlar", "Active sessions")} }
            p { class: "muted", {ts!("Hesabına giriş yapılmış cihazlar ve tarayıcılar.", "Devices and browsers signed in to your account.")} }
            ul { class: "session-list",
                for s in list.read().clone() {
                    li { key: "{s.id}", class: if s.current { "session-row current" } else { "session-row" },
                        Icon { glyph: Glyph::Screen }
                        div { class: "member-text",
                            strong { {s.label()} }
                            small { class: "muted",
                                if s.current { {ts!("Bu cihaz", "This device")} } else { {t!("Son görülme: {0}", "Last active: {0}", local_time(s.last_seen, "%d.%m.%Y %H:%M"))} }
                                {t!(" · Giriş: {0}", " · Signed in: {0}", local_time(s.created_at, "%d.%m.%Y"))}
                            }
                        }
                        if !s.current {
                            button { class: "secondary", onclick: move |_| end(s.id), {ts!("Çıkış yap", "Log out")} }
                        }
                    }
                }
            }
            ErrorBox { message: error() }
            if others > 0 {
                button { class: "danger", onclick: end_others, {t!("Diğer {others} cihazdan çıkış yap", "Log out of {others} other devices")} }
            }
        }
    }
}

/// Hesabı kalıcı olarak silme: önce düğme, sonra şifre.
#[component]
fn DeleteAccountCard() -> Element {
    let mut session = use_session();
    let store = use_store();
    let mut open = use_signal(|| false);
    let mut password = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let submit = move |e: FormEvent| async move {
        e.prevent_default();
        if busy() {
            return;
        }
        busy.set(true);
        match api::delete_account(password()).await {
            Ok(()) => {
                store.clear();
                session.set(Session::Anonymous);
            }
            Err(e) => {
                error.set(Some(e.message));
                busy.set(false);
            }
        }
    };
    rsx! {
        section { class: "card",
            h3 { {t!("Hesabı sil", "Delete account")} }
            p { class: "muted", {t!(
                "Profilin, arkadaşların ve ayarların silinir; bu işlem geri alınamaz. Yazdığın mesajlar \"Silinmiş kullanıcı\" adıyla kalır.",
                "Your profile, friends and settings are deleted; this can't be undone. Your messages stay under the name \"Deleted user\"."
            )} }
            if open() {
                form { class: "stack", onsubmit: submit,
                    label { {t!("Onaylamak için şifreni yaz", "Enter your password to confirm")}
                        input { r#type: "password", value: "{password}", autofocus: true, autocomplete: "current-password", oninput: move |e| password.set(e.value()) }
                    }
                    ErrorBox { message: error() }
                    div { class: "row",
                        button { class: "danger", r#type: "submit", disabled: busy() || password.read().is_empty(), {t!("Hesabımı kalıcı olarak sil", "Permanently delete my account")} }
                        button { r#type: "button", onclick: move |_| { open.set(false); error.set(None); password.set(String::new()) }, {t!("Vazgeç", "Cancel")} }
                    }
                }
            } else {
                button { class: "danger", onclick: move |_| open.set(true), {t!("Hesabı sil...", "Delete account...")} }
            }
        }
    }
}

/// Yöneticiye panelin yolunu gösterir.
#[component]
fn AdminCard() -> Element {
    rsx! {
        section { class: "card",
            h3 { {ts!("Yönetici paneli", "Admin panel")} }
            p { class: "muted", {ts!("Bütün Dediko'nun istatistikleri; hesapları askıya alma ve sunucuları silme.", "Statistics for all of Dediko; suspend accounts and delete servers.")} }
            Link { class: "button admin-link", to: Route::AdminPage {}, Icon { glyph: Glyph::Shield } {ts!("Paneli aç", "Open the panel")} }
        }
    }
}
