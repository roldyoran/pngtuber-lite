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
use crate::features::settings::{Settings, StageBackground};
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

    fn header(&self, mouth_open: bool, status: &AudioStatus) -> Div {
        let (state_text, state_color) = match status {
            AudioStatus::Running(_) if mouth_open => ("HABLANDO", ui::success()),
            AudioStatus::Running(_) => ("SILENCIO", ui::faint()),
            AudioStatus::Starting => ("CONECTANDO", ui::warning()),
            AudioStatus::Error(_) => ("ERROR", ui::danger()),
            AudioStatus::Stopped => ("APAGADO", ui::faint()),
        };

        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_3()
            .flex_shrink_0()
            .h(px(56.))
            .px(px(12.))
            .border_b_1()
            .border_color(ui::border())
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(32.))
                            .h(px(32.))
                            .rounded_md()
                            .bg(ui::primary())
                            .text_sm()
                            .font_weight(FontWeight::BOLD)
                            .text_color(ui::primary_fg())
                            .child("P"),
                    )
                    .child(
                        div().flex().flex_col().gap(px(1.)).child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(ui::fg())
                                .child("PNGTuber Lite"),
                        ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(ui::chip("estado #1", ui::muted()))
                    .child(ui::chip(state_text, state_color)),
            )
    }

    fn left_rail(&self, settings: &Settings, cx: &mut Context<Self>) -> Div {
        let mic_on = settings.audio.enabled;
        let grid_on = settings.stage.show_grid;

        div()
            .flex()
            .flex_col()
            .items_center()
            .gap_2()
            .flex_shrink_0()
            .w(px(64.))
            .py(px(10.))
            .border_r_1()
            .border_color(ui::border())
            .child(ui::rail_button("rail-mic", "M", "MIC", mic_on).on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, _, cx| {
                    let next = !this.state.read(cx).settings.audio.enabled;
                    this.update_state(cx, move |state| {
                        state.set_audio_enabled(next);
                    });
                }),
            ))
            .child(ui::rail_button("rail-grid", "#", "REJILLA", grid_on).on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, _, cx| {
                    let next = !this.state.read(cx).settings.stage.show_grid;
                    this.update_state(cx, move |state| state.set_show_grid(next));
                }),
            ))
            .child(
                ui::rail_button(
                    "rail-bg",
                    "B",
                    settings.stage.background.title(),
                    true,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, _, cx| {
                        this.update_state(cx, |state| state.cycle_stage_background());
                    }),
                ),
            )
            .child(ui::rail_button("rail-fit", "C", "CENTRAR", false).on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, _, cx| {
                    this.update_state(cx, |state| state.reset_avatar_view());
                }),
            ))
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

    fn stage_background_color(background: StageBackground) -> Rgba {
        match background {
            StageBackground::Green => ui::chroma_green(),
            StageBackground::Blue => ui::chroma_blue(),
            StageBackground::Magenta => ui::chroma_magenta(),
            StageBackground::Dark => ui::stage_dark(),
            StageBackground::Checker => ui::stage_dark(),
        }
    }

    /// Escenario central: fondo chroma, rejilla, avatar arrastrable,
    /// medidor vertical, barra de nivel y ayuda de OBS.
    fn stage(&self, cx: &mut Context<Self>) -> Div {
        let (settings, mouth_open, status, closed, open) = {
            let state = self.state.read(cx);
            (
                state.settings.clone(),
                state.mouth_open,
                state.audio_status.clone(),
                state.avatar_closed.clone(),
                state.avatar_open.clone(),
            )
        };
        let image = if mouth_open { open } else { closed };
        let running = matches!(status, AudioStatus::Running(_));
        let level = if running {
            db_fraction(self.display_db)
        } else {
            0.0
        };
        let threshold_fraction = db_fraction(Vad::threshold_db(settings.audio.sensitivity));
        let db_text = if running {
            format_db(self.display_db)
        } else {
            "—".to_string()
        };
        let (state_text, state_color) = match &status {
            AudioStatus::Running(_) if mouth_open => ("HABLANDO", ui::success()),
            AudioStatus::Running(_) => ("SILENCIO", ui::faint()),
            AudioStatus::Starting => ("CONECTANDO", ui::warning()),
            AudioStatus::Error(_) => ("ERROR", ui::danger()),
            AudioStatus::Stopped => ("APAGADO", ui::faint()),
        };

        let side = (AVATAR_BASE * settings.stage.scale).round().max(48.0);
        let offset_x = settings.stage.offset_x;
        let offset_y = settings.stage.offset_y;

        let mut stage = div()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden()
            .bg(Self::stage_background_color(settings.stage.background));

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
            .on_mouse_move(cx.listener(
                |this, event: &MouseMoveEvent, _, cx| {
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
                },
            ))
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
            .on_scroll_wheel(cx.listener(
                |this, event: &ScrollWheelEvent, _, cx| {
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
                },
            ));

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

        // Medidor vertical a la izquierda, como en Veadotube Mini.
        stage = stage.child(
            div()
                .absolute()
                .left(px(12.))
                .top(px(56.))
                .bottom(px(64.))
                .w(px(10.))
                .child(ui::vertical_meter(level, threshold_fraction, mouth_open)),
        );

        // Barra inferior de nivel sobre el escenario.
        stage = stage.child(
            div()
                .absolute()
                .left(px(32.))
                .right(px(12.))
                .bottom(px(12.))
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .px(px(12.))
                .py(px(8.))
                .rounded_md()
                .bg(rgba(0x00000088))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(ui::fg())
                        .child(db_text),
                )
                .child(div().flex_1().child(ui::meter(
                    level,
                    threshold_fraction,
                    mouth_open,
                )))
                .child(ui::chip(state_text, state_color)),
        );

        if self.show_help {
            stage = stage.child(self.obs_help(cx));
        }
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
                            .child(ui::hint("1 · Fuente → Captura de ventana."))
                            .child(ui::hint("2 · Ventana: PNGTuber Lite."))
                            .child(ui::hint("3 · Método: Windows 10 (1903+) (WGC)."))
                            .child(ui::hint(
                                "4 · Con fondo verde, azul o magenta agregá el filtro Chroma Key.",
                            ))
                            .child(ui::hint(
                                "Lo que ves en el escenario es lo que sale: arrastrá el avatar y usá la rueda para el tamaño.",
                            )),
                    ),
            )
    }

    fn right_panel(&self, cx: &mut Context<Self>) -> Div {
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
            .child(self.scene_section(&settings, cx));
        if let Some(message) = storage_error {
            sections = sections.child(
                div()
                    .text_xs()
                    .text_color(ui::danger())
                    .child(message),
            );
        }

        div()
            .id("right-panel")
            .flex_shrink_0()
            .w(px(304.))
            .h_full()
            .overflow_y_scroll()
            .track_scroll(&self.right_scroll)
            .border_l_1()
            .border_color(ui::border())
            .child(sections)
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
                            )
                            .child(
                                ui::ghost_button("sensitivity-help", "Ayuda OBS").on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _: &MouseDownEvent, _, cx| {
                                        this.show_help = !this.show_help;
                                        cx.notify();
                                    }),
                                ),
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

        let mut chromas = ui::segmented();
        for option in [
            StageBackground::Green,
            StageBackground::Blue,
            StageBackground::Magenta,
        ] {
            chromas = chromas.child(
                ui::segment(
                    ("bg", option as usize),
                    option.title(),
                    background == option,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                        this.update_state(cx, move |state| {
                            state.set_stage_background(option);
                        });
                    }),
                ),
            );
        }
        let mut neutrals = ui::segmented();
        for option in [StageBackground::Dark, StageBackground::Checker] {
            neutrals = neutrals.child(
                ui::segment(
                    ("bg", option as usize),
                    option.title(),
                    background == option,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                        this.update_state(cx, move |state| {
                            state.set_stage_background(option);
                        });
                    }),
                ),
            );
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
                            .child(chromas)
                            .child(neutrals)
                            .child(ui::hint("Verde, azul y magenta se recortan con Chroma Key.")),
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

    fn footer(&self, storage_error: Option<&str>, cx: &mut Context<Self>) -> Div {
        let mut footer = div()
            .flex()
            .flex_col()
            .gap_2()
            .flex_shrink_0()
            .px(px(12.))
            .py(px(10.))
            .border_t_1()
            .border_color(ui::border())
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .child(ui::hint(
                        "Se guarda solo. En OBS: Captura de ventana → PNGTuber Lite (WGC) + Chroma Key.",
                    ))
                    .child(
                        ui::destructive_button("quit-app", "Salir de la app").on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|_, _: &MouseDownEvent, _, cx| cx.quit()),
                        ),
                    ),
            );

        if let Some(message) = storage_error {
            footer = footer.child(
                div()
                    .text_xs()
                    .text_color(ui::danger())
                    .child(message.to_string()),
            );
        }

        footer
    }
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
        let (settings, mouth_open, status, storage_error) = {
            let state = self.state.read(cx);
            (
                state.settings.clone(),
                state.mouth_open,
                state.audio_status.clone(),
                state.storage_error.clone(),
            )
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(ui::window_bg())
            .text_color(ui::fg())
            .child(self.header(mouth_open, &status))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_h_0()
                    .child(self.left_rail(&settings, cx))
                    .child(self.stage(cx))
                    .child(self.right_panel(cx)),
            )
            .child(self.footer(storage_error.as_deref(), cx))
    }
}
