//! Ventana única de la aplicación, estilo Veadotube Mini.
//!
//! Todo ocurre en una sola ventana transparente: escenario con el avatar
//! a pantalla completa del área cliente, paneles de configuración flotando
//! por encima y botón para ocultar la interfaz. Sin overlay separado: con
//! la interfaz oculta, lo que se captura en OBS es solo el personaje
//! (fondo transparente o chroma + `Chroma Key`).

use gpui_kit::*;

use crate::app::AppState;
use crate::features::settings::SettingsView;

/// Título único de la ventana, para distinguirla en OBS.
pub const MAIN_TITLE: &str = "PNGTuber Lite";
/// Tamaño inicial de la ventana única. Cabe en 1366×768 con aire para
/// la barra superior.
pub fn main_bounds(cx: &mut App) -> Bounds<Pixels> {
    Bounds::centered(None, size(px(1120.), px(700.)), cx)
}

pub fn main_options(bounds: Bounds<Pixels>) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some(MAIN_TITLE.into()),
            appears_transparent: false,
            traffic_light_position: None,
        }),
        kind: WindowKind::Normal,
        is_movable: true,
        is_resizable: true,
        is_minimizable: true,
        window_min_size: Some(size(px(900.), px(600.))),
        // Transparente por píxel: los paneles flotan sobre el escenario y,
        // con la interfaz oculta, en OBS solo sale el personaje.
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    }
}

/// Abre la ventana única o la reactiva si ya existe (por ejemplo, tras
/// minimizarla desde la barra de tareas).
pub fn open_main(state: Entity<AppState>, cx: &mut App) -> anyhow::Result<()> {
    let already_open = state.read(cx).main_window.is_some_and(|handle| {
        handle
            .update(cx, |_, window, _| window.activate_window())
            .is_ok()
    });
    if already_open {
        return Ok(());
    }

    let bounds = main_bounds(cx);
    let view_state = state.clone();
    let handle = cx.open_window(main_options(bounds), move |_, cx| {
        cx.new(|cx| SettingsView::new(view_state, cx))
    })?;
    let handle: AnyWindowHandle = handle.into();
    let _ = handle.update(cx, |_, window, cx| {
        // La X nativa cierra toda la app, igual que **Salir de la app**.
        window.on_window_should_close(cx, |_, cx| {
            cx.quit();
            true
        });
        window.set_window_title(MAIN_TITLE);
        crate::win32::set_window_icon(window);
    });
    state.update(cx, |state, _| state.main_window = Some(handle));
    Ok(())
}

/// Aplica "siempre visible" a la ventana única.
pub fn apply_topmost(state: &Entity<AppState>, cx: &mut App) {
    let (handle, topmost) = {
        let state = state.read(cx);
        (state.main_window, state.settings.window.always_on_top)
    };
    if let Some(handle) = handle {
        let _ = handle.update(cx, |_, window, _| {
            crate::win32::set_topmost(window, topmost);
        });
    }
}
