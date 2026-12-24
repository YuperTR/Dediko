//! Keşfet: herkese açık sunucular. Arama adda ve tanıtımda yapılır; davetsiz katılınır.

use dioxus::prelude::*;
use shared::{DiscoverServer, t, ts};

use crate::{
    Route, api,
    components::{ErrorBox, Glyph, Icon, ServerIcon},
    layouts::{cap, use_words},
    store::{Event, use_store},
};

#[component]
pub fn DiscoverPage() -> Element {
    let w = use_words();
    let nav = navigator();
    let mut q = use_signal(String::new);
    let list = use_resource(move || async move { api::discover(&q()).await });
    let title = cap(&t!("herkese açık {0}", "public {0}", w.plural));

    let body = match &*list.read() {
        None => rsx! { p { class: "muted", {ts!("Yükleniyor...", "Loading...")} } },
        Some(Err(e)) => rsx! { ErrorBox { message: Some(e.message.clone()) } },
        Some(Ok(l)) if l.is_empty() && q.read().trim().is_empty() => rsx! {
            p { class: "muted discover-empty", {t!("Henüz herkese açık {0} yok. Ayarlarda kendi {1} herkese açabilirsin.", "No public {0} yet. You can make your own {1} public in its settings.", w.plural, w.acc)} }
        },
        Some(Ok(l)) if l.is_empty() => rsx! { p { class: "muted discover-empty", {ts!("Aramana uyan bulunamadı.", "Nothing matches your search.")} } },
        Some(Ok(l)) => rsx! {
            ul { class: "discover-grid",
                for s in l.iter().cloned() { DiscoverCard { key: "{s.server.id}", item: s } }
            }
        },
    };

    rsx! {
        main { class: "discover-page",
            header { class: "discover-head",
                button { class: "icon-button", title: ts!("Geri", "Back"), aria_label: ts!("Geri", "Back"),
                    onclick: move |_| { if nav.can_go_back() { nav.go_back() } else { nav.push(Route::Home {}); } },
                    Icon { glyph: Glyph::Back } }
                div {
                    h1 { Icon { glyph: Glyph::Compass, size: 26 } "{title}" }
                    p { class: "muted", {t!("Davet beklemeden katılabileceğin {0}", "{0} you can join without an invite", w.plural)} }
                }
            }
            input { class: "discover-search", r#type: "search", value: "{q}", autofocus: true,
                placeholder: ts!("Ad ya da tanıtımda ara", "Search names and descriptions"), aria_label: ts!("Ara", "Search"),
                oninput: move |e| q.set(e.value()) }
            {body}
        }
    }
}

#[component]
fn DiscoverCard(item: DiscoverServer) -> Element {
    let store = use_store();
    let nav = navigator();
    let w = use_words();
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let id = item.server.id;
    let join = move |_| {
        busy.set(true);
        spawn(async move {
            match api::join_server(id).await {
                Ok(server) => {
                    store.apply(Event::ServerAdded(server.summary()));
                    nav.push(Route::ServerPage { id });
                }
                Err(e) => error.set(Some(e.message)),
            }
            busy.set(false);
        });
    };
    rsx! {
        li { class: "discover-card",
            div { class: "discover-card-head",
                ServerIcon { name: item.server.name.clone(), url: item.server.icon_url.clone(), size: 56 }
                div {
                    h2 { "{item.server.name}" }
                    small { class: "muted", {t!("{0} üye", "{0} members", item.member_count)} }
                }
            }
            if item.description.is_empty() {
                p { class: "muted", em { {ts!("Tanıtım yazılmamış.", "No description.")} } }
            } else {
                p { "{item.description}" }
            }
            ErrorBox { message: error() }
            if item.joined {
                Link { class: "button", to: Route::ServerPage { id }, {t!("Üyesin, {0} git", "Member · go to {0}", w.dat)} }
            } else {
                button { class: "primary", disabled: busy(), onclick: join,
                    if busy() { {ts!("Katılınıyor...", "Joining...")} } else { {ts!("Katıl", "Join")} }
                }
            }
        }
    }
}
