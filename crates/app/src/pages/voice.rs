//! Sesli mesaj: kaydetme, göndermeden dinleme ve oynatma.

use dioxus::{document::Eval, prelude::*};
use serde::Deserialize;
use shared::{Attachment, VOICE_BARS, VOICE_MAX_MS, VoiceNote, clock, t, ts};

use crate::{
    api,
    components::{Glyph, Icon},
    store::new_id,
};

const RECORDER_JS: &str = include_str!("../../assets/voice.js");
const PLAYER_JS: &str = include_str!("../../assets/voice-player.js");

#[derive(Debug, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
enum Report {
    Level { ms: i32, level: f64 },
    Recorded { ms: i32, wave: String, url: String },
    Denied { blocked: bool },
    Sent { attachment: Attachment },
    Failed { message: Option<String> },
}

#[derive(Debug, Clone, PartialEq)]
enum Phase {
    /// Mikrofon izni bekleniyor.
    Opening,
    Recording,
    /// Mikrofon açılamadı.
    Denied,
    /// Bitti, gönderilmeden dinlenebilir.
    Review { note: VoiceNote, url: String },
}

/// Yazma kutusunun yerini alan kayıt çubuğu. Açılınca kayıt başlar; kapanınca
/// (başka sohbete geçmek dahil) mikrofon bırakılır.
#[component]
pub fn VoiceRecorder(on_close: EventHandler<()>, on_sent: EventHandler<Attachment>) -> Element {
    let mut phase = use_signal(|| Phase::Opening);
    let mut elapsed = use_signal(|| 0i32);
    let mut levels = use_signal(Vec::<f64>::new);
    let mut sending = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);

    let engine: Eval = use_hook(|| {
        let engine = document::eval(RECORDER_JS);
        let _ = engine.send(serde_json::json!({
            "url": api::upload_url(), "lang": ts!("tr", "en"), "name": ts!("sesli-mesaj", "voice-message"),
            "max_ms": VOICE_MAX_MS, "bars": VOICE_BARS,
        }));
        engine
    });
    use_future(move || async move {
        let mut engine = engine;
        while let Ok(report) = engine.recv::<Report>().await {
            match report {
                Report::Level { ms, level } => {
                    if *phase.peek() == Phase::Opening {
                        phase.set(Phase::Recording);
                    }
                    elapsed.set(ms);
                    let mut list = levels.write();
                    list.push(level);
                    let extra = list.len().saturating_sub(VOICE_BARS);
                    list.drain(..extra);
                }
                Report::Recorded { ms, wave, url } => phase.set(Phase::Review { note: VoiceNote { ms, wave }, url }),
                Report::Denied { blocked } => {
                    phase.set(Phase::Denied);
                    error.set(Some(
                    if blocked {
                        ts!("Mikrofon izni verilmedi. Adres çubuğundaki site ayarlarından açabilirsin.", "Microphone access was denied. You can allow it in the site settings next to the address bar.")
                    } else {
                        ts!("Mikrofon bulunamadı ya da başka bir program kullanıyor.", "No microphone found, or another program is using it.")
                    }
                    .into(),
                    ));
                }
                Report::Sent { attachment } => on_sent.call(attachment),
                Report::Failed { message } => {
                    sending.set(false);
                    error.set(Some(message.unwrap_or_else(|| ts!("Sesli mesaj gönderilemedi. Tekrar dene.", "Couldn't send the voice message. Try again.").into())));
                }
            }
        }
    });
    use_drop(move || {
        let _ = engine.send("cancel");
    });

    let opened = !matches!(phase(), Phase::Opening | Phase::Denied);
    let time = clock(elapsed() as i64 / 1000);
    let bars = levels();
    rsx! {
        div { class: "voice-bar", role: "group", aria_label: ts!("Sesli mesaj", "Voice message"), tabindex: "-1",
            onmounted: move |e| async move { let _ = e.set_focus(true).await; },
            onkeydown: move |e| if e.key() == Key::Escape { on_close.call(()) },
            button { class: "icon-button", r#type: "button", title: ts!("Kaydı sil", "Discard recording"), onclick: move |_| on_close.call(()), Icon { glyph: Glyph::Trash } }
            match phase() {
                Phase::Review { note, url } => rsx! { VoicePlayer { src: url, note } },
                Phase::Denied => rsx! { small { class: "err", role: "alert", {error().unwrap_or_default()} } },
                now => rsx! {
                    span { class: "voice-dot" }
                    time { if now == Phase::Opening { {ts!("Mikrofon açılıyor...", "Opening microphone...")} } else { "{time}" } }
                    div { class: "voice-live", aria_hidden: true,
                        for (i, l) in bars.iter().enumerate() { span { key: "{i}", style: "height: {(l * 100.0).clamp(8.0, 100.0):.0}%" } }
                    }
                    button { class: "icon-button", r#type: "button", title: ts!("Durdur ve dinle", "Stop and listen"), disabled: !opened, onclick: move |_| { let _ = engine.send("stop"); }, Icon { glyph: Glyph::Stop } }
                },
            }
            if phase() != Phase::Denied { button { class: "primary voice-send", r#type: "button", title: ts!("Sesli mesajı gönder", "Send voice message"), disabled: !opened || sending(),
                onclick: move |_| { sending.set(true); error.set(None); let _ = engine.send("send"); }, Icon { glyph: Glyph::Send } } }
            if let Some(e) = error().filter(|_| phase() != Phase::Denied) { small { class: "err", role: "alert", "{e}" } }
        }
    }
}

/// Dalga biçimli oynatıcı. Aynı anda tek sesli mesaj çalar.
#[component]
pub fn VoicePlayer(src: String, note: VoiceNote) -> Element {
    let id = use_hook(|| format!("ses-{}", new_id()));
    let mut playing = use_signal(|| false);
    // Çalınan yer, 0 ile 1 arası.
    let mut at = use_signal(|| 0f64);
    let mut speed = use_signal(|| 1.0f64);
    let seconds = note.ms as f64 / 1000.0;
    // Kayıttaki süre tarayıcının kaydettiği dosyada yazmaz; bu yüzden ölçülen süre kullanılır.
    let refresh = {
        let id = id.clone();
        move || {
            let js = format!("return document.getElementById('{id}')?.currentTime ?? 0");
            spawn(async move {
                if let Ok(now) = document::eval(&js).join::<f64>().await {
                    at.set((now / seconds).clamp(0.0, 1.0));
                }
            });
        }
    };
    let toggle = {
        let id = id.clone();
        move |_| {
            document::eval(&format!(
                "{PLAYER_JS} const a = document.getElementById('{id}'); if (!a) return;
                 if (!a.paused) return a.pause();
                 await start(a, {});",
                speed()
            ));
        }
    };
    let seek = {
        let id = id.clone();
        use_callback(move |to: f64| {
            let to = to.clamp(0.0, 1.0);
            at.set(to);
            document::eval(&format!("{PLAYER_JS} const a = document.getElementById('{id}'); if (a) {{ await ready(a); a.currentTime = {}; }}", to * seconds));
        })
    };
    // Dalgaya tıklanınca oradan çalar.
    let play_from = {
        let id = id.clone();
        use_callback(move |to: f64| {
            at.set(to);
            document::eval(&format!("{PLAYER_JS} const a = document.getElementById('{id}'); if (a) await start(a, {}, {});", speed(), to * seconds));
        })
    };
    use_drop({
        let id = id.clone();
        move || {
            document::eval(&format!("const all = window.__dedikoVoices ?? {{}}; if (all['{id}']) {{ URL.revokeObjectURL(all['{id}']); delete all['{id}']; }}"));
        }
    });
    let next_speed = {
        let id = id.clone();
        move |_| {
            let next = if speed() >= 2.0 { 1.0 } else { speed() + 0.5 };
            speed.set(next);
            document::eval(&format!("const a = document.getElementById('{id}'); if (a) a.playbackRate = {next};"));
        }
    };
    let total = clock(note.ms as i64 / 1000);
    let shown = if at() > 0.0 { clock((at() * seconds) as i64) } else { total.clone() };
    let bars = note.bars();
    let count = bars.len().max(1) as f64;
    rsx! {
        div { class: "voice-player",
            audio { id: "{id}", class: "voice", "data-src": "{src}", preload: "none",
                onplay: move |_| playing.set(true), onpause: move |_| playing.set(false),
                onended: move |_| { playing.set(false); at.set(0.0) },
                ontimeupdate: move |_| if playing() { refresh() } }
            button { class: "voice-play", r#type: "button", title: if playing() { ts!("Duraklat", "Pause") } else { ts!("Oynat", "Play") }, onclick: toggle,
                Icon { glyph: if playing() { Glyph::Pause } else { Glyph::Play }, size: 18 } }
            div { class: "voice-wave", role: "slider", tabindex: "0", aria_label: t!("Sesli mesaj, {total}", "Voice message, {total}"),
                aria_valuemin: "0", aria_valuemax: "{seconds:.0}", aria_valuenow: "{at() * seconds:.0}", aria_valuetext: "{shown}",
                onkeydown: move |e: KeyboardEvent| match e.key() {
                    Key::ArrowRight => { e.prevent_default(); seek(at() + 2.0 / seconds) }
                    Key::ArrowLeft => { e.prevent_default(); seek(at() - 2.0 / seconds) }
                    _ => {}
                },
                for (i, h) in bars.into_iter().enumerate() {
                    span { key: "{i}", class: if (i as f64 + 0.5) / count <= at() { "played" }, onclick: move |_| play_from(i as f64 / count),
                        i { style: "height: {(h * 100.0).max(10.0):.0}%" } }
                }
            }
            time { "{shown}" }
            button { class: "voice-speed", r#type: "button", title: ts!("Oynatma hızı", "Playback speed"), onclick: next_speed, "{speed}x" }
        }
    }
}
