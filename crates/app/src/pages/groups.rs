//! Grup sohbeti: kurma penceresi ve grup bilgisi.

use shared::t;
use shared::ts;
use dioxus::prelude::*;
use shared::{Conversation, GROUP_MEMBERS_MAX, GROUP_NAME_MAX, PublicUser, RelationKind, search_key};
use uuid::Uuid;

use crate::{
    Route, api,
    components::{Avatar, ErrorBox, Glyph, Icon, Modal},
    session::use_session,
    store::{Event, use_store},
};

/// Arkadaşlardan seçim listesi. `except`: listede görünmeyecekler.
#[component]
fn FriendPicker(chosen: Signal<Vec<Uuid>>, except: Vec<Uuid>, max: usize) -> Element {
    let store = use_store();
    let mut query = use_signal(String::new);
    let q = search_key(query.read().trim());
    let friends: Vec<PublicUser> = store
        .relations
        .read()
        .iter()
        .filter(|r| r.kind == RelationKind::Friend && !except.contains(&r.user.id))
        .map(|r| r.user.clone())
        .collect();
    let none = friends.is_empty();
    rsx! {
        if none {
            p { class: "muted", {ts!("Eklenebilecek arkadaşın yok. Gruba sadece arkadaşların eklenebilir.", "No friends to add. Only your friends can be added to a group.")} }
        } else {
            input { r#type: "search", value: "{query}", placeholder: ts!("Arkadaş ara", "Search friends"), aria_label: ts!("Arkadaş ara", "Search friends"), oninput: move |e| query.set(e.value()) }
            div { class: "pick-list", role: "group", aria_label: ts!("Arkadaşlar", "Friends"),
                for u in friends.into_iter().filter(|u| search_key(u.name()).contains(&q) || search_key(&u.username).contains(&q)) {
                    {
                        let on = chosen.read().contains(&u.id);
                        rsx! {
                            label { key: "{u.id}", class: "pick-row",
                                input { r#type: "checkbox", checked: on, disabled: !on && chosen.read().len() >= max,
                                    onchange: move |_| {
                                        let mut list = chosen.write();
                                        if on { list.retain(|x| *x != u.id) } else { list.push(u.id) }
                                    } }
                                Avatar { name: u.name().to_string(), url: u.avatar_url.clone(), size: 32, presence: u.presence }
                                span { class: "ellipsis", "{u.name()} " small { class: "muted", "@{u.username}" } }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
pub fn GroupModal(on_close: EventHandler<()>) -> Element {
    let store = use_store();
    let nav = navigator();
    let mut name = use_signal(String::new);
    let chosen = use_signal(Vec::<Uuid>::new);
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let submit = move |e: FormEvent| async move {
        e.prevent_default();
        if busy() {
            return;
        }
        busy.set(true);
        match api::create_group(name(), chosen()).await {
            Ok(c) => {
                let id = c.id;
                store.apply(Event::ConversationUpdated(c));
                on_close.call(());
                nav.push(Route::DmPage { id });
            }
            Err(e) => {
                error.set(Some(e.message));
                busy.set(false);
            }
        }
    };
    rsx! {
        Modal { title: ts!("Yeni grup", "New group"), on_close,
            form { class: "stack", onsubmit: submit,
                label { {ts!("Grup adı (isteğe bağlı)", "Group name (optional)")}
                    input { value: "{name}", autofocus: true, maxlength: "{GROUP_NAME_MAX}", placeholder: ts!("ör. Proje ekibi", "e.g. Project team"), oninput: move |e| name.set(e.value()) }
                }
                FriendPicker { chosen, except: vec![], max: GROUP_MEMBERS_MAX - 1 }
                ErrorBox { message: error() }
                button { class: "primary", r#type: "submit", disabled: busy() || chosen.read().is_empty(),
                    if chosen.read().is_empty() { {ts!("Grubu kur", "Create group")} } else { {t!("{0} kişiyle grubu kur", "Create group with {0}", chosen.read().len())} } }
            }
        }
    }
}

/// Grubun adı, üyeleri ve ayrılma.
#[component]
pub fn GroupInfo(group: Conversation, on_close: EventHandler<()>) -> Element {
    let store = use_store();
    let session = use_session();
    let mut name = use_signal(|| group.name.clone().unwrap_or_default());
    let mut chosen = use_signal(Vec::<Uuid>::new);
    let mut adding = use_signal(|| false);
    let mut leaving = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let Some(me) = session.read().me().cloned() else { return rsx! {} };
    let (id, owner, my_id) = (group.id, group.owner_id, me.id);
    let mut report = move |r: Result<(), shared::ApiError>| {
        error.set(r.err().map(|e| e.message));
        busy.set(false);
    };
    let old_name = group.name.clone().unwrap_or_default();

    rsx! {
        Modal { title: ts!("Grup bilgisi", "Group info"), on_close,
            div { class: "stack",
                form { class: "row",
                    onsubmit: move |e: FormEvent| async move {
                        e.prevent_default();
                        busy.set(true);
                        report(api::rename_group(id, name()).await.map(|c| store.apply(Event::ConversationUpdated(c))));
                    },
                    input { value: "{name}", maxlength: "{GROUP_NAME_MAX}", aria_label: ts!("Grup adı", "Group name"), placeholder: ts!("Grup adı", "Group name"), oninput: move |e| name.set(e.value()) }
                    button { r#type: "submit", disabled: busy() || name.read().trim() == old_name, {ts!("Kaydet", "Save")} }
                }
                h3 { {t!("Üyeler ({0})", "Members ({0})", group.members.len() + 1)} }
                div { class: "pick-list",
                    div { class: "pick-row",
                        Avatar { name: me.name().to_string(), url: me.avatar_url.clone(), size: 32 }
                        span { class: "ellipsis", "{me.name()} " small { class: "muted", {ts!("sen", "you")} } }
                        if owner == my_id { span { class: "owner-badge", title: ts!("Grubu yönetiyor", "Group owner"), Icon { glyph: Glyph::Crown, size: 14 } } }
                    }
                    for u in group.members.iter().cloned() {
                        div { key: "{u.id}", class: "pick-row",
                            Avatar { name: u.name().to_string(), url: u.avatar_url.clone(), size: 32, presence: u.presence }
                            span { class: "ellipsis", "{u.name()} " small { class: "muted", "@{u.username}" } }
                            if owner == u.id { span { class: "owner-badge", title: ts!("Grubu yönetiyor", "Group owner"), Icon { glyph: Glyph::Crown, size: 14 } } }
                            if owner == my_id {
                                button { class: "pick-action", disabled: busy(), onclick: move |_| async move {
                                        busy.set(true);
                                        report(api::remove_from_group(id, u.id).await);
                                    }, {ts!("Çıkar", "Remove")} }
                            }
                        }
                    }
                }
                if adding() {
                    FriendPicker { chosen, except: group.members.iter().map(|m| m.id).collect::<Vec<_>>(), max: GROUP_MEMBERS_MAX.saturating_sub(group.members.len() + 1) }
                    button { class: "primary", disabled: busy() || chosen.read().is_empty(), onclick: move |_| async move {
                            busy.set(true);
                            let mut result = Ok(());
                            for user in chosen() {
                                match api::add_to_group(id, user).await {
                                    Ok(c) => store.apply(Event::ConversationUpdated(c)),
                                    Err(e) => { result = Err(e); break }
                                }
                            }
                            adding.set(result.is_err());
                            chosen.set(vec![]);
                            report(result);
                        }, {ts!("Seçilenleri ekle", "Add selected")} }
                }
                ErrorBox { message: error() }
                div { class: "row",
                    if !adding() { button { onclick: move |_| adding.set(true), Icon { glyph: Glyph::Invite, size: 18 } {ts!("Kişi ekle", "Add people")} } }
                    if leaving() {
                        button { class: "danger", disabled: busy(), onclick: move |_| async move {
                                busy.set(true);
                                match api::remove_from_group(id, my_id).await {
                                    Ok(()) => { on_close.call(()); store.apply(Event::ConversationRemoved { conversation_id: id }) }
                                    Err(e) => report(Err(e)),
                                }
                            }, {ts!("Evet, ayrıl", "Yes, leave")} }
                        button { onclick: move |_| leaving.set(false), {ts!("Vazgeç", "Cancel")} }
                    } else {
                        button { class: "danger", onclick: move |_| leaving.set(true), Icon { glyph: Glyph::Door, size: 18 } {ts!("Gruptan ayrıl", "Leave group")} }
                    }
                }
            }
        }
    }
}
