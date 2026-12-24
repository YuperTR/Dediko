//! Sunucu ayarlarında denetim kaydı (kim ne yaptı) ve otomatik moderasyon kuralları.

use dioxus::prelude::*;
use shared::{AUDIT_PAGE, AuditAction, AuditEntry, AuditQuery, Automod, t, ts};
use uuid::Uuid;

use crate::{
    api,
    components::{Avatar, ErrorBox, Glyph, Icon, local_time},
};

/// Süzgeçte görünen kısa ad.
fn action_name(a: AuditAction) -> &'static str {
    use AuditAction::*;
    match a {
        ServerUpdated => ts!("Ayarlar", "Settings"),
        CategoryCreated => ts!("Kategori oluşturma", "Category created"),
        CategoryUpdated => ts!("Kategori düzenleme", "Category edited"),
        CategoryDeleted => ts!("Kategori silme", "Category deleted"),
        ChannelCreated => ts!("Kanal oluşturma", "Channel created"),
        ChannelUpdated => ts!("Kanal düzenleme", "Channel edited"),
        ChannelDeleted => ts!("Kanal silme", "Channel deleted"),
        RoleCreated => ts!("Rol oluşturma", "Role created"),
        RoleUpdated => ts!("Rol düzenleme", "Role edited"),
        RoleDeleted => ts!("Rol silme", "Role deleted"),
        RoleGiven => ts!("Rol verme", "Role given"),
        RoleTaken => ts!("Rol alma", "Role removed"),
        MemberKicked => ts!("Atma", "Kick"),
        MemberBanned => ts!("Yasaklama", "Ban"),
        MemberUnbanned => ts!("Yasak kaldırma", "Unban"),
        MemberMuted => ts!("Susturma", "Mute"),
        MemberUnmuted => ts!("Susturma kaldırma", "Unmute"),
        InviteCreated => ts!("Davet oluşturma", "Invite created"),
        InviteDeleted => ts!("Davet silme", "Invite deleted"),
        MessageDeleted => ts!("Mesaj silme", "Message deleted"),
        MessagePinned => ts!("Sabitleme", "Pin"),
        MessageUnpinned => ts!("Sabitleme kaldırma", "Unpin"),
        AutomodUpdated => ts!("Otomatik moderasyon ayarı", "Auto moderation settings"),
        AutomodBlocked => ts!("Engellenen mesaj", "Blocked message"),
    }
}

/// Değişen alanların adları: `name,color` → "ad, renk".
fn fields(extra: &Option<String>) -> String {
    let names: Vec<&str> = extra.as_deref().unwrap_or_default().split(',').filter(|f| !f.is_empty()).map(|f| match f {
        "name" => ts!("ad", "name"),
        "icon" => ts!("ikon", "icon"),
        "public" => ts!("görünürlük", "visibility"),
        "description" => ts!("tanıtım", "description"),
        "topic" => ts!("konu", "topic"),
        "category" => ts!("kategori", "category"),
        "private" => ts!("gizlilik", "privacy"),
        "permissions" => ts!("izinler", "permissions"),
        "color" => ts!("renk", "color"),
        "words" => ts!("yasaklı kelimeler", "blocked words"),
        "links" => ts!("bağlantılar", "links"),
        "spam" => "spam",
        "mentions" => ts!("anma sınırı", "mention limit"),
        other => other,
    }).collect();
    names.join(", ")
}

fn duration(minutes: &str) -> String {
    match minutes.parse::<i64>().unwrap_or(0) {
        m if m < 60 => t!("{m} dk", "{m} min"),
        m if m < 1440 => t!("{0} saat", "{0} h", m / 60),
        m => t!("{0} gün", "{0} d", m / 1440),
    }
}

/// "kanal oluşturdu: #genel" gibi; yapanın adından sonra gelir.
fn describe(e: &AuditEntry) -> String {
    use AuditAction::*;
    let target = e.target.clone().unwrap_or_default();
    let user = e.user.as_ref().map(|u| u.name().to_string()).unwrap_or_else(|| ts!("silinmiş kullanıcı", "deleted user").into());
    match e.action {
        ServerUpdated => t!("ayarları değiştirdi: {0}", "changed settings: {0}", fields(&e.extra)),
        CategoryCreated => t!("kategori oluşturdu: {target}", "created category {target}"),
        CategoryUpdated => t!("kategorinin adını değiştirdi: {0} → {target}", "renamed category {0} → {target}", e.extra.clone().unwrap_or_default()),
        CategoryDeleted => t!("kategori sildi: {target}", "deleted category {target}"),
        ChannelCreated => t!("kanal oluşturdu: {target}", "created channel {target}"),
        ChannelUpdated => t!("kanalı düzenledi: {target} ({0})", "edited channel {target} ({0})", fields(&e.extra)),
        ChannelDeleted => t!("kanal sildi: {target}", "deleted channel {target}"),
        RoleCreated => t!("rol oluşturdu: {target}", "created role {target}"),
        RoleUpdated => t!("rolü düzenledi: {target} ({0})", "edited role {target} ({0})", fields(&e.extra)),
        RoleDeleted => t!("rol sildi: {target}", "deleted role {target}"),
        RoleGiven => t!("rol verdi: {target} · {user}", "gave role {target} to {user}"),
        RoleTaken => t!("rolü geri aldı: {target} · {user}", "removed role {target} from {user}"),
        MemberKicked => t!("attı: {user}", "kicked {user}"),
        MemberBanned => match &e.extra {
            Some(reason) => t!("yasakladı: {user} · sebep: {reason}", "banned {user} · reason: {reason}"),
            None => t!("yasakladı: {user}", "banned {user}"),
        },
        MemberUnbanned => t!("yasağı kaldırdı: {user}", "unbanned {user}"),
        MemberMuted => match &e.extra {
            Some(m) => t!("zaman aşımı verdi: {user} · {0}", "timed out {user} · {0}", duration(m)),
            None => t!("susturdu: {user}", "muted {user}"),
        },
        MemberUnmuted => t!("susturmayı kaldırdı: {user}", "unmuted {user}"),
        InviteCreated => t!("davet oluşturdu: {target}", "created invite {target}"),
        InviteDeleted => t!("daveti sildi: {target}", "deleted invite {target}"),
        MessageDeleted => t!("bir mesajı sildi: {target} · yazan {user}", "deleted a message by {user} in {target}"),
        MessagePinned => t!("mesaj sabitledi: {target} · yazan {user}", "pinned a message by {user} in {target}"),
        MessageUnpinned => t!("sabitlemeyi kaldırdı: {target} · yazan {user}", "unpinned a message by {user} in {target}"),
        AutomodUpdated => t!("otomatik moderasyonu değiştirdi: {0}", "changed auto moderation: {0}", fields(&e.extra)),
        AutomodBlocked => {
            let rule = match e.extra.as_deref().unwrap_or_default() {
                r if r.starts_with("word:") => t!("yasaklı kelime: {0}", "blocked word: {0}", &r[5..]),
                "links" => ts!("bağlantı", "link").into(),
                "mentions" => ts!("çok fazla anma", "too many mentions").into(),
                _ => "spam".into(),
            };
            t!("mesajı engelledi: {user} · {target} · {rule}", "blocked a message by {user} in {target} · {rule}")
        }
    }
}

#[component]
pub fn AuditLog(server_id: Uuid) -> Element {
    let mut items = use_signal(Vec::<AuditEntry>::new);
    let mut more = use_signal(|| false);
    let mut loading = use_signal(|| true);
    let mut error = use_signal(|| None::<String>);
    let mut action = use_signal(|| None::<AuditAction>);
    let mut load = move |before: Option<Uuid>| {
        loading.set(true);
        spawn(async move {
            let q = AuditQuery { before, action: action(), actor: None };
            match api::audit(server_id, &q).await {
                Ok(list) => {
                    more.set(list.len() as i64 == AUDIT_PAGE);
                    if before.is_none() { items.set(list) } else { items.write().extend(list) }
                    error.set(None);
                }
                Err(e) => error.set(Some(e.message)),
            }
            loading.set(false);
        });
    };
    use_effect(move || {
        let _ = action();
        load(None);
    });
    rsx! {
        section { class: "card",
            div { class: "row audit-head",
                h3 { {ts!("Denetim kaydı", "Audit log")} }
                select { aria_label: ts!("İşlem türü", "Action type"),
                    onchange: move |e| action.set(AuditAction::parse(&e.value())),
                    option { value: "", {ts!("Bütün işlemler", "All actions")} }
                    for a in AuditAction::ALL.iter().copied() { option { key: "{a.as_str()}", value: a.as_str(), selected: action() == Some(a), {action_name(a)} } }
                }
                button { title: ts!("Yenile", "Refresh"), onclick: move |_| load(None), {ts!("Yenile", "Refresh")} }
            }
            ErrorBox { message: error() }
            if items.read().is_empty() && !loading() {
                p { class: "muted", {ts!("Henüz kayıt yok. Kanal, rol, üye ve davet işlemleri burada görünür.", "Nothing here yet. Channel, role, member and invite changes show up here.")} }
            }
            ul { class: "audit-list",
                for e in items.read().iter().cloned() {
                    li { key: "{e.id}", class: "audit-row",
                        match &e.actor {
                            Some(a) => rsx! { Avatar { name: a.name().to_string(), url: a.avatar_url.clone(), size: 32 } },
                            None => rsx! { span { class: "audit-bot", Icon { glyph: Glyph::Shield, size: 18 } } },
                        }
                        div { class: "member-text",
                            span { strong { {e.actor.as_ref().map(|a| a.name().to_string()).unwrap_or_else(|| ts!("Otomatik moderasyon", "Auto moderation").into())} } " " {describe(&e)} }
                            small { class: "muted", {local_time(e.created_at, "%d.%m.%Y %H:%M")} }
                        }
                    }
                }
            }
            if loading() { p { class: "muted", {ts!("Yükleniyor...", "Loading...")} } }
            else if more() { button { onclick: move |_| load(items.peek().last().map(|e| e.id)), {ts!("Daha eski kayıtlar", "Older entries")} } }
        }
    }
}

#[component]
pub fn AutomodSettings(server_id: Uuid) -> Element {
    let current = use_resource(use_reactive!(|server_id| async move { api::automod(server_id).await }));
    match &*current.read() {
        None => rsx! { p { class: "muted", {ts!("Yükleniyor...", "Loading...")} } },
        Some(Err(e)) => rsx! { ErrorBox { message: Some(e.message.clone()) } },
        Some(Ok(rules)) => rsx! { AutomodForm { server_id, rules: rules.clone() } },
    }
}

#[component]
fn AutomodForm(server_id: Uuid, rules: Automod) -> Element {
    let mut words = use_signal(|| rules.words.join("\n"));
    let mut links = use_signal(|| rules.block_links);
    let mut spam = use_signal(|| rules.spam);
    let mut limit = use_signal(|| rules.max_mentions);
    let mut error = use_signal(|| None::<String>);
    let mut saved = use_signal(|| false);
    let save = move |e: FormEvent| {
        e.prevent_default();
        let rules = Automod {
            words: words().lines().map(str::to_string).collect(),
            block_links: links(),
            spam: spam(),
            max_mentions: limit(),
        };
        spawn(async move {
            match api::set_automod(server_id, &rules).await {
                Ok(r) => {
                    words.set(r.words.join("\n"));
                    error.set(None);
                    saved.set(true);
                }
                Err(e) => error.set(Some(e.message)),
            }
        });
    };
    let mut changed = move || saved.set(false);
    rsx! {
        form { class: "card stack automod", onsubmit: save,
            h3 { {ts!("Otomatik moderasyon", "Auto moderation")} }
            p { class: "muted", {ts!("Kurala takılan mesaj gönderilmez, yazan kişi nedenini görür ve olay denetim kaydına geçer. \"Mesajları yönet\" izni olanlara uygulanmaz.", "Messages that break a rule aren't sent; the writer sees why and it goes into the audit log. People who can manage messages are exempt.")} }
            label { {ts!("Yasaklı kelimeler (her satıra bir tane)", "Blocked words (one per line)")}
                textarea { rows: 5, value: "{words}", placeholder: ts!("örnek\nkaba söz\naptal*", "example\nrude phrase\nidiot*"),
                    oninput: move |e| { words.set(e.value()); changed() } }
                small { class: "muted", {ts!("Tam kelime olarak eşleşir; büyük/küçük harf önemsizdir. Sonuna * koyarsan ekleriyle birlikte yakalar (aptal* → aptallar).", "Matches whole words, ignoring case. End with * to catch longer forms too (idiot* → idiots).")} }
            }
            label { class: "toggle",
                input { r#type: "checkbox", checked: links(), onchange: move |e| { links.set(e.checked()); changed() } }
                div { strong { {ts!("Bağlantıları engelle", "Block links")} } small { class: "muted", {ts!("İçinde internet adresi olan mesajlar gönderilmez.", "Messages with web addresses aren't sent.")} } }
            }
            label { class: "toggle",
                input { r#type: "checkbox", checked: spam(), onchange: move |e| { spam.set(e.checked()); changed() } }
                div { strong { {ts!("Spam'i engelle", "Block spam")} } small { class: "muted", {ts!("5 saniyede 5'ten fazla mesaj ya da 30 saniyede aynı mesajı üçüncü kez göndermek engellenir.", "Blocks more than 5 messages in 5 seconds, or the same message a third time within 30 seconds.")} } }
            }
            label { class: "toggle",
                input { r#type: "checkbox", checked: limit().is_some(), onchange: move |e| { limit.set(e.checked().then_some(5)); changed() } }
                div { strong { {ts!("Anma sınırı", "Mention limit")} } small { class: "muted", {ts!("Bir mesajda anılabilecek en fazla kişi ve rol sayısı.", "The most people and roles one message can mention.")} } }
            }
            if let Some(n) = limit() {
                label { class: "inline-number", {ts!("En fazla", "At most")}
                    input { r#type: "number", min: 1, max: 50, value: "{n}", aria_label: ts!("Anma sınırı", "Mention limit"),
                        oninput: move |e| { limit.set(Some(e.value().parse().unwrap_or(n))); changed() } }
                }
            }
            ErrorBox { message: error() }
            div { class: "row",
                button { class: "primary", r#type: "submit", {ts!("Kaydet", "Save")} }
                if saved() { span { class: "ok", {ts!("Kaydedildi", "Saved")} } }
            }
        }
    }
}
