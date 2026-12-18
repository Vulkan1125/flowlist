//! App icon shapes, palettes and Dock-icon compositing.
//!
//! macOS has no per-app icon picker. `setApplicationIconImage` swaps the icon
//! shown in the Dock and app switcher for the lifetime of the process. Each
//! shape is drawn over a palette plate at runtime from embedded 512 px parts,
//! so theme-following and manual colours stay crisp without embedding 64
//! pre-rendered icons.

use std::collections::HashMap;
use std::io::Cursor;
use std::sync::{Arc, Mutex, OnceLock};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AppIcon {
    #[default]
    Original,
    OrigamiF,
    Plane,
    Stack,
    Fan,
    Folio,
    Cascade,
    Folded,
    Checklist,
}

impl AppIcon {
    pub const ALL: [AppIcon; 9] = [
        AppIcon::Original,
        AppIcon::OrigamiF,
        AppIcon::Plane,
        AppIcon::Stack,
        AppIcon::Fan,
        AppIcon::Folio,
        AppIcon::Cascade,
        AppIcon::Folded,
        AppIcon::Checklist,
    ];

    pub fn slug(self) -> &'static str {
        match self {
            AppIcon::OrigamiF => "origami_f",
            AppIcon::Plane => "plane",
            AppIcon::Stack => "stack",
            AppIcon::Folio => "folio",
            AppIcon::Cascade => "cascade",
            AppIcon::Folded => "folded",
            AppIcon::Checklist => "checklist",
            AppIcon::Fan => "fan",
            AppIcon::Original => "original",
        }
    }

    pub fn from_slug(value: &str) -> Option<Self> {
        match value {
            "folded_ink" | "folded_paper" => Some(AppIcon::Folded),
            "origami_f" => Some(AppIcon::OrigamiF),
            "plane" => Some(AppIcon::Plane),
            "stack" => Some(AppIcon::Stack),
            "folio" => Some(AppIcon::Folio),
            "cascade" => Some(AppIcon::Cascade),
            "folded" => Some(AppIcon::Folded),
            "checklist" => Some(AppIcon::Checklist),
            "fan" => Some(AppIcon::Fan),
            "original" | "classic" => Some(AppIcon::Original),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            AppIcon::OrigamiF => "Origami F",
            AppIcon::Plane => "Paper Plane",
            AppIcon::Stack => "Paper Stack",
            AppIcon::Folio => "Paper Folio",
            AppIcon::Cascade => "Cascade",
            AppIcon::Folded => "Folded Check",
            AppIcon::Checklist => "Checklist",
            AppIcon::Fan => "Paper Fan",
            AppIcon::Original => "Original",
        }
    }

    /// Compact single-line label for the Dock icon picker.
    pub fn short_label(self) -> &'static str {
        match self {
            AppIcon::OrigamiF => "Origami F",
            AppIcon::Plane => "Plane",
            AppIcon::Stack => "Stack",
            AppIcon::Fan => "Fan",
            AppIcon::Folio => "Folio",
            AppIcon::Cascade => "Cascade",
            AppIcon::Folded => "Folded",
            AppIcon::Checklist => "Checklist",
            AppIcon::Original => "Original",
        }
    }

    /// Stable index matching [AppIcon::ALL], used to cache images.
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|icon| *icon == self)
            .unwrap_or_default()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppIconColor {
    Theme,
    Ink,
    Terracotta,
    Slate,
    Sage,
    Amber,
    Plum,
    Graphite,
}

impl Default for AppIconColor {
    fn default() -> Self {
        Self::Slate
    }
}

impl AppIconColor {
    pub const ALL: [AppIconColor; 8] = [
        AppIconColor::Theme,
        AppIconColor::Ink,
        AppIconColor::Terracotta,
        AppIconColor::Slate,
        AppIconColor::Sage,
        AppIconColor::Amber,
        AppIconColor::Plum,
        AppIconColor::Graphite,
    ];

    pub fn slug(self) -> &'static str {
        match self {
            AppIconColor::Theme => "theme",
            AppIconColor::Ink => "ink",
            AppIconColor::Terracotta => "terracotta",
            AppIconColor::Slate => "slate",
            AppIconColor::Sage => "sage",
            AppIconColor::Amber => "amber",
            AppIconColor::Plum => "plum",
            AppIconColor::Graphite => "graphite",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            AppIconColor::Theme => "Theme",
            AppIconColor::Ink => "Ink",
            AppIconColor::Terracotta => "Terracotta",
            AppIconColor::Slate => "Slate",
            AppIconColor::Sage => "Sage",
            AppIconColor::Amber => "Amber",
            AppIconColor::Plum => "Plum",
            AppIconColor::Graphite => "Graphite",
        }
    }

    pub fn tone(self) -> Option<IconPalette> {
        match self {
            AppIconColor::Theme => None,
            AppIconColor::Ink => Some(IconPalette::Ink),
            AppIconColor::Terracotta => Some(IconPalette::Terracotta),
            AppIconColor::Slate => Some(IconPalette::Slate),
            AppIconColor::Sage => Some(IconPalette::Sage),
            AppIconColor::Amber => Some(IconPalette::Amber),
            AppIconColor::Plum => Some(IconPalette::Plum),
            AppIconColor::Graphite => Some(IconPalette::Graphite),
        }
    }

    pub fn from_slug(value: &str) -> Option<Self> {
        match value {
            "ink" => Some(AppIconColor::Ink),
            "terracotta" => Some(AppIconColor::Terracotta),
            "slate" => Some(AppIconColor::Slate),
            "sage" => Some(AppIconColor::Sage),
            "amber" => Some(AppIconColor::Amber),
            "plum" => Some(AppIconColor::Plum),
            "graphite" => Some(AppIconColor::Graphite),
            _ => None,
        }
    }

    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|c| *c == self)
            .unwrap_or_default()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconPalette {
    Paper,
    Ink,
    Terracotta,
    Slate,
    Sage,
    Amber,
    Plum,
    Graphite,
}
impl IconPalette {
    pub const ALL: [IconPalette; 8] = [
        IconPalette::Paper,
        IconPalette::Ink,
        IconPalette::Terracotta,
        IconPalette::Slate,
        IconPalette::Sage,
        IconPalette::Amber,
        IconPalette::Plum,
        IconPalette::Graphite,
    ];

    pub fn slug(self) -> &'static str {
        match self {
            IconPalette::Paper => "paper",
            IconPalette::Ink => "ink",
            IconPalette::Terracotta => "terracotta",
            IconPalette::Slate => "slate",
            IconPalette::Sage => "sage",
            IconPalette::Amber => "amber",
            IconPalette::Plum => "plum",
            IconPalette::Graphite => "graphite",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            IconPalette::Paper => "Paper",
            IconPalette::Ink => "Ink",
            IconPalette::Terracotta => "Terracotta",
            IconPalette::Slate => "Slate",
            IconPalette::Sage => "Sage",
            IconPalette::Amber => "Amber",
            IconPalette::Plum => "Plum",
            IconPalette::Graphite => "Graphite",
        }
    }

    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|p| *p == self)
            .unwrap_or_default()
    }

    /// Swatch colours for the Settings picker.

    pub fn swatch(self) -> (u32, u32) {
        match self {
            IconPalette::Paper => (0xEFE3D2, 0xDCCBB3),
            IconPalette::Ink => (0x2A241F, 0x181513),
            IconPalette::Terracotta => (0xC05A45, 0x9D4637),
            IconPalette::Slate => (0x3D82CC, 0x21599E),
            IconPalette::Sage => (0x50856A, 0x3B6650),
            IconPalette::Amber => (0xC57A35, 0x9F5F24),
            IconPalette::Plum => (0x735D9E, 0x57437F),
            IconPalette::Graphite => (0x45413D, 0x2E2B28),
        }
    }
}

/// Maps the active app theme family and appearance to the icon palette used
/// while the colour preference is "Follow theme".
pub fn palette_for_theme(theme_slug: &str, dark: bool) -> IconPalette {
    match theme_slug {
        "tomato" | "plain" | "paper" => {
            if dark {
                IconPalette::Ink
            } else {
                IconPalette::Paper
            }
        }
        "mist" | "catppuccin" | "nord" | "tokyo-night" | "midnight" => IconPalette::Slate,
        "gruvbox" | "vesper" => IconPalette::Amber,
        "dracula" => IconPalette::Plum,
        "graphite" => IconPalette::Graphite,
        _ => {
            if dark {
                IconPalette::Ink
            } else {
                IconPalette::Paper
            }
        }
    }
}

pub fn resolve_palette(color: AppIconColor, theme_slug: &str, dark: bool) -> IconPalette {
    color
        .tone()
        .unwrap_or_else(|| palette_for_theme(theme_slug, dark))
}

pub fn background_bytes(palette: IconPalette) -> &'static [u8] {
    match palette {
        IconPalette::Paper => include_bytes!("../../../assets/icons/parts/background_paper.png"),
        IconPalette::Ink => include_bytes!("../../../assets/icons/parts/background_ink.png"),
        IconPalette::Terracotta => {
            include_bytes!("../../../assets/icons/parts/background_terracotta.png")
        }
        IconPalette::Slate => include_bytes!("../../../assets/icons/parts/background_slate.png"),
        IconPalette::Sage => include_bytes!("../../../assets/icons/parts/background_sage.png"),
        IconPalette::Amber => include_bytes!("../../../assets/icons/parts/background_amber.png"),
        IconPalette::Plum => include_bytes!("../../../assets/icons/parts/background_plum.png"),
        IconPalette::Graphite => {
            include_bytes!("../../../assets/icons/parts/background_graphite.png")
        }
    }
}

pub fn foreground_bytes(shape: AppIcon, palette: IconPalette) -> &'static [u8] {
    match (shape, palette) {
        (AppIcon::OrigamiF, IconPalette::Paper) => {
            include_bytes!("../../../assets/icons/parts/foreground_origami_f_paper.png")
        }
        (AppIcon::OrigamiF, IconPalette::Ink) => {
            include_bytes!("../../../assets/icons/parts/foreground_origami_f_ink.png")
        }
        (AppIcon::OrigamiF, IconPalette::Terracotta) => {
            include_bytes!("../../../assets/icons/parts/foreground_origami_f_terracotta.png")
        }
        (AppIcon::OrigamiF, IconPalette::Slate) => {
            include_bytes!("../../../assets/icons/parts/foreground_origami_f_slate.png")
        }
        (AppIcon::OrigamiF, IconPalette::Sage) => {
            include_bytes!("../../../assets/icons/parts/foreground_origami_f_sage.png")
        }
        (AppIcon::OrigamiF, IconPalette::Amber) => {
            include_bytes!("../../../assets/icons/parts/foreground_origami_f_amber.png")
        }
        (AppIcon::OrigamiF, IconPalette::Plum) => {
            include_bytes!("../../../assets/icons/parts/foreground_origami_f_plum.png")
        }
        (AppIcon::OrigamiF, IconPalette::Graphite) => {
            include_bytes!("../../../assets/icons/parts/foreground_origami_f_graphite.png")
        }
        (AppIcon::Plane, IconPalette::Paper) => {
            include_bytes!("../../../assets/icons/parts/foreground_plane_paper.png")
        }
        (AppIcon::Plane, IconPalette::Ink) => {
            include_bytes!("../../../assets/icons/parts/foreground_plane_ink.png")
        }
        (AppIcon::Plane, IconPalette::Terracotta) => {
            include_bytes!("../../../assets/icons/parts/foreground_plane_terracotta.png")
        }
        (AppIcon::Plane, IconPalette::Slate) => {
            include_bytes!("../../../assets/icons/parts/foreground_plane_slate.png")
        }
        (AppIcon::Plane, IconPalette::Sage) => {
            include_bytes!("../../../assets/icons/parts/foreground_plane_sage.png")
        }
        (AppIcon::Plane, IconPalette::Amber) => {
            include_bytes!("../../../assets/icons/parts/foreground_plane_amber.png")
        }
        (AppIcon::Plane, IconPalette::Plum) => {
            include_bytes!("../../../assets/icons/parts/foreground_plane_plum.png")
        }
        (AppIcon::Plane, IconPalette::Graphite) => {
            include_bytes!("../../../assets/icons/parts/foreground_plane_graphite.png")
        }
        (AppIcon::Stack, IconPalette::Paper) => {
            include_bytes!("../../../assets/icons/parts/foreground_stack_paper.png")
        }
        (AppIcon::Stack, IconPalette::Ink) => {
            include_bytes!("../../../assets/icons/parts/foreground_stack_ink.png")
        }
        (AppIcon::Stack, IconPalette::Terracotta) => {
            include_bytes!("../../../assets/icons/parts/foreground_stack_terracotta.png")
        }
        (AppIcon::Stack, IconPalette::Slate) => {
            include_bytes!("../../../assets/icons/parts/foreground_stack_slate.png")
        }
        (AppIcon::Stack, IconPalette::Sage) => {
            include_bytes!("../../../assets/icons/parts/foreground_stack_sage.png")
        }
        (AppIcon::Stack, IconPalette::Amber) => {
            include_bytes!("../../../assets/icons/parts/foreground_stack_amber.png")
        }
        (AppIcon::Stack, IconPalette::Plum) => {
            include_bytes!("../../../assets/icons/parts/foreground_stack_plum.png")
        }
        (AppIcon::Stack, IconPalette::Graphite) => {
            include_bytes!("../../../assets/icons/parts/foreground_stack_graphite.png")
        }
        (AppIcon::Folio, IconPalette::Paper) => {
            include_bytes!("../../../assets/icons/parts/foreground_folio_paper.png")
        }
        (AppIcon::Folio, IconPalette::Ink) => {
            include_bytes!("../../../assets/icons/parts/foreground_folio_ink.png")
        }
        (AppIcon::Folio, IconPalette::Terracotta) => {
            include_bytes!("../../../assets/icons/parts/foreground_folio_terracotta.png")
        }
        (AppIcon::Folio, IconPalette::Slate) => {
            include_bytes!("../../../assets/icons/parts/foreground_folio_slate.png")
        }
        (AppIcon::Folio, IconPalette::Sage) => {
            include_bytes!("../../../assets/icons/parts/foreground_folio_sage.png")
        }
        (AppIcon::Folio, IconPalette::Amber) => {
            include_bytes!("../../../assets/icons/parts/foreground_folio_amber.png")
        }
        (AppIcon::Folio, IconPalette::Plum) => {
            include_bytes!("../../../assets/icons/parts/foreground_folio_plum.png")
        }
        (AppIcon::Folio, IconPalette::Graphite) => {
            include_bytes!("../../../assets/icons/parts/foreground_folio_graphite.png")
        }
        (AppIcon::Cascade, IconPalette::Paper) => {
            include_bytes!("../../../assets/icons/parts/foreground_cascade_paper.png")
        }
        (AppIcon::Cascade, IconPalette::Ink) => {
            include_bytes!("../../../assets/icons/parts/foreground_cascade_ink.png")
        }
        (AppIcon::Cascade, IconPalette::Terracotta) => {
            include_bytes!("../../../assets/icons/parts/foreground_cascade_terracotta.png")
        }
        (AppIcon::Cascade, IconPalette::Slate) => {
            include_bytes!("../../../assets/icons/parts/foreground_cascade_slate.png")
        }
        (AppIcon::Cascade, IconPalette::Sage) => {
            include_bytes!("../../../assets/icons/parts/foreground_cascade_sage.png")
        }
        (AppIcon::Cascade, IconPalette::Amber) => {
            include_bytes!("../../../assets/icons/parts/foreground_cascade_amber.png")
        }
        (AppIcon::Cascade, IconPalette::Plum) => {
            include_bytes!("../../../assets/icons/parts/foreground_cascade_plum.png")
        }
        (AppIcon::Cascade, IconPalette::Graphite) => {
            include_bytes!("../../../assets/icons/parts/foreground_cascade_graphite.png")
        }
        (AppIcon::Folded, IconPalette::Paper) => {
            include_bytes!("../../../assets/icons/parts/foreground_folded_paper.png")
        }
        (AppIcon::Folded, IconPalette::Ink) => {
            include_bytes!("../../../assets/icons/parts/foreground_folded_ink.png")
        }
        (AppIcon::Folded, IconPalette::Terracotta) => {
            include_bytes!("../../../assets/icons/parts/foreground_folded_terracotta.png")
        }
        (AppIcon::Folded, IconPalette::Slate) => {
            include_bytes!("../../../assets/icons/parts/foreground_folded_slate.png")
        }
        (AppIcon::Folded, IconPalette::Sage) => {
            include_bytes!("../../../assets/icons/parts/foreground_folded_sage.png")
        }
        (AppIcon::Folded, IconPalette::Amber) => {
            include_bytes!("../../../assets/icons/parts/foreground_folded_amber.png")
        }
        (AppIcon::Folded, IconPalette::Plum) => {
            include_bytes!("../../../assets/icons/parts/foreground_folded_plum.png")
        }
        (AppIcon::Folded, IconPalette::Graphite) => {
            include_bytes!("../../../assets/icons/parts/foreground_folded_graphite.png")
        }
        (AppIcon::Checklist, IconPalette::Paper) => {
            include_bytes!("../../../assets/icons/parts/foreground_checklist_paper.png")
        }
        (AppIcon::Checklist, IconPalette::Ink) => {
            include_bytes!("../../../assets/icons/parts/foreground_checklist_ink.png")
        }
        (AppIcon::Checklist, IconPalette::Terracotta) => {
            include_bytes!("../../../assets/icons/parts/foreground_checklist_terracotta.png")
        }
        (AppIcon::Checklist, IconPalette::Slate) => {
            include_bytes!("../../../assets/icons/parts/foreground_checklist_slate.png")
        }
        (AppIcon::Checklist, IconPalette::Sage) => {
            include_bytes!("../../../assets/icons/parts/foreground_checklist_sage.png")
        }
        (AppIcon::Checklist, IconPalette::Amber) => {
            include_bytes!("../../../assets/icons/parts/foreground_checklist_amber.png")
        }
        (AppIcon::Checklist, IconPalette::Plum) => {
            include_bytes!("../../../assets/icons/parts/foreground_checklist_plum.png")
        }
        (AppIcon::Checklist, IconPalette::Graphite) => {
            include_bytes!("../../../assets/icons/parts/foreground_checklist_graphite.png")
        }
        (AppIcon::Fan, IconPalette::Paper) => {
            include_bytes!("../../../assets/icons/parts/foreground_fan_paper.png")
        }
        (AppIcon::Fan, IconPalette::Ink) => {
            include_bytes!("../../../assets/icons/parts/foreground_fan_ink.png")
        }
        (AppIcon::Fan, IconPalette::Terracotta) => {
            include_bytes!("../../../assets/icons/parts/foreground_fan_terracotta.png")
        }
        (AppIcon::Fan, IconPalette::Slate) => {
            include_bytes!("../../../assets/icons/parts/foreground_fan_slate.png")
        }
        (AppIcon::Fan, IconPalette::Sage) => {
            include_bytes!("../../../assets/icons/parts/foreground_fan_sage.png")
        }
        (AppIcon::Fan, IconPalette::Amber) => {
            include_bytes!("../../../assets/icons/parts/foreground_fan_amber.png")
        }
        (AppIcon::Fan, IconPalette::Plum) => {
            include_bytes!("../../../assets/icons/parts/foreground_fan_plum.png")
        }
        (AppIcon::Fan, IconPalette::Graphite) => {
            include_bytes!("../../../assets/icons/parts/foreground_fan_graphite.png")
        }
        (AppIcon::Original, IconPalette::Paper) => {
            include_bytes!("../../../assets/icons/parts/foreground_original_paper.png")
        }
        (AppIcon::Original, IconPalette::Ink) => {
            include_bytes!("../../../assets/icons/parts/foreground_original_ink.png")
        }
        (AppIcon::Original, IconPalette::Terracotta) => {
            include_bytes!("../../../assets/icons/parts/foreground_original_terracotta.png")
        }
        (AppIcon::Original, IconPalette::Slate) => {
            include_bytes!("../../../assets/icons/parts/foreground_original_slate.png")
        }
        (AppIcon::Original, IconPalette::Sage) => {
            include_bytes!("../../../assets/icons/parts/foreground_original_sage.png")
        }
        (AppIcon::Original, IconPalette::Amber) => {
            include_bytes!("../../../assets/icons/parts/foreground_original_amber.png")
        }
        (AppIcon::Original, IconPalette::Plum) => {
            include_bytes!("../../../assets/icons/parts/foreground_original_plum.png")
        }
        (AppIcon::Original, IconPalette::Graphite) => {
            include_bytes!("../../../assets/icons/parts/foreground_original_graphite.png")
        }
    }
}

/// Composite a shape over a palette plate and cache the PNG bytes.
pub fn composite_bytes(shape: AppIcon, palette: IconPalette) -> Arc<Vec<u8>> {
    static CACHE: OnceLock<Mutex<HashMap<(usize, usize), Arc<Vec<u8>>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let key = (shape.index(), palette.index());
    if let Ok(map) = cache.lock() {
        if let Some(bytes) = map.get(&key) {
            return bytes.clone();
        }
    }
    let bytes = Arc::new(compose(shape, palette));
    if let Ok(mut map) = cache.lock() {
        map.insert(key, bytes.clone());
    }
    bytes
}

fn compose(shape: AppIcon, palette: IconPalette) -> Vec<u8> {
    let mut out = image::load_from_memory(background_bytes(palette))
        .expect("embedded icon background is valid PNG")
        .to_rgba8();
    let fg = image::load_from_memory(foreground_bytes(shape, palette))
        .expect("embedded icon foreground is valid PNG")
        .to_rgba8();
    let width = out.width().min(fg.width());
    let height = out.height().min(fg.height());
    for y in 0..height {
        for x in 0..width {
            let src = fg.get_pixel(x, y);
            let alpha = src[3] as f32 / 255.0;
            if alpha <= 0.0 {
                continue;
            }
            let dst = out.get_pixel_mut(x, y);
            let dest_a = dst[3] as f32 / 255.0;
            let out_a = alpha + dest_a * (1.0 - alpha);
            if out_a <= 0.0 {
                continue;
            }
            for c in 0..3 {
                let value =
                    (src[c] as f32 * alpha + dst[c] as f32 * dest_a * (1.0 - alpha)) / out_a;
                dst[c] = value.round().clamp(0.0, 255.0) as u8;
            }
            dst[3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
    let mut cursor = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(out)
        .write_to(&mut cursor, image::ImageFormat::Png)
        .expect("composited Dock icon encodes as PNG");
    cursor.into_inner()
}

pub fn apply(icon: AppIcon, palette: IconPalette) {
    #[cfg(target_os = "macos")]
    set_dock_icon(&composite_bytes(icon, palette));
    #[cfg(not(target_os = "macos"))]
    let _ = (icon, palette);
}

#[cfg(target_os = "macos")]
fn set_dock_icon(bytes: &[u8]) {
    use objc::runtime::Object;
    use objc::{class, msg_send, sel, sel_impl};

    // The call is made from the main thread when the app is built and from a
    // click handler, so AppKit is already on the right thread.
    unsafe {
        let data: *mut Object = msg_send![
            class!(NSData),
            dataWithBytes: bytes.as_ptr()
            length: bytes.len()
        ];
        if data.is_null() {
            return;
        }
        let image: *mut Object = msg_send![class!(NSImage), alloc];
        let image: *mut Object = msg_send![image, initWithData: data];
        if image.is_null() {
            return;
        }
        let app: *mut Object = msg_send![class!(NSApplication), sharedApplication];
        let _: () = msg_send![app, setApplicationIconImage: image];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_has_a_unique_slug() {
        let mut slugs: Vec<&str> = AppIcon::ALL.iter().map(|icon| icon.slug()).collect();
        slugs.sort_unstable();
        slugs.dedup();
        assert_eq!(slugs.len(), AppIcon::ALL.len());
        for icon in AppIcon::ALL {
            assert_eq!(AppIcon::from_slug(icon.slug()), Some(icon));
            assert_eq!(AppIcon::ALL[icon.index()], icon);
        }
        assert_eq!(AppIcon::from_slug("folded_ink"), Some(AppIcon::Folded));
        assert_eq!(AppIcon::from_slug("folded_paper"), Some(AppIcon::Folded));
    }

    #[test]
    fn theme_palettes_follow_light_dark_and_cool_families() {
        assert_eq!(palette_for_theme("tomato", false), IconPalette::Paper);
        assert_eq!(palette_for_theme("tomato", true), IconPalette::Ink);
        assert_eq!(palette_for_theme("paper", false), IconPalette::Paper);
        assert_eq!(palette_for_theme("plain", true), IconPalette::Ink);
        assert_eq!(palette_for_theme("mist", false), IconPalette::Slate);
        assert_eq!(palette_for_theme("nord", false), IconPalette::Slate);
        assert_eq!(palette_for_theme("gruvbox", false), IconPalette::Amber);
        assert_eq!(palette_for_theme("dracula", false), IconPalette::Plum);
        assert_eq!(
            resolve_palette(AppIconColor::Ink, "paper", false),
            IconPalette::Ink
        );
    }

    #[test]
    fn every_palette_and_composite_exists() {
        for icon in AppIcon::ALL {
            for palette in IconPalette::ALL {
                assert!(foreground_bytes(icon, palette).len() > 1024);
                assert!(composite_bytes(icon, palette).len() > 1024);
            }
        }
        for palette in IconPalette::ALL {
            assert!(background_bytes(palette).len() > 1024);
        }
    }
}
