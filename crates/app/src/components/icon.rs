//! Dediko'nun kendi çizgi ikonları (24x24). Rengini çevresindeki yazıdan alır.

use dioxus::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Glyph {
    Home,
    People,
    Plus,
    Door,
    Gear,
    Hash,
    Megaphone,
    Speaker,
    Lock,
    Chevron,
    Close,
    Pencil,
    Invite,
    Folder,
    Crown,
    Chat,
    Back,
    Forward,
    Check,
    Send,
    User,
    Palette,
    Trash,
    Reply,
    Smile,
    Clip,
    File,
    Download,
    Shield,
    Muted,
    Ban,
    Search,
    Pin,
    Bookmark,
    Share,
    Poll,
    Bell,
    BellOff,
    CheckAll,
    Keyboard,
    More,
    Copy,
}

impl Glyph {
    fn path(self) -> &'static str {
        match self {
            Glyph::Home => "M4 11l8-7 8 7v8a1 1 0 0 1-1 1h-4v-6H9v6H5a1 1 0 0 1-1-1z",
            Glyph::People => "M9 11a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7zM2.5 20c0-3.6 2.9-6 6.5-6s6.5 2.4 6.5 6M16 4.5a3.5 3.5 0 0 1 0 6.3M18 14.5c2.2.8 3.5 2.8 3.5 5.5",
            Glyph::Plus => "M12 5v14M5 12h14",
            Glyph::Door => "M13 4h5a1 1 0 0 1 1 1v14a1 1 0 0 1-1 1h-5M4 12h10M10.5 8l4 4-4 4",
            Glyph::Gear => "M12 15.5a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7zM12 3v3M12 18v3M3 12h3M18 12h3M5.6 5.6l2.2 2.2M16.2 16.2l2.2 2.2M18.4 5.6l-2.2 2.2M7.8 16.2l-2.2 2.2",
            Glyph::Hash => "M9.5 4L7.5 20M16.5 4l-2 16M4.5 9h16M3.5 15h16",
            Glyph::Megaphone => "M4 10v4h3l9 5V5L7 10zM19 9.5c1.2 1.4 1.2 3.6 0 5M8 14.5V19h2.5",
            Glyph::Speaker => "M4 9.5v5h3.5L13 19V5L7.5 9.5zM16 9c1.5 1.7 1.5 4.3 0 6M18.5 6.5c3 3.2 3 7.8 0 11",
            Glyph::Lock => "M6 11h12v9H6zM8.5 11V8a3.5 3.5 0 0 1 7 0v3",
            Glyph::Chevron => "M6 9.5l6 6 6-6",
            Glyph::Close => "M6 6l12 12M18 6L6 18",
            Glyph::Pencil => "M4 20l1-4.5L16.5 4 20 7.5 8.5 19zM14 6.5l3.5 3.5",
            Glyph::Invite => "M10 11a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7zM3.5 20c0-3.6 2.9-6 6.5-6 1.7 0 3.2.5 4.3 1.4M18.5 14v7M15 17.5h7",
            Glyph::Folder => "M3.5 6h6l2 2.5h9V19h-17z",
            Glyph::Chat => "M4 5h16v11H10l-4.5 4v-4H4zM8 9.5h8M8 12.5h5",
            Glyph::Back => "M19 12H5M11 6l-6 6 6 6",
            Glyph::Forward => "M9.5 6l6 6-6 6",
            Glyph::Check => "M5 12.5l4.5 4.5L19 7.5",
            Glyph::Send => "M5 12h13M12.5 6l6 6-6 6",
            Glyph::User => "M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM4.5 20c0-3.9 3.3-6 7.5-6s7.5 2.1 7.5 6",
            Glyph::Palette => "M12 3.5a8.5 8.5 0 1 0 0 17c1.4 0 2-.9 2-1.8 0-1.4-.9-1.6-.9-2.7 0-.9.7-1.5 1.7-1.5h2.2c2 0 3.5-1.5 3.5-3.6 0-4.2-3.8-7.4-8.5-7.4zM8 11h.01M11 7.5h.01M15.5 8.5h.01",
            Glyph::Trash => "M5 7h14M9.5 7V4.5h5V7M7 7l1 13h8l1-13M10.5 11v5M13.5 11v5",
            Glyph::Reply => "M10 6l-6 5.5 6 5.5v-3.5c5 0 8 1.5 10 5-.5-5.5-3.5-9-10-9z",
            Glyph::Smile => "M12 20.5a8.5 8.5 0 1 0 0-17 8.5 8.5 0 0 0 0 17zM8.5 14c.8 1.3 2 2 3.5 2s2.7-.7 3.5-2M9 9.500h.01M15 9.500h.01",
            Glyph::Clip => "M19.5 11.500l-7.8 7.600a4.7 4.7 0 0 1-6.6-6.700l8-7.700a3.1 3.1 0 0 1 4.4 4.400l-7.9 7.700a1.6 1.6 0 0 1-2.2-2.300l7.2-7",
            Glyph::File => "M6 3.500h8l4.5 4.500v12.500H6zM14 3.500V8h4.5",
            Glyph::Download => "M12 4v11M7.5 11l4.5 4.5 4.5-4.500M5 20h14",
            Glyph::Search => "M10.5 17a6.5 6.5 0 1 0 0-13 6.5 6.500 0 0 0 0 13zM15.300 15.300L20 20",
            Glyph::Pin => "M9 4h6M10 4v6l-3 3.500h10L14 10V4M12 13.500V20",
            Glyph::Bookmark => "M7 4h10v16l-5-4-5 4z",
            Glyph::Share => "M14 6l6 5.500-6 5.500v-3.500c-5 0-8 1.500-10 5 .5-5.500 3.500-9 10-9z",
            Glyph::Poll => "M5 20V11M12 20V4M19 20v-6",
            Glyph::Bell => "M6 16.500V11a6 6 0 0 1 12 0v5.500l1.500 1.500h-15zM10 20.500h4",
            Glyph::BellOff => "M6 16.500V11a6 6 0 0 1 9-5.200M18 10.500v6l1.500 1.500h-13M10 20.500h4M4 4l16 16",
            Glyph::CheckAll => "M2.500 12.500L7 17l9-9.500M11.500 16l1 1 9-9.500",
            Glyph::Keyboard => "M3 7h18v10H3zM6.500 10.500h.01M10 10.500h.01M14 10.500h.01M17.500 10.500h.01M8 14h8",
            Glyph::More => "M5.500 12h.01M12 12h.01M18.500 12h.01",
            Glyph::Copy => "M9 9h11v11H9zM15 9V4H4v11h5",
            Glyph::Shield => "M12 3.500l7 2.500v5.500c0 4.500-3 7.500-7 9-4-1.500-7-4.500-7-9V6z",
            Glyph::Muted => "M4 9.5v5h3.5L13 19V5L7.5 9.500zM16.5 9.500l5 5M21.5 9.500l-5 5",
            Glyph::Ban => "M12 20.5a8.5 8.5 0 1 0 0-17 8.5 8.5 0 0 0 0 17zM6 6l12 12",
            Glyph::Crown => "M4 18h16M4.5 15L3.5 7l5 3.5L12 5l3.5 5.5 5-3.5-1 8z",
        }
    }
}

/// Süs amaçlıdır; anlamı bulunduğu düğmenin yazısı ya da `title`'ı verir.
#[component]
pub fn Icon(glyph: Glyph, #[props(default = 20)] size: u32) -> Element {
    rsx! {
        svg {
            class: "icon",
            width: "{size}",
            height: "{size}",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "1.8",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            "aria-hidden": "true",
            path { d: glyph.path() }
        }
    }
}
