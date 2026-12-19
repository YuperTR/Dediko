//! Arkadaşlar, birebir sohbet ve profil penceresi.

use dioxus::prelude::*;
use shared::{Permissions, Presence, PublicUser, RelationKind, Relationship, USER_SEARCH_MIN};
use uuid::Uuid;

use crate::{
    Route, api,
    components::{Avatar, ErrorBox, Glyph, Icon, Modal, name_hue},
    pages::{GroupModal, HeaderTools, chat::ChatView, groups::GroupInfo, moderation::MemberAdmin},
    session::use_session,
    store::{Event, Store, use_store},
};

#[component]
pub fn DmPage(id: Uuid) -> Element {
    let store = use_store();
    let nav = navigator();
    let mut profile = use_signal(|| false);
    // Listede olmayan (ya da bize ait olmayan) sohbet: arkadaşlara dön.
    use_effect(use_reactive!(|id| {
        if store.social_loaded() && !store.conversations.read().iter().any(|c| c.id == id) {
            nav.replace(Route::FriendsPage {});
        }
    }));

    let Some(c) = store.conversations.read().iter().find(|c| c.id == id).cloned() else {
        return rsx! { div { class: "pane-message muted", "Yükleniyor..." } };
    };
    let title = c.title();
    let peer = c.peer().cloned();
    let is_group = peer.is_none();
    let blocked = peer.as_ref().is_some_and(|p| store.relation(p.id) == Some(RelationKind::Blocked));

    rsx! {
        div { key: "{c.id}", class: "channel-content",
            header { class: "channel-header",
                // Sadece tek panel gösteren dar ekranlarda görünür.
                Link { class: "icon-button back-link", to: Route::Home {}, title: "Sohbetlere dön", Icon { glyph: Glyph::Back } }
                if let Some(p) = &peer {
                    button { class: "header-person", title: "Profili aç", onclick: move |_| profile.set(true),
                        Avatar { name: title.clone(), url: p.avatar_url.clone(), size: 30, presence: p.presence }
                        div { class: "member-text",
                            h2 { "{title}" }
                            small { class: "muted ellipsis header-presence",
                                {p.custom_status.clone().unwrap_or_else(|| p.presence.label().into())} }
                        }
                    }
                    if let Some(cs) = &p.custom_status { span { class: "muted topic", "{cs}" } }
                } else {
                    button { class: "header-person", title: "Grup bilgisi", onclick: move |_| profile.set(true),
                        Avatar { name: title.clone(), url: None::<String>, size: 30 }
                        div { class: "member-text",
                            h2 { "{title}" }
                            small { class: "muted ellipsis", "{c.members.len() + 1} kişi" }
                        }
                    }
                }
                HeaderTools {}
            }
            ChatView { id: c.id, server_id: None,
                intro_title: "{title}",
                intro_text: if is_group { "Grubun başlangıcı.".to_string() } else { format!("{title} ile mesajlaşmanın başlangıcı.") },
                placeholder: if is_group { format!("{title} grubuna mesaj gönder") } else { format!("{title} kişisine mesaj gönder") },
                permissions: Permissions::default_role(),
                show_author: is_group,
                disabled: blocked.then(|| "Bu kişiyi engelledin. Mesajlaşmak için profilinden engeli kaldır.".to_string()) }
        }
        match peer {
            _ if !profile() => rsx! {},
            Some(p) => rsx! { ProfileModal { user: p, on_close: move |_| profile.set(false) } },
            None => rsx! { GroupInfo { group: c, on_close: move |_| profile.set(false) } },
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Online,
    All,
    Pending,
    Blocked,
    Add,
}

#[component]
pub fn FriendsPage() -> Element {
    let store = use_store();
    let mut tab = use_signal(|| Tab::Online);
    let mut new_group = use_signal(|| false);
    let mut profile = use_signal(|| None::<PublicUser>);
    let incoming = store.incoming_count();

    let list: Vec<Relationship> = store
        .relations
        .read()
        .iter()
        .filter(|r| match tab() {
            Tab::Online => r.kind == RelationKind::Friend && r.user.presence != Presence::Offline,
            Tab::All => r.kind == RelationKind::Friend,
            Tab::Pending => matches!(r.kind, RelationKind::Incoming | RelationKind::Outgoing),
            Tab::Blocked => r.kind == RelationKind::Blocked,
            Tab::Add => false,
        })
        .cloned()
        .collect();
    let empty = match tab() {
        Tab::Online => "Şu an çevrimiçi arkadaşın yok.",
        Tab::All => "Henüz arkadaşın yok. \"Arkadaş ekle\" sekmesinden birini bul.",
        Tab::Pending => "Bekleyen istek yok.",
        Tab::Blocked => "Engellediğin kimse yok.",
        Tab::Add => "",
    };

    rsx! {
        header { class: "channel-header friends-header",
            Link { class: "icon-button back-link", to: Route::Home {}, title: "Geri", Icon { glyph: Glyph::Back } }
            h2 { "Arkadaşlar" }
            button { class: "new-group", onclick: move |_| new_group.set(true), Icon { glyph: Glyph::People, size: 16 } "Yeni grup" }
            div { class: "segmented", role: "tablist",
                for (t, label) in [(Tab::Online, "Çevrimiçi"), (Tab::All, "Tümü"), (Tab::Pending, "Bekleyen"),
                                   (Tab::Blocked, "Engellenen"), (Tab::Add, "Arkadaş ekle")] {
                    button { key: "{label}", role: "tab", aria_selected: tab() == t,
                        class: if tab() == t { "active" }, onclick: move |_| tab.set(t),
                        "{label}"
                        if t == Tab::Pending && incoming > 0 { span { class: "badge", "{incoming}" } }
                    }
                }
            }
        }
        div { class: "friends-body",
            if tab() == Tab::Add {
                UserSearch { on_profile: move |u| profile.set(Some(u)) }
            } else if !store.social_loaded() {
                p { class: "muted", "Yükleniyor..." }
            } else if list.is_empty() {
                p { class: "muted", "{empty}" }
            } else {
                for r in list {
                    PersonRow { key: "{r.user.id}", user: r.user, on_profile: move |u| profile.set(Some(u)) }
                }
            }
        }
        if new_group() { GroupModal { on_close: move |_| new_group.set(false) } }
        if let Some(user) = profile() {
            ProfileModal { user, on_close: move |_| profile.set(None) }
        }
    }
}

/// Kullanıcı adı ya da görünen adla arama. Yazdıkça sonuçlar güncellenir.
#[component]
fn UserSearch(on_profile: EventHandler<PublicUser>) -> Element {
    let mut query = use_signal(String::new);
    // Yazı değişince önceki istek iptal edilir, eski sonuç yenisinin üstüne yazamaz.
    let results = use_resource(move || async move {
        let q = query();
        if q.trim().trim_start_matches('@').chars().count() < USER_SEARCH_MIN {
            return None;
        }
        Some(api::search_users(&q).await)
    });

    rsx! {
        label { "Kullanıcı adı ya da görünen ad"
            input { r#type: "search", value: "{query}", autofocus: true, placeholder: "ör. ayse",
                oninput: move |e| query.set(e.value()) }
        }
        match &*results.read() {
            Some(Some(Ok(users))) if users.is_empty() => rsx! { p { class: "muted", "Kimse bulunamadı." } },
            Some(Some(Ok(users))) => rsx! {
                for u in users.iter().cloned() {
                    PersonRow { key: "{u.id}", user: u, on_profile }
                }
            },
            Some(Some(Err(e))) => rsx! { ErrorBox { message: e.message.clone() } },
            _ => rsx! { p { class: "muted", "Aramak için en az {USER_SEARCH_MIN} harf yaz." } },
        }
    }
}

/// Arkadaş listesi ve arama sonucundaki bir satır.
#[component]
fn PersonRow(user: PublicUser, on_profile: EventHandler<PublicUser>) -> Element {
    let store = use_store();
    let relation = store.relation(user.id);
    let is_friend = relation == Some(RelationKind::Friend);
    let detail = match relation {
        Some(RelationKind::Incoming) => "Sana arkadaşlık isteği gönderdi".to_string(),
        Some(RelationKind::Outgoing) => "İstek gönderildi".to_string(),
        Some(RelationKind::Blocked) => "Engellendi".to_string(),
        Some(RelationKind::Friend) => user.custom_status.clone().unwrap_or_else(|| user.presence.label().into()),
        None => String::new(),
    };
    rsx! {
        div { class: "person-row",
            button { class: "person-main", title: "Profili aç",
                onclick: { let user = user.clone(); move |_| on_profile.call(user.clone()) },
                Avatar { name: user.name().to_string(), url: user.avatar_url.clone(), size: 38,
                    // Çevrimiçi bilgisi sadece arkadaşlarda gelir.
                    presence: is_friend.then_some(user.presence) }
                div { class: "member-text",
                    span { class: "member-name", "{user.name()} " span { class: "muted", "@{user.username}" } }
                    if !detail.is_empty() { small { class: "muted ellipsis", "{detail}" } }
                }
            }
            RelationActions { user_id: user.id, full: false }
        }
    }
}

/// Kişiye göre değişen işlem düğmeleri. `full`: profil penceresinde, bütün işlemler.
#[component]
fn RelationActions(user_id: Uuid, full: bool, on_navigate: Option<EventHandler<()>>) -> Element {
    let store = use_store();
    let nav = navigator();
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let relation = store.relation(user_id);

    let mut run = move |action: Action| {
        if busy() {
            return;
        }
        busy.set(true);
        error.set(None);
        spawn(async move {
            match action.perform(store, user_id).await {
                Ok(Some(conversation)) => {
                    nav.push(Route::DmPage { id: conversation });
                    if let Some(f) = on_navigate {
                        f.call(());
                    }
                }
                Ok(None) => {}
                Err(e) => error.set(Some(e.message)),
            }
            busy.set(false);
        });
    };

    rsx! {
        div { class: "relation-actions",
            if relation != Some(RelationKind::Blocked) && (full || relation == Some(RelationKind::Friend)) {
                button { class: if full { "primary" }, disabled: busy(), onclick: move |_| run(Action::Message), "Mesaj gönder" }
            }
            match relation {
                None => rsx! {
                    button { disabled: busy(), onclick: move |_| run(Action::Add), "Arkadaş ekle" }
                },
                Some(RelationKind::Incoming) => rsx! {
                    button { class: "primary", disabled: busy(), onclick: move |_| run(Action::Add), "Kabul et" }
                    button { disabled: busy(), onclick: move |_| run(Action::Remove), "Reddet" }
                },
                Some(RelationKind::Outgoing) => rsx! {
                    button { disabled: busy(), onclick: move |_| run(Action::Remove), "İsteği geri çek" }
                },
                Some(RelationKind::Friend) if full => rsx! {
                    button { disabled: busy(), onclick: move |_| run(Action::Remove), "Arkadaşlıktan çıkar" }
                },
                Some(RelationKind::Blocked) => rsx! {
                    button { disabled: busy(), onclick: move |_| run(Action::Unblock), "Engeli kaldır" }
                },
                _ => rsx! {},
            }
            if full && relation != Some(RelationKind::Blocked) {
                button { class: "danger", disabled: busy(), onclick: move |_| run(Action::Block), "Engelle" }
            }
            ErrorBox { message: error() }
        }
    }
}

#[derive(Clone, Copy)]
enum Action {
    Message,
    /// İstek gönder ya da gelen isteği kabul et.
    Add,
    /// Arkadaşlıktan çıkar, reddet ya da geri çek.
    Remove,
    Block,
    Unblock,
}

impl Action {
    /// İsteği gönderir ve sonucu yerel veriye işler. Mesaj için sohbetin id'sini döndürür.
    async fn perform(self, store: Store, user_id: Uuid) -> api::ApiResult<Option<Uuid>> {
        match self {
            Action::Message => {
                let c = api::open_conversation(user_id).await?;
                let id = c.id;
                store.apply(Event::ConversationUpdated(c));
                return Ok(Some(id));
            }
            Action::Add => store.apply(Event::RelationUpdated(api::add_friend(user_id).await?)),
            Action::Block => store.apply(Event::RelationUpdated(api::block(user_id).await?)),
            Action::Remove => {
                api::remove_friend(user_id).await?;
                store.apply(Event::RelationRemoved { user_id });
            }
            Action::Unblock => {
                api::unblock(user_id).await?;
                store.apply(Event::RelationRemoved { user_id });
            }
        }
        Ok(None)
    }
}

/// Bir kullanıcının profili ve onunla yapılabilecek işlemler. `server_id` verilirse
/// oradaki rolleri ve moderasyon işlemleri de görünür.
#[component]
pub fn ProfileModal(user: PublicUser, server_id: Option<Uuid>, on_close: EventHandler<()>) -> Element {
    let session = use_session();
    let is_me = session.read().me().is_some_and(|m| m.id == user.id);
    rsx! {
        Modal { title: "Profil", on_close,
            div { class: "stack",
                div { class: "profile-banner", style: "--hue: {name_hue(user.name())};" }
                div { class: "profile-card",
                    Avatar { name: user.name().to_string(), url: user.avatar_url.clone(), size: 72 }
                    div {
                        h2 { "{user.name()}" }
                        p { class: "muted", "@{user.username}" }
                        if let Some(cs) = &user.custom_status { p { "{cs}" } }
                    }
                }
                if !user.about.is_empty() {
                    div { h3 { "Hakkında" } p { class: "pre-wrap", "{user.about}" } }
                }
                if let Some(server_id) = server_id { MemberAdmin { server_id, user_id: user.id, name: user.name().to_string() } }
                if !is_me {
                    RelationActions { user_id: user.id, full: true, on_navigate: on_close }
                }
            }
        }
    }
}
