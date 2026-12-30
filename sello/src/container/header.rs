//! Cabecera binaria fija de **48 bytes** (little-endian) con verificación IEEE CRC32.
//!
//! Disposición exacta de bytes:
//! - `0..8`:   `magic` (`"SELLO\0\x01\0"`)
//! - `8..10`:  `width` (`u16`)
//! - `10..12`: `height` (`u16`)
//! - `12..16`: `fps_num` (`u32`)
//! - `16..20`: `fps_den` (`u32`)
//! - `20..24`: `frame_count` (`u32`)
//! - `24..26`: `gop_size` (`u16`)
//! - `26..28`: `flags` (`u16`)
//! - `28`:     `epsilon` (`u8`)
//! - `29`:     `preset_id` (`u8`)
//! - `30`:     `audio_channels` (`u8`: `0`, `1` o `2`)
//! - `31`:     `audio_reserved` (`u8`: reservado en `0`)
//! - `32..36`: `audio_sample_rate` (`u32`)
//! - `36..44`: `index_offset` (`u64`)
//! - `44..48`: `header_crc32` (`u32`, sobre los bytes `0..44`)

use crc32fast::Hasher;

use super::{MAGIC, MAX_DURATION_SECS, MAX_FPS, MAX_FRAMES, MAX_HEIGHT, MAX_WIDTH, ResolutionPreset};

pub const HEADER_SIZE: usize = 48;

/// Metadatos globales de un archivo `.sllo`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelloHeader {
    pub width: u16,
    pub height: u16,
    pub fps_num: u32,
    pub fps_den: u32,
    pub frame_count: u32,
    pub gop_size: u16,
    pub flags: u16,
    pub epsilon: u8,
    pub preset: ResolutionPreset,
    pub audio_channels: u8,
    pub audio_sample_rate: u32,
    pub index_offset: u64,
}

impl SelloHeader {
    /// Valida dimensiones, FPS racional, duración máxima y canales de audio.
    pub fn validate(&self) -> Result<(), String> {
        if self.width == 0 || self.height == 0 {
            return Err("Las dimensiones deben ser mayores que cero".into());
        }
        if self.width > MAX_WIDTH || self.height > MAX_HEIGHT {
            return Err(format!(
                "Resolución {}x{} excede el máximo v1 ({}x{})",
                self.width, self.height, MAX_WIDTH, MAX_HEIGHT
            ));
        }
        if self.fps_num == 0 || self.fps_den == 0 {
            return Err("La tasa de fotogramas racional no puede tener ceros".into());
        }
        // Comprueba fps <= 60 usando aritmética entera exacta.
        if (self.fps_num as u64) > (MAX_FPS as u64) * (self.fps_den as u64) {
            return Err(format!("FPS excede el límite v1 de {MAX_FPS} fps"));
        }
        if self.frame_count == 0 || self.frame_count > MAX_FRAMES {
            return Err(format!(
                "Cantidad de fotogramas ({}) fuera de rango (1..={MAX_FRAMES})",
                self.frame_count
            ));
        }
        // Duración total <= 60 segundos: frame_count * fps_den <= 60 * fps_num
        if (self.frame_count as u128) * (self.fps_den as u128)
            > (MAX_DURATION_SECS as u128) * (self.fps_num as u128)
        {
            return Err(format!(
                "Duración excede el límite v1 de {MAX_DURATION_SECS} segundos"
            ));
        }
        if self.audio_channels > 2 {
            return Err(format!(
                "Canales de audio no soportados en v1: {}",
                self.audio_channels
            ));
        }
        if self.epsilon > 8 {
            return Err(format!(
                "Epsilon {} fuera del rango permitido (0..=8)",
                self.epsilon
            ));
        }
        Ok(())
    }

    /// Devuelve la tasa de FPS en coma flotante únicamente para informes informativos.
    pub fn fps_display(&self) -> f64 {
        self.fps_num as f64 / self.fps_den as f64
    }

    /// Duración total en milisegundos con aritmética entera.
    pub fn duration_ms(&self) -> u64 {
        ((self.frame_count as u128) * (self.fps_den as u128) * 1000 / (self.fps_num as u128)) as u64
    }

    /// Serializa la cabecera en exactamente 48 bytes con CRC32 calculado.
    pub fn to_bytes(&self) -> [u8; HEADER_SIZE] {
        let mut buf = [0u8; HEADER_SIZE];
        buf[0..8].copy_from_slice(&MAGIC);
        buf[8..10].copy_from_slice(&self.width.to_le_bytes());
        buf[10..12].copy_from_slice(&self.height.to_le_bytes());
        buf[12..16].copy_from_slice(&self.fps_num.to_le_bytes());
        buf[16..20].copy_from_slice(&self.fps_den.to_le_bytes());
        buf[20..24].copy_from_slice(&self.frame_count.to_le_bytes());
        buf[24..26].copy_from_slice(&self.gop_size.to_le_bytes());
        buf[26..28].copy_from_slice(&self.flags.to_le_bytes());
        buf[28] = self.epsilon;
        buf[29] = self.preset as u8;
        buf[30] = self.audio_channels;
        buf[31] = 0;
        buf[32..36].copy_from_slice(&self.audio_sample_rate.to_le_bytes());
        buf[36..44].copy_from_slice(&self.index_offset.to_le_bytes());

        let mut hasher = Hasher::new();
        hasher.update(&buf[0..44]);
        let crc = hasher.finalize();
        buf[44..48].copy_from_slice(&crc.to_le_bytes());
        buf
    }

    /// Lee, verifica firma mágica y CRC32, y valida los campos de la cabecera.
    pub fn from_bytes(buf: &[u8]) -> Result<Self, String> {
        if buf.len() < HEADER_SIZE {
            return Err("Archivo demasiado corto para contener cabecera Sello".into());
        }
        if buf[0..8] != MAGIC {
            return Err("Firma mágica inválida: no es un archivo Sello v1".into());
        }
        let mut hasher = Hasher::new();
        hasher.update(&buf[0..44]);
        let expected_crc = hasher.finalize();
        let stored_crc = u32::from_le_bytes([buf[44], buf[45], buf[46], buf[47]]);
        if expected_crc != stored_crc {
            return Err(format!(
                "CRC32 de cabecera inválido (esperado {expected_crc:#010x}, leído {stored_crc:#010x})"
            ));
        }

        let header = Self {
            width: u16::from_le_bytes([buf[8], buf[9]]),
            height: u16::from_le_bytes([buf[10], buf[11]]),
            fps_num: u32::from_le_bytes([buf[12], buf[13], buf[14], buf[15]]),
            fps_den: u32::from_le_bytes([buf[16], buf[17], buf[18], buf[19]]),
            frame_count: u32::from_le_bytes([buf[20], buf[21], buf[22], buf[23]]),
            gop_size: u16::from_le_bytes([buf[24], buf[25]]),
            flags: u16::from_le_bytes([buf[26], buf[27]]),
            epsilon: buf[28],
            preset: ResolutionPreset::from_u8(buf[29]),
            audio_channels: buf[30],
            audio_sample_rate: u32::from_le_bytes([buf[32], buf[33], buf[34], buf[35]]),
            index_offset: u64::from_le_bytes([
                buf[36], buf[37], buf[38], buf[39], buf[40], buf[41], buf[42], buf[43],
            ]),
        };
        header.validate()?;
        Ok(header)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cabecera_roundtrip_48_bytes_y_detecta_corrupcion() {
        let h = SelloHeader {
            width: 512,
            height: 512,
            fps_num: 60,
            fps_den: 1,
            frame_count: 120,
            gop_size: 30,
            flags: super::super::FLAG_LOOP,
            epsilon: 0,
            preset: ResolutionPreset::Tipico,
            audio_channels: 2,
            audio_sample_rate: 48000,
            index_offset: 4096,
        };
        let mut bytes = h.to_bytes();
        assert_eq!(bytes.len(), HEADER_SIZE);
        let parsed = SelloHeader::from_bytes(&bytes).unwrap();
        assert_eq!(parsed, h);

        bytes[10] ^= 0xFF;
        assert!(SelloHeader::from_bytes(&bytes).is_err());
    }
}
