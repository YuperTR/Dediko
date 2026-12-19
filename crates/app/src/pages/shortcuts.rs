//! Klavye kısayolları ve hızlı geçiş penceresi.

use dioxus::prelude::*;
use shared::{ChannelKind, search_key, t};
use uuid::Uuid;

use super::server::channel_glyph;
use crate::{
    Route,
    components::{Avatar, Icon, Modal, ServerIcon},
    store::{PanelTab, use_store},
};

const LISTEN: &str = "
    removeEventListener('keydown', window.__dedikoKeys);
    window.__dedikoKeys = e => {
        const k = e.key.toLowerCase(), c = e.ctrlKey || e.metaKey;
        const name = c && !e.shiftKey && !e.altKey && k === 'k' ? 'switch' : c && k === '/' ? 'help' : c && k === ',' ? 'settings'
            : c && e.shiftKey && k === 'f' ? 'search' : e.altKey && !c && k === 'arrowup' ? 'prev' : e.altKey && !c && k === 'arrowdown' ? 'next' : null;
        if (name) { e.preventDefault(); dioxus.send(name); }
    };
    addEventListener('keydown', window.__dedikoKeys); await new Promise(() => {});";

#[component]
pub fn ShortcutList() -> Element {
    let rows = [
        ("Ctrl + K", t!("Kanal, kişi ya da sunucuya hızlı geçiş", "Jump to a channel, person or server")),
        ("Alt + ↑ / ↓", t!("Önceki / sonraki kanal ya da sohbet", "Previous / next channel or chat")),
        ("Ctrl + Shift + F", t!("Mesajlarda ara", "Search messages")),
        ("Ctrl + ,", t!("Ayarlar", "Settings")),
        ("Ctrl + /", t!("Bu liste", "This list")),
        ("Enter", t!("Mesajı gönder", "Send message")),
        ("Shift + Enter", t!("Yeni satır", "New line")),
        ("↑", t!("Boş kutuda: son mesajını düzenle", "In an empty box: edit your last message")),
        ("Esc", t!("Açık pencereyi kapat, yanıttan ya da düzenlemeden vazgeç", "Close the open window, cancel a reply or edit")),
    ];
    rsx! {
        dl { class: "shortcut-list",
            for (keys, what) in rows {
                div { key: "{keys}", dt { for k in keys.split(" + ") { kbd { key: "{k}", "{k}" } } } dd { "{what}" } }
            }
        }
    }
}

#[component]
pub fn Shortcuts() -> Element {
    let store = use_store();
    let nav = navigator();
    let route = use_route::<Route>();
    let mut here = use_signal(|| route.clone());
    use_effect(use_reactive!(|route| here.set(route)));
    let mut switching = use_signal(|| false);
    let mut help = use_signal(|| false);
    let mut panel = store.panel;

    use_future(move || async move {
        let mut eval = document::eval(LISTEN);
        while let Ok(name) = eval.recv::<String>().await {
            match name.as_str() {
                "switch" => switching.toggle(),
                "help" => help.toggle(),
                "settings" => {
                    nav.push(Route::Settings {});
                }
                "search" => panel.set(Some(PanelTab::Search)),
                _ => {
                    if let Some(to) = neighbour(store, &here.peek(), name == "next") {
                        nav.push(to);
                    }
                }
            }
        }
    });

    rsx! {
        if switching() { Switcher { on_close: move |_| switching.set(false) } }
        if help() {
            Modal { title: t!("Klavye kısayolları", "Keyboard shortcuts"), on_close: move |_| help.set(false), ShortcutList {} }
        }
    }
}

/// Sunucudayken yanındaki kanal, dışarıdayken yanındaki sohbet.
fn neighbour(store: crate::store::Store, route: &Route, next: bool) -> Option<Route> {
    let pick = |ids: Vec<Uuid>, now: Option<Uuid>| -> Option<Uuid> {
        let len = ids.len();
        let at = now.and_then(|id| ids.iter().position(|x| *x == id));
        let to = match (at, next) {
            _ if len == 0 => return None,
            (Some(i), true) => (i + 1) % len,
            (Some(i), false) => (i + len - 1) % len,
            (None, true) => 0,
            (None, false) => len - 1,
        };
        ids.get(to).copied()
    };
    let in_server = match route {
        Route::ServerPage { id } => Some((*id, None)),
        Route::ChannelPage { id, channel } => Some((*id, Some(*channel))),
        _ => None,
    };
    if let Some((id, now)) = in_server {
        let details = store.details.peek();
        let d = details.get(&id)?;
        // Kenar çubuğundaki sırayla.
        let ids = std::iter::once(None).chain(d.categories.iter().map(|c| Some(c.id))).flat_map(|cat| d.channels_in(cat)).map(|c| c.id).collect();
        return Some(Route::ChannelPage { id, channel: pick(ids, now)? });
    }
    let now = if let Route::DmPage { id } = route { Some(*id) } else { None };
    let ids = store.conversations.peek().iter().map(|c| c.id).collect();
    Some(Route::DmPage { id: pick(ids, now)? })
}

#[derive(Debug, Clone, PartialEq)]
struct Target {
    key: Uuid,
    name: String,
    detail: String,
    to: Route,
    icon: TargetIcon,
}

#[derive(Debug, Clone, PartialEq)]
enum TargetIcon {
    Person(Option<String>),
    Server(Option<String>),
    Channel(ChannelKind),
}

#[component]
fn Switcher(on_close: EventHandler<()>) -> Element {
    let store = use_store();
    let nav = navigator();
    let mut query = use_signal(String::new);
    let mut selected = use_signal(|| 0usize);
    use_effect(move || {
        for s in store.servers.read().iter() {
            store.ensure_server(s.id);
        }
    });

    let mut all: Vec<Target> = Vec::new();
    for c in store.conversations.read().iter() {
        let detail = c.peer().map_or(t!("Grup", "Group"), |p| format!("@{}", p.username));
        let icon = TargetIcon::Person(c.peer().and_then(|p| p.avatar_url.clone()));
        all.push(Target { key: c.id, name: c.title(), detail, to: Route::DmPage { id: c.id }, icon });
    }
    for s in store.servers.read().iter() {
        all.push(Target { key: s.id, name: s.name.clone(), detail: String::new(), to: Route::ServerPage { id: s.id }, icon: TargetIcon::Server(s.icon_url.clone()) });
        if let Some(d) = store.details.read().get(&s.id) {
            all.extend(d.channels.iter().map(|c| Target {
                key: c.id,
                name: c.name.clone(),
                detail: s.name.clone(),
                to: Route::ChannelPage { id: s.id, channel: c.id },
                icon: TargetIcon::Channel(c.kind),
            }));
        }
    }
    let q = search_key(query.read().trim());
    all.retain(|x| search_key(&x.name).contains(&q) || search_key(&x.detail).contains(&q));
    // Adı yazılanla başlayanlar önce.
    all.sort_by_key(|x| !search_key(&x.name).starts_with(&q));
    all.truncate(12);
    let picked = selected().min(all.len().saturating_sub(1));
    let len = all.len();
    let go = move |to: Route| {
        on_close.call(());
        nav.push(to);
    };
    let enter = all.get(picked).map(|x| x.to.clone());

    rsx! {
        Modal { title: t!("Hızlı geçiş", "Quick switcher"), on_close,
            input { r#type: "search", value: "{query}", autofocus: true, placeholder: t!("Nereye gitmek istiyorsun?", "Where do you want to go?"),
                aria_label: t!("Kanal, kişi ya da sunucu ara", "Search channels, people or servers"),
                oninput: move |e| { query.set(e.value()); selected.set(0) },
                onkeydown: move |e: KeyboardEvent| match e.key() {
                    Key::ArrowDown if len > 0 => { e.prevent_default(); selected.set((picked + 1) % len) }
                    Key::ArrowUp if len > 0 => { e.prevent_default(); selected.set((picked + len - 1) % len) }
                    Key::Enter => if let Some(to) = enter.clone() { e.prevent_default(); go(to) },
                    _ => {}
                } }
            div { class: "switch-list", role: "listbox",
                if all.is_empty() { p { class: "muted", {t!("Sonuç bulunamadı.", "No results.")} } }
                for (i, x) in all.into_iter().enumerate() {
                    button { key: "{x.key}", role: "option", aria_selected: i == picked, class: if i == picked { "active" }, onclick: move |_| go(x.to.clone()),
                        match x.icon.clone() {
                            TargetIcon::Person(url) => rsx! { Avatar { name: x.name.clone(), url, size: 26 } },
                            TargetIcon::Server(url) => rsx! { ServerIcon { name: x.name.clone(), url, size: 26 } },
                            TargetIcon::Channel(kind) => rsx! { span { class: "switch-icon", Icon { glyph: channel_glyph(kind) } } },
                        }
                        span { class: "ellipsis", "{x.name}" }
                        small { class: "muted ellipsis", "{x.detail}" }
                    }
                }
            }
        }
    }
}
