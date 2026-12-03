//! Ajustes persistentes y rutas de datos.
//!
//! Esquema v1, sin migraciones: cualquier versión distinta o JSON corrupto
//! vuelve a los valores por defecto. La escritura es atómica (temporal +
//! `rename`, que en Windows reemplaza el destino).

pub mod view;

pub use view::SettingsView;

use std::fs;
use std::path::PathBuf;

use anyhow::Result;
use serde::{Deserialize, Serialize};

/// Versión del esquema de `settings.json`. Solo existe la 1.
pub const SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub schema_version: u32,
    pub audio: AudioSettings,
    pub avatar: AvatarSettings,
    pub window: WindowSettings,
    /// Escena de la ventana única (estilo Veadotube Mini). Los archivos
    /// viejos no la traen: `default` la rellena sin migraciones.
    #[serde(default)]
    pub stage: StageSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            audio: AudioSettings::default(),
            avatar: AvatarSettings::default(),
            window: WindowSettings::default(),
            stage: StageSettings::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AudioSettings {
    pub enabled: bool,
    /// `DeviceId` de cpal serializado con `Display`; `None` = predeterminado.
    pub device_id: Option<String>,
    /// 0 = poco sensible (−20 dBFS) … 100 = muy sensible (−60 dBFS).
    pub sensitivity: u8,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            device_id: None,
            sensitivity: 55,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AvatarSettings {
    /// Ruta relativa al directorio de datos (`avatars/closed.png`).
    pub closed: Option<String>,
    pub open: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindowSettings {
    pub always_on_top: bool,
}

/// Fondo del escenario. Transparente deja ver el escritorio (para que en
/// OBS solo salga el personaje); verde, azul y magenta se recortan con
/// `Chroma Key`; cuadros y oscuro son solo previsualización.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum StageBackground {
    #[default]
    Transparent,
    Green,
    Blue,
    Magenta,
    Dark,
    Checker,
    Custom,
}

impl StageBackground {
    pub const ALL: [Self; 7] = [
        Self::Transparent,
        Self::Green,
        Self::Blue,
        Self::Magenta,
        Self::Dark,
        Self::Checker,
        Self::Custom,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::Transparent => "Transparente",
            Self::Green => "Verde",
            Self::Blue => "Azul",
            Self::Magenta => "Magenta",
            Self::Dark => "Oscuro",
            Self::Checker => "Cuadros",
            Self::Custom => "Personalizado",
        }
    }

    /// Avanza al siguiente fondo (botón de la barra izquierda).
    pub fn next(self) -> Self {
        match self {
            Self::Transparent => Self::Green,
            Self::Green => Self::Blue,
            Self::Blue => Self::Magenta,
            Self::Magenta => Self::Dark,
            Self::Dark => Self::Checker,
            Self::Checker => Self::Custom,
            Self::Custom => Self::Transparent,
        }
    }
}

/// Estado del escenario: fondo, rejilla y encuadre del avatar.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StageSettings {
    pub background: StageBackground,
    pub show_grid: bool,
    /// Desplazamiento del avatar desde el centro, en píxeles lógicos.
    pub offset_x: f32,
    pub offset_y: f32,
    /// Escala del avatar. 1.0 = 320 px de base.
    pub scale: f32,
    /// Color personalizado del fondo (canales 0-255). Se usa cuando el
    /// fondo es `Custom`; elegir un canal lo aplica al instante.
    #[serde(default = "default_custom_red")]
    pub custom_r: u8,
    #[serde(default = "default_custom_green")]
    pub custom_g: u8,
    #[serde(default = "default_custom_blue")]
    pub custom_b: u8,
}

fn default_custom_red() -> u8 {
    0
}

fn default_custom_green() -> u8 {
    177
}

fn default_custom_blue() -> u8 {
    64
}

impl Default for StageSettings {
    fn default() -> Self {
        Self {
            background: StageBackground::Transparent,
            show_grid: true,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            custom_r: default_custom_red(),
            custom_g: default_custom_green(),
            custom_b: default_custom_blue(),
        }
    }
}

impl Default for WindowSettings {
    fn default() -> Self {
        Self {
            always_on_top: true,
        }
    }
}

impl Settings {
    /// Lee los ajustes; cualquier problema devuelve los valores por defecto.
    pub fn load(paths: &Paths) -> Self {
        let Ok(text) = fs::read_to_string(&paths.settings) else {
            return Self::default();
        };
        let Ok(settings) = serde_json::from_str::<Self>(&text) else {
            return Self::default();
        };
        if settings.schema_version != SCHEMA_VERSION {
            return Self::default();
        }
        let mut settings = settings;
        settings.sanitize();
        settings
    }

    /// Escribe `settings.json` de forma atómica.
    pub fn save(&self, paths: &Paths) -> Result<()> {
        paths.ensure()?;
        let json = serde_json::to_vec_pretty(self)?;
        let tmp = paths.settings.with_extension("json.tmp");
        fs::write(&tmp, json)?;
        fs::rename(&tmp, &paths.settings)?;
        Ok(())
    }

    /// Corrige valores fuera de rango para que la escena siempre sea válida.
    fn sanitize(&mut self) {
        self.audio.sensitivity = self.audio.sensitivity.min(100);

        if !self.stage.offset_x.is_finite() {
            self.stage.offset_x = 0.0;
        }
        if !self.stage.offset_y.is_finite() {
            self.stage.offset_y = 0.0;
        }
        self.stage.offset_x = self.stage.offset_x.clamp(-1600.0, 1600.0);
        self.stage.offset_y = self.stage.offset_y.clamp(-1600.0, 1600.0);
        if !self.stage.scale.is_finite() {
            self.stage.scale = 1.0;
        }
        self.stage.scale = self.stage.scale.clamp(0.2, 4.0);
    }
}

/// Rutas de datos: `%APPDATA%\pngtuber-lite` o equivalente XDG/HOME.
#[derive(Clone, Debug)]
pub struct Paths {
    pub dir: PathBuf,
    pub settings: PathBuf,
    pub avatars: PathBuf,
}

impl Paths {
    pub fn discover() -> Self {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from))
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
            .unwrap_or_else(|| PathBuf::from("."));

        let dir = base.join("pngtuber-lite");
        Self {
            settings: dir.join("settings.json"),
            avatars: dir.join("avatars"),
            dir,
        }
    }

    pub fn ensure(&self) -> Result<()> {
        fs::create_dir_all(&self.avatars)?;
        Ok(())
    }

    /// Bytes de un PNG guardado, relativo al directorio de datos.
    pub fn avatar_bytes(&self, relative: &str) -> Option<Vec<u8>> {
        fs::read(self.dir.join(relative)).ok()
    }
}
