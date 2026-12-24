//! Yandan açılan panel: arama, sabitlenenler, dosyalar ve kayıtlı mesajlar.
//! Üç düzende de aynı yerde durur; açık olan kanal ya da sohbeti izler.

use shared::t;
use shared::ts;
use chrono::{Days, Local, NaiveDate, TimeZone, Utc};
use dioxus::prelude::*;
use shared::{AttachmentKind, Message, NotifyLevel, SEARCH_PAGE, SearchQuery};
use uuid::Uuid;

use super::message_parts::{file_size, reply_count};
use crate::{
    Route, api,
    components::{Avatar, CountBadge, ErrorBox, Glyph, Icon, short_date},
    layouts::{Ui, use_ui, use_words},
    session::use_session,
    store::{Event, PanelTab, Spot, use_store},
};

/// Açık olan (kanal ya da sohbet, sunucu).
fn use_place() -> Option<(Uuid, Option<Uuid>)> {
    match use_route::<Route>() {
        Route::ChannelPage { id, channel } => Some((channel, Some(id))),
        Route::DmPage { id } => Some((id, None)),
        _ => None,
    }
}

/// Sohbet başlığındaki düğmeler.
#[component]
pub fn HeaderTools() -> Element {
    let place = use_place();
    let store = use_store();
    let mut panel = store.panel;
    // Çalışma alanı düzeninde ve sohbet listesinde bu düğme zaten sol tarafta durur.
    let threads_here = use_ui() != Ui::Workspace && place.is_some_and(|(_, server)| server.is_some());
    rsx! {
        div { class: "header-tools",
            if let Some((id, None)) = place { super::CallButtons { conversation: id } }
            if let Some((id, None)) = place.filter(|(id, _)| store.conversations.read().iter().any(|c| c.id == *id && c.peer().is_none())) {
                super::rooms::GroupVoiceButton { conversation: id }
            }
            if threads_here { ThreadsButton { class: "icon-button", compact: true } }
            for (tab, glyph, title) in [(PanelTab::Pins, Glyph::Pin, ts!("Sabitlenen mesajlar", "Pinned messages")), (PanelTab::Search, Glyph::Search, ts!("Mesajlarda ara", "Search messages"))] {
                button { key: "{title}", class: if panel() == Some(tab) { "icon-button active" } else { "icon-button" }, title, aria_pressed: panel() == Some(tab),
                    onclick: move |_| panel.set(if panel() == Some(tab) { None } else { Some(tab) }),
                    Icon { glyph } }
            }
            if let Some((id, server)) = place { super::notifications::NotifyButton { target: id, server } }
        }
    }
}

/// Kayıtlı mesajları açan düğme; yerini ve biçimini düzen belirler.
#[component]
pub fn SavedButton(class: &'static str, #[props(default)] compact: bool) -> Element {
    let mut panel = use_store().panel;
    let on = panel() == Some(PanelTab::Saved);
    rsx! {
        button { class, title: ts!("Kayıtlı mesajlar", "Saved messages"), aria_pressed: on, onclick: move |_| panel.set(if on { None } else { Some(PanelTab::Saved) }),
            Icon { glyph: Glyph::Bookmark }
            if !compact { span { {ts!("Kayıtlılar", "Saved")} } }
        }
    }
}

/// Takip edilen yanıt dizilerini açan düğme; yeni yanıt sayısı üzerinde görünür.
#[component]
pub fn ThreadsButton(class: &'static str, #[props(default)] compact: bool) -> Element {
    let store = use_store();
    let mut panel = store.panel;
    let on = panel() == Some(PanelTab::Threads);
    rsx! {
        button { class: "{class} threads-button", title: ts!("Yanıt dizileri", "Threads"), aria_pressed: on, onclick: move |_| panel.set(if on { None } else { Some(PanelTab::Threads) }),
            Icon { glyph: Glyph::Thread }
            if !compact { span { {ts!("Diziler", "Threads")} } }
            CountBadge { count: store.unread_threads(), label: ts!("yeni yanıt", "new replies") }
        }
    }
}

#[component]
pub fn SidePanel() -> Element {
    let store = use_store();
    let mut panel = store.panel;
    let place = use_place();
    let Some(tab) = panel() else { return rsx! {} };
    if let PanelTab::Thread { channel, root } = tab {
        // Başka yere geçilince gizlenir, geri dönülünce yerinde durur.
        let Some((_, server)) = place.filter(|(id, _)| *id == channel) else { return rsx! {} };
        return rsx! { ThreadPane { key: "{root}", channel, server, root } };
    }
    let mut tabs = vec![(PanelTab::Search, ts!("Ara", "Search"))];
    if place.is_some() {
        tabs.extend([(PanelTab::Pins, ts!("Sabitlenen", "Pinned")), (PanelTab::Files, ts!("Dosyalar", "Files"))]);
    }
    tabs.extend([(PanelTab::Threads, ts!("Diziler", "Threads")), (PanelTab::Saved, ts!("Kayıtlı", "Saved"))]);
    let tab = if tabs.iter().any(|(t, _)| *t == tab) { tab } else { PanelTab::Search };
    rsx! {
        aside { class: "side-drawer", role: "dialog", aria_label: ts!("Mesaj paneli", "Message panel"),
            onkeydown: move |e| if e.key() == Key::Escape { panel.set(None) },
            header {
                div { class: "segmented", role: "tablist",
                    for (t, label) in tabs {
                        button { key: "{label}", role: "tab", aria_selected: t == tab, class: if t == tab { "active" }, onclick: move |_| panel.set(Some(t)), "{label}" }
                    }
                }
                button { class: "icon-button", title: ts!("Paneli kapat", "Close panel"), onclick: move |_| panel.set(None), Icon { glyph: Glyph::Close } }
            }
            match (tab, place) {
                (PanelTab::Pins, Some((id, _))) => rsx! { Pins { key: "{id}", place: id } },
                (PanelTab::Files, Some((id, _))) => rsx! { Files { key: "{id}", place: id } },
                (PanelTab::Threads, _) => rsx! { Threads {} },
                (PanelTab::Saved, _) => rsx! { Results { items: store.saved.read().clone(), empty: ts!("Kayıtlı mesajın yok. Bir mesajın \"Diğer işlemler\" menüsünden kaydedebilirsin.", "You have no saved messages. Save one from its \"More actions\" menu.") } },
                _ => rsx! { Search { place } },
            }
        }
    }
}

/// Bir mesajın altındaki yanıt dizisi: ilk mesaj, yanıtlar ve yazma kutusu.
#[component]
fn ThreadPane(channel: Uuid, server: Option<Uuid>, root: Uuid) -> Element {
    let store = use_store();
    let mut panel = store.panel;
    let found = server.and_then(|id| store.details.read().get(&id).and_then(|d| d.channels.iter().find(|c| c.id == channel).cloned()));
    let conversation = store.conversations.read().iter().find(|c| c.id == channel).cloned();
    let place = found.as_ref().map(|c| format!("#{}", c.name)).or_else(|| conversation.as_ref().map(|c| c.title())).unwrap_or_default();
    rsx! {
        aside { class: "side-drawer thread-pane", aria_label: ts!("Yanıt dizisi", "Thread"),
            header {
                div { class: "member-text", h2 { {ts!("Yanıt dizisi", "Thread")} } small { class: "muted ellipsis", "{place}" } }
                FollowButton { channel, root }
                button { class: "icon-button", title: ts!("Diziyi kapat", "Close thread"), onclick: move |_| panel.set(None), Icon { glyph: Glyph::Close } }
            }
            if let Some(channel) = found {
                super::ChannelChat { channel, thread: root }
            } else if let Some(conversation) = conversation {
                super::social::ConversationChat { conversation, thread: root }
            }
        }
    }
}

/// Diziyi takip etme: yeni yanıtlar okunmamış sayılır ve bildirilir. Seçilmemişse
/// diziyi başlatan, yanıtlayan ve orada anılan kendiliğinden takip eder.
#[component]
fn FollowButton(channel: Uuid, root: Uuid) -> Element {
    let store = use_store();
    let session = use_session();
    // Diziye yazınca kendiliğinden takip başlar; o zaman yeniden sorulur.
    let my_last = use_memo(move || {
        let me = session.read().me().map(|m| m.id);
        store.messages.read().get(&root).and_then(|e| e.items.iter().rev().find(|m| Some(m.author.id) == me).map(|m| m.id))
    });
    let state = use_resource(move || {
        let _ = (my_last(), store.notify_override(root));
        api::thread(root)
    });
    let Some(Ok(following)) = state.read().as_ref().map(|r| r.as_ref().map(|t| t.following)) else { return rsx! {} };
    let toggle = move |_| async move {
        let level = Some(if following { NotifyLevel::None } else { NotifyLevel::All });
        if api::set_notify(root, level).await.is_ok() {
            store.apply(Event::NotifyUpdated { target_id: root, level });
            // Takibe alınca eski yanıtlar okunmamış görünmesin.
            let last = store.messages.peek().get(&root).and_then(|e| e.items.last().map(|m| m.id)).filter(|id| !following && *id != root);
            if let Some(last) = last {
                store.mark_read(Spot { channel, thread: Some(root) }, last);
            }
        }
    };
    rsx! {
        button { class: "icon-button", aria_pressed: following, onclick: toggle,
            title: if following { ts!("Takibi bırak", "Unfollow") } else { ts!("Diziyi takip et", "Follow thread") },
            Icon { glyph: if following { Glyph::Bell } else { Glyph::BellOff } }
        }
    }
}

/// Takip ettiğim diziler, bütün kanal ve sohbetlerden; son yanıtlanan önce.
#[component]
fn Threads() -> Element {
    let store = use_store();
    // Yeni yanıt gelince ya da takip değişince liste yenilensin.
    let latest = use_memo(move || store.unread.read().values().filter(|u| u.thread.is_some()).map(|u| u.last_id).max());
    let list = use_resource(move || {
        let _ = (latest(), store.unread_loaded());
        api::threads()
    });
    match &*list.read() {
        Some(Ok(items)) => rsx! {
            div { class: "drawer-body",
                if items.is_empty() { p { class: "muted", {ts!("Takip ettiğin yanıt dizisi yok. Bir mesajın \"Dizide yanıtla\" düğmesiyle başlatabilirsin.", "You're not following any threads. Start one with \"Reply in thread\" on a message.")} } }
                for m in items.iter().cloned() { ResultRow { key: "{m.id}", message: m, thread: true } }
            }
        },
        Some(Err(e)) => rsx! { ErrorBox { message: e.message.clone() } },
        None => rsx! { p { class: "muted drawer-body", {ts!("Yükleniyor...", "Loading...")} } },
    }
}

#[component]
fn Results(items: Vec<Message>, empty: String) -> Element {
    rsx! {
        div { class: "drawer-body",
            if items.is_empty() { p { class: "muted", "{empty}" } }
            for m in items { ResultRow { key: "{m.id}", message: m } }
        }
    }
}

/// Bulunan mesaj: kim, nerede, ne zaman. Tıklayınca mesaja gider.
/// `thread`: mesajın altındaki dizi listeleniyor; tıklayınca o açılır.
#[component]
fn ResultRow(message: Message, #[props(default)] thread: bool) -> Element {
    let store = use_store();
    let mut panel = store.panel;
    let channel = message.channel_id;
    let server = message.server_id;
    use_effect(use_reactive!(|server| {
        if let Some(id) = server {
            store.ensure_server(id);
        }
    }));
    let place = match server {
        Some(id) => store.details.read().get(&id).map(|d| {
            let name = d.channels.iter().find(|c| c.id == channel).map_or("kanal", |c| &c.name);
            format!("#{name} · {}", d.name)
        }),
        None => store.conversations.read().iter().find(|c| c.id == channel).map(|c| c.title()),
    };
    let name = message.author.name().to_string();
    // Dizideki bir yanıt bulunduysa nerede olduğu belli olsun.
    let in_thread = message.thread_id.is_some();
    let summary = if message.deleted { ts!("Bu mesaj silindi", "This message was deleted").to_string() } else { message.summary() };
    let replies = message.thread.clone().filter(|_| thread);
    let unread = if thread { store.unread_in(message.id).0 } else { 0 };
    rsx! {
        button { class: "result", title: if thread { ts!("Yanıt dizisini aç", "Open thread") } else { ts!("Mesaja git", "Go to message") },
            onclick: move |_| {
                store.go_to(&message);
                if thread {
                    return store.open_thread(message.channel_id, message.id);
                }
                if message.thread_id.is_some() {
                    return;
                }
                // Dar ekranda panel mesajın üstünü örter.
                spawn(async move {
                    if document::eval("return innerWidth < 900").join::<bool>().await.unwrap_or(false) { panel.set(None) }
                });
            },
            Avatar { name: name.clone(), url: message.author.avatar_url.clone(), size: 32 }
            span { class: "result-text",
                span { class: "row-top", strong { class: "ellipsis", "{name}" } time { class: "muted", {short_date(message.created_at)} } }
                span { "{summary}" }
                if let Some(place) = place { small { class: "muted ellipsis", if in_thread { {ts!("Yanıt dizisi · ", "Thread · ")} } "{place}" } }
                if let Some(t) = replies {
                    span { class: "row-top",
                        small { strong { {reply_count(t.count)} } span { class: "muted", {t!(" · Son yanıt: {0}", " · Last reply: {0}", short_date(t.last_at))} } }
                        if unread > 0 { span { class: "badge", {t!("{unread} yeni", "{unread} new")} } }
                    }
                }
            }
        }
    }
}

#[component]
fn Pins(place: Uuid) -> Element {
    let store = use_store();
    // Yüklü mesajlardaki sabitleme değişince liste yenilensin.
    let pinned = use_memo(move || {
        let map = store.messages.read();
        map.get(&place).map(|e| e.items.iter().filter(|m| m.pinned).map(|m| m.id).collect::<Vec<_>>()).unwrap_or_default()
    });
    let list = use_resource(move || {
        let _ = pinned();
        api::pins(place)
    });
    match &*list.read() {
        Some(Ok(items)) => rsx! { Results { items: items.clone(), empty: ts!("Burada sabitlenmiş mesaj yok.", "No pinned messages here.") } },
        Some(Err(e)) => rsx! { ErrorBox { message: e.message.clone() } },
        None => rsx! { p { class: "muted drawer-body", {ts!("Yükleniyor...", "Loading...")} } },
    }
}

/// Buraya gönderilen dosyalar: önce resimler, altında diğerleri.
#[component]
fn Files(place: Uuid) -> Element {
    let pages = use_paged(move || SearchQuery { place: Some(place), files: true, ..Default::default() });
    let files: Vec<_> = pages.items.read().iter().flat_map(|m| m.attachments.iter().map(move |a| (a.clone(), m.clone()))).collect();
    let (images, others): (Vec<_>, Vec<_>) = files.into_iter().partition(|(a, _)| a.kind() == AttachmentKind::Image);
    let store = use_store();
    rsx! {
        div { class: "drawer-body",
            if pages.done() && images.is_empty() && others.is_empty() { p { class: "muted", {ts!("Buraya henüz dosya gönderilmemiş.", "No files have been sent here yet.")} } }
            if !images.is_empty() {
                div { class: "media-grid",
                    for (a, m) in images {
                        button { key: "{a.id}", title: "{a.name}", aria_label: t!("Mesaja git: {0}", "Go to message: {0}", a.name), onclick: move |_| store.go_to(&m), img { src: api::file_url(a.id), alt: "{a.name}" } }
                    }
                }
            }
            for (a, m) in others {
                div { key: "{a.id}", class: "file-row",
                    button { class: "result", title: ts!("Mesaja git", "Go to message"), onclick: move |_| store.go_to(&m),
                        Icon { glyph: if a.voice.is_some() { Glyph::Mic } else { Glyph::File }, size: 26 }
                        span { class: "result-text", strong { class: "ellipsis", if a.voice.is_some() { {a.label().trim_start_matches("🎤 ").to_string()} } else { "{a.name}" } } small { class: "muted", "{file_size(a.size)} · {m.author.name()}" } }
                    }
                    a { class: "icon-button", href: api::file_url(a.id), download: "{a.name}", title: t!("İndir: {0}", "Download: {0}", a.name), Icon { glyph: Glyph::Download, size: 18 } }
                }
            }
            MoreButton { pages }
        }
    }
}

/// Sayfa sayfa yüklenen arama sonucu.
#[derive(Clone, Copy, PartialEq)]
struct Paged {
    items: Signal<Vec<Message>>,
    query: Memo<SearchQuery>,
    state: Signal<PageState>,
}

#[derive(Debug, Clone, PartialEq)]
enum PageState {
    Loading,
    Ready { more: bool },
    Failed(String),
}

impl Paged {
    fn done(self) -> bool {
        matches!(*self.state.read(), PageState::Ready { .. })
    }

    async fn load(mut self, cursor: Option<Uuid>) {
        let query = SearchQuery { cursor, ..self.query.peek().clone() };
        self.state.set(PageState::Loading);
        match api::search(&query).await {
            Ok(list) => {
                self.state.set(PageState::Ready { more: list.len() as i64 == SEARCH_PAGE });
                if cursor.is_none() {
                    self.items.set(list);
                } else {
                    self.items.write().extend(list);
                }
            }
            Err(e) => self.state.set(PageState::Failed(e.message)),
        }
    }
}

fn use_paged(query: impl Fn() -> SearchQuery + 'static) -> Paged {
    let query = use_memo(query);
    let pages = Paged { items: use_signal(Vec::new), query, state: use_signal(|| PageState::Loading) };
    // Yazı değişince önceki istek iptal olur; her harfte istek atılmaz.
    use_resource(move || {
        let _ = query();
        async move {
            #[cfg(target_arch = "wasm32")]
            gloo_timers::future::TimeoutFuture::new(250).await;
            pages.load(None).await;
        }
    });
    pages
}

#[component]
fn MoreButton(pages: Paged) -> Element {
    match pages.state.read().clone() {
        PageState::Ready { more: true } => rsx! {
            button { onclick: move |_| pages.load(pages.items.peek().last().map(|m| m.id)), {ts!("Daha fazla", "More")} }
        },
        PageState::Loading => rsx! { p { class: "muted", {ts!("Aranıyor...", "Searching...")} } },
        PageState::Failed(e) => rsx! { ErrorBox { message: e } },
        _ => rsx! {},
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Scope {
    Here,
    Server,
    Everywhere,
}

/// `YYYY-AA-GG` → o günün yerel gece yarısı; `next`: ertesi günün.
fn day_start(text: &str, next: bool) -> Option<chrono::DateTime<Utc>> {
    let day: NaiveDate = text.parse().ok()?;
    let day = if next { day.checked_add_days(Days::new(1))? } else { day };
    Some(Local.from_local_datetime(&day.and_hms_opt(0, 0, 0)?).earliest()?.with_timezone(&Utc))
}

#[component]
fn Search(place: Option<(Uuid, Option<Uuid>)>) -> Element {
    let store = use_store();
    let session = use_session();
    let w = use_words();
    let mut text = use_signal(String::new);
    let mut scope = use_signal(|| Scope::Here);
    let mut author = use_signal(|| None::<Uuid>);
    let mut from = use_signal(String::new);
    let mut to = use_signal(String::new);
    let mut files = use_signal(|| false);
    let mut filters = use_signal(|| false);

    // Panel açıkken başka kanala geçilebilir.
    let mut current = use_signal(|| place);
    use_effect(use_reactive!(|place| current.set(place)));
    let effective = use_memo(move || match (scope(), current()) {
        (_, None) => Scope::Everywhere,
        (Scope::Server, Some((_, None))) => Scope::Here,
        (s, _) => s,
    });
    // Seçilen yerde yazmış olabilecek kişiler.
    let people = use_memo(move || {
        let mut list: Vec<(Uuid, String)> = session.read().me().map(|m| (m.id, m.name().to_string())).into_iter().collect();
        match (effective(), current()) {
            (Scope::Here | Scope::Server, Some((_, Some(server)))) => {
                list.extend(store.members.read().get(&server).into_iter().flatten().map(|m| (m.user.id, m.name().to_string())))
            }
            (Scope::Here, Some((id, None))) => {
                list.extend(store.conversations.read().iter().filter(|c| c.id == id).flat_map(|c| &c.members).map(|u| (u.id, u.name().to_string())))
            }
            _ => list.extend(store.relations.read().iter().map(|r| (r.user.id, r.user.name().to_string()))),
        }
        let mut seen = std::collections::HashSet::new();
        list.retain(|(id, _)| seen.insert(*id));
        list
    });
    let pages = use_paged(move || {
        let (place, server) = match (effective(), current()) {
            (Scope::Here, Some((id, _))) => (Some(id), None),
            (Scope::Server, Some((_, server))) => (None, server),
            _ => (None, None),
        };
        SearchQuery {
            q: text().trim().to_string(),
            place,
            server,
            author: author().filter(|a| people.read().iter().any(|(id, _)| id == a)),
            after: day_start(&from(), false),
            before: day_start(&to(), true),
            files: files(),
            cursor: None,
        }
    });
    let query = pages.query.read().clone();
    let asked = !query.q.is_empty() || query.author.is_some() || query.after.is_some() || query.before.is_some() || query.files;
    let items = pages.items.read().clone();
    let in_server = place.is_some_and(|(_, s)| s.is_some());

    rsx! {
        div { class: "drawer-search",
            input { r#type: "search", value: "{text}", placeholder: ts!("Mesajlarda ara", "Search messages"), aria_label: ts!("Mesajlarda ara", "Search messages"),
                onmounted: move |e| async move { let _ = e.set_focus(true).await; },
                oninput: move |e| text.set(e.value()) }
            div { class: "row",
                if place.is_some() {
                    select { aria_label: ts!("Nerede", "Where"), onchange: move |e| scope.set(match e.value().as_str() { "server" => Scope::Server, "all" => Scope::Everywhere, _ => Scope::Here }),
                        option { value: "here", selected: effective() == Scope::Here, if in_server { {ts!("Bu kanalda", "In this channel")} } else { {ts!("Bu sohbette", "In this chat")} } }
                        if in_server { option { value: "server", selected: effective() == Scope::Server, {t!("Bu {0}", "In this {0}", w.loc)} } }
                        option { value: "all", selected: effective() == Scope::Everywhere, {ts!("Her yerde", "Everywhere")} }
                    }
                }
                button { class: "link-button", aria_expanded: filters(), onclick: move |_| filters.toggle(), if filters() { {ts!("Süzgeçleri gizle", "Hide filters")} } else { {ts!("Süzgeçler", "Filters")} } }
            }
            if filters() {
                div { class: "search-filters",
                    label { {ts!("Kimden", "From")}
                        select { onchange: move |e| author.set(e.value().parse().ok()),
                            option { value: "", selected: query.author.is_none(), {ts!("Herkes", "Everyone")} }
                            for (id, name) in people() { option { key: "{id}", value: "{id}", selected: query.author == Some(id), "{name}" } }
                        }
                    }
                    label { {ts!("Başlangıç", "From date")} input { r#type: "date", value: "{from}", onchange: move |e| from.set(e.value()) } }
                    label { {ts!("Bitiş", "To date")} input { r#type: "date", value: "{to}", onchange: move |e| to.set(e.value()) } }
                    label { class: "toggle", input { r#type: "checkbox", checked: files(), onchange: move |e| files.set(e.checked()) } {ts!("Sadece dosyalı mesajlar", "Only messages with files")} }
                }
            }
        }
        div { class: "drawer-body",
            if !asked {
                p { class: "muted", {ts!("Aranacak kelimeyi yaz ya da süzgeç seç.", "Type something to search or pick a filter.")} }
            } else {
                if items.is_empty() && pages.done() { p { class: "muted", {ts!("Sonuç bulunamadı.", "No results.")} } }
                for m in items { ResultRow { key: "{m.id}", message: m } }
                MoreButton { pages }
            }
        }
    }
}
