//! Módulo `codec`: API pública de alto nivel para codificar, decodificar e inspeccionar
//! archivos `.sllo` y medir su fidelidad matemática.

pub mod decoder;
pub mod encoder;
pub mod quality;

pub use decoder::{
    BorrowedStreamEvent, StreamEvent, StreamingDecoder, decode_sticker, decode_sticker_streaming,
    inspect_sticker,
};
pub use encoder::{StreamEncoder, clamp_target_fps, encode_sticker};
pub use quality::{QualityReport, compare_audio_pcm16, compare_frames_rgba};

use crate::container::header::SelloHeader;
use crate::container::index::IndexEntry;

/// Pista de audio PCM16 lista para empaquetarse en el contenedor `.sllo`.
#[derive(Debug, Clone)]
pub struct AudioTrack {
    pub sample_rate: u32,
    /// `1` (mono) o `2` (estéreo intercalado `[L, R, L, R, ...]`).
    pub channels: u8,
    pub samples: Vec<i16>,
}

/// Entrada completa para codificar un sticker animado.
#[derive(Debug, Clone)]
pub struct StickerInput {
    pub width: u16,
    pub height: u16,
    pub fps_num: u32,
    pub fps_den: u32,
    /// Cada elemento tiene exactamente `width * height * 4` bytes (`RGBA8`).
    pub frames: Vec<Vec<u8>>,
    pub audio: Option<AudioTrack>,
}

/// Opciones de codificación del formato Sello.
#[derive(Debug, Clone)]
pub struct EncodeOptions {
    /// `0` = sin pérdida bit a bit (`lossless`). `1..=8` = `near-lossless` acotado.
    pub epsilon: u8,
    /// Distancia entre keyframes (I-frames) para arranque y seek instantáneos.
    pub gop_size: u16,
    /// Pone RGB=0 en píxeles con `alpha == 0` para mejorar compresión sin cambio visual.
    pub clean_alpha: bool,
    /// Marca el sticker para reproducción en bucle continuo.
    pub loop_playback: bool,
}

impl Default for EncodeOptions {
    fn default() -> Self {
        Self {
            epsilon: 0,
            gop_size: 30,
            clean_alpha: false,
            loop_playback: true,
        }
    }
}

/// Resultado completo tras decodificar un archivo `.sllo`.
#[derive(Debug, Clone)]
pub struct DecodedSticker {
    pub header: SelloHeader,
    pub index: Vec<IndexEntry>,
    pub frames: Vec<Vec<u8>>,
    pub audio: Option<AudioTrack>,
}

/// Resumen estructural obtenido sin necesidad de descomprimir todos los píxeles.
#[derive(Debug, Clone)]
pub struct StickerInfo {
    pub header: SelloHeader,
    pub total_bytes: usize,
    pub keyframe_count: usize,
    pub delta_frame_count: usize,
    pub audio_chunk_count: usize,
    pub video_payload_bytes: usize,
    pub audio_payload_bytes: usize,
    pub raw_video_bytes: u64,
}
