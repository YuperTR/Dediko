//! Üç düzenden birini küçük çizimleriyle seçtirir. Ayarlarda ve kayıtta kullanılır.

use shared::ts;
use dioxus::prelude::*;
use shared::Layout;

#[component]
pub fn LayoutPicker(value: Layout, on_select: EventHandler<Layout>) -> Element {
    rsx! {
        div { class: "choice-grid layout-picker", role: "group", aria_label: ts!("Arayüz düzeni", "Interface layout"),
            for l in Layout::ALL.iter().copied() {
                button { key: "{l.as_str()}", r#type: "button", class: if value == l { "choice active" } else { "choice" },
                    aria_pressed: value == l,
                    onclick: move |_| on_select.call(l),
                    Preview { layout: l }
                    strong { "{l.label()}" }
                    small { class: "muted",
                        match l {
                            Layout::Chat => ts!("WhatsApp tarzı", "WhatsApp style"),
                            Layout::Server => ts!("Discord tarzı", "Discord style"),
                            Layout::Workspace => ts!("Slack tarzı", "Slack style"),
                        }
                    }
                }
            }
        }
    }
}

/// Dikdörtgen: x, y, genişlik, yükseklik, köşe, sınıf (CSS'te renk verir).
type Shape = (u32, u32, u32, u32, u32, &'static str);

#[component]
fn Preview(layout: Layout) -> Element {
    let shapes: &[Shape] = match layout {
        Layout::Chat => &[
            (0, 0, 44, 70, 0, "pane"),
            (5, 7, 10, 10, 5, "mark"), (19, 9, 19, 5, 2, "line"),
            (5, 23, 10, 10, 5, "line"), (19, 25, 15, 5, 2, "line"),
            (5, 39, 10, 10, 5, "line"), (19, 41, 18, 5, 2, "line"),
            (51, 10, 38, 11, 5, "line"), (72, 26, 42, 11, 5, "mark"), (51, 42, 28, 11, 5, "line"),
            (51, 59, 63, 6, 3, "pane"),
        ],
        Layout::Server => &[
            (0, 0, 14, 70, 0, "deep"),
            (3, 5, 8, 8, 3, "mark"), (3, 17, 8, 8, 3, "line"), (3, 29, 8, 8, 3, "line"),
            (14, 0, 27, 70, 0, "pane"),
            (18, 9, 18, 4, 2, "line"), (18, 18, 19, 5, 2, "mark"), (18, 28, 15, 4, 2, "line"),
            (47, 12, 8, 8, 4, "line"), (59, 14, 28, 4, 2, "line"), (47, 28, 8, 8, 4, "line"), (59, 30, 22, 4, 2, "line"),
            (47, 59, 43, 6, 3, "pane"),
            (97, 0, 23, 70, 0, "pane"), (101, 9, 7, 7, 4, "line"), (101, 21, 7, 7, 4, "line"),
        ],
        Layout::Workspace => &[
            (0, 0, 46, 70, 0, "deep"),
            (4, 5, 9, 9, 3, "mark"), (18, 7, 22, 5, 2, "line"),
            (18, 20, 18, 4, 2, "line"), (16, 28, 27, 7, 2, "mark"), (18, 39, 16, 4, 2, "line"), (18, 48, 20, 4, 2, "line"),
            (53, 7, 24, 5, 2, "line"), (53, 18, 8, 8, 2, "line"), (65, 20, 42, 4, 2, "line"),
            (53, 32, 8, 8, 2, "line"), (65, 34, 34, 4, 2, "line"),
            (53, 50, 61, 14, 3, "pane"), (106, 56, 6, 5, 1, "mark"),
        ],
    };
    rsx! {
        svg { class: "layout-preview", view_box: "0 0 120 70", "aria-hidden": "true",
            for (i, (x, y, w, h, r, class)) in shapes.iter().copied().enumerate() {
                rect { key: "{i}", class, x: "{x}", y: "{y}", width: "{w}", height: "{h}", rx: "{r}" }
            }
        }
    }
}
