#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Punto de entrada: arranque y composición, sin lógica.
//!
//! La app abre siempre la ventana única estilo Veadotube Mini: el escenario
//! con el avatar es lo que se captura en OBS. No hay overlay separado.
//!
//! En release el binario usa el subsistema `windows`: al abrir el `.exe` no
//! aparece ninguna consola. En debug se conserva para ver los mensajes.

use gpui_kit::*;

use pngtuber_lite::app::AppState;
use pngtuber_lite::features::settings::{Paths, Settings};
use pngtuber_lite::window;

fn main() {
    gpui_kit::application().run(|cx| {
        gpui_kit::init(cx);
        // Los componentes del kit (deslizador, selector de color) usan
        // el tema global: oscuro para que combinen con la interfaz.
        gpui_kit::component::theme::Theme::change(
            gpui_kit::component::theme::ThemeMode::Dark,
            None,
            cx,
        );

        let paths = Paths::discover();
        let settings = Settings::load(&paths);

        let state = cx.new(|cx| AppState::new(cx, paths, settings));
        let _ = window::open_main(state, cx);
    });
}
