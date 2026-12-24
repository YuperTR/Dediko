//! Mikrofon ve kamera seçme. Ayarlarda denemesiyle birlikte, aramada sadece
//! listelerle görünür.

use dioxus::{document::Eval, prelude::*};
use serde::Deserialize;
use shared::ts;

const DEVICES_JS: &str = include_str!("../../assets/devices.js");

#[derive(Debug, Clone, PartialEq, Deserialize)]
struct Device {
    id: String,
    label: String,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
struct Devices {
    mics: Vec<Device>,
    cameras: Vec<Device>,
    /// Seçili olanların kimliği; boşsa tarayıcının varsayılanı.
    mic: String,
    camera: String,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
enum Report {
    List(Devices),
    Level { level: f64 },
    Test { kind: String, on: bool },
    Denied { kind: String, blocked: bool },
    Unsupported,
}

#[component]
pub fn DeviceSettings(#[props(default)] in_call: bool) -> Element {
    let mut devices = use_signal(Devices::default);
    let mut level = use_signal(|| 0f64);
    let mut mic_test = use_signal(|| false);
    let mut camera_test = use_signal(|| false);
    let mut error = use_signal(|| None::<&'static str>);

    let engine: Eval = use_hook(|| document::eval(DEVICES_JS));
    // Gürültü engelleme: bu bilgisayara özel, varsayılan açık.
    let mut noise = use_signal(|| crate::layouts::local_get("dediko-noise").as_deref() != Some("off"));
    use_future(move || async move {
        let mut engine = engine;
        while let Ok(report) = engine.recv::<Report>().await {
            match report {
                Report::List(list) => devices.set(list),
                Report::Level { level: l } => level.set(l),
                Report::Test { kind, on } => {
                    if kind == "audio" { mic_test.set(on) } else { camera_test.set(on) }
                    if on { error.set(None) } else if kind == "audio" { level.set(0.0) }
                }
                Report::Denied { kind, blocked } => {
                    let mic = kind == "audio";
                    if mic { mic_test.set(false) } else { camera_test.set(false) }
                    error.set(Some(match (blocked, mic) {
                        (true, _) => ts!("İzin verilmedi. Adres çubuğundaki site ayarlarından açabilirsin.", "Access was denied. You can allow it in the site settings next to the address bar."),
                        (false, true) => ts!("Mikrofon bulunamadı ya da başka bir program kullanıyor.", "No microphone found, or another program is using it."),
                        (false, false) => ts!("Kamera bulunamadı ya da başka bir program kullanıyor.", "No camera found, or another program is using it."),
                    }));
                }
                Report::Unsupported => error.set(Some(ts!("Bu tarayıcı mikrofon ve kameraya erişemiyor.", "This browser can't access the microphone or camera."))),
            }
        }
    });
    use_drop(move || {
        let _ = engine.send(serde_json::json!({ "t": "close" }));
    });

    let pick = move |kind: &'static str, id: String| {
        let _ = engine.send(serde_json::json!({ "t": "pick", "kind": kind, "id": id }));
        super::call::use_device(kind, &id);
    };
    let test = move |kind: &'static str, on: bool| {
        let _ = engine.send(serde_json::json!({ "t": "test", "kind": kind, "on": on }));
    };
    let list = devices();
    let mic = rsx! {
        DeviceSelect { label: ts!("Mikrofon", "Microphone"), devices: list.mics, value: list.mic, on_pick: move |id| pick("audio", id) }
    };
    let camera = rsx! {
        DeviceSelect { label: ts!("Kamera", "Camera"), devices: list.cameras, value: list.camera, on_pick: move |id| pick("video", id) }
    };
    if in_call {
        return rsx! { div { class: "call-devices", {mic} {camera} if let Some(e) = error() { small { class: "err", "{e}" } } } };
    }
    rsx! {
        section { class: "card",
            h3 { {ts!("Mikrofon", "Microphone")} }
            {mic}
            div { class: "row",
                button { onclick: move |_| test("audio", !mic_test()), if mic_test() { {ts!("Denemeyi bitir", "Stop test")} } else { {ts!("Mikrofonu dene", "Test microphone")} } }
                div { class: "mic-level", role: "meter", aria_label: ts!("Mikrofon sesi", "Microphone level"), aria_valuemin: "0", aria_valuemax: "100", aria_valuenow: "{(level() * 100.0).round()}",
                    span { style: "width: {(level() * 100.0).round()}%" } }
            }
            if mic_test() { small { class: "muted", {ts!("Konuş; çubuk hareket ediyorsa mikrofonun çalışıyor.", "Speak; if the bar moves, your microphone works.")} } }
            label { class: "switch-row",
                input { r#type: "checkbox", checked: noise(), onchange: move |e| {
                    let on = e.checked();
                    noise.set(on);
                    crate::layouts::local_set("dediko-noise", if on { "on" } else { "off" });
                    // Süren arama ya da odada mikrofon yeni ayarla yeniden açılır.
                    let mic = devices.peek().mic.clone();
                    super::call::use_device("audio", &mic);
                } }
                span { {ts!("Gürültü engelleme", "Noise suppression")}
                    small { class: "muted", {ts!("Klavye, fan gibi arka plan seslerini azaltır. Müzik çalarken kapatabilirsin.", "Reduces background noise like keyboards and fans. Turn it off when playing music.")} } }
            }
        }
        section { class: "card",
            h3 { {ts!("Kamera", "Camera")} }
            {camera}
            video { id: "device-preview", class: if camera_test() { "device-preview" } else { "device-preview hidden" }, autoplay: true, muted: true, "playsinline": true }
            div { class: "row",
                button { onclick: move |_| test("video", !camera_test()), if camera_test() { {ts!("Denemeyi bitir", "Stop test")} } else { {ts!("Kamerayı dene", "Test camera")} } }
            }
        }
        if let Some(e) = error() { p { class: "err", role: "alert", "{e}" } }
        p { class: "muted", {ts!("Aygıt adları izin verdikten sonra görünür. Seçimin sadece bu tarayıcıda geçerlidir; aramalarda ve sesli mesajlarda kullanılır.", "Device names appear after you allow access. Your choice applies to this browser only and is used for calls and voice messages.")} }
    }
}

#[component]
fn DeviceSelect(label: &'static str, devices: Vec<Device>, value: String, on_pick: EventHandler<String>) -> Element {
    // Seçili aygıt çıkarılmışsa tarayıcının varsayılanı kullanılır.
    let chosen = devices.iter().any(|d| d.id == value);
    rsx! {
        label { class: "device-select", span { "{label}" }
            select { aria_label: "{label}", onchange: move |e| on_pick.call(e.value()),
                option { value: "", selected: !chosen, {ts!("Tarayıcının varsayılanı", "Browser default")} }
                for d in devices {
                    option { key: "{d.id}", value: "{d.id}", selected: d.id == value, "{d.label}" }
                }
            }
        }
    }
}
