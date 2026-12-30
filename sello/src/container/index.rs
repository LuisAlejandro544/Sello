//! Tabla de índice temporal (Seek Table) ubicada al final del archivo `.sllo`.
//!
//! Permite saltar instantáneamente a cualquier keyframe o fotograma para reproducción
//! en bucle perfecto y previsualización sin necesidad de escanear todo el archivo.

use crc32fast::Hasher;

pub const INDEX_MAGIC: [u8; 4] = *b"IDX1";

/// Entrada individual de la tabla de índice (17 bytes en disco).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IndexEntry {
    pub frame_index: u32,
    pub chunk_offset: u64,
    pub timestamp_ms: u32,
    pub is_keyframe: bool,
}

/// Serializa la tabla de índice protegida por firma `IDX1` y CRC32.
pub fn serialize_index(entries: &[IndexEntry]) -> Vec<u8> {
    let mut buf = Vec::with_capacity(8 + entries.len() * 17 + 4);
    buf.extend_from_slice(&INDEX_MAGIC);
    buf.extend_from_slice(&(entries.len() as u32).to_le_bytes());

    for e in entries {
        buf.extend_from_slice(&e.frame_index.to_le_bytes());
        buf.extend_from_slice(&e.chunk_offset.to_le_bytes());
        buf.extend_from_slice(&e.timestamp_ms.to_le_bytes());
        buf.push(if e.is_keyframe { 1 } else { 0 });
    }

    let mut hasher = Hasher::new();
    hasher.update(&buf);
    buf.extend_from_slice(&hasher.finalize().to_le_bytes());
    buf
}

/// Deserializa y valida la tabla de índice desde `data`.
pub fn deserialize_index(data: &[u8]) -> Result<Vec<IndexEntry>, String> {
    if data.len() < 12 {
        return Err("Tabla de índice truncada".into());
    }
    if data[0..4] != INDEX_MAGIC {
        return Err("Firma de tabla de índice inválida".into());
    }
    let count = u32::from_le_bytes([data[4], data[5], data[6], data[7]]) as usize;
    let body_len = 8 + count * 17;
    if data.len() < body_len + 4 {
        return Err("Entradas de tabla de índice truncadas".into());
    }

    let mut hasher = Hasher::new();
    hasher.update(&data[0..body_len]);
    let expected = hasher.finalize();
    let stored = u32::from_le_bytes([
        data[body_len],
        data[body_len + 1],
        data[body_len + 2],
        data[body_len + 3],
    ]);
    if expected != stored {
        return Err("CRC32 de tabla de índice inválido".into());
    }

    let mut out = Vec::with_capacity(count);
    let mut pos = 8usize;
    for _ in 0..count {
        let frame_index = u32::from_le_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]);
        let chunk_offset = u64::from_le_bytes([
            data[pos + 4],
            data[pos + 5],
            data[pos + 6],
            data[pos + 7],
            data[pos + 8],
            data[pos + 9],
            data[pos + 10],
            data[pos + 11],
        ]);
        let timestamp_ms =
            u32::from_le_bytes([data[pos + 12], data[pos + 13], data[pos + 14], data[pos + 15]]);
        let is_keyframe = data[pos + 16] != 0;
        pos += 17;
        out.push(IndexEntry {
            frame_index,
            chunk_offset,
            timestamp_ms,
            is_keyframe,
        });
    }

    Ok(out)
}
