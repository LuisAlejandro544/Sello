//! Lectura y escritura de chunks en streaming dentro del contenedor `.sllo`.
//!
//! Cada chunk tiene una cabecera fija de `14` bytes:
//! - `chunk_type`: `u8` (`1 = Keyframe`, `2 = Delta`, `3 = Audio`)
//! - `flags`: `u8`
//! - `timestamp_ms`: `u32`
//! - `payload_len`: `u32`
//! - `payload_crc32`: `u32`
//! Seguido de `payload_len` bytes exactos.

use crc32fast::Hasher;

pub const CHUNK_HEADER_SIZE: usize = 14;

/// Tipo de contenido transportado en un chunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ChunkType {
    Keyframe = 1,
    Delta = 2,
    Audio = 3,
}

impl ChunkType {
    pub fn from_u8(v: u8) -> Result<Self, String> {
        match v {
            1 => Ok(Self::Keyframe),
            2 => Ok(Self::Delta),
            3 => Ok(Self::Audio),
            _ => Err(format!("Tipo de chunk desconocido: {v}")),
        }
    }
}

/// Chunk decodificado del contenedor.
#[derive(Debug, Clone)]
pub struct Chunk {
    pub chunk_type: ChunkType,
    pub flags: u8,
    pub timestamp_ms: u32,
    pub payload: Vec<u8>,
}

/// Escribe un chunk completo al final de `dst` devolviendo el offset donde comenzó.
pub fn write_chunk(dst: &mut Vec<u8>, chunk: &Chunk) -> u64 {
    let offset = dst.len() as u64;
    let mut hasher = Hasher::new();
    hasher.update(&chunk.payload);
    let crc = hasher.finalize();

    dst.push(chunk.chunk_type as u8);
    dst.push(chunk.flags);
    dst.extend_from_slice(&chunk.timestamp_ms.to_le_bytes());
    dst.extend_from_slice(&(chunk.payload.len() as u32).to_le_bytes());
    dst.extend_from_slice(&crc.to_le_bytes());
    dst.extend_from_slice(&chunk.payload);
    offset
}

/// Lee y valida integridad CRC32 de un chunk a partir de `src[offset..]`.
/// Devuelve `(chunk, siguiente_offset)`.
pub fn read_chunk(src: &[u8], offset: usize) -> Result<(Chunk, usize), String> {
    if offset + CHUNK_HEADER_SIZE > src.len() {
        return Err("Cabecera de chunk truncada".into());
    }
    let chunk_type = ChunkType::from_u8(src[offset])?;
    let flags = src[offset + 1];
    let timestamp_ms = u32::from_le_bytes([
        src[offset + 2],
        src[offset + 3],
        src[offset + 4],
        src[offset + 5],
    ]);
    let payload_len = u32::from_le_bytes([
        src[offset + 6],
        src[offset + 7],
        src[offset + 8],
        src[offset + 9],
    ]) as usize;
    let stored_crc = u32::from_le_bytes([
        src[offset + 10],
        src[offset + 11],
        src[offset + 12],
        src[offset + 13],
    ]);

    let payload_start = offset + CHUNK_HEADER_SIZE;
    let payload_end = payload_start
        .checked_add(payload_len)
        .ok_or_else(|| "Desbordamiento de tamaño de chunk".to_string())?;
    if payload_end > src.len() {
        return Err("Carga útil de chunk truncada".into());
    }

    let payload = &src[payload_start..payload_end];
    let mut hasher = Hasher::new();
    hasher.update(payload);
    let actual_crc = hasher.finalize();
    if actual_crc != stored_crc {
        return Err(format!(
            "CRC32 de chunk corrupto en offset {offset} (esperado {actual_crc:#010x}, leído {stored_crc:#010x})"
        ));
    }

    Ok((
        Chunk {
            chunk_type,
            flags,
            timestamp_ms,
            payload: payload.to_vec(),
        },
        payload_end,
    ))
}
