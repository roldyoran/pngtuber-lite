//! Ventana única estilo Veadotube Mini: escenario + barras laterales.
//!
//! Todo ocurre en una sola pantalla: a la izquierda la barra de escena
//! (micrófono, rejilla, fondo, encuadre y ayuda), en el centro el escenario
//! con el avatar —lo que se ve es lo que sale en OBS— y a la derecha el
//! panel de estado, micrófono, sensibilidad y escena. Sin overlay separado,
//! sin mostrar/ocultar: el avatar se arrastra directo en el escenario y la
//! rueda ajusta su tamaño.
//!
//! Sin botón "Guardar": cada control confirma su cambio, lo persiste y avisa
//! al resto de la aplicación. Todos los controles son piezas de
//! `shared::ui`; no hay componentes de terceros.

use std::time::Duration;

use gpui_kit::*;

use crate::app::AppState;
use crate::features::audio::AudioStatus;
use crate::features::audio::Vad;
use crate::features::audio::devices::DeviceEntry;
use crate::features::avatar::{self, AvatarSlot};
use crate::features::settings::{Settings, StageBackground, StageSettings};
use crate::shared::ui;

const MAX_DEVICE_ROWS: usize = 4;
/// Escala visible del medidor, en dBFS.
const METER_FLOOR_DB: f32 = -60.0;
/// Refresco de los medidores mientras la ventana existe.
const METER_FRAME: Duration = Duration::from_millis(45);
/// Pausa del ticker cuando el audio no está capturando.
const METER_IDLE_FRAME: Duration = Duration::from_millis(500);
/// Tamaño base del avatar a escala 1.0, en píxeles lógicos.
const AVATAR_BASE: f32 = 320.0;

pub struct SettingsView {
    state: Entity<AppState>,
    right_scroll: ScrollHandle,
    /// Nivel suavizado que se dibuja; el audio solo guarda el instantáneo.
    display_db: f32,
    /// Arrastre del avatar en curso: última posición del cursor.
    avatar_drag: Option<Point<Pixels>>,
    /// Muestra la ayuda de OBS sobre el escenario.
    show_help: bool,
    /// La interfaz flota sobre el escenario. Oculta, solo queda el avatar
    /// para que OBS capture únicamente al personaje.
    show_ui: bool,
    #[allow(dead_code)]
    observed: Subscription,
    #[allow(dead_code)]
    ticker: Task<()>,
}

impl SettingsView {
    pub fn new(state: Entity<AppState>, cx: &mut Context<Self>) -> Self {
        let observed = cx.observe(&state, |_, _, cx| cx.notify());
        let ticker = cx.spawn(async move |this, cx| {
            loop {
                let running = this
                    .update(cx, |view, cx| {
                        matches!(view.state.read(cx).audio_status, AudioStatus::Running(_))
                    })
                    .unwrap_or(false);
                if !running {
                    // Sin captura: fijar el suelo una sola vez y dormir largo.
                    let alive = this
                        .update(cx, |view, cx| {
                            if view.display_db.to_bits() != METER_FLOOR_DB.to_bits() {
                                view.display_db = METER_FLOOR_DB;
                                cx.notify();
                            }
                        })
                        .is_ok();
                    if !alive {
                        break;
                    }
                    cx.background_executor().timer(METER_IDLE_FRAME).await;
                    continue;
                }
                cx.background_executor().timer(METER_FRAME).await;
                let alive = this
                    .update(cx, |view, cx| {
                        let instant = view.state.read(cx).level_db();
                        if view.push_level(instant) {
                            cx.notify();
                        }
                    })
                    .is_ok();
                if !alive {
                    break;
                }
            }
        });

        Self {
            state,
            right_scroll: ScrollHandle::new(),
            display_db: METER_FLOOR_DB,
            avatar_drag: None,
            show_help: false,
            show_ui: true,
            observed,
            ticker,
        }
    }

    /// Suaviza la caída de los medidores; las subidas se ven al instante.
    /// Devuelve `true` solo cuando el valor dibujado cambió lo suficiente.
    fn push_level(&mut self, instant: f32) -> bool {
        let instant = if instant.is_finite() {
            instant.clamp(METER_FLOOR_DB, 0.0)
        } else {
            METER_FLOOR_DB
        };
        let previous = self.display_db;
        if instant >= self.display_db {
            self.display_db = instant;
        } else {
            self.display_db += (instant - self.display_db) * 0.22;
        }
        (self.display_db - previous).abs() > 0.25
    }

    fn update_state(&self, cx: &mut Context<Self>, update: impl FnOnce(&mut AppState)) {
        self.state.update(cx, |state, cx| {
            update(state);
            cx.notify();
        });
    }

    fn refresh_devices(&self, cx: &mut Context<Self>) {
        self.update_state(cx, |state| state.refresh_devices());
    }

    fn pick_png(&mut self, slot: AvatarSlot, cx: &mut Context<Self>) {
        let paths = self.state.read(cx).paths.clone();
        let Some(source) = rfd::FileDialog::new()
            .add_filter("PNG", &["png"])
            .pick_file()
        else {
            return;
        };

        match avatar::import_png(&paths, &source, slot) {
            Ok(relative) => {
                self.update_state(cx, move |state| state.set_avatar(slot, relative));
            }
            Err(error) => {
                let message = format!("{error:#}");
                self.update_state(cx, move |state| {
                    state.storage_error = Some(message);
                });
            }
        }
    }

    fn apply_topmost(&self, topmost: bool, cx: &mut Context<Self>) {
        let handle = self.state.read(cx).main_window;
        if let Some(handle) = handle {
            let _ = handle.update(cx, |_, window, _| {
                crate::win32::set_topmost(window, topmost);
            });
        }
    }

    /// Muestra u oculta toda la interfaz. Oculta solo queda el avatar:
    /// es lo que captura OBS. No se persiste: siempre arranca visible.
    fn toggle_ui(&mut self, cx: &mut Context<Self>) {
        self.show_ui = !self.show_ui;
        cx.notify();
    }

    /// Barra superior flotante: marca, estado y ocultar interfaz.
    fn top_bar(&self, cx: &mut Context<Self>) -> Div {
        let (state_text, state_color) = {
            let state = self.state.read(cx);
            match &state.audio_status {
                AudioStatus::Running(_) if state.mouth_open => ("HABLANDO", ui::success()),
                AudioStatus::Running(_) => ("SILENCIO", ui::faint()),
                AudioStatus::Starting => ("CONECTANDO", ui::warning()),
                AudioStatus::Error(_) => ("ERROR", ui::danger()),
                AudioStatus::Stopped => ("APAGADO", ui::faint()),
            }
        };

        div()
            .absolute()
            .top(px(12.))
            .left(px(88.))
            .right(px(336.))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_3()
            .px(px(12.))
            .py(px(8.))
            .rounded_lg()
            .bg(ui::panel_float())
            .border_1()
            .border_color(ui::border())
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .min_w_0()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .flex_shrink_0()
                            .w(px(24.))
                            .h(px(24.))
                            .rounded_md()
                            .bg(ui::primary())
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(ui::primary_fg())
                            .child("P"),
                    )
                    .child(ui::chip("estado #1", ui::muted()))
                    .child(ui::chip(state_text, state_color)),
            )
            .child(
                ui::ghost_button("hide-ui", "Ocultar interfaz").on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, _, cx| this.toggle_ui(cx)),
                ),
            )
    }

    fn left_rail(&self, settings: &Settings, cx: &mut Context<Self>) -> Div {
        let mic_on = settings.audio.enabled;
        let grid_on = settings.stage.show_grid;

        div()
            .absolute()
            .left(px(12.))
            .top(px(12.))
            .flex()
            .flex_col()
            .items_center()
            .gap_2()
            .w(px(72.))
            .py(px(8.))
            .rounded_lg()
            .bg(ui::panel_float())
            .border_1()
            .border_color(ui::border())
            .child(
                ui::rail_button("rail-mic", "M", "MIC", mic_on).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, _, cx| {
                        let next = !this.state.read(cx).settings.audio.enabled;
                        this.update_state(cx, move |state| {
                            state.set_audio_enabled(next);
                        });
                    }),
                ),
            )
            .child(
                ui::rail_button("rail-grid", "#", "REJILLA", grid_on).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, _, cx| {
                        let next = !this.state.read(cx).settings.stage.show_grid;
                        this.update_state(cx, move |state| state.set_show_grid(next));
                    }),
                ),
            )
            .child(
                ui::rail_button("rail-bg", "B", settings.stage.background.title(), true)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _: &MouseDownEvent, _, cx| {
                            this.update_state(cx, |state| state.cycle_stage_background());
                        }),
                    ),
            )
            .child(
                ui::rail_button("rail-fit", "C", "CENTRAR", false).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, _, cx| {
                        this.update_state(cx, |state| state.reset_avatar_view());
                    }),
                ),
            )
            .child(
                ui::rail_button("rail-help", "?", "AYUDA", self.show_help).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, _, cx| {
                        this.show_help = !this.show_help;
                        cx.notify();
                    }),
                ),
            )
    }

    fn stage_background_color(stage: &StageSettings) -> Rgba {
        match stage.background {
            StageBackground::Transparent => rgba(0x00000000),
            StageBackground::Green => ui::chroma_green(),
            StageBackground::Blue => ui::chroma_blue(),
            StageBackground::Magenta => ui::chroma_magenta(),
            StageBackground::Dark => ui::stage_dark(),
            StageBackground::Checker => ui::stage_dark(),
            StageBackground::Custom => rgb(custom_hex(stage)),
        }
    }

    /// Escenario a pantalla completa: fondo, rejilla y avatar arrastrable.
    /// La interfaz flota por encima; clic derecho la oculta o la muestra.
    fn stage(&self, cx: &mut Context<Self>) -> Div {
        let (settings, mouth_open, closed, open) = {
            let state = self.state.read(cx);
            (
                state.settings.clone(),
                state.mouth_open,
                state.avatar_closed.clone(),
                state.avatar_open.clone(),
            )
        };
        let image = if mouth_open { open } else { closed };

        let side = (AVATAR_BASE * settings.stage.scale).round().max(48.0);
        let offset_x = settings.stage.offset_x;
        let offset_y = settings.stage.offset_y;

        let mut stage = div()
            .absolute()
            .top(px(0.))
            .left(px(0.))
            .w_full()
            .h_full()
            .overflow_hidden()
            .bg(Self::stage_background_color(&settings.stage));

        if settings.stage.background == StageBackground::Checker {
            stage = stage.child(ui::checkerboard(14, 9));
        }
        if settings.stage.show_grid {
            stage = stage.child(ui::stage_grid(12, 8));
        }

        // Avatar centrado con su desplazamiento; al final para quedar encima.
        let mut center = div()
            .absolute()
            .top(px(0.))
            .left(px(0.))
            .w_full()
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                let Some(last) = this.avatar_drag else {
                    return;
                };
                if event.pressed_button != Some(MouseButton::Left) {
                    return;
                }
                let dx = f32::from(event.position.x) - f32::from(last.x);
                let dy = f32::from(event.position.y) - f32::from(last.y);
                if dx == 0.0 && dy == 0.0 {
                    return;
                }
                this.avatar_drag = Some(event.position);
                this.state.update(cx, |state, cx| {
                    state.move_avatar_live(dx, dy);
                    cx.notify();
                });
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| {
                    if this.avatar_drag.take().is_some() {
                        this.state.update(cx, |state, _| state.persist());
                    }
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| {
                    if this.avatar_drag.take().is_some() {
                        this.state.update(cx, |state, _| state.persist());
                    }
                }),
            )
            // Clic derecho: oculta la interfaz (o la devuelve). Con la
            // interfaz oculta, OBS captura solo al personaje.
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _: &MouseDownEvent, _, cx| this.toggle_ui(cx)),
            )
            .on_scroll(cx.listener(|this, event: &ScrollEvent, _, cx| {
                let delta = match event.delta {
                    ScrollDelta::Pixels(point) => f32::from(point.y),
                    ScrollDelta::Lines(point) => point.y * 30.0,
                };
                if delta == 0.0 {
                    return;
                }
                let scale = this.state.read(cx).settings.stage.scale;
                let next = (scale * (1.0 + delta * 0.001)).clamp(0.2, 4.0);
                this.update_state(cx, move |state| state.set_avatar_scale(next));
            }));

        let mut avatar = div()
            .relative()
            .left(px(offset_x))
            .top(px(offset_y))
            .cursor_move()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _, _| {
                    this.avatar_drag = Some(event.position);
                }),
            );
        if let Some(image) = image {
            avatar = avatar.child(
                img(image)
                    .w(px(side))
                    .h(px(side))
                    .object_fit(ObjectFit::Contain),
            );
        } else {
            avatar = avatar.child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_2()
                    .p(px(24.))
                    .rounded_lg()
                    .bg(rgba(0x00000088))
                    .child(ui::section_label("sin PNG"))
                    .child(
                        div()
                            .text_xs()
                            .text_center()
                            .text_color(ui::fg())
                            .child("Importá boca cerrada y abierta en Estado #1 →"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_center()
                            .text_color(ui::faint())
                            .child("Arrastrá aquí para mover · rueda para el tamaño"),
                    ),
            );
        }
        center = center.child(avatar);
        stage = stage.child(center);
        stage
    }

    fn obs_help(&self, cx: &mut Context<Self>) -> Div {
        div()
            .absolute()
            .top(px(0.))
            .left(px(0.))
            .w_full()
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(0x000000aa))
            .child(
                ui::card()
                    .w(px(340.))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .px(px(16.))
                            .py(px(12.))
                            .child(ui::label("Capturar en OBS"))
                            .child(ui::icon_button("help-close", "×").on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _: &MouseDownEvent, _, cx| {
                                    this.show_help = false;
                                    cx.notify();
                                }),
                            )),
                    )
                    .child(ui::divider())
                    .child(
                        ui::card_body()
                            .gap_2()
                            .child(ui::hint("1 · Fuente → Captura de ventana (método WGC)."))
                            .child(ui::hint("2 · Ventana: PNGTuber Lite + Client Area."))
                            .child(ui::hint(
                                "3 · Ocultá la interfaz: en OBS solo sale el personaje.",
                            ))
                            .child(ui::hint(
                                "4 · Transparente no necesita Chroma Key; con verde, azul, magenta o personalizado agregá el filtro.",
                            ))
                            .child(ui::hint(
                                "Lo que ves en el escenario es lo que sale: arrastrá el avatar y usá la rueda para el tamaño.",
                            )),
                    ),
            )
    }

    fn right_panel(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let (settings, mouth_open, status, audio_error, devices, devices_error, storage_error) = {
            let state = self.state.read(cx);
            (
                state.settings.clone(),
                state.mouth_open,
                state.audio_status.clone(),
                state.audio_error.clone(),
                state.devices.clone(),
                state.devices_error.clone(),
                state.storage_error.clone(),
            )
        };

        let mut sections = div()
            .flex()
            .flex_col()
            .gap_6()
            .w_full()
            .p(px(16.))
            .child(self.state_section(&settings, cx))
            .child(Self::audio_section(
                &settings,
                &devices,
                devices_error.as_deref(),
                &status,
                audio_error.as_deref(),
                cx,
            ))
            .child(self.sensitivity_section(&settings, &status, mouth_open, cx))
            .child(self.scene_section(&settings, cx))
            .child(self.interface_section(cx));
        if let Some(message) = storage_error {
            sections = sections.child(div().text_xs().text_color(ui::danger()).child(message));
        }

        div()
            .id("right-panel")
            .absolute()
            .top(px(12.))
            .right(px(12.))
            .bottom(px(12.))
            .w(px(320.))
            .rounded_lg()
            .bg(ui::panel_float())
            .border_1()
            .border_color(ui::border())
            .overflow_hidden()
            .child(
                div()
                    .id("right-panel-body")
                    .w_full()
                    .h_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.right_scroll)
                    .child(sections),
            )
    }

    /// Estado #1: las dos imágenes que se alternan al hablar, con miniatura.
    fn state_section(&self, settings: &Settings, cx: &mut Context<Self>) -> Div {
        let (closed_thumb, open_thumb) = {
            let state = self.state.read(cx);
            (state.avatar_closed.clone(), state.avatar_open.clone())
        };

        ui::section(
            "Estado #1",
            "Boca cerrada y abierta. Clic en Elegir para cambiar cada PNG.",
        )
        .child(
            ui::card()
                .p(px(6.))
                .child(Self::avatar_row(
                    AvatarSlot::Closed,
                    settings.avatar.closed.as_deref(),
                    closed_thumb,
                    cx,
                ))
                .child(ui::divider())
                .child(Self::avatar_row(
                    AvatarSlot::Open,
                    settings.avatar.open.as_deref(),
                    open_thumb,
                    cx,
                )),
        )
    }

    fn avatar_thumb(image: Option<std::sync::Arc<Image>>) -> Div {
        let mut box_ = div()
            .flex()
            .items_center()
            .justify_center()
            .w(px(40.))
            .h(px(40.))
            .rounded_md()
            .bg(ui::muted_bg())
            .border_1()
            .border_color(ui::border())
            .overflow_hidden();
        if let Some(image) = image {
            box_ = box_.child(
                img(image)
                    .w(px(36.))
                    .h(px(36.))
                    .object_fit(ObjectFit::Contain),
            );
        } else {
            box_ = box_.child(div().text_xs().text_color(ui::faint()).child("PNG"));
        }
        box_
    }

    fn avatar_row(
        slot: AvatarSlot,
        current: Option<&str>,
        thumb: Option<std::sync::Arc<Image>>,
        cx: &mut Context<Self>,
    ) -> Div {
        let file = current
            .map(|path| path.rsplit('/').next().unwrap_or(path).to_string())
            .unwrap_or_else(|| "Sin imagen".to_string());
        let pick_id = match slot {
            AvatarSlot::Closed => "pick-closed",
            AvatarSlot::Open => "pick-open",
        };

        ui::row()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .flex_1()
                    .min_w_0()
                    .child(Self::avatar_thumb(thumb))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .min_w_0()
                            .child(ui::label(slot.title()))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(ui::faint())
                                    .truncate()
                                    .child(file),
                            ),
                    ),
            )
            .child(ui::button(pick_id, "Elegir").on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, _window, cx| this.pick_png(slot, cx)),
            ))
    }

    fn audio_section(
        settings: &Settings,
        devices: &[DeviceEntry],
        devices_error: Option<&str>,
        status: &AudioStatus,
        audio_error: Option<&str>,
        cx: &mut Context<Self>,
    ) -> Div {
        let enabled = settings.audio.enabled;

        let mut device_list = div().flex().flex_col().p(px(6.));
        device_list = device_list.child(Self::device_row(
            "device-default".to_string(),
            None,
            "Predeterminado del sistema".to_string(),
            settings.audio.device_id.is_none(),
            cx,
        ));
        for (index, entry) in devices.iter().take(MAX_DEVICE_ROWS).enumerate() {
            let selected = settings.audio.device_id.as_deref() == Some(entry.id.as_str());
            device_list = device_list.child(Self::device_row(
                format!("device-{index}"),
                Some(entry.id.clone()),
                entry.name.clone(),
                selected,
                cx,
            ));
        }
        if devices.is_empty() {
            device_list = device_list.child(
                div()
                    .px(px(10.))
                    .py(px(8.))
                    .text_xs()
                    .text_color(ui::faint())
                    .child(if devices_error.is_some() {
                        "No se encontraron micrófonos."
                    } else {
                        "Buscando micrófonos…"
                    }),
            );
        }

        let (status_text, status_color) = match status {
            AudioStatus::Stopped => ("Detección desactivada".to_string(), ui::faint()),
            AudioStatus::Starting => ("Conectando con el micrófono…".to_string(), ui::warning()),
            AudioStatus::Running(name) => (name.clone(), ui::success()),
            AudioStatus::Error(message) => (message.clone(), ui::danger()),
        };

        let mut card = ui::card()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .p(px(16.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(ui::label("Micrófono"))
                            .child(ui::hint("Abre la boca cuando superas el umbral.")),
                    )
                    .child(ui::switch("audio-enabled", enabled).on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _: &MouseDownEvent, _, cx| {
                            let next = !this.state.read(cx).settings.audio.enabled;
                            this.update_state(cx, move |state| {
                                state.set_audio_enabled(next);
                            });
                        }),
                    )),
            )
            .child(ui::divider())
            .child(device_list)
            .child(ui::divider())
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .px(px(16.))
                    .py(px(12.))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .min_w_0()
                            .child(ui::status_dot(status_color))
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_xs()
                                    .text_color(status_color)
                                    .child(status_text),
                            ),
                    )
                    .child(
                        ui::ghost_button("refresh-devices", "Actualizar").on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _: &MouseDownEvent, _, cx| this.refresh_devices(cx)),
                        ),
                    ),
            );

        if let Some(message) = audio_error {
            card = card.child(ui::notice(message.to_string(), ui::warning()).child(
                ui::ghost_button("dismiss-audio-error", "Descartar").on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, _, cx| {
                        this.update_state(cx, |state| state.clear_audio_error());
                    }),
                ),
            ));
        }

        if let Some(message) = devices_error {
            card = card.child(ui::notice(message.to_string(), ui::danger()));
        }

        if devices.len() > MAX_DEVICE_ROWS {
            let hidden = devices.len() - MAX_DEVICE_ROWS;
            card = card.child(
                div()
                    .px(px(16.))
                    .pb(px(12.))
                    .text_xs()
                    .text_color(ui::faint())
                    .child(format!("{hidden} micrófonos más no listados")),
            );
        }

        ui::section("Micrófono", "Entrada de voz y dispositivo.").child(card)
    }

    fn device_row(
        row_id: String,
        id: Option<String>,
        name: String,
        selected: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        ui::list_row(row_id, selected)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .flex_1()
                    .min_w_0()
                    .child(ui::radio(selected))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_sm()
                            .text_color(if selected { ui::fg() } else { ui::muted() })
                            .child(name),
                    ),
            )
            .child(if selected {
                ui::chip("ACTIVO", ui::success())
            } else {
                div()
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                    let id = id.clone();
                    this.update_state(cx, move |state| state.set_device(id.clone()));
                }),
            )
    }

    fn sensitivity_section(
        &self,
        settings: &Settings,
        status: &AudioStatus,
        mouth_open: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let value = settings.audio.sensitivity;
        let threshold = Vad::threshold_db(value);
        let running = matches!(status, AudioStatus::Running(_));
        let level = if running {
            db_fraction(self.display_db)
        } else {
            0.0
        };
        let threshold_fraction = db_fraction(threshold);
        let db_text = if running {
            format_db(self.display_db)
        } else {
            "—".to_string()
        };
        let (state_text, state_color) = match status {
            AudioStatus::Running(_) if mouth_open => ("HABLANDO", ui::success()),
            AudioStatus::Running(_) => ("SILENCIO", ui::faint()),
            AudioStatus::Starting => ("CONECTANDO", ui::warning()),
            AudioStatus::Error(_) => ("ERROR", ui::danger()),
            AudioStatus::Stopped => ("APAGADO", ui::faint()),
        };

        let lower = value.saturating_sub(5);
        let higher = value.saturating_add(5).min(100);

        let mut presets = ui::segmented();
        for (label, preset) in [("Baja", 25_u8), ("Media", 55), ("Alta", 80)] {
            presets = presets.child(
                ui::segment(("preset", preset as usize), label, value == preset).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                        this.update_state(cx, move |state| state.set_sensitivity(preset));
                    }),
                ),
            );
        }

        ui::section(
            "Sensibilidad",
            "El umbral marca el punto exacto en que se abre la boca.",
        )
        .child(
            ui::card().child(
                ui::card_body()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .child(
                                div()
                                    .text_lg()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(if mouth_open {
                                        ui::success()
                                    } else {
                                        ui::fg()
                                    })
                                    .child(db_text),
                            )
                            .child(ui::chip(state_text, state_color)),
                    )
                    .child(ui::meter(level, threshold_fraction, mouth_open))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(ui::hint("−60 dB"))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_1()
                                    .child(ui::status_dot(ui::warning()))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(ui::warning())
                                            .child(format!("Umbral {}", format_db(threshold))),
                                    ),
                            )
                            .child(ui::hint("0 dB")),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(ui::label("Umbral manual"))
                            .child(Self::threshold_slider(threshold_fraction, cx))
                            .child(ui::hint(
                                "Tocá la barra para poner el umbral justo donde veas tu voz.",
                            )),
                    )
                    .child(ui::divider())
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .child(ui::icon_button("sensitivity-down", "−").on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                                            this.update_state(cx, move |state| {
                                                state.set_sensitivity(lower);
                                            });
                                        }),
                                    ))
                                    .child(ui::value_badge(format!("{value} / 100")))
                                    .child(ui::icon_button("sensitivity-up", "+").on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                                            this.update_state(cx, move |state| {
                                                state.set_sensitivity(higher);
                                            });
                                        }),
                                    )),
                            ),
                    )
                    .child(presets)
                    .child(ui::hint(
                        "Hablá y mirá el escenario: la barra lateral se llena en verde y la boca se abre al pasar el umbral.",
                    )),
            ),
        )
    }

    fn scene_section(&self, settings: &Settings, cx: &mut Context<Self>) -> Div {
        let background = settings.stage.background;
        let show_grid = settings.stage.show_grid;
        let topmost = settings.window.always_on_top;
        let percent = (settings.stage.scale * 100.0).round() as i32;
        let smaller = (settings.stage.scale - 0.1).clamp(0.2, 4.0);
        let bigger = (settings.stage.scale + 0.1).clamp(0.2, 4.0);

        let mut bg_list = div()
            .flex()
            .flex_col()
            .rounded_md()
            .border_1()
            .border_color(ui::border())
            .overflow_hidden();
        for option in StageBackground::ALL {
            bg_list = bg_list.child(Self::background_row(
                option,
                background == option,
                &settings.stage,
                cx,
            ));
        }

        ui::section(
            "Escena",
            "Fondo para chroma en OBS, rejilla y encuadre del avatar.",
        )
        .child(
            ui::card().child(
                ui::card_body()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(ui::label("Fondo del escenario"))
                            .child(bg_list)
                            .child(ui::hint(
                                "Verde, azul, magenta y personalizado se recortan con Chroma Key.",
                            )),
                    )
                    .child(ui::divider())
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(ui::label("Color personalizado"))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_3()
                                    .child(
                                        div()
                                            .w(px(40.))
                                            .h(px(40.))
                                            .flex_shrink_0()
                                            .rounded_md()
                                            .border_1()
                                            .border_color(ui::border())
                                            .bg(rgb(custom_hex(&settings.stage))),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap_2()
                                            .flex_1()
                                            .min_w_0()
                                            .child(ui::value_badge(format!(
                                                "#{:02X}{:02X}{:02X}",
                                                settings.stage.custom_r,
                                                settings.stage.custom_g,
                                                settings.stage.custom_b
                                            )))
                                            .child(
                                                ui::button("pick-color", "Elegir…").on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(
                                                        |this, _: &MouseDownEvent, _, cx| {
                                                            this.update_state(cx, |state| {
                                                                state.pick_custom_color()
                                                            });
                                                        },
                                                    ),
                                                ),
                                            ),
                                    ),
                            )
                            .child(Self::channel_stepper(
                                "Rojo",
                                settings.stage.custom_r,
                                0,
                                cx,
                            ))
                            .child(Self::channel_stepper(
                                "Verde",
                                settings.stage.custom_g,
                                1,
                                cx,
                            ))
                            .child(Self::channel_stepper(
                                "Azul",
                                settings.stage.custom_b,
                                2,
                                cx,
                            )),
                    )
                    .child(ui::divider())
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap_4()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(ui::label("Rejilla"))
                                    .child(ui::hint("Guía para centrar al avatar.")),
                            )
                            .child(ui::switch("show-grid", show_grid).on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _: &MouseDownEvent, _, cx| {
                                    let next = !this.state.read(cx).settings.stage.show_grid;
                                    this.update_state(cx, move |state| {
                                        state.set_show_grid(next);
                                    });
                                }),
                            )),
                    )
                    .child(ui::divider())
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(ui::label("Tamaño"))
                                    .child(ui::hint("También con la rueda sobre el avatar.")),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .child(ui::icon_button("zoom-down", "−").on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                                            this.update_state(cx, move |state| {
                                                state.set_avatar_scale(smaller);
                                            });
                                        }),
                                    ))
                                    .child(ui::value_badge(format!("{percent} %")))
                                    .child(ui::icon_button("zoom-up", "+").on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                                            this.update_state(cx, move |state| {
                                                state.set_avatar_scale(bigger);
                                            });
                                        }),
                                    )),
                            ),
                    )
                    .child(
                        ui::button("reset-view", "Centrar avatar")
                            .w_full()
                            .justify_center()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _: &MouseDownEvent, _, cx| {
                                    this.update_state(cx, |state| state.reset_avatar_view());
                                }),
                            ),
                    )
                    .child(ui::hint("Arrastrá el avatar en el escenario para moverlo."))
                    .child(ui::divider())
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap_4()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(ui::label("Siempre visible"))
                                    .child(ui::hint("Por encima de las demás ventanas.")),
                            )
                            .child(ui::switch("always-on-top", topmost).on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _: &MouseDownEvent, _, cx| {
                                    let next = !this.state.read(cx).settings.window.always_on_top;
                                    this.update_state(cx, move |state| {
                                        state.set_always_on_top(next);
                                    });
                                    this.apply_topmost(next, cx);
                                }),
                            )),
                    ),
            ),
        )
    }

    /// Ocultar la interfaz y salir: lo que deja solo al personaje en OBS.
    fn interface_section(&self, cx: &mut Context<Self>) -> Div {
        ui::section("Interfaz", "Oculta para que OBS capture solo al personaje.").child(
            ui::card().child(
                ui::card_body()
                    .child(
                        ui::button("hide-ui-panel", "Ocultar interfaz")
                            .w_full()
                            .justify_center()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _: &MouseDownEvent, _, cx| this.toggle_ui(cx)),
                            ),
                    )
                    .child(ui::hint(
                        "Clic derecho en el escenario también la oculta o la muestra.",
                    ))
                    .child(ui::divider())
                    .child(
                        ui::destructive_button("quit-app", "Salir de la app")
                            .w_full()
                            .justify_center()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|_, _: &MouseDownEvent, _, cx| cx.quit()),
                            ),
                    ),
            ),
        )
    }

    /// Fila del selector de fondo: muestra, nombre y estado. En lista
    /// vertical no hay textos que se rompan por ancho.
    fn background_row(
        option: StageBackground,
        selected: bool,
        stage: &StageSettings,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        ui::list_row(("bg-row", option as usize), selected)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .flex_1()
                    .min_w_0()
                    .child(Self::background_dot(option, stage))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_sm()
                            .text_color(if selected { ui::fg() } else { ui::muted() })
                            .child(option.title()),
                    ),
            )
            .child(if selected {
                ui::chip("ACTIVO", ui::success())
            } else {
                div()
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                    this.update_state(cx, move |state| {
                        state.set_stage_background(option);
                    });
                }),
            )
    }

    /// Muestra del color de cada fondo (el personalizado, el elegido).
    fn background_dot(option: StageBackground, stage: &StageSettings) -> Div {
        let color = match option {
            StageBackground::Transparent => rgba(0x00000000),
            StageBackground::Green => ui::chroma_green(),
            StageBackground::Blue => ui::chroma_blue(),
            StageBackground::Magenta => ui::chroma_magenta(),
            StageBackground::Dark => ui::stage_dark(),
            StageBackground::Checker => ui::checker_light(),
            StageBackground::Custom => rgb(custom_hex(stage)),
        };
        div()
            .flex_shrink_0()
            .w(px(16.))
            .h(px(16.))
            .rounded_md()
            .border_1()
            .border_color(ui::border())
            .bg(color)
    }

    /// Barra de 24 segmentos para poner el umbral a mano: cada clic fija
    /// la sensibilidad según la posición (−20 dB a la izquierda,
    /// −60 dB a la derecha). El segmento ámbar marca el umbral actual.
    fn threshold_slider(fraction: f32, cx: &mut Context<Self>) -> Div {
        let mut bar = div().flex().flex_row().gap(px(2.)).w_full();
        let marker = ((fraction * 24.0).floor() as usize).min(23);
        for index in 0..24usize {
            let filled = (index as f32 + 1.0) / 24.0 <= fraction + 0.001;
            let color = if index == marker {
                ui::warning()
            } else if filled {
                ui::primary()
            } else {
                ui::muted_bg()
            };
            let sensitivity = (((index + 1) as f32 / 24.0 * 100.0).round() as u8).min(100);
            bar = bar.child(
                div()
                    .id(("threshold-seg", index))
                    .flex_1()
                    .h(px(26.))
                    .rounded_md()
                    .cursor_pointer()
                    .bg(color)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                            this.update_state(cx, move |state| state.set_sensitivity(sensitivity));
                        }),
                    ),
            );
        }
        bar
    }

    /// Paso de un canal (0-255) del color personalizado. Elegir un valor
    /// lo aplica al fondo al instante.
    fn channel_stepper(label: &'static str, value: u8, channel: u8, cx: &mut Context<Self>) -> Div {
        let down = value.saturating_sub(8);
        let up = value.saturating_add(8);
        let (down_id, up_id) = match channel {
            0 => ("custom-r-down", "custom-r-up"),
            1 => ("custom-g-down", "custom-g-up"),
            _ => ("custom-b-down", "custom-b-up"),
        };

        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_3()
            .child(ui::label(label))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(ui::icon_button(down_id, "−").on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                            this.update_state(cx, move |state| match channel {
                                0 => state.set_custom_red(down),
                                1 => state.set_custom_green(down),
                                _ => state.set_custom_blue(down),
                            });
                        }),
                    ))
                    .child(ui::value_badge(format!("{value}")))
                    .child(ui::icon_button(up_id, "+").on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                            this.update_state(cx, move |state| match channel {
                                0 => state.set_custom_red(up),
                                1 => state.set_custom_green(up),
                                _ => state.set_custom_blue(up),
                            });
                        }),
                    )),
            )
    }
}

/// Color personalizado del fondo como hexadecimal para `rgb()`.
fn custom_hex(stage: &StageSettings) -> u32 {
    ((stage.custom_r as u32) << 16) | ((stage.custom_g as u32) << 8) | (stage.custom_b as u32)
}

/// Lleva un nivel en dBFS a la escala visible 0..=1.
fn db_fraction(db: f32) -> f32 {
    ((db.clamp(METER_FLOOR_DB, 0.0) - METER_FLOOR_DB) / -METER_FLOOR_DB).clamp(0.0, 1.0)
}

/// Formatea dBFS con el signo menos tipográfico.
fn format_db(db: f32) -> String {
    format!("{db:.0} dB").replace('-', "−")
}

impl Render for SettingsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let settings = self.state.read(cx).settings.clone();
        let show_ui = self.show_ui;

        let mut root = div()
            .size_full()
            .relative()
            .text_color(ui::fg())
            .child(self.stage(cx));

        if show_ui {
            root = root
                .child(self.top_bar(cx))
                .child(self.left_rail(&settings, cx))
                .child(self.right_panel(cx));
            if self.show_help {
                root = root.child(self.obs_help(cx));
            }
        }
        root
    }
}
