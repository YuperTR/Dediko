//! Bildirim tercihleri, sessize alma ve okundu işaretleri.

use dioxus::prelude::*;
use shared::{NotifyLevel, UpdateSettings, t};
use uuid::Uuid;

use crate::{
    api,
    components::{ErrorBox, Glyph, Icon, Modal, PointMenu},
    session::{Session, use_session},
    store::{Event, use_store},
};

/// Bir yer için bildirim seçenekleri. `inherited`: ayrı tercih yoksa geçerli olan.
#[component]
fn NotifyOptions(target: Uuid, inherited: NotifyLevel, on_done: EventHandler<()>) -> Element {
    let store = use_store();
    let current = store.notify_override(target);
    let mut error = use_signal(|| None::<String>);
    let set = move |level: Option<NotifyLevel>| async move {
        match api::set_notify(target, level).await {
            Ok(()) => {
                store.apply(Event::NotifyUpdated { target_id: target, level });
                on_done.call(());
            }
            Err(e) => error.set(Some(e.message)),
        }
    };
    let default = t!("Varsayılan ({})", "Default ({})", inherited.label());
    rsx! {
        for (level, label) in [(None, default)].into_iter().chain(NotifyLevel::ALL.iter().map(|l| (Some(*l), l.label().to_string()))) {
            button { key: "{label}", class: "notify-option", role: "menuitemradio", aria_checked: current == level, onclick: move |_| set(level),
                span { class: "notify-check", if current == level { Icon { glyph: Glyph::Check, size: 16 } } }
                "{label}"
            }
        }
        ErrorBox { message: error() }
    }
}

fn use_global_level() -> NotifyLevel {
    use_session().read().me().map_or(NotifyLevel::All, |m| m.settings.notify_level)
}

/// Sohbet başlığındaki zil.
#[component]
pub fn NotifyButton(target: Uuid, server: Option<Uuid>) -> Element {
    let store = use_store();
    let mut open = use_signal(|| None::<(f64, f64)>);
    let global = use_global_level();
    let inherited = server.and_then(|s| store.notify_override(s)).unwrap_or(global);
    let level = store.notify_level(target, server);
    rsx! {
        button { class: "icon-button", title: t!("Bildirimler: {}", "Notifications: {}", level.label()),
            onclick: move |e: MouseEvent| { let p = e.client_coordinates(); open.set(Some((p.x, p.y))) },
            Icon { glyph: if level == NotifyLevel::None { Glyph::BellOff } else { Glyph::Bell } } }
        if let Some((x, y)) = open() {
            PointMenu { label: t!("Bildirimler", "Notifications"), x, y, on_close: move |_| open.set(None),
                NotifyOptions { target, inherited, on_done: move |_| open.set(None) }
            }
        }
    }
}

/// Bütün bir sunucu için.
#[component]
pub fn NotifyModal(target: Uuid, name: String, on_close: EventHandler<()>) -> Element {
    let inherited = use_global_level();
    rsx! {
        Modal { title: t!("{name} bildirimleri", "{name} notifications"), on_close,
            div { class: "stack",
                p { class: "muted", {t!("Ayrı tercih verilmemiş bütün kanallar için geçerlidir.", "Applies to every channel without its own setting.")} }
                div { class: "notify-list", NotifyOptions { target, inherited, on_done: on_close } }
            }
        }
    }
}

/// Sessize alınmış satırların yanındaki işaret.
#[component]
pub fn MutedIcon(target: Uuid) -> Element {
    let muted = use_store().notify_override(target) == Some(NotifyLevel::None);
    rsx! { if muted { span { class: "muted-mark", title: t!("Sessize alındı", "Muted"), Icon { glyph: Glyph::BellOff, size: 13 } } } }
}

/// Mesajı okuyanların adları ve hepsinin okuyup okumadığı.
fn use_seen(channel: Uuid, message: Uuid) -> Option<(String, bool)> {
    let store = use_store();
    // Okundu bilgisi sohbetin kendisi içindir; dizideki yanıtın okunduğu bilinmez.
    let in_thread = use_context::<super::chat::Chat>().thread.is_some();
    let readers = if in_thread { vec![] } else { store.readers(channel, message) };
    let conversations = store.conversations.read();
    let c = conversations.iter().find(|c| c.id == channel)?;
    let names: Vec<&str> = c.members.iter().filter(|m| readers.contains(&m.id)).map(|m| m.name()).collect();
    (!names.is_empty()).then(|| (names.join(", "), names.len() == c.members.len()))
}

/// Balondaki tik: gönderildi ya da okundu.
#[component]
pub fn ReadMark(channel: Uuid, message: Uuid) -> Element {
    match use_seen(channel, message) {
        Some((names, true)) => rsx! { span { class: "read-mark seen", title: t!("Okundu: {names}", "Read by {names}"), Icon { glyph: Glyph::CheckAll, size: 15 } } },
        Some((names, false)) => rsx! { span { class: "read-mark", title: t!("Okuyan: {names}", "Read by {names}"), Icon { glyph: Glyph::CheckAll, size: 15 } } },
        None => rsx! { span { class: "read-mark", title: t!("Gönderildi", "Sent"), Icon { glyph: Glyph::Check, size: 14 } } },
    }
}

/// Düz satırlarda: son mesajımın altında "Okundu".
#[component]
pub fn SeenLine(channel: Uuid, message: Uuid) -> Element {
    let store = use_store();
    let session = use_session();
    let me = session.read().me().map(|m| m.id);
    let last = store.messages.read().get(&channel).and_then(|e| e.items.iter().rev().find(|m| Some(m.author.id) == me).map(|m| m.id));
    let seen = use_seen(channel, message);
    match seen {
        Some((names, all)) if last == Some(message) => rsx! {
            small { class: "seen-line muted", Icon { glyph: Glyph::CheckAll, size: 14 }
                if all { {t!("Okundu", "Read")} } else { {t!("Okuyan: {names}", "Read by {names}")} } }
        },
        _ => rsx! {},
    }
}

/// Tarayıcının bildirim izni ve bu tarayıcıdaki seçim.
const STATE_JS: &str = "if (!('Notification' in window)) return 'unsupported';
    if (Notification.permission === 'denied') return 'denied';
    return Notification.permission === 'granted' && localStorage.getItem('dediko-notify') === 'on' ? 'on' : 'off';";

#[component]
pub fn NotificationSettings() -> Element {
    let mut session = use_session();
    let mut state = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let level = use_global_level();
    use_future(move || async move { state.set(document::eval(STATE_JS).join::<String>().await.unwrap_or_default()) });
    let on = state() == "on";
    let blocked = state() == "denied" || state() == "unsupported";
    let toggle = move |_| async move {
        let js = if on {
            format!("localStorage.setItem('dediko-notify', 'off'); {STATE_JS}")
        } else {
            format!("if (await Notification.requestPermission() === 'granted') localStorage.setItem('dediko-notify', 'on'); {STATE_JS}")
        };
        state.set(document::eval(&js).join::<String>().await.unwrap_or_default());
    };
    rsx! {
        section { class: "card",
            h3 { {t!("Tarayıcı bildirimleri", "Browser notifications")} }
            label { class: "toggle",
                input { r#type: "checkbox", checked: on, disabled: blocked, onchange: toggle }
                div {
                    strong { {t!("Bu tarayıcıda bildirim göster", "Show notifications in this browser")} }
                    small { class: "muted", {t!("Dediko açıkken, bakmadığın bir yere mesaj gelince haber verir.", "Tells you about messages in places you're not looking at while Dediko is open.")} }
                }
            }
            if state() == "denied" { p { class: "err", {t!("Bildirimler tarayıcıda engellenmiş. Adres çubuğundaki site ayarlarından izin verebilirsin.", "Notifications are blocked in the browser. You can allow them in the site settings next to the address bar.")} } }
            if state() == "unsupported" { p { class: "err", {t!("Bu tarayıcı bildirim göstermiyor.", "This browser doesn't support notifications.")} } }
        }
        section { class: "card",
            h3 { {t!("Hangi mesajlar için?", "For which messages?")} }
            div { class: "segmented",
                for l in NotifyLevel::ALL.iter().copied() {
                    button { class: if level == l { "active" }, onclick: move |_| async move {
                            match api::update_settings(&UpdateSettings { notify_level: Some(l), ..Default::default() }).await {
                                Ok(me) => session.set(Session::User(me)),
                                Err(e) => error.set(Some(e.message)),
                            }
                        }, "{l.label()}" }
                }
            }
            p { class: "muted", {t!(
                "Birebir mesajlar da anılma sayılır. Bir kanal ya da sohbet için başlıktaki zilden ayrı tercih verebilirsin. \"Rahatsız etmeyin\" durumundayken bildirim gelmez.",
                "Direct messages count as mentions. You can choose differently for a channel or chat with the bell in its header. No notifications arrive while you're in \"Do not disturb\"."
            )} }
            ErrorBox { message: error() }
        }
    }
}
