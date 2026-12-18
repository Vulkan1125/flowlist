//! Alternate Dock icons.
//!
//! macOS has no per-app icon picker. `setApplicationIconImage` swaps the icon
//! shown in the Dock and the app switcher for the lifetime of the process; the
//! Finder still shows the bundle's built-in artwork. The choice is saved with
//! the session and applied on the next launch.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AppIcon {
    #[default]
    OrigamiF,
    Plane,
    Stack,
    Folio,
    Cascade,
    FoldedInk,
    FoldedPaper,
    Checklist,
}

impl AppIcon {
    pub const ALL: [AppIcon; 8] = [
        AppIcon::OrigamiF,
        AppIcon::Plane,
        AppIcon::Stack,
        AppIcon::Folio,
        AppIcon::Cascade,
        AppIcon::FoldedInk,
        AppIcon::FoldedPaper,
        AppIcon::Checklist,
    ];

    pub fn slug(self) -> &'static str {
        match self {
            AppIcon::OrigamiF => "origami_f",
            AppIcon::Plane => "plane",
            AppIcon::Stack => "stack",
            AppIcon::Folio => "folio",
            AppIcon::Cascade => "cascade",
            AppIcon::FoldedInk => "folded_ink",
            AppIcon::FoldedPaper => "folded_paper",
            AppIcon::Checklist => "checklist",
        }
    }

    pub fn from_slug(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|icon| icon.slug() == value)
    }

    pub fn label(self) -> &'static str {
        match self {
            AppIcon::OrigamiF => "Origami F",
            AppIcon::Plane => "Paper Plane",
            AppIcon::Stack => "Paper Stack",
            AppIcon::Folio => "Paper Folio",
            AppIcon::Cascade => "Cascade",
            AppIcon::FoldedInk => "Folded Check Ink",
            AppIcon::FoldedPaper => "Folded Check Paper",
            AppIcon::Checklist => "Refined Checklist",
        }
    }

    /// Stable index matching [AppIcon::ALL], used to cache decoded images.
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|icon| *icon == self)
            .unwrap_or_default()
    }

    pub fn bytes(self) -> &'static [u8] {
        match self {
            AppIcon::OrigamiF => include_bytes!("../../../assets/icons/Flowlist-origami_f.png"),
            AppIcon::Plane => include_bytes!("../../../assets/icons/Flowlist-plane.png"),
            AppIcon::Stack => include_bytes!("../../../assets/icons/Flowlist-stack.png"),
            AppIcon::Folio => include_bytes!("../../../assets/icons/Flowlist-folio.png"),
            AppIcon::Cascade => include_bytes!("../../../assets/icons/Flowlist-cascade.png"),
            AppIcon::FoldedInk => include_bytes!("../../../assets/icons/Flowlist-folded_ink.png"),
            AppIcon::FoldedPaper => {
                include_bytes!("../../../assets/icons/Flowlist-folded_paper.png")
            }
            AppIcon::Checklist => include_bytes!("../../../assets/icons/Flowlist-checklist.png"),
        }
    }
}

pub fn apply(icon: AppIcon) {
    #[cfg(target_os = "macos")]
    set_dock_icon(icon.bytes());
    #[cfg(not(target_os = "macos"))]
    let _ = icon;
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
    }

    #[test]
    fn each_icon_embeds_an_image() {
        for icon in AppIcon::ALL {
            assert!(icon.bytes().len() > 1024, "{} icon is empty", icon.slug());
        }
    }
}
