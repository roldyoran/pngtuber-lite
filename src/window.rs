//! Opciones de las dos ventanas y ciclo de vida del overlay.
//!
//! El overlay es una ventana normal con barra superior nativa (título,
//! minimizar, maximizar y cerrar) y fondo transparente en el área cliente.
//! No se crea al arrancar: nace la primera vez que el usuario pulsa
//! **Mostrar**. Ajustes es una ventana normal, redimensionable, cuya X nativa
//! cierra toda la app (ajustes + overlay); lo mismo ocurre al cerrar el
//! overlay.

use gpui_kit::*;

use crate::app::AppState;
use crate::features::avatar::AvatarView;
use crate::features::settings::{Settings, SettingsView};

/// Título único del overlay, para que OBS lo distinga de ajustes.
pub const AVATAR_TITLE: &str = "PNGTuber Lite · avatar";
/// Título único de la ventana de ajustes.
pub const SETTINGS_TITLE: &str = "PNGTuber Lite · ajustes";

/// Bounds iniciales del avatar: los guardados o centrado en pantalla.
pub fn avatar_bounds(settings: &Settings, cx: &mut App) -> Bounds<Pixels> {
    let window_size = size(px(settings.window.width), px(settings.window.height));
    match (settings.window.x, settings.window.y) {
        (Some(x), Some(y)) => Bounds::new(point(px(x), px(y)), window_size),
        _ => Bounds::centered(None, window_size, cx),
    }
}

/// Ventana del avatar: normal con barra superior nativa y cliente transparente.
///
/// La barra superior muestra `AVATAR_TITLE` con sus botones de minimizar,
/// maximizar y cerrar, y funciona junto a ajustes: cerrar cualquiera de las
/// dos ventanas sale de toda la app. El área cliente sigue siendo
/// transparente para que el escritorio (y OBS) solo vea el PNG.
pub fn avatar_options(bounds: Bounds<Pixels>) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some(AVATAR_TITLE.into()),
            appears_transparent: false,
            traffic_light_position: None,
        }),
        focus: false,
        show: true,
        kind: WindowKind::Normal,
        is_movable: true,
        is_resizable: true,
        is_minimizable: true,
        window_min_size: Some(size(px(120.), px(120.))),
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    }
}

/// Ventana de ajustes: normal, redimensionable y con cierre.
///
/// La X nativa cierra toda la app (ajustes + overlay), igual que el botón
/// **Salir de la app** del pie. El tamaño inicial cabe en pantallas de
/// 1366×768 con la barra superior siempre visible.
pub fn settings_options(bounds: Bounds<Pixels>) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some(SETTINGS_TITLE.into()),
            appears_transparent: false,
            traffic_light_position: None,
        }),
        kind: WindowKind::Normal,
        is_movable: true,
        is_resizable: true,
        is_minimizable: true,
        window_min_size: Some(size(px(560.), px(480.))),
        ..Default::default()
    }
}

/// Bounds iniciales de ajustes: centrados y recortados a la pantalla visible.
///
/// `Bounds::centered` ya recorta al área visible del monitor principal, así
/// que en pantallas pequeñas la ventana nace encajada sin tapar su propia
/// barra superior. Se usa un alto comedido (620 px) para dejar aire arriba y
/// abajo incluso en 1366×768.
pub fn settings_bounds(cx: &mut App) -> Bounds<Pixels> {
    Bounds::centered(None, size(px(980.), px(620.)), cx)
}

/// Abre ajustes o reactiva la ventana si ya existe.
pub fn open_settings(state: Entity<AppState>, cx: &mut App) -> anyhow::Result<()> {
    let settings_window = state.read(cx).settings_window;
    let already_open = settings_window.is_some_and(|handle| {
        handle
            .update(cx, |_, window, _| window.activate_window())
            .is_ok()
    });
    if already_open {
        return Ok(());
    }

    let bounds = settings_bounds(cx);
    let view_state = state.clone();
    let handle = cx.open_window(settings_options(bounds), move |_, cx| {
        cx.new(|cx| SettingsView::new(view_state, cx))
    })?;
    let handle: AnyWindowHandle = handle.into();
    // La X nativa, `Alt+F4` y el menú del sistema cierran toda la app
    // (ajustes + overlay), igual que **Salir de la app**.
    let _ = handle.update(cx, |_, window, cx| {
        window.on_window_should_close(cx, |_, cx| {
            cx.quit();
            true
        });
        window.set_window_title(SETTINGS_TITLE);
        crate::win32::set_window_icon(window);
    });
    state.update(cx, |state, _| state.settings_window = Some(handle));
    Ok(())
}

/// Crea el overlay la primera vez o lo devuelve a su última posición.
///
/// Mientras no se llame a esta función no existe ninguna ventana transparente:
/// el primer arranque solo enseña la previsualización de ajustes.
pub fn show_avatar_overlay(state: &Entity<AppState>, cx: &mut App) {
    let (existing, settings, topmost, ready) = {
        let state = state.read(cx);
        (
            state.avatar_window,
            state.settings.clone(),
            state.settings.window.always_on_top,
            state.avatar_closed.is_some() || state.avatar_open.is_some(),
        )
    };

    if let Some(handle) = existing {
        let _ = handle.update(cx, |_, window, _| {
            crate::win32::show(window);
            crate::win32::raise(window);
        });
        state.update(cx, |state, cx| {
            state.avatar_parked = false;
            cx.notify();
        });
        return;
    }
    if !ready {
        return;
    }

    let bounds = avatar_bounds(&settings, cx);
    let view_state = state.clone();
    let view = cx.new(|cx| AvatarView::new(view_state, cx));
    let Ok(handle) = cx.open_window(avatar_options(bounds), move |_, _| view) else {
        return;
    };
    let handle: AnyWindowHandle = handle.into();
    state.update(cx, |state, cx| {
        state.avatar_window = Some(handle);
        state.avatar_parked = false;
        cx.notify();
    });
    let _ = handle.update(cx, |_, window, cx| {
        // La X nativa del overlay también cierra toda la app.
        window.on_window_should_close(cx, |_, cx| {
            cx.quit();
            true
        });
        window.set_window_title(AVATAR_TITLE);
        crate::win32::set_window_icon(window);
        crate::win32::prepare_capture(window);
        crate::win32::set_topmost(window, topmost);
        crate::win32::remember_origin(window);
        crate::win32::raise(window);
    });
}

/// Redimensiona el overlay con los valores ya persistidos.
pub fn resize_avatar(state: &Entity<AppState>, cx: &mut App) {
    let (handle, window_size) = {
        let state = state.read(cx);
        (
            state.avatar_window,
            size(
                px(state.settings.window.width),
                px(state.settings.window.height),
            ),
        )
    };

    if let Some(handle) = handle {
        let _ = handle.update(cx, |_, window, _| window.resize(window_size));
    }
}

/// Saca el avatar de todos los monitores sin dejar de renderizar.
pub fn park_avatar(state: &Entity<AppState>, cx: &mut App) {
    let handle = state.read(cx).avatar_window;
    if let Some(handle) = handle {
        let _ = handle.update(cx, |_, window, _| crate::win32::park(window));
        state.update(cx, |state, cx| {
            state.avatar_parked = true;
            cx.notify();
        });
    }
}

/// Devuelve el avatar a su última posición visible; lo crea si no existe.
pub fn show_avatar(state: &Entity<AppState>, cx: &mut App) {
    if state.read(cx).avatar_window.is_none() {
        show_avatar_overlay(state, cx);
        return;
    }
    let handle = state.read(cx).avatar_window;
    if let Some(handle) = handle {
        let _ = handle.update(cx, |_, window, _| {
            crate::win32::show(window);
            crate::win32::raise(window);
        });
        state.update(cx, |state, cx| {
            state.avatar_parked = false;
            cx.notify();
        });
    }
}
