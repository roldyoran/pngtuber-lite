//! Assets embebidos: iconos Tabler para el panel de ajustes.
//!
//! GPUI carga `svg().path("icons/...")` a través de un `AssetSource`.
//! Los bytes van con `include_bytes!`: sin `gpui-kit-assets` ni crates nuevas.

use std::borrow::Cow;

use gpui_kit::{AssetSource, SharedString};

/// Assets del binario.
pub struct Embedded;

const ICONS: &[(&str, &[u8])] = &[
    (
        "icons/photo.svg",
        include_bytes!("../assets/icons/photo.svg"),
    ),
    (
        "icons/photo-plus.svg",
        include_bytes!("../assets/icons/photo-plus.svg"),
    ),
    (
        "icons/microphone.svg",
        include_bytes!("../assets/icons/microphone.svg"),
    ),
    (
        "icons/wave-sine.svg",
        include_bytes!("../assets/icons/wave-sine.svg"),
    ),
    (
        "icons/palette.svg",
        include_bytes!("../assets/icons/palette.svg"),
    ),
    (
        "icons/grid-3x3.svg",
        include_bytes!("../assets/icons/grid-3x3.svg"),
    ),
    (
        "icons/layout-sidebar.svg",
        include_bytes!("../assets/icons/layout-sidebar.svg"),
    ),
    (
        "icons/refresh.svg",
        include_bytes!("../assets/icons/refresh.svg"),
    ),
    (
        "icons/check.svg",
        include_bytes!("../assets/icons/check.svg"),
    ),
    (
        "icons/minus.svg",
        include_bytes!("../assets/icons/minus.svg"),
    ),
    ("icons/plus.svg", include_bytes!("../assets/icons/plus.svg")),
    (
        "icons/crosshair.svg",
        include_bytes!("../assets/icons/crosshair.svg"),
    ),
    (
        "icons/eye-off.svg",
        include_bytes!("../assets/icons/eye-off.svg"),
    ),
    (
        "icons/power.svg",
        include_bytes!("../assets/icons/power.svg"),
    ),
    (
        "icons/color-picker.svg",
        include_bytes!("../assets/icons/color-picker.svg"),
    ),
    (
        "icons/chevron-down.svg",
        include_bytes!("../assets/icons/chevron-down.svg"),
    ),
    (
        "icons/chevron-up.svg",
        include_bytes!("../assets/icons/chevron-up.svg"),
    ),
    ("icons/help.svg", include_bytes!("../assets/icons/help.svg")),
    ("icons/x.svg", include_bytes!("../assets/icons/x.svg")),
    (
        "icons/diamond.svg",
        include_bytes!("../assets/icons/diamond.svg"),
    ),
];

impl AssetSource for Embedded {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        Ok(ICONS
            .iter()
            .find(|(name, _)| *name == path)
            .map(|(_, bytes)| Cow::Borrowed(*bytes)))
    }

    fn list(&self, _path: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}
