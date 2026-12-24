//! Birebir sesli ve görüntülü arama. Sıra şöyle:
//! arayan `Invite` → aranan `Accept` → arayan `Offer` → aranan `Answer`;
//! bu sırada iki taraf da bağlanılabilecek adreslerini (`Ice`) gönderir.

use dioxus::{core::spawn_forever, document::Eval, prelude::*};
use serde::Deserialize;
use shared::{CallMessage, CallSignal, PublicUser, RelationKind, Status, clock, t, ts};
use uuid::Uuid;

use crate::{
    api,
    components::{Avatar, Glyph, Icon},
    pages::devices::DeviceSettings,
    layouts::{Ui, use_ui},
    session::use_session,
    store::{Store, new_id, show_notification, use_store},
};

const ENGINE_JS: &str = include_str!("../../assets/call.js");
/// Yanıtlanmayan arama bu kadar çalar.
const RING_MS: u32 = 40_000;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    /// Beni arıyorlar.
    Ringing,
    /// Arıyorum.
    Calling,
    /// Kabul edildi, bağlantı kuruluyor.
    Connecting,
    /// Konuşuluyor; başladığı an (ms).
    Active(i64),
    /// Bitti; nedeni kısa süre ekranda kalır.
    Over(&'static str),
}

#[derive(Debug, Clone, PartialEq)]
struct Call {
    id: Uuid,
    conversation: Uuid,
    peer: PublicUser,
    outgoing: bool,
    video: bool,
    phase: Phase,
    /// Mikrofonum, kameram ve ekranım.
    mic: bool,
    camera: bool,
    screen: bool,
    /// Bu tarayıcı ekran paylaşabiliyor mu? Telefonlar paylaşamaz.
    can_share: bool,
    /// Karşı tarafınkiler.
    their_mic: bool,
    their_camera: bool,
    /// Kulaklığım ve karşının kulaklığı kapalı mı?
    deaf: bool,
    their_deaf: bool,
    their_screen: bool,
    minimized: bool,
}

/// Sekmede aynı anda en fazla bir arama olur.
static CALL: GlobalSignal<Option<Call>> = Signal::global(|| None);
static ENGINE: GlobalSignal<Option<Eval>> = Signal::global(|| None);
/// Bu sekmenin kimliği.
static CLIENT: GlobalSignal<Uuid> = Signal::global(new_id);

/// Motordan gelen bildirim.
#[derive(Debug, Deserialize)]
struct Report {
    t: String,
    #[serde(default)]
    data: Option<String>,
    #[serde(default)]
    mic: bool,
    #[serde(default)]
    camera: bool,
    #[serde(default)]
    screen: bool,
    #[serde(default)]
    can_share: bool,
    #[serde(default)]
    deaf: bool,
}

fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn message(call_id: Uuid, signal: CallSignal) -> CallMessage {
    CallMessage { call_id, client: *CLIENT.peek(), signal }
}

fn post(conversation: Uuid, call_id: Uuid, signal: CallSignal) {
    spawn_forever(async move {
        let _ = api::call_signal(conversation, &message(call_id, signal)).await;
    });
}

/// Çalan ya da süren arama; bitmiş olan sayılmaz.
fn current() -> Option<Call> {
    CALL.peek().clone().filter(|c| !matches!(c.phase, Phase::Over(_)))
}

fn is_current(id: Uuid) -> bool {
    current().is_some_and(|c| c.id == id)
}

fn update(id: Uuid, f: impl FnOnce(&mut Call)) {
    if is_current(id) {
        if let Some(call) = CALL.write().as_mut() {
            f(call);
        }
    }
}

fn tell_engine(command: serde_json::Value) {
    if let Some(engine) = *ENGINE.peek() {
        let _ = engine.send(command);
    }
}

/// Seçilen mikrofon ya da kamera değişti: süren aramada hemen kullanılır.
pub fn use_device(kind: &str, id: &str) {
    tell_engine(serde_json::json!({ "t": "device", "kind": kind, "id": id }));
    super::rooms::use_device(kind, id);
}

/// Birebir arama sürüyor ya da çalıyor mu?
pub fn in_call() -> bool {
    current().is_some()
}

fn close_engine() {
    tell_engine(serde_json::json!({ "t": "close" }));
    *ENGINE.write() = None;
}

/// Çıkış yapılınca: sessizce kapatır.
pub fn reset() {
    if let Some(call) = current() {
        post(call.conversation, call.id, if call.phase == Phase::Ringing { CallSignal::Decline } else { CallSignal::End });
    }
    close_engine();
    if CALL.peek().is_some() {
        *CALL.write() = None;
    }
}

/// Aramayı bitirir ve nedenini birkaç saniye gösterir.
fn finish(id: Uuid, reason: &'static str) {
    if !is_current(id) {
        return;
    }
    close_engine();
    if let Some(call) = CALL.write().as_mut() {
        call.phase = Phase::Over(reason);
    }
    spawn_forever(async move {
        pause(4000).await;
        dismiss(id);
    });
}

fn dismiss(id: Uuid) {
    if CALL.peek().as_ref().is_some_and(|c| c.id == id && matches!(c.phase, Phase::Over(_))) {
        *CALL.write() = None;
    }
}

async fn pause(_ms: u32) {
    #[cfg(target_arch = "wasm32")]
    gloo_timers::future::TimeoutFuture::new(_ms).await;
}

fn new_call(id: Uuid, conversation: Uuid, peer: PublicUser, outgoing: bool, video: bool) -> Call {
    let phase = if outgoing { Phase::Calling } else { Phase::Ringing };
    Call {
        id,
        conversation,
        peer,
        outgoing,
        video,
        phase,
        mic: true,
        camera: false,
        screen: false,
        can_share: false,
        their_mic: true,
        their_camera: false,
        deaf: false,
        their_deaf: false,
        their_screen: false,
        minimized: false,
    }
}

/// Arama başlatır.
fn start(conversation: Uuid, peer: PublicUser, video: bool) {
    if current().is_some() {
        return;
    }
    // Sesli odadaysam önce oradan çıkarım.
    super::rooms::leave();
    let call = new_call(new_id(), conversation, peer, true, video);
    let id = call.id;
    *CALL.write() = Some(call);
    run_engine(id, conversation, video, CallSignal::Invite { video });
    spawn_forever(async move {
        pause(RING_MS).await;
        if current().is_some_and(|c| c.id == id && c.phase == Phase::Calling) {
            post(conversation, id, CallSignal::End);
            finish(id, ts!("Yanıt yok", "No answer"));
        }
    });
}

fn accept(call: &Call, video: bool) {
    update(call.id, |c| {
        c.phase = Phase::Connecting;
        c.video = video;
    });
    super::rooms::leave();
    run_engine(call.id, call.conversation, video, CallSignal::Accept);
}

fn hang_up(call: &Call) {
    let signal = if call.phase == Phase::Ringing { CallSignal::Decline } else { CallSignal::End };
    post(call.conversation, call.id, signal);
    finish(call.id, ts!("Arama bitti", "Call ended"));
    dismiss(call.id);
}

/// Motoru çalıştırır; kamera ve mikrofon açılınca `first` sinyalini gönderir.
fn run_engine(id: Uuid, conversation: Uuid, video: bool, first: CallSignal) {
    let end_body = serde_json::to_string(&message(id, CallSignal::End)).unwrap_or_default();
    let mut engine = document::eval(ENGINE_JS);
    let _ = engine.send(serde_json::json!({ "video": video, "end_url": api::call_url(conversation), "end_body": end_body }));
    *ENGINE.write() = Some(engine);
    spawn_forever(async move {
        // Sinyaller sırayla gönderilir; adresler tekliften önce gitmesin.
        while let Ok(report) = engine.recv::<Report>().await {
            if !is_current(id) {
                break;
            }
            let data = report.data.unwrap_or_default();
            let signals = match report.t.as_str() {
                "ready" | "media" => {
                    let media = CallSignal::Media { mic: report.mic, camera: report.camera, screen: report.screen, deafened: report.deaf };
                    update(id, |c| {
                        c.mic = report.mic;
                        c.camera = report.camera;
                        c.screen = report.screen;
                        c.can_share = report.can_share;
                        c.deaf = report.deaf;
                    });
                    if report.t == "ready" { vec![first.clone(), media] } else { vec![media] }
                }
                "offer" => vec![CallSignal::Offer { sdp: data }],
                "answer" => vec![CallSignal::Answer { sdp: data }],
                "ice" => vec![CallSignal::Ice { candidate: data }],
                "connected" => {
                    update(id, |c| {
                        if !matches!(c.phase, Phase::Active(_)) {
                            c.phase = Phase::Active(now());
                        }
                    });
                    // Aranan, kabul edene kadarki `Media` mesajını kaçırmış olabilir.
                    current().map(|c| CallSignal::Media { mic: c.mic, camera: c.camera, screen: c.screen, deafened: c.deaf }).into_iter().collect()
                }
                "failed" => {
                    post(conversation, id, CallSignal::End);
                    finish(id, ts!("Bağlantı kurulamadı", "Connection failed"));
                    break;
                }
                _ => vec![],
            };
            for signal in signals {
                // Arama kurulurken gelen ret (ör. engel) aramayı bitirir.
                let fatal = matches!(signal, CallSignal::Invite { .. } | CallSignal::Accept | CallSignal::Offer { .. } | CallSignal::Answer { .. });
                if api::call_signal(conversation, &message(id, signal)).await.is_err() && fatal {
                    finish(id, ts!("Aranamadı", "Couldn't call"));
                }
            }
        }
    });
}

/// WebSocket'ten gelen sinyal.
pub fn on_signal(store: Store, conversation: Uuid, from: Uuid, msg: CallMessage) {
    let id = msg.call_id;
    let me = store.session.peek().me().map(|m| (m.id, m.status));
    let Some((my_id, status)) = me else { return };
    if from == my_id {
        // Diğer sekmem açtı ya da reddetti: burada çalmasın.
        let answered = matches!(msg.signal, CallSignal::Accept | CallSignal::Decline);
        if answered && msg.client != *CLIENT.peek() && current().is_some_and(|c| c.id == id && c.phase == Phase::Ringing) {
            *CALL.write() = None;
        }
        return;
    }
    if let CallSignal::Invite { video } = msg.signal {
        if let Some(call) = current() {
            // İkimiz de aynı anda aradıysak kimliği küçük olan arama geçerlidir.
            let crossed = call.conversation == conversation && call.phase == Phase::Calling;
            if crossed && call.id < id {
                return;
            }
            if !crossed {
                return post(conversation, id, CallSignal::Busy);
            }
            close_engine();
        }
        let peer = store.conversations.peek().iter().find(|c| c.id == conversation).and_then(|c| c.peer().cloned());
        let Some(peer) = peer else { return };
        let title = t!("{} arıyor", "{} is calling", peer.name());
        *CALL.write() = Some(new_call(id, conversation, peer, false, video));
        if status != Status::Dnd {
            let body = if video { ts!("Görüntülü arama", "Video call") } else { ts!("Sesli arama", "Voice call") };
            show_notification(&title, body, id, &(None, conversation, Uuid::nil(), None));
        }
        // Arayanın bağlantısı koparsa sonsuza dek çalmasın.
        spawn_forever(async move {
            pause(RING_MS + 5000).await;
            if current().is_some_and(|c| c.id == id && c.phase == Phase::Ringing) {
                finish(id, ts!("Cevapsız arama", "Missed call"));
            }
        });
        return;
    }
    let Some(call) = current().filter(|c| c.id == id) else { return };
    let ringing = call.phase == Phase::Ringing;
    match msg.signal {
        CallSignal::Invite { .. } => {}
        CallSignal::Accept if call.phase == Phase::Calling => {
            update(id, |c| c.phase = Phase::Connecting);
            tell_engine(serde_json::json!({ "t": "call" }));
        }
        CallSignal::Accept => {}
        CallSignal::Decline => finish(id, ts!("Arama reddedildi", "Call declined")),
        CallSignal::Busy => finish(id, ts!("Başka bir aramada", "On another call")),
        CallSignal::End => finish(id, if ringing { ts!("Cevapsız arama", "Missed call") } else { ts!("Arama bitti", "Call ended") }),
        CallSignal::Media { mic, camera, screen, deafened } => update(id, |c| {
            c.their_deaf = deafened;
            c.their_mic = mic;
            c.their_camera = camera;
            c.their_screen = screen;
        }),
        _ if ringing => {}
        CallSignal::Offer { sdp } => tell_engine(serde_json::json!({ "t": "offer", "data": sdp })),
        CallSignal::Answer { sdp } => tell_engine(serde_json::json!({ "t": "answer", "data": sdp })),
        CallSignal::Ice { candidate } => tell_engine(serde_json::json!({ "t": "ice", "data": candidate })),
    }
}

/// Birebir sohbetin başlığındaki arama düğmeleri.
#[component]
pub fn CallButtons(conversation: Uuid) -> Element {
    let store = use_store();
    let peer = store.conversations.read().iter().find(|c| c.id == conversation).and_then(|c| c.peer().cloned());
    let Some(peer) = peer.filter(|p| store.relation(p.id) != Some(RelationKind::Blocked)) else { return rsx! {} };
    let busy = CALL.read().as_ref().is_some_and(|c| !matches!(c.phase, Phase::Over(_)));
    rsx! {
        for (video, glyph, title) in [(false, Glyph::Phone, ts!("Sesli ara", "Voice call")), (true, Glyph::Camera, ts!("Görüntülü ara", "Video call"))] {
            button { key: "{video}", class: "icon-button", title, disabled: busy,
                onclick: { let peer = peer.clone(); move |_| start(conversation, peer.clone(), video) },
                Icon { glyph } }
        }
    }
}

const RING_JS: &str = "clearInterval(window.__dedikoRing);
    const ctx = window.__dedikoAudio ??= new AudioContext();
    const beep = () => { if (ctx.state !== 'running') { ctx.resume().catch(() => {}); } for (const [at, hz] of [[0, 660], [.22, 880]]) {
        const o = ctx.createOscillator(), g = ctx.createGain(); o.frequency.value = hz; o.connect(g).connect(ctx.destination);
        const t = ctx.currentTime + at; g.gain.setValueAtTime(.0001, t); g.gain.exponentialRampToValueAtTime(.12, t + .02); g.gain.exponentialRampToValueAtTime(.0001, t + .2); o.start(t); o.stop(t + .21); } };
    beep(); window.__dedikoRing = setInterval(beep, 2000);";

/// Gelen arama penceresi ve süren arama. Her sayfada, düzenlerin dışında durur.
#[component]
pub fn CallOverlay() -> Element {
    let session = use_session();
    let ringing = use_memo(|| CALL.read().as_ref().is_some_and(|c| c.phase == Phase::Ringing));
    use_effect(move || {
        let quiet = session.peek().me().is_none_or(|m| m.status == Status::Dnd);
        document::eval(if ringing() && !quiet { RING_JS } else { "clearInterval(window.__dedikoRing)" });
    });
    let place = match use_ui() {
        Ui::Server => "call-server",
        Ui::Chat => "call-chat",
        Ui::Workspace => "call-workspace",
    };
    let Some(call) = CALL.read().clone() else { return rsx! {} };
    if call.phase == Phase::Ringing {
        return rsx! { Incoming { call } };
    }
    rsx! { CallWindow { key: "{call.id}", call, place } }
}

#[component]
fn Incoming(call: Call) -> Element {
    let name = call.peer.name().to_string();
    rsx! {
        div { class: "call-incoming", role: "alertdialog", aria_label: t!("{name} arıyor", "{name} is calling"),
            Avatar { name: name.clone(), url: call.peer.avatar_url.clone(), size: 56 }
            div { class: "member-text",
                strong { "{name}" }
                small { class: "muted", if call.video { {ts!("Görüntülü arıyor...", "Incoming video call...")} } else { {ts!("Sesli arıyor...", "Incoming voice call...")} } }
            }
            button { class: "call-button hang", title: ts!("Reddet", "Decline"), onclick: { let c = call.clone(); move |_| hang_up(&c) }, Icon { glyph: Glyph::PhoneDown } }
            button { class: "call-button answer", title: ts!("Aç", "Answer"), onclick: { let c = call.clone(); move |_| accept(&c, false) }, Icon { glyph: Glyph::Phone } }
            if call.video {
                button { class: "call-button answer", title: ts!("Kamerayla aç", "Answer with video"), onclick: { let c = call.clone(); move |_| accept(&c, true) }, Icon { glyph: Glyph::Camera } }
            }
        }
    }
}

#[component]
fn CallWindow(call: Call, place: &'static str) -> Element {
    let session = use_session();
    let mut tick = use_signal(now);
    use_future(move || async move {
        loop {
            pause(1000).await;
            #[cfg(not(target_arch = "wasm32"))]
            break;
            #[cfg(target_arch = "wasm32")]
            tick.set(now());
        }
    });
    let name = call.peer.name().to_string();
    let status = match call.phase {
        Phase::Ringing => String::new(),
        Phase::Calling => ts!("Aranıyor...", "Calling...").into(),
        Phase::Connecting => ts!("Bağlanıyor...", "Connecting...").into(),
        Phase::Active(since) => clock((tick() - since).max(0) / 1000),
        Phase::Over(reason) => reason.into(),
    };
    let over = matches!(call.phase, Phase::Over(_));
    let active = matches!(call.phase, Phase::Active(_));
    let me = session.read().me().map(|m| (m.name().to_string(), m.avatar_url.clone())).unwrap_or_default();
    let id = call.id;
    let video_on = call.camera || (active && call.their_camera);
    // İkimiz de paylaşıyorsak karşınınki büyük görünür.
    let their_screen = active && call.their_screen;
    let screen_on = !over && (their_screen || call.screen);
    let mut devices = use_signal(|| false);
    rsx! {
        section { class: "call-window {place}", class: if call.minimized { "minimized" }, class: if video_on { "with-video" }, class: if screen_on { "with-screen" }, aria_label: t!("{name} ile arama", "Call with {name}"),
            header {
                div { class: "member-text", strong { class: "ellipsis", "{name}" } small { class: "muted", role: "status", "{status}" }
                    if call.minimized && their_screen { small { class: "muted", {ts!("Ekranını paylaşıyor", "Sharing their screen")} } }
                }
                if over {
                    button { class: "icon-button", title: ts!("Kapat", "Close"), onclick: move |_| dismiss(id), Icon { glyph: Glyph::Close } }
                } else {
                    button { class: "icon-button", title: if call.minimized { ts!("Büyüt", "Expand") } else { ts!("Küçült", "Minimize") }, onclick: move |_| update(id, |c| c.minimized = !c.minimized),
                        Icon { glyph: if call.minimized { Glyph::Expand } else { Glyph::Minimize } } }
                }
            }
            div { class: "call-stage",
                if screen_on {
                    div { class: "call-tile screen",
                        // Anahtar farklı olsun ki kaynak değişince eleman yeniden kurulsun.
                        for id in [if their_screen { "call-remote-screen" } else { "call-local-screen" }] {
                            video { key: "{id}", id, autoplay: true, muted: true, "playsinline": true, onmounted: move |_| tell_engine(serde_json::json!({ "t": "attach" })) }
                        }
                        span { class: "call-name", Icon { glyph: Glyph::Screen, size: 14 } if their_screen { {t!("{name} ekranını paylaşıyor", "{name} is sharing their screen")} } else { {ts!("Ekranını paylaşıyorsun", "You're sharing your screen")} } }
                        if their_screen {
                            button { class: "icon-button call-full", title: ts!("Tam ekran", "Full screen"),
                                onclick: move |_| { document::eval("document.getElementById('call-remote-screen')?.requestFullscreen?.().catch(() => {})"); }, Icon { glyph: Glyph::Expand } }
                        }
                    }
                }
                div { class: "call-tile",
                    // Karşı tarafın sesi de bu elemandan çalar; kamerası kapalıyken gizli kalır.
                    video { id: "call-remote", autoplay: true, "playsinline": true, class: if !(active && call.their_camera) { "off" }, onmounted: move |_| tell_engine(serde_json::json!({ "t": "attach" })) }
                    if !(active && call.their_camera) { Avatar { name: name.clone(), url: call.peer.avatar_url.clone(), size: 84 } }
                    span { class: "call-name", if call.their_deaf { span { title: ts!("Kulaklığı kapalı", "Deafened"), Icon { glyph: Glyph::HeadphonesOff, size: 14 } } } if !call.their_mic { Icon { glyph: Glyph::MicOff, size: 14 } } "{name}" }
                }
                div { class: "call-tile own",
                    video { id: "call-local", autoplay: true, muted: true, "playsinline": true, class: if !call.camera { "off" }, onmounted: move |_| tell_engine(serde_json::json!({ "t": "attach" })) }
                    if !call.camera { Avatar { name: me.0.clone(), url: me.1.clone(), size: 84 } }
                    span { class: "call-name", if !call.mic { Icon { glyph: Glyph::MicOff, size: 14 } } {ts!("Sen", "You")} }
                }
            }
            if !over && devices() && !call.minimized { DeviceSettings { in_call: true } }
            if !over {
                div { class: "call-controls",
                    button { class: if call.mic { "call-button" } else { "call-button off" }, aria_pressed: !call.mic, title: if call.mic { ts!("Mikrofonu kapat", "Mute microphone") } else { ts!("Mikrofonu aç", "Unmute microphone") },
                        onclick: move |_| tell_engine(serde_json::json!({ "t": "mic", "on": !call.mic })), Icon { glyph: if call.mic { Glyph::Mic } else { Glyph::MicOff } } }
                    button { class: if call.deaf { "call-button off" } else { "call-button" }, aria_pressed: call.deaf, title: if call.deaf { ts!("Kulaklığı aç", "Undeafen") } else { ts!("Kulaklığı kapat", "Deafen") },
                        onclick: move |_| tell_engine(serde_json::json!({ "t": "deafen", "on": !call.deaf })), Icon { glyph: if call.deaf { Glyph::HeadphonesOff } else { Glyph::Headphones } } }
                    button { class: if call.camera { "call-button" } else { "call-button off" }, aria_pressed: call.camera, title: if call.camera { ts!("Kamerayı kapat", "Turn camera off") } else { ts!("Kamerayı aç", "Turn camera on") },
                        onclick: move |_| tell_engine(serde_json::json!({ "t": "camera", "on": !call.camera })), Icon { glyph: if call.camera { Glyph::Camera } else { Glyph::CameraOff } } }
                    if active && call.can_share {
                        button { class: if call.screen { "call-button on" } else { "call-button" }, aria_pressed: call.screen, title: if call.screen { ts!("Paylaşımı durdur", "Stop sharing") } else { ts!("Ekranı paylaş", "Share screen") },
                            onclick: move |_| tell_engine(serde_json::json!({ "t": "screen", "on": !call.screen })), Icon { glyph: Glyph::Screen } }
                    }
                    if !call.minimized {
                        button { class: if devices() { "call-button on" } else { "call-button" }, aria_expanded: devices(), title: ts!("Mikrofon ve kamera seç", "Choose microphone and camera"), onclick: move |_| devices.toggle(), Icon { glyph: Glyph::Gear } }
                    }
                    button { class: "call-button hang", title: if call.outgoing && call.phase == Phase::Calling { ts!("Vazgeç", "Cancel") } else { ts!("Aramayı bitir", "End call") },
                        onclick: { let c = call.clone(); move |_| hang_up(&c) }, Icon { glyph: Glyph::PhoneDown } }
                }
            }
        }
    }
}
