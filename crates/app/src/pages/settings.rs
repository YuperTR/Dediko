//! Kullanıcı ayarları. Çerçevesini seçili düzen çizer (`layouts::SettingsFrame`).

use dioxus::prelude::*;
use shared::{
    AVATAR_MAX_BYTES, AVATAR_TYPES, Density, Layout, Me, Status, Theme, UpdateProfile,
    UpdateSettings, UpdateStatus,
};

use crate::{
    Route, api,
    api::ApiResult,
    components::{Avatar, ErrorBox, Glyph, local_time, presence_of},
    layouts::{SettingsFrame, SettingsTab},
    session::{Session, use_session},
    store::use_store,
};

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Profile,
    Appearance,
    Privacy,
    Account,
}

impl Tab {
    const ALL: [Tab; 4] = [Tab::Profile, Tab::Appearance, Tab::Privacy, Tab::Account];
    fn info(self) -> SettingsTab {
        match self {
            Tab::Profile => SettingsTab::new("Profil", "Ad, fotoğraf ve durum", Glyph::User),
            Tab::Appearance => SettingsTab::new("Görünüm", "Düzen, tema ve yazı boyutu", Glyph::Palette),
            Tab::Privacy => SettingsTab::new("Gizlilik", "Yazıyor ve okundu bilgisi", Glyph::Lock),
            Tab::Account => SettingsTab::new("Hesap", "Hesap bilgileri ve çıkış", Glyph::Gear),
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
        SettingsFrame { title: "Kullanıcı ayarları",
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
                Tab::Account => rsx! { AccountSettings {} },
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
            let content_type = file.content_type().unwrap_or_default();
            if !AVATAR_TYPES.contains(&content_type.as_str()) {
                error.set(Some("Sadece PNG, JPEG, WebP ya da GIF yüklenebilir.".into()));
                return;
            }
            if file.size() > AVATAR_MAX_BYTES as u64 {
                error.set(Some("Resim en fazla 5 MB olabilir.".into()));
                return;
            }
            match file.read_bytes().await {
                Ok(bytes) => error.set(apply(session, api::upload_avatar(bytes.to_vec(), content_type).await)),
                Err(e) => error.set(Some(format!("Dosya okunamadı: {e}"))),
            }
        });
    };

    let remove_avatar = move |_| {
        spawn(async move { error.set(apply(session, api::delete_avatar().await)) });
    };

    rsx! {
        section { class: "card",
            h3 { "Profil fotoğrafı" }
            div { class: "avatar-row",
                Avatar { name: me.name().to_string(), url: me.avatar_url.clone(), size: 80 }
                label { class: "button",
                    "Fotoğraf yükle"
                    input { r#type: "file", accept: AVATAR_TYPES.join(","), class: "hidden", onchange: upload }
                }
                if me.avatar_url.is_some() {
                    button { onclick: remove_avatar, "Kaldır" }
                }
            }
        }
        form { class: "card", onsubmit: save,
            h3 { "Profil" }
            label { "Kullanıcı adı"
                input { value: "{me.username}", disabled: true }
            }
            label { "Görünen ad"
                input { value: "{display_name}", placeholder: "{me.username}", maxlength: 32,
                    oninput: move |e| { display_name.set(e.value()); saved.set(false) } }
            }
            label { "Hakkında"
                textarea { value: "{about}", maxlength: 190, rows: 3,
                    oninput: move |e| { about.set(e.value()); saved.set(false) } }
            }
            ErrorBox { message: error() }
            div { class: "row",
                button { class: "primary", r#type: "submit", "Kaydet" }
                if saved() { span { class: "ok", "Kaydedildi" } }
            }
        }
        section { class: "card",
            h3 { "Durum" }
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
            input { value: "{custom}", placeholder: "Özel durum (ör. Toplantıda)", maxlength: 128,
                oninput: move |e| custom.set(e.value()) }
            button { r#type: "submit", "Ayarla" }
            if me.custom_status.is_some() {
                button { r#type: "button",
                    onclick: move |_| { custom.set(String::new()); set_status(me.status) },
                    "Temizle"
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
            h3 { "Arayüz düzeni" }
            p { class: "muted", "Herkes aynı sohbetleri görür; sadece senin ekranının görünümü değişir." }
            div { class: "choice-grid",
                for l in Layout::ALL.iter().copied() {
                    button { class: if settings.layout == l { "choice active" } else { "choice" },
                        onclick: move |_| update(UpdateSettings { layout: Some(l), ..Default::default() }),
                        strong { "{l.label()}" }
                        small { class: "muted",
                            match l {
                                Layout::Chat => "WhatsApp tarzı",
                                Layout::Server => "Discord tarzı",
                                Layout::Workspace => "Slack tarzı",
                            }
                        }
                    }
                }
            }
        }
        section { class: "card",
            h3 { "Tema" }
            div { class: "segmented",
                for t in Theme::ALL.iter().copied() {
                    button { class: if settings.theme == t { "active" },
                        onclick: move |_| update(UpdateSettings { theme: Some(t), ..Default::default() }),
                        match t { Theme::Light => "Açık", Theme::Dark => "Koyu" }
                    }
                }
            }
        }
        section { class: "card",
            h3 { "Yazı boyutu" }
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
            h3 { "Mesaj yoğunluğu" }
            div { class: "segmented",
                for d in Density::ALL.iter().copied() {
                    button { class: if settings.density == d { "active" },
                        onclick: move |_| update(UpdateSettings { density: Some(d), ..Default::default() }),
                        match d { Density::Compact => "Sıkışık", Density::Cozy => "Rahat" }
                    }
                }
            }
            h3 { "Dil" }
            div { class: "segmented",
                for (code, name) in [("tr", "Türkçe"), ("en", "English")] {
                    button { class: if settings.locale == code { "active" },
                        onclick: move |_| update(UpdateSettings { locale: Some(code.into()), ..Default::default() }),
                        "{name}"
                    }
                }
            }
            p { class: "muted", "İngilizce çeviriler ilerleyen günlerde eklenecek." }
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
            h3 { "Gizlilik" }
            label { class: "toggle",
                input { r#type: "checkbox", checked: settings.show_typing,
                    onchange: move |e| update(UpdateSettings { show_typing: Some(e.checked()), ..Default::default() }) }
                div {
                    strong { "Yazıyor göstergesi" }
                    small { class: "muted", "Açıksa sen yazarken karşı taraf \"yazıyor...\" görür." }
                }
            }
            label { class: "toggle",
                input { r#type: "checkbox", checked: settings.send_read_receipts,
                    onchange: move |e| update(UpdateSettings { send_read_receipts: Some(e.checked()), ..Default::default() }) }
                div {
                    strong { "Okundu bilgisi" }
                    small { class: "muted", "Kapalıysa sen de başkalarının mesajlarını okuyup okumadığını göremezsin." }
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
            h3 { "Hesap" }
            p { "E-posta: " strong { "{me.email}" } }
            p { class: "muted", "Hesap oluşturma: {local_time(me.created_at, \"%d.%m.%Y\")}" }
            button { class: "danger", onclick: logout, "Çıkış yap" }
            ErrorBox { message: error() }
        }
    }
}
