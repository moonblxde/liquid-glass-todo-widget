use iced::widget::image as iced_image;
use iced::window;
use std::sync::OnceLock;

pub(crate) fn tinted_icon_handle(png_bytes: &[u8], r: u8, g: u8, b: u8, alpha_mul: f32) -> iced_image::Handle {
    let mut img = image::load_from_memory(png_bytes)
        .expect("embedded icon png")
        .into_rgba8();
    for px in img.pixels_mut() {
        px[0] = r;
        px[1] = g;
        px[2] = b;
        px[3] = ((px[3] as f32) * alpha_mul).round().clamp(0.0, 255.0) as u8;
    }
    let (w, h) = img.dimensions();
    iced_image::Handle::from_rgba(w, h, img.into_raw())
}

pub(crate) fn icon_pin(active: bool) -> iced_image::Handle {
    static ACTIVE: OnceLock<iced_image::Handle> = OnceLock::new();
    static INACTIVE: OnceLock<iced_image::Handle> = OnceLock::new();
    let bytes = include_bytes!("../assets/icons/pin.png");
    if active {
        ACTIVE.get_or_init(|| tinted_icon_handle(bytes, 255, 255, 255, 0.96)).clone()
    } else {
        INACTIVE.get_or_init(|| tinted_icon_handle(bytes, 255, 255, 255, 0.72)).clone()
    }
}

pub(crate) fn icon_trash(active: bool, hovered: bool) -> iced_image::Handle {
    static ACTIVE: OnceLock<iced_image::Handle> = OnceLock::new();
    static HOVERED: OnceLock<iced_image::Handle> = OnceLock::new();
    static MUTED: OnceLock<iced_image::Handle> = OnceLock::new();
    let bytes = include_bytes!("../assets/icons/trash.png");
    if !active {
        MUTED.get_or_init(|| tinted_icon_handle(bytes, 255, 255, 255, 0.28)).clone()
    } else if hovered {
        HOVERED.get_or_init(|| tinted_icon_handle(bytes, 224, 143, 143, 0.96)).clone()
    } else {
        ACTIVE.get_or_init(|| tinted_icon_handle(bytes, 255, 255, 255, 0.90)).clone()
    }
}

pub(crate) fn icon_folder(active: bool) -> iced_image::Handle {
    static ACTIVE: OnceLock<iced_image::Handle> = OnceLock::new();
    static NORMAL: OnceLock<iced_image::Handle> = OnceLock::new();
    let bytes = include_bytes!("../assets/icons/folder.png");
    if active {
        ACTIVE.get_or_init(|| tinted_icon_handle(bytes, 255, 255, 255, 0.98)).clone()
    } else {
        NORMAL.get_or_init(|| tinted_icon_handle(bytes, 255, 255, 255, 0.78)).clone()
    }
}

pub(crate) fn icon_back() -> iced_image::Handle {
    static BACK: OnceLock<iced_image::Handle> = OnceLock::new();
    let bytes = include_bytes!("../assets/icons/back.png");
    BACK.get_or_init(|| tinted_icon_handle(bytes, 255, 255, 255, 0.85)).clone()
}

pub(crate) fn icon_gear(active: bool) -> iced_image::Handle {
    static ACTIVE: OnceLock<iced_image::Handle> = OnceLock::new();
    static INACTIVE: OnceLock<iced_image::Handle> = OnceLock::new();
    let bytes = include_bytes!("../assets/icons/gear.png");
    if active {
        ACTIVE.get_or_init(|| tinted_icon_handle(bytes, 255, 255, 255, 0.96)).clone()
    } else {
        INACTIVE.get_or_init(|| tinted_icon_handle(bytes, 255, 255, 255, 0.72)).clone()
    }
}

pub(crate) fn icon_chevron() -> iced_image::Handle {
    static CHEV: OnceLock<iced_image::Handle> = OnceLock::new();
    let bytes = include_bytes!("../assets/icons/chevron.png");
    CHEV.get_or_init(|| tinted_icon_handle(bytes, 255, 255, 255, 0.85)).clone()
}


pub(crate) fn load_window_icon() -> Option<window::Icon> {
    let img = image::load_from_memory(include_bytes!("../assets/icon.png"))
        .ok()?
        .into_rgba8();
    let (w, h) = img.dimensions();
    window::icon::from_rgba(img.into_raw(), w, h).ok()
}

