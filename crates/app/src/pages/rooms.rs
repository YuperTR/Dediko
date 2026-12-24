//! Sesli odalar: sesli kanallar ve grup sohbetleri. Kimin hangi odada olduğunu sunucu
//! söyler (`VoiceState`); ses ve görüntü tarayıcılar arasında `room.js` ile akar.
//! Sekmede aynı anda en fazla bir odada olunur; birebir aramadayken odaya girilmez.

use std::collections::{HashMap, HashSet};

use dioxus::{core::spawn_forever, document::Eval, prelude::*};
use serde::Deserialize;
use shared::{CallSignal, Perm, PublicUser, VOICE_ROOM_MAX, VoiceJoin, VoiceMedia, VoiceMember, VoiceRoom, VoiceSignal, t, ts};
use uuid::Uuid;

use crate::{
    api,
    components::{Avatar, Glyph, Icon},
    store::{Store, use_store},
    Route,
};

const ENGINE_JS: &str = include_str!("../../assets/room.js");

/// İçinde olduğum oda.
#[derive(Debug, Clone, PartialEq)]
struct Joined {
    room: Uuid,
    server_id: Option<Uuid>,
    mic: bool,
    camera: bool,
    screen: bool,
    can_share: bool,
    /// Bas-konuş açık mı, tuş şu an basılı mı?
    ptt: bool,
    held: bool,
    /// Sunucu beni odaya aldı.
    confirmed: bool,
    /// Yetkili beni odada susturdu.
    silenced: bool,
    /// Kulaklığım kapalı: kimseyi duymuyorum.
    deaf: bool,
}

/// Odalar: oda id → katılanlar. Boşalan oda silinir.
static ROOMS: GlobalSignal<HashMap<Uuid, VoiceRoom>> = Signal::global(HashMap::new);
static JOINED: GlobalSignal<Option<Joined>> = Signal::global(|| None);
/// Bu sekmenin WebSocket bağlantı numarası (0: bağlı değil).
static CONN: GlobalSignal<u64> = Signal::global(|| 0);
/// Şu an konuşanların bağlantı numaraları.
static SPEAKING: GlobalSignal<HashSet<u64>> = Signal::global(HashSet::new);
static ENGINE: GlobalSignal<Option<Eval>> = Signal::global(|| None);
static ERROR: GlobalSignal<Option<String>> = Signal::global(|| None);
/// Liste istenirken canlı haberi gelen odalar: gelen liste bunları eskisiyle ezmesin.
static FRESH: GlobalSignal<HashSet<Uuid>> = Signal::global(HashSet::new);

#[derive(Debug, Deserialize)]
struct Report {
    t: String,
    #[serde(default)]
    to: u64,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    data: String,
    #[serde(default)]
    conns: Vec<u64>,
    #[serde(default)]
    mic: bool,
    #[serde(default)]
    camera: bool,
    #[serde(default)]
    screen: bool,
    #[serde(default)]
    ptt: bool,
    #[serde(default)]
    deaf: bool,
    #[serde(default)]
    on: bool,
    #[serde(default)]
    can_share: bool,
}

fn tell(command: serde_json::Value) {
    if let Some(engine) = *ENGINE.peek() {
        let _ = engine.send(command);
    }
}

/// Seçilen mikrofon ya da kamera değişti.
pub fn use_device(kind: &str, id: &str) {
    tell(serde_json::json!({ "t": "device", "kind": kind, "id": id }));
}

fn close_engine() {
    tell(serde_json::json!({ "t": "close" }));
    *ENGINE.write() = None;
    SPEAKING.write().clear();
}

pub fn joined_room() -> Option<Uuid> {
    JOINED.peek().as_ref().map(|j| j.room)
}

/// Odadakiler; boşsa boş liste.
fn members(room: Uuid) -> Vec<VoiceMember> {
    ROOMS.read().get(&room).map(|r| r.members.clone()).unwrap_or_default()
}

fn media(j: &Joined) -> VoiceMedia {
    VoiceMedia { conn: *CONN.peek(), mic: j.mic, camera: j.camera, screen: j.screen, deafened: j.deaf }
}

/// Odaya girer (başka odadaysam oradan çıkarım).
pub fn join(room: Uuid, server_id: Option<Uuid>, video: bool) {
    if super::call::in_call() {
        *ERROR.write() = Some(ts!("Önce birebir aramayı bitir.", "End your call first.").into());
        return;
    }
    if joined_room() == Some(room) {
        return;
    }
    leave();
    *ERROR.write() = None;
    *JOINED.write() = Some(Joined { room, server_id, mic: true, camera: video, screen: false, can_share: false, ptt: false, held: false, confirmed: false, silenced: false, deaf: false });
    run_engine(room, video);
}

/// Odadan çıkar.
pub fn leave() {
    let Some(j) = JOINED.peek().clone() else { return };
    close_engine();
    *JOINED.write() = None;
    let req = media(&j);
    let conn = req.conn;
    spawn_forever(async move {
        let _ = api::voice_leave(&req).await;
    });
    // Kendi yerimi hemen kaldır; sunucunun haberi de gelecek.
    if let Some(r) = ROOMS.write().get_mut(&j.room) {
        r.members.retain(|m| m.conn != conn);
    }
}

/// Çıkış yapılınca.
pub fn reset() {
    leave();
    ROOMS.write().clear();
    *CONN.write() = 0;
}

fn run_engine(room: Uuid, video: bool) {
    let mut engine = document::eval(ENGINE_JS);
    let _ = engine.send(serde_json::json!({ "me": *CONN.peek(), "video": video }));
    *ENGINE.write() = Some(engine);
    spawn_forever(async move {
        // Bağlantı bilgileri sırayla gönderilir; adresler tekliften önce gitmesin.
        while let Ok(r) = engine.recv::<Report>().await {
            if joined_room() != Some(room) {
                break;
            }
            match r.t.as_str() {
                "ready" => {
                    let Some(j) = JOINED.peek().clone() else { break };
                    let req = VoiceJoin { conn: *CONN.peek(), mic: j.mic, camera: j.camera };
                    match api::voice_join(room, &req).await {
                        Ok(state) => {
                            if let Some(j) = JOINED.write().as_mut() {
                                j.confirmed = true;
                            }
                            on_state(state);
                        }
                        Err(e) => {
                            *ERROR.write() = Some(e.to_string());
                            close_engine();
                            *JOINED.write() = None;
                            break;
                        }
                    }
                }
                "media" => {
                    let changed = {
                        let mut joined = JOINED.write();
                        let Some(j) = joined.as_mut() else { break };
                        let changed = (j.mic, j.camera, j.screen, j.deaf) != (r.mic, r.camera, r.screen, r.deaf);
                        (j.mic, j.camera, j.screen, j.ptt, j.can_share, j.deaf) = (r.mic, r.camera, r.screen, r.ptt, r.can_share, r.deaf);
                        changed.then(|| media(j))
                    };
                    if let Some(req) = changed {
                        let _ = api::voice_media(&req).await;
                    }
                }
                "held" => {
                    if let Some(j) = JOINED.write().as_mut() {
                        j.held = r.on;
                    }
                }
                "speaking" => *SPEAKING.write() = r.conns.into_iter().collect(),
                "signal" => {
                    let signal = match r.kind.as_str() {
                        "offer" => CallSignal::Offer { sdp: r.data },
                        "answer" => CallSignal::Answer { sdp: r.data },
                        _ => CallSignal::Ice { candidate: r.data },
                    };
                    let _ = api::voice_signal(&VoiceSignal { conn: *CONN.peek(), to: r.to, signal }).await;
                }
                _ => {}
            }
        }
    });
}

/// Motora odadaki diğer kişileri söyler.
fn tell_peers(room: &VoiceRoom) {
    let me = *CONN.peek();
    let list: Vec<_> = room.members.iter().filter(|m| m.conn != me).map(|m| serde_json::json!({ "conn": m.conn, "user": m.user_id })).collect();
    tell(serde_json::json!({ "t": "peers", "list": list }));
}

/// Oda artık yok ya da oraya erişimim kalmadı (sunucudan atıldım, kanal silindi...).
pub fn room_gone(pick: impl Fn(Uuid, Option<Uuid>) -> bool) {
    if let Some(j) = JOINED.peek().clone() {
        if pick(j.room, j.server_id) {
            leave();
        }
    }
    if ROOMS.peek().iter().any(|(id, r)| pick(*id, r.server_id)) {
        ROOMS.write().retain(|id, r| !pick(*id, r.server_id));
    }
}

/// Kişinin sesi bu bilgisayarda (0-100).
fn volume_of(user: Uuid) -> u32 {
    crate::layouts::local_get(&format!("dediko-vol-{user}")).and_then(|v| v.parse::<f64>().ok()).map_or(100, |v| (v * 100.0).round() as u32)
}

/// Odadakilere yetkili işlemi yapabilir miyim? Sunucuda "Üyeleri sustur" izni, grupta grubu yönetmek.
fn can_moderate(store: Store, room: Uuid, server_id: Option<Uuid>) -> bool {
    match server_id {
        Some(s) => store.rights(s).can(Perm::MuteMembers),
        None => {
            let me = store.session.peek().me().map(|m| m.id);
            store.conversations.read().iter().any(|c| c.id == room && Some(c.owner_id) == me)
        }
    }
}

fn moderate(room: Uuid, conn: u64, action: &'static str) {
    spawn_forever(async move {
        let res = match action {
            "kick" => api::voice_disconnect(room, conn).await,
            on => api::voice_silence(room, conn, on == "silence").await,
        };
        *ERROR.write() = res.err().map(|e| e.to_string());
    });
}

/// WebSocket bağlandı (ya da koptuktan sonra yeniden bağlandı).
pub fn on_ready(conn: u64) {
    let old = *CONN.peek();
    *CONN.write() = conn;
    FRESH.write().clear();
    spawn_forever(async move {
        if let Ok(list) = api::voice_rooms().await {
            let fresh = std::mem::take(&mut *FRESH.write());
            let mut rooms = ROOMS.write();
            rooms.retain(|id, _| fresh.contains(id));
            for r in list.into_iter().filter(|r| !fresh.contains(&r.room)) {
                rooms.insert(r.room, r);
            }
        }
    });
    // Bağlantı koptuğunda sunucu beni odadan çıkardı: yeni numarayla geri gir.
    if old != 0 && old != conn {
        if let Some(j) = JOINED.peek().clone() {
            close_engine();
            *JOINED.write() = None;
            join(j.room, j.server_id, j.camera);
        }
    }
}

pub fn on_state(room: VoiceRoom) {
    let me = *CONN.peek();
    FRESH.write().insert(room.room);
    if joined_room() == Some(room.room) {
        if let Some(mine) = room.members.iter().find(|m| m.conn == me) {
            let silenced = mine.silenced;
            let was = JOINED.peek().as_ref().is_some_and(|j| j.silenced);
            if was != silenced {
                if let Some(j) = JOINED.write().as_mut() {
                    j.silenced = silenced;
                }
            }
            if silenced != was {
                tell(serde_json::json!({ "t": "silence", "on": silenced }));
            }
            tell_peers(&room);
        } else if JOINED.peek().as_ref().is_some_and(|j| j.confirmed) {
            // Başka sekmemden girdim ya da odadan çıkarıldım.
            close_engine();
            *JOINED.write() = None;
        }
    }
    let mut rooms = ROOMS.write();
    if room.members.is_empty() {
        rooms.remove(&room.room);
    } else {
        rooms.insert(room.room, room);
    }
}

pub fn on_signal(room: Uuid, from: u64, signal: CallSignal) {
    if joined_room() != Some(room) {
        return;
    }
    let (t, data) = match signal {
        CallSignal::Offer { sdp } => ("offer", sdp),
        CallSignal::Answer { sdp } => ("answer", sdp),
        CallSignal::Ice { candidate } => ("ice", candidate),
        _ => return,
    };
    tell(serde_json::json!({ "t": t, "from": from, "data": data }));
}

/// Odadaki birinin bilgisi: sunucu üyelerinden ya da grubun kişilerinden.
fn person(store: Store, server_id: Option<Uuid>, room: Uuid, user: Uuid) -> Option<PublicUser> {
    if let Some(me) = store.session.peek().me().filter(|m| m.id == user) {
        return Some(PublicUser {
            id: me.id,
            username: me.username.clone(),
            display_name: me.display_name.clone(),
            avatar_url: me.avatar_url.clone(),
            about: String::new(),
            presence: shared::Presence::Online,
            custom_status: None,
        });
    }
    match server_id {
        Some(s) => store.members.read().get(&s)?.iter().find(|m| m.user.id == user).map(|m| m.user.clone()),
        None => store.conversations.read().iter().find(|c| c.id == room)?.members.iter().find(|m| m.id == user).cloned(),
    }
}

fn room_title(store: Store, room: Uuid, server_id: Option<Uuid>) -> String {
    match server_id {
        Some(s) => store.details.read().get(&s).and_then(|d| d.channels.iter().find(|c| c.id == room).map(|c| c.name.clone())).unwrap_or_default(),
        None => store.conversations.read().iter().find(|c| c.id == room).map(|c| c.title()).unwrap_or_default(),
    }
}

fn room_route(room: Uuid, server_id: Option<Uuid>) -> Route {
    match server_id {
        Some(id) => Route::ChannelPage { id, channel: room },
        None => Route::DmPage { id: room },
    }
}

/// Kenar çubuğunda sesli kanalın altındaki kişiler.
#[component]
pub fn VoiceMembers(room: Uuid, server_id: Option<Uuid>) -> Element {
    let store = use_store();
    let list = members(room);
    if list.is_empty() {
        return rsx! {};
    }
    let speaking = SPEAKING.read().clone();
    rsx! {
        ul { class: "voice-members", aria_label: ts!("Odadakiler", "In the room"),
            for m in list {
                if let Some(p) = person(store, server_id, room, m.user_id) {
                    li { key: "{m.conn}", class: if speaking.contains(&m.conn) { "voice-member speaking" } else { "voice-member" },
                        Avatar { name: p.name().to_string(), url: p.avatar_url.clone(), size: 22 }
                        span { class: "ellipsis", {p.name().to_string()} }
                        if m.screen { span { class: "live-badge", title: ts!("Ekran paylaşıyor", "Sharing screen"), {ts!("CANLI", "LIVE")} } }
                        if m.camera { span { class: "muted", title: ts!("Kamera açık", "Camera on"), Icon { glyph: Glyph::Camera, size: 14 } } }
                        if m.silenced { span { class: "silenced", title: ts!("Yetkili susturdu", "Muted by a moderator"), Icon { glyph: Glyph::MicOff, size: 14 } } }
                        else if !m.mic { span { class: "muted", title: ts!("Mikrofon kapalı", "Muted"), Icon { glyph: Glyph::MicOff, size: 14 } } }
                        if m.deafened { span { class: "muted", title: ts!("Kulaklığı kapalı", "Deafened"), Icon { glyph: Glyph::HeadphonesOff, size: 14 } } }
                    }
                }
            }
        }
    }
}

/// Odanın sayfası: kim var, katıl düğmesi; içerideysem kişilerin kutuları.
#[component]
pub fn VoiceStage(room: Uuid, server_id: Option<Uuid>, #[props(default)] compact: bool) -> Element {
    let store = use_store();
    let list = members(room);
    let here = JOINED.read().as_ref().is_some_and(|j| j.room == room);
    let speaking = SPEAKING.read().clone();
    let me = *CONN.read();
    let my_id = store.session.read().me().map(|m| m.id);
    let full = !here && list.iter().filter(|m| my_id != Some(m.user_id)).count() >= VOICE_ROOM_MAX;
    let can_mod = can_moderate(store, room, server_id);
    // Kutular yeniden çizilince görüntüler bağlansın.
    use_effect(move || {
        let _ = ROOMS.read();
        tell(serde_json::json!({ "t": "attach" }));
    });
    if compact && list.is_empty() && !here {
        return rsx! {};
    }
    rsx! {
        section { class: if compact { "voice-stage compact" } else { "voice-stage" }, aria_label: ts!("Sesli oda", "Voice room"),
            if !list.is_empty() {
                div { class: "voice-tiles",
                    for m in list.clone() {
                        if let Some(p) = person(store, server_id, room, m.user_id) {
                            VoiceTile { key: "{m.conn}", member: m.clone(), user: p, speaking: speaking.contains(&m.conn), mine: m.conn == me, live: here, room, can_mod }
                        }
                    }
                }
            } else {
                p { class: "muted voice-empty", {ts!("Odada kimse yok.", "Nobody's in the room.")} }
            }
            if !here {
                div { class: "voice-join",
                    if full { p { class: "muted", {t!("Oda dolu: en fazla {VOICE_ROOM_MAX} kişi.", "The room is full: at most {VOICE_ROOM_MAX} people.")} } }
                    button { class: "primary voice-join-button", disabled: full, onclick: move |_| join(room, server_id, false),
                        Icon { glyph: Glyph::Phone } {ts!("Odaya katıl", "Join room")} }
                    button { class: "secondary", disabled: full, onclick: move |_| join(room, server_id, true),
                        Icon { glyph: Glyph::Camera } {ts!("Kamerayla katıl", "Join with camera")} }
                }
            }
            if let Some(e) = ERROR.read().clone() { p { class: "err", role: "alert", "{e}" } }
        }
    }
}

#[component]
fn VoiceTile(member: VoiceMember, user: PublicUser, speaking: bool, mine: bool, live: bool, room: Uuid, can_mod: bool) -> Element {
    let mut vol = use_signal(|| volume_of(user.id));
    let uid = user.id;
    let name = user.name().to_string();
    let mut class = String::from("voice-tile");
    if speaking {
        class.push_str(" speaking");
    }
    if member.screen {
        class.push_str(" sharing");
    }
    let conn = member.conn;
    rsx! {
        div { class, "data-conn": "{conn}",
            if live && member.screen {
                video { id: "room-s-{conn}", class: "voice-screen", autoplay: true, muted: true, "playsinline": true }
            }
            if live && member.camera {
                video { id: "room-v-{conn}", class: if mine { "voice-video mirror" } else { "voice-video" }, autoplay: true, muted: true, "playsinline": true }
            } else if !member.screen || !live {
                div { class: "voice-avatar", Avatar { name: name.clone(), url: user.avatar_url.clone(), size: 64 } }
            }
            div { class: "voice-label",
                if member.silenced { span { class: "silenced", title: ts!("Yetkili susturdu", "Muted by a moderator"), Icon { glyph: Glyph::MicOff, size: 14 } } }
                else if !member.mic { Icon { glyph: Glyph::MicOff, size: 14 } }
                if member.deafened { span { class: "deafened", title: ts!("Kulaklığı kapalı", "Deafened"), Icon { glyph: Glyph::HeadphonesOff, size: 14 } } }
                span { class: "ellipsis", if mine { {t!("{name} (sen)", "{name} (you)")} } else { "{name}" } }
            }
            if live && !mine {
                div { class: "voice-tile-tools",
                    label { class: "voice-volume", title: t!("{name} kişisinin sesi: %{0}", "{name}'s volume: {0}%", vol()),
                        Icon { glyph: Glyph::Speaker, size: 14 }
                        input { r#type: "range", min: "0", max: "100", step: "5", value: "{vol}", aria_label: t!("{name} kişisinin sesi", "{name}'s volume"),
                            oninput: move |e| {
                                let v: u32 = e.value().parse().unwrap_or(100);
                                vol.set(v);
                                tell(serde_json::json!({ "t": "volume", "user": uid, "value": v as f64 / 100.0 }));
                            } }
                    }
                    if can_mod {
                        button { class: "icon-button", title: if member.silenced { ts!("Susturmayı kaldır", "Unmute") } else { ts!("Odada sustur", "Mute in room") },
                            onclick: move |_| moderate(room, conn, if member.silenced { "unsilence" } else { "silence" }),
                            Icon { glyph: if member.silenced { Glyph::Mic } else { Glyph::MicOff }, size: 16 } }
                        button { class: "icon-button danger", title: ts!("Odadan çıkar", "Remove from room"), onclick: move |_| moderate(room, conn, "kick"),
                            Icon { glyph: Glyph::PhoneDown, size: 16 } }
                    }
                }
            }
        }
    }
}

/// İçinde olduğum odanın denetimleri. Her sayfada, düzenlerin dışında durur.
#[component]
pub fn VoiceBar() -> Element {
    let store = use_store();
    let Some(j) = JOINED.read().clone() else { return rsx! {} };
    let title = room_title(store, j.room, j.server_id);
    let count = members(j.room).len();
    let talking = SPEAKING.read().contains(&*CONN.read());
    let room = j.room;
    let server = j.server_id;
    rsx! {
        div { class: "voice-bar", role: "region", aria_label: ts!("Sesli oda", "Voice room"),
            Link { class: "voice-bar-title", to: room_route(room, server), title: ts!("Odaya git", "Go to room"),
                span { class: if talking { "voice-dot speaking" } else { "voice-dot" } }
                span { class: "member-text",
                    strong { class: "ellipsis", {ts!("Sesli odadasın", "In voice")} }
                    small { class: "muted ellipsis", "{title} · {count}" }
                }
            }
            div { class: "voice-controls",
                button { class: if j.mic { "icon-button" } else { "icon-button off" }, aria_pressed: !j.mic, disabled: j.silenced,
                    title: if j.silenced { ts!("Yetkili seni odada susturdu", "A moderator muted you in this room") } else if j.mic { ts!("Mikrofonu kapat", "Mute") } else { ts!("Mikrofonu aç", "Unmute") },
                    onclick: move |_| tell(serde_json::json!({ "t": "mic", "on": !j.mic })),
                    Icon { glyph: if j.mic { Glyph::Mic } else { Glyph::MicOff } } }
                button { class: if j.camera { "icon-button on" } else { "icon-button" }, aria_pressed: j.camera,
                    title: if j.camera { ts!("Kamerayı kapat", "Turn camera off") } else { ts!("Kamerayı aç", "Turn camera on") },
                    onclick: move |_| tell(serde_json::json!({ "t": "camera", "on": !j.camera })),
                    Icon { glyph: if j.camera { Glyph::Camera } else { Glyph::CameraOff } } }
                if j.can_share {
                    button { class: if j.screen { "icon-button on" } else { "icon-button" }, aria_pressed: j.screen,
                        title: if j.screen { ts!("Paylaşımı durdur", "Stop sharing") } else { ts!("Ekranı paylaş", "Share screen") },
                        onclick: move |_| tell(serde_json::json!({ "t": "screen", "on": !j.screen })),
                        Icon { glyph: Glyph::Screen } }
                }
                button { class: if j.deaf { "icon-button off" } else { "icon-button" }, aria_pressed: j.deaf,
                    title: if j.deaf { ts!("Kulaklığı aç", "Undeafen") } else { ts!("Kulaklığı kapat", "Deafen") },
                    onclick: move |_| tell(serde_json::json!({ "t": "deafen", "on": !j.deaf })),
                    Icon { glyph: if j.deaf { Glyph::HeadphonesOff } else { Glyph::Headphones } } }
                button { class: if j.ptt { "icon-button ptt on" } else { "icon-button ptt" }, aria_pressed: j.ptt,
                    title: if j.ptt { ts!("Bas-konuş açık: konuşmak için V tuşunu basılı tut", "Push to talk is on: hold V to talk") } else { ts!("Bas-konuşu aç (V)", "Turn on push to talk (V)") },
                    onclick: move |_| tell(serde_json::json!({ "t": "ptt", "on": !j.ptt })),
                    span { class: "ptt-key", if j.ptt && j.held { {ts!("Konuşuyor", "Talking")} } else { "V" } } }
                button { class: "icon-button hang", title: ts!("Odadan çık", "Leave room"), onclick: move |_| leave(),
                    Icon { glyph: Glyph::PhoneDown } }
            }
        }
    }
}

/// Grup sohbetinin başlığındaki oda düğmesi.
#[component]
pub fn GroupVoiceButton(conversation: Uuid) -> Element {
    let count = members(conversation).len();
    let here = JOINED.read().as_ref().is_some_and(|j| j.room == conversation);
    let title = if here {
        ts!("Odadan çık", "Leave room").to_string()
    } else if count > 0 {
        t!("Sesli odaya katıl ({count} kişi)", "Join the voice room ({count} in)")
    } else {
        ts!("Sesli oda başlat", "Start a voice room").to_string()
    };
    rsx! {
        button { class: if here { "icon-button on group-voice" } else { "icon-button group-voice" }, title: "{title}", aria_pressed: here,
            onclick: move |_| if here { leave() } else { join(conversation, None, false) },
            Icon { glyph: Glyph::Phone }
            if count > 0 { span { class: "voice-count", "{count}" } }
        }
    }
}
