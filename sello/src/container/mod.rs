//! Módulo `container`: especificación binaria del archivo `.sllo`.
//!
//! Define constantes, límites de v1 (hasta `1024×1024`, `60 FPS`, `60 s`),
//! perfiles de resolución estándar, cabecera fija de 48 bytes, chunks en streaming
//! y tabla de índice para salto y reproducción instantánea.

pub mod header;
pub mod index;
pub mod io;

/// Firma mágica de 8 bytes que identifica cualquier archivo Sello v1.
pub const MAGIC: [u8; 8] = *b"SELLO\0\x01\0";

/// Límites de la primera versión del formato.
pub const MAX_WIDTH: u16 = 1024;
pub const MAX_HEIGHT: u16 = 1024;
pub const MAX_FPS: u32 = 60;
pub const MAX_DURATION_SECS: u32 = 60;
pub const MAX_FRAMES: u32 = MAX_FPS * MAX_DURATION_SECS; // 3600

/// Banderas globales almacenadas en la cabecera.
pub const FLAG_LOOP: u16 = 1 << 0;
pub const FLAG_HAS_AUDIO: u16 = 1 << 1;
pub const FLAG_NEAR_LOSSLESS: u16 = 1 << 2;
pub const FLAG_CLEAN_ALPHA: u16 = 1 << 3;
/// Imagen o video codificado con el modo lossy propio en enteros (`YCoCg-R + DCT 8×8`, compatible con `WHT`).
pub const FLAG_LOSSY: u16 = 1 << 4;
/// Pista de audio comprimida con cuantización LPC de lazo cerrado propia.
pub const FLAG_LOSSY_AUDIO: u16 = 1 << 5;

/// Perfiles estándar de resolución para stickers animados.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ResolutionPreset {
    /// Resolución pequeña estándar (`256×256`).
    Pequeno = 1,
    /// Resolución típica de stickers (`512×512`).
    Tipico = 2,
    /// Resolución grande HD (`1024×1024`).
    Grande = 3,
    /// Dimensiones personalizadas dentro de `1..=1024`.
    Libre = 0,
}

impl ResolutionPreset {
    /// Devuelve las dimensiones `(width, height)` para presets fijos.
    pub fn dimensions(self) -> Option<(u16, u16)> {
        match self {
            Self::Pequeno => Some((256, 256)),
            Self::Tipico => Some((512, 512)),
            Self::Grande => Some((1024, 1024)),
            Self::Libre => None,
        }
    }

    /// Determina el perfil correspondiente a una pareja `(width, height)`.
    pub fn from_dims(width: u16, height: u16) -> Self {
        match (width, height) {
            (256, 256) => Self::Pequeno,
            (512, 512) => Self::Tipico,
            (1024, 1024) => Self::Grande,
            _ => Self::Libre,
        }
    }

    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Pequeno,
            2 => Self::Tipico,
            3 => Self::Grande,
            _ => Self::Libre,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Pequeno => "pequeño (256x256)",
            Self::Tipico => "típico (512x512)",
            Self::Grande => "grande (1024x1024)",
            Self::Libre => "libre",
        }
    }
}
