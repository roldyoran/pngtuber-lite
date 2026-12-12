//! Ventana única estilo Veadotube Mini: escenario + menú + medidor.
//!
//! Todo ocurre en una sola pantalla: a la izquierda el menú alto con los
//! cuatro grupos (avatar, audio, escena, aplicación), en el centro el
//! escenario con el avatar —lo que se ve es lo que sale en OBS— y a la
//! derecha el medidor vertical de nivel con el rombo del umbral que abre
//! la boca. Sin overlay separado, sin mostrar/ocultar: el avatar se
//! arrastra directo en el escenario y la rueda ajusta su tamaño.
//!
//! Sin botón "Guardar": cada control confirma su cambio, lo persiste y avisa
//! al resto de la aplicación. Todos los controles son piezas de
//! `shared::ui`; el campo hexadecimal usa el `Input` base de GPUI Kit,
//! sin la librería de componentes para que el binario siga ligero.

use std::time::Duration;

use gpui_kit::base::input::{Input, InputEditorStyle, InputEvent, InputState};
use gpui_kit::*;

use crate::app::AppState;
use crate::features::audio::AudioStatus;
use crate::features::audio::Vad;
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

/// Índices de los cuatro grupos del panel (variante B · Áreas).
const GROUP_AVATAR: usize = 0;
const GROUP_AUDIO: usize = 1;
const GROUP_SCENE: usize = 2;
const GROUP_APP: usize = 3;

pub struct SettingsView {
    state: Entity<AppState>,
    menu_scroll: ScrollHandle,
    /// Nivel suavizado que se dibuja; el audio solo guarda el instantáneo.
    display_db: f32,
    /// Arrastre del avatar en curso: última posición del cursor.
    avatar_drag: Option<Point<Pixels>>,
    /// Arrastre del rombo del umbral en curso: posición al soltar el
    /// botón y sensibilidad de partida, para mover en relativo.
    threshold_drag: Option<(Point<Pixels>, f32)>,
    /// Muestra la ayuda de OBS sobre el escenario.
    show_help: bool,
    /// Muestra la modal para elegir el micrófono.
    show_mic_modal: bool,
    /// La interfaz flota sobre el escenario. Oculta, solo queda el avatar
    /// para que OBS capture únicamente al personaje.
    show_ui: bool,
    /// Avatar, Audio, Escena, Aplicación. Estado de UI: no se persiste.
    groups: [bool; 4],
    /// Campo hexadecimal del fondo personalizado (Input base, sin
    /// componentes): al escribir un color válido se aplica al fondo como
    /// Personalizado al instante.
    hex_input: Entity<InputState>,
    #[allow(dead_code)]
    observed: Subscription,
    #[allow(dead_code)]
    hex_sub: Subscription,
    #[allow(dead_code)]
    ticker: Task<()>,
}

impl SettingsView {
    pub fn new(state: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let observed = cx.observe(&state, |_, _, cx| cx.notify());
        // El campo parte del color personalizado guardado; al escribir un
        // hexadecimal válido se aplica al fondo al instante.
        let (custom_r, custom_g, custom_b) = {
            let stage = &state.read(cx).settings.stage;
            (stage.custom_r, stage.custom_g, stage.custom_b)
        };
        let initial_hex = format!("#{custom_r:02X}{custom_g:02X}{custom_b:02X}");
        let hex_input = cx.new(|cx| {
            let mut state = InputState::new(window, cx)
                .placeholder("#RRGGBB")
                .default_value(initial_hex);
            // Estilo del panel Zinc: texto claro sobre pozo translúcido.
            state.set_editor_style(InputEditorStyle {
                foreground: Hsla::from(ui::settings_text()),
                background: Hsla::from(ui::settings_well()),
                border: Hsla::from(ui::settings_card_border()),
                caret: Hsla::from(ui::settings_text()),
                ..Default::default()
            });
            state
        });
        let hex_sub = cx.subscribe(&hex_input, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                let text = this.hex_input.read(cx).value().to_string();
                if let Some(next) = parse_hex_color(&text) {
                    this.update_state(cx, |state| state.set_custom_rgb(next));
                }
            }
        });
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

        let groups = {
            // En el primer arranque se abre Avatar; cuando ya hay dos
            // PNG, se abre Audio. No se persiste: es estado de UI.
            let settings = &state.read(cx).settings;
            let has_avatars = settings.avatar.closed.is_some() && settings.avatar.open.is_some();
            [!has_avatars, has_avatars, false, false]
        };

        Self {
            state,
            menu_scroll: ScrollHandle::new(),
            display_db: METER_FLOOR_DB,
            avatar_drag: None,
            threshold_drag: None,
            show_help: false,
            show_mic_modal: false,
            show_ui: true,
            groups,
            hex_input,
            observed,
            hex_sub,
            ticker,
        }
    }

    fn toggle_group(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(open) = self.groups.get_mut(index) {
            *open = !*open;
            cx.notify();
        }
    }

    fn avatar_summary(settings: &Settings) -> (String, Option<Rgba>) {
        let count = settings.avatar.closed.is_some() as u8 + settings.avatar.open.is_some() as u8;
        match count {
            2 => ("2 PNG · cerrada y abierta".into(), Some(ui::success())),
            1 => ("1 de 2 PNG".into(), Some(ui::warning())),
            _ => ("Sin PNG · elegí dos".into(), Some(ui::warning())),
        }
    }

    fn audio_summary(settings: &Settings, status: &AudioStatus) -> (String, Option<Rgba>) {
        if !settings.audio.enabled {
            return ("Detección desactivada".into(), None);
        }
        match status {
            AudioStatus::Running(name) => (
                format!("{name} · {}/100", settings.audio.sensitivity),
                Some(ui::success()),
            ),
            AudioStatus::Starting => ("Conectando…".into(), Some(ui::warning())),
            AudioStatus::Error(_) => ("Error de micrófono".into(), Some(ui::danger())),
            AudioStatus::Stopped => ("Micrófono apagado".into(), None),
        }
    }

    fn scene_summary(settings: &Settings) -> (String, Option<Rgba>) {
        (
            format!(
                "{} · {}",
                settings.stage.background.title(),
                if settings.stage.show_grid {
                    "rejilla"
                } else {
                    "sin rejilla"
                }
            ),
            None,
        )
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

    /// Empuja el color personalizado al campo hexadecimal cuando cambió por
    /// otro camino. Compara el RGB parseado para no pelear con lo que el
    /// usuario está escribiendo (mayúsculas, sin `#`, etc.).
    fn sync_hex(&self, settings: &Settings, window: &mut Window, cx: &mut Context<Self>) {
        let want_rgb = (
            settings.stage.custom_r,
            settings.stage.custom_g,
            settings.stage.custom_b,
        );
        let want = format!("#{:02X}{:02X}{:02X}", want_rgb.0, want_rgb.1, want_rgb.2);
        let current = self.hex_input.read(cx).value().to_string();
        if current == want {
            return;
        }
        // Si el texto actual ya representa el mismo color, no lo pises:
        // el usuario puede estar escribiendo en minúsculas o sin `#`.
        if parse_hex_color(&current) == Some(want_rgb) {
            return;
        }
        self.hex_input.update(cx, |input, cx| {
            input.set_value(want, window, cx);
        });
    }

    /// Muestra u oculta toda la interfaz. Oculta solo queda el avatar:
    /// es lo que captura OBS. No se persiste: siempre arranca visible.
    fn toggle_ui(&mut self, cx: &mut Context<Self>) {
        self.show_ui = !self.show_ui;
        cx.notify();
    }

    /// Chip de estado de audio para la cabecera del menú.
    fn audio_chip(&self, cx: &mut Context<Self>) -> (&'static str, Rgba) {
        let state = self.state.read(cx);
        match &state.audio_status {
            AudioStatus::Running(_) if state.mouth_open => ("HABLANDO", ui::success()),
            AudioStatus::Running(_) => ("SILENCIO", ui::settings_faint()),
            AudioStatus::Starting => ("CONECTANDO", ui::warning()),
            AudioStatus::Error(_) => ("ERROR", ui::danger()),
            AudioStatus::Stopped => ("APAGADO", ui::settings_faint()),
        }
    }

    /// Columna izquierda: el menú alto con todos los grupos y, debajo,
    /// el botón de esquina para ocultar o mostrar la interfaz.
    fn left_column(&self, cx: &mut Context<Self>) -> Div {
        div()
            .absolute()
            .left(px(12.))
            .top(px(12.))
            .bottom(px(12.))
            .w(px(320.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(self.left_menu(cx))
            .child(
                ui::settings_corner_button(
                    "corner-hide-ui",
                    "icons/eye-off.svg",
                    "Ocultar interfaz",
                    ui::settings_muted(),
                    false,
                )
                .flex_shrink_0()
                .w_full()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, _, cx| this.toggle_ui(cx)),
                ),
            )
    }

    /// Columna derecha: medidor vertical de nivel con el rombo del
    /// umbral (arrastrable: cambia la sensibilidad) y, debajo, el botón
    /// de esquina del micrófono que abre la modal de dispositivos.
    fn right_column(&self, cx: &mut Context<Self>, viewport_height: f32) -> Div {
        let (sensitivity, mouth_open, status) = {
            let state = self.state.read(cx);
            (
                state.settings.audio.sensitivity,
                state.mouth_open,
                state.audio_status.clone(),
            )
        };
        let running = matches!(status, AudioStatus::Running(_));
        let threshold_db = Vad::threshold_db(sensitivity);
        let level = if running {
            db_fraction(self.display_db)
        } else {
            0.0
        };
        let speaking = running && mouth_open;
        let db_text = if running {
            format_db(self.display_db)
        } else {
            "—".to_string()
        };
        let mic_color = match &status {
            AudioStatus::Running(_) => ui::success(),
            AudioStatus::Starting => ui::warning(),
            AudioStatus::Error(_) => ui::danger(),
            AudioStatus::Stopped => ui::settings_faint(),
        };
        // Alto aproximado de la pista: alto de ventana menos márgenes,
        // el botón del micrófono y las etiquetas del panel. Solo se usa
        // para convertir el arrastre del rombo a sensibilidad.
        let track_px = (viewport_height - 194.0).max(120.0);

        div()
            .absolute()
            .right(px(12.))
            .top(px(12.))
            .bottom(px(12.))
            .w(px(72.))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(10.))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_2()
                    .px(px(10.))
                    .py(px(10.))
                    .rounded(px(14.))
                    .bg(ui::settings_panel())
                    .border_1()
                    .border_color(ui::settings_panel_border())
                    .overflow_hidden()
                    .child(
                        div()
                            .text_xs()
                            .text_color(ui::settings_faint())
                            .child("0 dB"),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .flex()
                            .justify_center()
                            .cursor_move()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, event: &MouseDownEvent, _, cx| {
                                    let start =
                                        this.state.read(cx).settings.audio.sensitivity as f32;
                                    this.threshold_drag = Some((event.position, start));
                                }),
                            )
                            .on_mouse_move(cx.listener(
                                move |this, event: &MouseMoveEvent, _, cx| {
                                    let Some((start_pos, start_sens)) = this.threshold_drag else {
                                        return;
                                    };
                                    if event.pressed_button != Some(MouseButton::Left) {
                                        return;
                                    }
                                    let dy = f32::from(event.position.y) - f32::from(start_pos.y);
                                    let next = sensitivity_from_drag(start_sens, dy, track_px);
                                    this.state.update(cx, |state, cx| {
                                        state.set_sensitivity_live(next);
                                        cx.notify();
                                    });
                                },
                            ))
                            .on_mouse_up(
                                MouseButton::Left,
                                cx.listener(|this, _: &MouseUpEvent, _, cx| {
                                    if this.threshold_drag.take().is_some() {
                                        this.state.update(cx, |state, _| state.persist());
                                    }
                                }),
                            )
                            .on_mouse_up_out(
                                MouseButton::Left,
                                cx.listener(|this, _: &MouseUpEvent, _, cx| {
                                    if this.threshold_drag.take().is_some() {
                                        this.state.update(cx, |state, _| state.persist());
                                    }
                                }),
                            )
                            .child(ui::settings_vertical_meter(
                                level,
                                db_fraction(threshold_db),
                                speaking,
                            )),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(ui::settings_faint())
                            .child("−60 dB"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if speaking {
                                ui::success()
                            } else {
                                ui::settings_text()
                            })
                            .child(db_text),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(ui::warning())
                            .child(format_db(threshold_db)),
                    ),
            )
            .child(
                ui::settings_corner_button(
                    "corner-mic",
                    "icons/microphone.svg",
                    "MIC",
                    mic_color,
                    self.show_mic_modal,
                )
                .flex_shrink_0()
                .w_full()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, _, cx| {
                        this.show_mic_modal = !this.show_mic_modal;
                        cx.notify();
                    }),
                ),
            )
    }

    /// Modal para elegir el micrófono: la misma pieza del grupo Audio,
    /// con otra copia de identificadores. Se abre desde el botón de
    /// esquina inferior derecho.
    fn mic_modal(&self, settings: &Settings, cx: &mut Context<Self>) -> Div {
        let status = self.state.read(cx).audio_status.clone();
        let (summary, _) = Self::audio_summary(settings, &status);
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
                div()
                    .flex()
                    .flex_col()
                    .w(px(360.))
                    .rounded(px(18.))
                    .bg(ui::settings_panel())
                    .border_1()
                    .border_color(ui::settings_panel_border())
                    .overflow_hidden()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(9.))
                            .px(px(10.))
                            .py(px(9.))
                            .border_b_1()
                            .border_color(ui::settings_line())
                            .child(ui::settings_icon_tile("icons/microphone.svg"))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(1.))
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(ui::settings_text())
                                            .child("Micrófono"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(ui::settings_faint())
                                            .truncate()
                                            .child(summary),
                                    ),
                            )
                            .child(
                                ui::settings_icon_button("mic-modal-close", "icons/x.svg")
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _: &MouseDownEvent, _, cx| {
                                            this.show_mic_modal = false;
                                            cx.notify();
                                        }),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .p(px(9.))
                            .child(self.mic_block(settings, cx, true))
                            .child(
                                ui::settings_button("mic-modal-done", None, "Listo")
                                    .w_full()
                                    .justify_center()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _: &MouseDownEvent, _, cx| {
                                            this.show_mic_modal = false;
                                            cx.notify();
                                        }),
                                    ),
                            ),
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
                            .child("Importá boca cerrada y abierta en el menú Avatar"),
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

    /// Ayuda de OBS con el vidrio del panel: 4 pasos en lenguaje natural.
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
                div()
                    .flex()
                    .flex_col()
                    .w(px(360.))
                    .rounded(px(18.))
                    .bg(ui::settings_panel())
                    .border_1()
                    .border_color(ui::settings_panel_border())
                    .overflow_hidden()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(9.))
                            .px(px(10.))
                            .py(px(9.))
                            .border_b_1()
                            .border_color(ui::settings_line())
                            .child(ui::settings_icon_tile("icons/help.svg"))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(1.))
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(ui::settings_text())
                                            .child("Capturar en OBS"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(ui::settings_faint())
                                            .child("Tu avatar al aire en 4 pasos"),
                                    ),
                            )
                            .child(
                                ui::settings_icon_button("help-close", "icons/x.svg")
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _: &MouseDownEvent, _, cx| {
                                            this.show_help = false;
                                            cx.notify();
                                        }),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .p(px(9.))
                            .child(Self::help_step(
                                "1",
                                "Agregá una fuente en OBS",
                                "Tocá el + en Fuentes y elegí «Captura de ventana». En Windows, el método WGC es el que mejor funciona.",
                            ))
                            .child(Self::help_step(
                                "2",
                                "Elegí esta ventana",
                                "Seleccioná «PNGTuber Lite» y marcá el área de cliente, así no salen los bordes en la transmisión.",
                            ))
                            .child(Self::help_step(
                                "3",
                                "Ocultá la interfaz",
                                "Tocá el ojo abajo a la izquierda o hacé clic derecho en el escenario: en OBS se va a ver solo tu personaje.",
                            ))
                            .child(Self::help_step(
                                "4",
                                "Ajustá el fondo",
                                "Con el fondo Transparente no necesitás ningún filtro. Si usás Verde, Azul, Magenta o Personalizado, agregale el filtro «Chroma Key» a la fuente.",
                            ))
                            .child(ui::settings_divider())
                            .child(ui::settings_hint(
                                "Probá hablar un momento: si la boca se mueve con tu voz, ya está todo listo para salir en vivo.",
                            ))
                            .child(
                                ui::settings_button("help-ok", None, "Entendido")
                                    .w_full()
                                    .justify_center()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _: &MouseDownEvent, _, cx| {
                                            this.show_help = false;
                                            cx.notify();
                                        }),
                                    ),
                            ),
                    ),
            )
    }

    /// Paso numerado de la ayuda: número + título + explicación.
    fn help_step(number: &str, title: &str, body: &str) -> Div {
        div()
            .flex()
            .flex_row()
            .items_start()
            .gap_2()
            .py(px(2.))
            .child(ui::settings_step_number(number))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .flex_1()
                    .min_w_0()
                    .child(ui::settings_label(title))
                    .child(ui::settings_hint(body)),
            )
    }

    /// Menú flotante de la izquierda: cabecera y los cuatro grupos con
    /// scroll propio. La columna lo posiciona; aquí solo va el panel.
    fn left_menu(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let settings = self.state.read(cx).settings.clone();
        let storage_error = self.state.read(cx).storage_error.clone();

        let mut body = div()
            .flex()
            .flex_col()
            .gap_2()
            .p(px(9.))
            .child(self.avatar_group(&settings, cx))
            .child(self.audio_group(&settings, cx))
            .child(self.scene_group(&settings, cx))
            .child(self.app_group(cx));

        if let Some(message) = storage_error {
            body = body.child(div().text_xs().text_color(ui::danger()).child(message));
        }

        div()
            .id("left-menu")
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .rounded(px(18.))
            .bg(ui::settings_panel())
            .border_1()
            .border_color(ui::settings_panel_border())
            .overflow_hidden()
            .child(self.panel_header(cx))
            .child(
                div()
                    .id("left-menu-body")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.menu_scroll)
                    .child(body),
            )
    }

    fn panel_header(&self, cx: &mut Context<Self>) -> Div {
        let (state_text, state_color) = self.audio_chip(cx);
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .px(px(10.))
            .py(px(9.))
            .border_b_1()
            .border_color(ui::settings_line())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(28.))
                    .h(px(28.))
                    .rounded(px(8.))
                    .bg(ui::settings_accent())
                    .text_sm()
                    .font_weight(FontWeight::BOLD)
                    .text_color(ui::settings_accent_ink())
                    .child("P"),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(ui::settings_text())
                            .child("PNGTuber Lite"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(ui::settings_faint())
                            .child("4 áreas · Se guarda solo"),
                    ),
            )
            .child(div().flex_1())
            .child(ui::chip(state_text, state_color))
            .child(
                ui::settings_icon_button("menu-help", "icons/help.svg").on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, _, cx| {
                        this.show_help = !this.show_help;
                        cx.notify();
                    }),
                ),
            )
    }

    fn avatar_group(&self, settings: &Settings, cx: &mut Context<Self>) -> Div {
        let open = self.groups[GROUP_AVATAR];
        let (summary, dot) = Self::avatar_summary(settings);

        let mut group = ui::settings_group().child(
            ui::settings_group_header(
                "group-avatar",
                "icons/photo.svg",
                "Avatar",
                summary,
                dot,
                open,
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, _, cx| {
                    this.toggle_group(GROUP_AVATAR, cx);
                }),
            ),
        );

        if open {
            group = group.child(ui::settings_group_body().child(self.avatar_body(settings, cx)));
        }
        group
    }

    fn audio_group(&self, settings: &Settings, cx: &mut Context<Self>) -> Div {
        let status = self.state.read(cx).audio_status.clone();
        let open = self.groups[GROUP_AUDIO];
        let (summary, dot) = Self::audio_summary(settings, &status);

        let mut group = ui::settings_group().child(
            ui::settings_group_header(
                "group-audio",
                "icons/microphone.svg",
                "Audio",
                summary,
                dot,
                open,
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, _, cx| {
                    this.toggle_group(GROUP_AUDIO, cx);
                }),
            ),
        );

        if open {
            group = group.child(
                ui::settings_group_body()
                    .child(self.mic_block(settings, cx, false))
                    .child(ui::settings_divider())
                    .child(self.sensitivity_block(settings, &status, cx)),
            );
        }
        group
    }

    fn scene_group(&self, settings: &Settings, cx: &mut Context<Self>) -> Div {
        let open = self.groups[GROUP_SCENE];
        let (summary, dot) = Self::scene_summary(settings);

        let mut group = ui::settings_group().child(
            ui::settings_group_header(
                "group-scene",
                "icons/palette.svg",
                "Escena",
                summary,
                dot,
                open,
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, _, cx| {
                    this.toggle_group(GROUP_SCENE, cx);
                }),
            ),
        );

        if open {
            group = group.child(ui::settings_group_body().child(self.scene_body(settings, cx)));
        }
        group
    }

    fn app_group(&self, cx: &mut Context<Self>) -> Div {
        let open = self.groups[GROUP_APP];

        let mut group = ui::settings_group().child(
            ui::settings_group_header(
                "group-app",
                "icons/layout-sidebar.svg",
                "Aplicación",
                "Interfaz y salida".to_string(),
                None,
                open,
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, _, cx| {
                    this.toggle_group(GROUP_APP, cx);
                }),
            ),
        );

        if open {
            group = group.child(
                ui::settings_group_body()
                    .child(
                        ui::settings_ghost_button(
                            "hide-ui-panel",
                            Some("icons/eye-off.svg"),
                            "Ocultar interfaz",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _: &MouseDownEvent, _, cx| this.toggle_ui(cx)),
                        ),
                    )
                    .child(ui::settings_hint(
                        "Clic derecho en el escenario también la oculta o la muestra.",
                    ))
                    .child(ui::settings_divider())
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .p(px(8.))
                            .rounded(px(10.))
                            .bg(ui::settings_danger_bg())
                            .border_1()
                            .border_color(ui::settings_danger_border())
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(ui::danger())
                                    .child("CERRAR LA APLICACIÓN"),
                            )
                            .child(
                                ui::settings_danger_button(
                                    "quit-app",
                                    Some("icons/power.svg"),
                                    "Salir de la app",
                                )
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|_, _: &MouseDownEvent, _, cx| cx.quit()),
                                ),
                            ),
                    ),
            );
        }
        group
    }

    fn avatar_body(&self, settings: &Settings, cx: &mut Context<Self>) -> Div {
        let (closed_thumb, open_thumb) = {
            let state = self.state.read(cx);
            (state.avatar_closed.clone(), state.avatar_open.clone())
        };
        div()
            .flex()
            .flex_col()
            .child(Self::avatar_row(
                AvatarSlot::Closed,
                settings.avatar.closed.as_deref(),
                closed_thumb,
                cx,
            ))
            .child(ui::settings_divider())
            .child(Self::avatar_row(
                AvatarSlot::Open,
                settings.avatar.open.as_deref(),
                open_thumb,
                cx,
            ))
    }

    /// Bloque de micrófono: interruptor, lista de dispositivos, estado y
    /// errores. La modal usa otra copia con identificadores propios.
    fn mic_block(&self, settings: &Settings, cx: &mut Context<Self>, modal: bool) -> Div {
        let (devices, devices_error, audio_error, status) = {
            let state = self.state.read(cx);
            (
                state.devices.clone(),
                state.devices_error.clone(),
                state.audio_error.clone(),
                state.audio_status.clone(),
            )
        };
        let enabled = settings.audio.enabled;
        let switch_id = if modal {
            "audio-enabled-modal"
        } else {
            "audio-enabled"
        };
        let default_id = if modal {
            "mic-modal-default"
        } else {
            "device-default"
        };
        let refresh_id = if modal {
            "mic-modal-refresh"
        } else {
            "refresh-devices"
        };
        let dismiss_id = if modal {
            "mic-modal-dismiss"
        } else {
            "dismiss-audio-error"
        };

        let (status_text, status_color) = match &status {
            AudioStatus::Stopped => ("Micrófono apagado".to_string(), ui::settings_faint()),
            AudioStatus::Starting => ("Conectando…".to_string(), ui::warning()),
            AudioStatus::Running(name) => (name.clone(), ui::success()),
            AudioStatus::Error(message) => (message.clone(), ui::danger()),
        };

        let mut list = div().flex().flex_col();
        list = list.child(Self::settings_device_entry(
            default_id,
            None,
            "Predeterminado del sistema".to_string(),
            settings.audio.device_id.is_none(),
            cx,
        ));
        for (index, entry) in devices.iter().take(MAX_DEVICE_ROWS).enumerate() {
            let selected = settings.audio.device_id.as_deref() == Some(entry.id.as_str());
            let row_id: ElementId = if modal {
                ("mic-modal-device", index).into()
            } else {
                ("device", index).into()
            };
            list = list.child(Self::settings_device_entry(
                row_id,
                Some(entry.id.clone()),
                entry.name.clone(),
                selected,
                cx,
            ));
        }
        if devices.is_empty() {
            list = list.child(
                div()
                    .px(px(8.))
                    .py(px(6.))
                    .text_xs()
                    .text_color(ui::settings_faint())
                    .child(if devices_error.is_some() {
                        "No se encontraron micrófonos."
                    } else {
                        "Buscando micrófonos…"
                    }),
            );
        }

        let mut block = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(ui::settings_sub_label("icons/microphone.svg", "Micrófono"))
                    .child(ui::settings_switch(switch_id, enabled).on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _: &MouseDownEvent, _, cx| {
                            let next = !this.state.read(cx).settings.audio.enabled;
                            this.update_state(cx, move |state| {
                                state.set_audio_enabled(next);
                            });
                        }),
                    )),
            )
            .child(list)
            .child(ui::settings_divider())
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_shrink_0()
                            .w(px(5.))
                            .h(px(5.))
                            .rounded_full()
                            .bg(status_color),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_xs()
                            .text_color(status_color)
                            .child(status_text),
                    )
                    .child(
                        ui::settings_ghost_button(
                            refresh_id,
                            Some("icons/refresh.svg"),
                            "Actualizar",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _: &MouseDownEvent, _, cx| {
                                this.refresh_devices(cx);
                            }),
                        ),
                    ),
            );

        if let Some(message) = audio_error {
            block = block.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_xs()
                            .text_color(ui::warning())
                            .child(message),
                    )
                    .child(
                        ui::settings_ghost_button(dismiss_id, None, "Descartar").on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _: &MouseDownEvent, _, cx| {
                                this.update_state(cx, |state| state.clear_audio_error());
                            }),
                        ),
                    ),
            );
        }

        if let Some(message) = devices_error {
            block = block.child(div().text_xs().text_color(ui::danger()).child(message));
        }

        if devices.len() > MAX_DEVICE_ROWS {
            let hidden = devices.len() - MAX_DEVICE_ROWS;
            block = block.child(
                div()
                    .text_xs()
                    .text_color(ui::settings_faint())
                    .child(format!("{hidden} micrófonos más no listados")),
            );
        }

        block
    }

    fn settings_device_entry(
        row_id: impl Into<ElementId>,
        id: Option<String>,
        name: String,
        selected: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        ui::settings_device_row(row_id, selected)
            .child(ui::settings_radio(selected))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .text_color(if selected {
                        ui::settings_text()
                    } else {
                        ui::settings_muted()
                    })
                    .child(name),
            )
            .child(if selected {
                div().child(ui::settings_check(ui::settings_accent()))
            } else {
                // Espacio reservado para alinear con la fila elegida.
                div().w(px(13.)).h(px(13.))
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                    let id = id.clone();
                    this.update_state(cx, move |state| state.set_device(id.clone()));
                }),
            )
    }

    fn sensitivity_block(
        &self,
        settings: &Settings,
        status: &AudioStatus,
        cx: &mut Context<Self>,
    ) -> Div {
        let mouth_open = self.state.read(cx).mouth_open;
        let value = settings.audio.sensitivity;
        let threshold = Vad::threshold_db(value);
        let running = matches!(status, AudioStatus::Running(_));
        let db_text = if running {
            format_db(self.display_db)
        } else {
            "—".to_string()
        };
        let (state_text, state_color) = match status {
            AudioStatus::Running(_) if mouth_open => ("HABLANDO", ui::success()),
            AudioStatus::Running(_) => ("SILENCIO", ui::settings_faint()),
            AudioStatus::Starting => ("CONECTANDO", ui::warning()),
            AudioStatus::Error(_) => ("ERROR", ui::danger()),
            AudioStatus::Stopped => ("APAGADO", ui::settings_faint()),
        };

        let lower = value.saturating_sub(5);
        let higher = value.saturating_add(5).min(100);

        let mut presets = ui::settings_segmented();
        for (label, preset) in [("Baja", 25_u8), ("Media", 55), ("Alta", 80)] {
            presets = presets.child(
                ui::settings_segment(("preset", preset as usize), label, value == preset)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                            this.update_state(cx, move |state| state.set_sensitivity(preset));
                        }),
                    ),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(ui::settings_sub_label(
                "icons/wave-sine.svg",
                "Sensibilidad",
            ))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if mouth_open {
                                ui::success()
                            } else {
                                ui::settings_text()
                            })
                            .child(db_text),
                    )
                    .child(ui::chip(state_text, state_color)),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1()
                            .child(div().w(px(5.)).h(px(5.)).rounded_full().bg(ui::warning()))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(ui::warning())
                                    .child(format!("Umbral {}", format_db(threshold))),
                            ),
                    )
                    .child(ui::settings_hint("rombo a la derecha")),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        ui::settings_icon_button("sensitivity-down", "icons/minus.svg")
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                                    this.update_state(cx, move |state| {
                                        state.set_sensitivity(lower);
                                    });
                                }),
                            ),
                    )
                    .child(ui::settings_value_badge(format!("{value} / 100")))
                    .child(
                        ui::settings_icon_button("sensitivity-up", "icons/plus.svg").on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                                this.update_state(cx, move |state| {
                                    state.set_sensitivity(higher);
                                });
                            }),
                        ),
                    ),
            )
            .child(presets)
            .child(ui::settings_hint(
                "Hablá y mirá el medidor vertical: la boca se abre al pasar el rombo. Arrastralo para ajustar el umbral o usá estos controles.",
            ))
    }

    fn scene_body(&self, settings: &Settings, cx: &mut Context<Self>) -> Div {
        let background = settings.stage.background;
        let show_grid = settings.stage.show_grid;
        let hex_text = self.hex_input.read(cx).value().to_string();
        let hex_empty = hex_text.trim().is_empty();
        let hex_valid = parse_hex_color(&hex_text).is_some();
        let hex_error = if !hex_empty && !hex_valid {
            div().text_xs().text_color(ui::danger()).child(
                "Ese texto no es un color válido. Usá 6 dígitos en hexadecimal, con o sin #, por ejemplo #00B140 o 00B140.",
            )
        } else {
            div()
        };

        let mut grid = div().flex().flex_col().gap_2();
        for pair in StageBackground::ALL.chunks(2) {
            let mut row = div().flex().flex_row().gap_2();
            for option in pair {
                row = row.child(
                    Self::background_tile(*option, background == *option, &settings.stage, cx)
                        .flex_1(),
                );
            }
            grid = grid.child(row);
        }

        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(ui::settings_label("Fondo del escenario"))
                    .child(grid)
                    .child(ui::settings_hint(
                        "Verde, azul, magenta y personalizado se recortan con Chroma Key.",
                    )),
            )
            .child(ui::settings_divider())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(ui::settings_sub_label(
                        "icons/color-picker.svg",
                        "Color personalizado (hexadecimal)",
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .w(px(32.))
                                    .h(px(32.))
                                    .rounded(px(8.))
                                    .border_1()
                                    .border_color(ui::settings_card_border())
                                    .bg(rgb(custom_hex(&settings.stage))),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .h(px(32.))
                                    .px(px(10.))
                                    .flex()
                                    .items_center()
                                    .bg(ui::settings_well())
                                    .border_1()
                                    .border_color(ui::settings_card_border())
                                    .rounded(px(9.))
                                    .child(Input::new(&self.hex_input)),
                            ),
                    )
                    .child(ui::settings_hint(
                        "Ingresá el color en hexadecimal, con o sin #, por ejemplo #00B140 o 00B140. Al escribir un color válido, el fondo cambia a Personalizado automáticamente.",
                    ))
                    .child(hex_error),
            )
            .child(ui::settings_divider())
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div().flex().flex_col().gap(px(1.)).child(ui::settings_label("Rejilla")).child(
                            ui::settings_hint("Guía para centrar al avatar."),
                        ),
                    )
                    .child(ui::settings_switch("show-grid", show_grid).on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _: &MouseDownEvent, _, cx| {
                            let next = !this.state.read(cx).settings.stage.show_grid;
                            this.update_state(cx, move |state| {
                                state.set_show_grid(next);
                            });
                        }),
                    )),
            )
            .child(ui::settings_divider())
            .child(
                ui::settings_button(
                    "reset-view",
                    Some("icons/crosshair.svg"),
                    "Centrar avatar",
                )
                .w_full()
                .justify_center()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, _, cx| {
                        this.update_state(cx, |state| state.reset_avatar_view());
                    }),
                ),
            )
            .child(ui::settings_hint(
                "Arrastrá el avatar en el escenario para moverlo.",
            ))
    }

    fn avatar_thumb(image: Option<std::sync::Arc<Image>>) -> Div {
        let mut thumb = div()
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .w(px(44.))
            .h(px(44.))
            .rounded(px(10.))
            .bg(ui::settings_well())
            .border_1()
            .border_color(ui::settings_card_border())
            .overflow_hidden();
        if let Some(image) = image {
            thumb = thumb.child(
                img(image)
                    .w(px(40.))
                    .h(px(40.))
                    .object_fit(ObjectFit::Contain),
            );
        } else {
            thumb = thumb.child(
                div()
                    .text_xs()
                    .text_color(ui::settings_faint())
                    .child("PNG"),
            );
        }
        thumb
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

        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_3()
            .py(px(6.))
            .child(Self::avatar_thumb(thumb))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_sm()
                            .text_color(ui::settings_text())
                            .child(slot.title()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(ui::settings_faint())
                            .truncate()
                            .child(file),
                    ),
            )
            .child(
                ui::settings_button(pick_id, Some("icons/photo-plus.svg"), "Elegir").on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                        this.pick_png(slot, cx);
                    }),
                ),
            )
    }

    fn background_tile(
        option: StageBackground,
        selected: bool,
        stage: &StageSettings,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let color = match option {
            StageBackground::Transparent => rgba(0x00000000),
            StageBackground::Green => ui::chroma_green(),
            StageBackground::Blue => ui::chroma_blue(),
            StageBackground::Magenta => ui::chroma_magenta(),
            StageBackground::Dark => ui::stage_dark(),
            StageBackground::Checker => ui::checker_light(),
            StageBackground::Custom => rgb(custom_hex(stage)),
        };
        let mut tile = ui::settings_device_row(("bg-tile", option as usize), selected)
            .border_1()
            .border_color(if selected {
                ui::settings_accent()
            } else {
                rgba(0x00000000)
            })
            .child(
                div()
                    .flex_shrink_0()
                    .w(px(14.))
                    .h(px(14.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(ui::settings_tile_border())
                    .bg(color),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .text_color(if selected {
                        ui::settings_text()
                    } else {
                        ui::settings_muted()
                    })
                    .child(option.title()),
            );
        if selected {
            tile = tile.child(ui::settings_check(ui::settings_accent()));
        }
        tile.on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                this.update_state(cx, move |state| {
                    state.set_stage_background(option);
                });
            }),
        )
    }
}

/// Color personalizado del fondo como hexadecimal para `rgb()`.
fn custom_hex(stage: &StageSettings) -> u32 {
    ((stage.custom_r as u32) << 16) | ((stage.custom_g as u32) << 8) | (stage.custom_b as u32)
}

/// Acepta `#RRGGBB`, `RRGGBB` o la forma corta `#RGB` / `RGB` y devuelve
/// el RGB. Devuelve `None` con texto incompleto o con caracteres fuera de
/// hexadecimal: la interfaz solo aplica el fondo con un color válido.
fn parse_hex_color(text: &str) -> Option<(u8, u8, u8)> {
    let trimmed = text.trim();
    let hex = trimmed.strip_prefix('#').unwrap_or(trimmed).trim();
    let expanded;
    let hex = if hex.len() == 3 {
        expanded = hex.chars().flat_map(|c| [c, c]).collect::<String>();
        &expanded
    } else {
        hex
    };
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some((r, g, b))
}

/// Lleva un nivel en dBFS a la escala visible 0..=1.
fn db_fraction(db: f32) -> f32 {
    ((db.clamp(METER_FLOOR_DB, 0.0) - METER_FLOOR_DB) / -METER_FLOOR_DB).clamp(0.0, 1.0)
}

/// Formatea dBFS con el signo menos tipográfico.
fn format_db(db: f32) -> String {
    format!("{db:.0} dB").replace('-', "−")
}

/// Convierte el arrastre vertical del rombo en sensibilidad (0..=100).
///
/// Arrastrar hacia abajo baja el umbral y sube la sensibilidad. El rombo
/// recorre los 2/3 inferiores de la pista (el umbral va de −20 dB a
/// −60 dB sobre una escala de −60…0 dB), así que el recorrido completo
/// de la pista equivale a 150 puntos de sensibilidad.
fn sensitivity_from_drag(start_sensitivity: f32, dy_px: f32, track_px: f32) -> u8 {
    let start = start_sensitivity.clamp(0.0, 100.0);
    if !dy_px.is_finite() || !track_px.is_finite() || track_px <= 0.0 {
        return start.round() as u8;
    }
    (start + dy_px / track_px * 150.0).clamp(0.0, 100.0).round() as u8
}

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let settings = self.state.read(cx).settings.clone();
        let show_ui = self.show_ui;
        // El campo hexadecimal guarda su propio estado: se sincroniza
        // cuando el ajuste cambió por otro camino (carga inicial).
        self.sync_hex(&settings, &mut *window, cx);

        let mut root = div()
            .size_full()
            .relative()
            .text_color(ui::fg())
            .child(self.stage(cx));

        if show_ui {
            let viewport_height = f32::from(window.viewport_size().height);
            root = root
                .child(self.left_column(cx))
                .child(self.right_column(cx, viewport_height));
            if self.show_help {
                root = root.child(self.obs_help(cx));
            }
            if self.show_mic_modal {
                root = root.child(self.mic_modal(&settings, cx));
            }
        }
        root
    }
}

#[cfg(test)]
mod tests {
    use super::sensitivity_from_drag;

    #[test]
    fn arrastrar_abajo_subir_sensibilidad() {
        // Media pista hacia abajo desde 55 llega arriba del rango útil.
        assert!(sensitivity_from_drag(55.0, 150.0, 300.0) > 55);
        assert_eq!(sensitivity_from_drag(55.0, 300.0, 300.0), 100);
    }

    #[test]
    fn arrastrar_arriba_baja_sensibilidad() {
        assert!(sensitivity_from_drag(55.0, -60.0, 300.0) < 55);
        assert_eq!(sensitivity_from_drag(55.0, -300.0, 300.0), 0);
    }

    #[test]
    fn sin_desplazamiento_no_cambia() {
        assert_eq!(sensitivity_from_drag(55.0, 0.0, 300.0), 55);
    }

    #[test]
    fn pista_invalida_devuelve_el_inicio() {
        assert_eq!(sensitivity_from_drag(55.0, 120.0, 0.0), 55);
        assert_eq!(sensitivity_from_drag(55.0, f32::NAN, 300.0), 55);
    }
}
