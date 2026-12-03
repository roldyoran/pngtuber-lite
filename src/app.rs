//! Estado global de la aplicación y bomba de eventos de audio.
//!
//! `AppState` es la única fuente de verdad: ajustes persistidos, estado de la
//! boca y handle de la ventana única. La vista lo observa y se redibuja
//! solo cuando cambia. El audio corre en su propio hilo y publica eventos por
//! un canal acotado; aquí se drenan en una tarea de GPUI, sin polling.

use async_channel::Receiver;
use gpui_kit::*;

use std::sync::Arc;

use crate::features::audio::devices::DeviceEntry;
use crate::features::audio::{AudioConfig, AudioEvent, AudioService, AudioStatus};
use crate::features::avatar::{AvatarSlot, decode_png};
use crate::features::settings::{Paths, Settings, StageBackground};

/// Estado compartido por la ventana única y su escenario.
pub struct AppState {
    pub settings: Settings,
    pub paths: Paths,
    pub audio: AudioService,
    pub mouth_open: bool,
    pub audio_status: AudioStatus,
    pub audio_error: Option<String>,
    pub devices: Vec<DeviceEntry>,
    pub devices_error: Option<String>,
    pub storage_error: Option<String>,
    /// PNG ya decodificados. Los comparte el escenario y las miniaturas de
    /// estado: se decodifican una sola vez.
    pub avatar_closed: Option<Arc<Image>>,
    pub avatar_open: Option<Arc<Image>>,
    pub main_window: Option<AnyWindowHandle>,
    #[allow(dead_code)]
    pump: Task<()>,
}

impl AppState {
    /// Crea el estado, arranca el hilo de audio y engancha la bomba de eventos.
    pub fn new(cx: &mut Context<Self>, paths: Paths, settings: Settings) -> Self {
        let (events_tx, events_rx) = async_channel::bounded(8);
        let audio = AudioService::start(events_tx);
        let pump = cx.spawn(async move |this, cx| {
            drain_audio(events_rx, this, cx).await;
        });

        let mut state = Self {
            settings,
            paths,
            audio,
            mouth_open: false,
            audio_status: AudioStatus::Stopped,
            audio_error: None,
            devices: Vec::new(),
            devices_error: None,
            storage_error: None,
            avatar_closed: None,
            avatar_open: None,
            main_window: None,
            pump,
        };
        state.apply_audio();
        state.refresh_devices();
        state.reload_avatars();
        state
    }

    /// Decodifica los PNG configurados. Se llama al arrancar y al importar.
    fn reload_avatars(&mut self) {
        let closed = self
            .settings
            .avatar
            .closed
            .as_ref()
            .and_then(|relative| self.paths.avatar_bytes(relative))
            .and_then(decode_png);
        let open = self
            .settings
            .avatar
            .open
            .as_ref()
            .and_then(|relative| self.paths.avatar_bytes(relative))
            .and_then(decode_png);
        self.avatar_closed = closed;
        self.avatar_open = open;
    }

    /// Aplica la configuración de audio vigente al hilo dueño del stream.
    pub fn apply_audio(&self) {
        self.audio.apply(AudioConfig {
            enabled: self.settings.audio.enabled,
            device_id: self.settings.audio.device_id.clone(),
            sensitivity: self.settings.audio.sensitivity,
        });
    }

    /// Pide al hilo de audio la lista de micrófonos.
    pub fn refresh_devices(&self) {
        self.audio.refresh_devices();
    }

    /// Nivel RMS instantáneo en dBFS; `−∞` si no hay captura.
    pub fn level_db(&self) -> f32 {
        self.audio.level_db()
    }

    /// Descarta el último aviso del micrófono.
    pub fn clear_audio_error(&mut self) {
        self.audio_error = None;
    }

    /// Guarda los ajustes de forma atómica y deja constancia de un fallo.
    pub fn persist(&mut self) {
        match self.settings.save(&self.paths) {
            Ok(()) => self.storage_error = None,
            Err(error) => self.storage_error = Some(format!("No se pudo guardar: {error:#}")),
        }
    }

    pub fn set_audio_enabled(&mut self, enabled: bool) {
        if self.settings.audio.enabled == enabled {
            return;
        }
        self.settings.audio.enabled = enabled;
        self.persist();
        self.apply_audio();
    }

    pub fn set_device(&mut self, device_id: Option<String>) {
        if self.settings.audio.device_id == device_id {
            return;
        }
        self.settings.audio.device_id = device_id;
        self.persist();
        self.apply_audio();
    }

    pub fn set_sensitivity(&mut self, sensitivity: u8) {
        let sensitivity = sensitivity.min(100);
        if self.settings.audio.sensitivity == sensitivity {
            return;
        }
        self.settings.audio.sensitivity = sensitivity;
        self.persist();
        self.apply_audio();
    }

    pub fn set_always_on_top(&mut self, always_on_top: bool) {
        if self.settings.window.always_on_top == always_on_top {
            return;
        }
        self.settings.window.always_on_top = always_on_top;
        self.persist();
    }

    pub fn set_stage_background(&mut self, background: StageBackground) {
        if self.settings.stage.background == background {
            return;
        }
        self.settings.stage.background = background;
        self.persist();
    }

    pub fn cycle_stage_background(&mut self) {
        let next = self.settings.stage.background.next();
        self.settings.stage.background = next;
        self.persist();
    }

    /// Canal del color personalizado (0-255). Elegir un canal aplica el
    /// fondo personalizado al instante, como un selector de color.
    pub fn set_custom_red(&mut self, value: u8) {
        self.set_custom_channel(0, value);
    }

    pub fn set_custom_green(&mut self, value: u8) {
        self.set_custom_channel(1, value);
    }

    pub fn set_custom_blue(&mut self, value: u8) {
        self.set_custom_channel(2, value);
    }

    fn set_custom_channel(&mut self, channel: u8, value: u8) {
        let current = match channel {
            0 => self.settings.stage.custom_r,
            1 => self.settings.stage.custom_g,
            _ => self.settings.stage.custom_b,
        };
        if current == value && self.settings.stage.background == StageBackground::Custom {
            return;
        }
        match channel {
            0 => self.settings.stage.custom_r = value,
            1 => self.settings.stage.custom_g = value,
            _ => self.settings.stage.custom_b = value,
        }
        self.settings.stage.background = StageBackground::Custom;
        self.persist();
    }

    /// Abre el selector de color nativo y aplica el elegido al fondo.
    pub fn pick_custom_color(&mut self) {
        let initial = (
            self.settings.stage.custom_r,
            self.settings.stage.custom_g,
            self.settings.stage.custom_b,
        );
        if let Some((r, g, b)) = crate::win32::pick_color(initial) {
            self.settings.stage.custom_r = r;
            self.settings.stage.custom_g = g;
            self.settings.stage.custom_b = b;
            self.settings.stage.background = StageBackground::Custom;
            self.persist();
        }
    }

    pub fn set_show_grid(&mut self, show_grid: bool) {
        if self.settings.stage.show_grid == show_grid {
            return;
        }
        self.settings.stage.show_grid = show_grid;
        self.persist();
    }

    /// Mueve el avatar mientras se arrastra. No persiste en cada píxel:
    /// la vista guarda al soltar el botón.
    pub fn move_avatar_live(&mut self, dx: f32, dy: f32) {
        if !dx.is_finite() || !dy.is_finite() {
            return;
        }
        self.settings.stage.offset_x = (self.settings.stage.offset_x + dx).clamp(-1600.0, 1600.0);
        self.settings.stage.offset_y = (self.settings.stage.offset_y + dy).clamp(-1600.0, 1600.0);
    }

    pub fn set_avatar_scale(&mut self, scale: f32) {
        let scale = if scale.is_finite() {
            scale.clamp(0.2, 4.0)
        } else {
            1.0
        };
        if (self.settings.stage.scale - scale).abs() < f32::EPSILON {
            return;
        }
        self.settings.stage.scale = scale;
        self.persist();
    }

    pub fn set_avatar(&mut self, slot: AvatarSlot, relative: String) {
        let changed = match slot {
            AvatarSlot::Closed => self.settings.avatar.closed.as_deref() != Some(relative.as_str()),
            AvatarSlot::Open => self.settings.avatar.open.as_deref() != Some(relative.as_str()),
        };
        match slot {
            AvatarSlot::Closed => self.settings.avatar.closed = Some(relative),
            AvatarSlot::Open => self.settings.avatar.open = Some(relative),
        }
        // El archivo pudo cambiar aunque la ruta sea la misma: recargar siempre.
        self.reload_avatars();
        if changed {
            self.persist();
        }
    }

    /// Centra el avatar y restaura su tamaño base.
    pub fn reset_avatar_view(&mut self) {
        let centered = self.settings.stage.offset_x.abs() < 0.5
            && self.settings.stage.offset_y.abs() < 0.5
            && (self.settings.stage.scale - 1.0).abs() < f32::EPSILON;
        if centered {
            return;
        }
        self.settings.stage.offset_x = 0.0;
        self.settings.stage.offset_y = 0.0;
        self.settings.stage.scale = 1.0;
        self.persist();
    }

    fn on_audio_event(&mut self, event: AudioEvent) -> bool {
        match event {
            AudioEvent::Mouth(open) => {
                let changed = self.mouth_open != open;
                self.mouth_open = open;
                changed
            }
            AudioEvent::Status(status) => {
                let limpio = if matches!(&status, AudioStatus::Error(_)) {
                    false
                } else {
                    self.audio_error.take().is_some()
                };
                let changed = limpio || self.audio_status != status;
                self.audio_status = status;
                changed
            }
            AudioEvent::Devices(list) => {
                let habia_error = self.devices_error.take().is_some();
                if self.devices == list {
                    return habia_error;
                }
                self.devices = list;
                true
            }
            AudioEvent::DevicesError(message) => {
                self.devices_error = Some(message);
                true
            }
            AudioEvent::Error(message) => {
                self.audio_error = Some(message);
                true
            }
        }
    }
}

/// Drena eventos de audio hasta que se cierre el canal o muera el estado.
///
/// Tras el primer `recv`, vacía con `try_recv` y aplica el lote en orden con
/// una sola notificación.
async fn drain_audio(events: Receiver<AudioEvent>, this: WeakEntity<AppState>, cx: &mut AsyncApp) {
    while let Ok(first) = events.recv().await {
        let alive = this
            .update(cx, |state, cx| {
                let mut changed = state.on_audio_event(first);
                while let Ok(event) = events.try_recv() {
                    changed |= state.on_audio_event(event);
                }
                if changed {
                    cx.notify();
                }
            })
            .is_ok();
        if !alive {
            break;
        }
    }
}
