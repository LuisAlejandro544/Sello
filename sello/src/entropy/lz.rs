//! Compresor/descompresor `LZ-Sello` (LZ77 compacto con cadena hash).
//!
//! Usa una ventana deslizante de hasta `65535` bytes (`u16`), ideal para:
//! - Bloques planos y fondos de stickers.
//! - Patrones repetidos entre filas de imágenes y residuos de video.
//!
//! Formato de tokens:
//! - `0..=127`: racha literal de `(ctrl + 1)` bytes (`1..=128`).
//! - `128..=255`: copia de coincidencia de longitud `(ctrl & 0x7F) + 3` (`3..=130`)
//!   seguida de distancia `u16` little-endian (`1..=65535`).

const WINDOW_SIZE: usize = 65535;
const MIN_MATCH: usize = 3;
const MAX_MATCH: usize = 130;
const HASH_BITS: usize = 14;
const HASH_SIZE: usize = 1 << HASH_BITS;

#[inline]
fn hash3(data: &[u8], pos: usize) -> usize {
    let v = (data[pos] as u32) | ((data[pos + 1] as u32) << 8) | ((data[pos + 2] as u32) << 16);
    ((v.wrapping_mul(2_654_435_761)) >> (32 - HASH_BITS)) as usize
}

fn flush_literals(out: &mut Vec<u8>, lits: &[u8]) {
    let mut off = 0usize;
    while off < lits.len() {
        let chunk = (lits.len() - off).min(128);
        out.push((chunk - 1) as u8);
        out.extend_from_slice(&lits[off..off + chunk]);
        off += chunk;
    }
}

/// Comprime `input` usando `LZ-Sello` sin pérdida.
pub fn compress(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len() + 8);
    // Cabecera de 4 bytes: tamaño original sin comprimir (permite pre-alocar en decode).
    out.extend_from_slice(&(input.len() as u32).to_le_bytes());
    if input.is_empty() {
        return out;
    }

    let mut head = vec![u32::MAX; HASH_SIZE];
    let mut pos = 0usize;
    let mut lit_start = 0usize;

    while pos + MIN_MATCH <= input.len() {
        let h = hash3(input, pos);
        let prev = head[h];
        head[h] = pos as u32;

        if prev != u32::MAX {
            let prev_idx = prev as usize;
            let dist = pos - prev_idx;
            if dist > 0 && dist <= WINDOW_SIZE && input[prev_idx..prev_idx + 3] == input[pos..pos + 3] {
                let max_len = (input.len() - pos).min(MAX_MATCH);
                let mut len = 3usize;
                while len < max_len && input[prev_idx + len] == input[pos + len] {
                    len += 1;
                }

                // Solo emite coincidencia si ahorra espacio o empata frente a literales.
                if len >= 4 || (len == 3 && lit_start == pos) {
                    if lit_start < pos {
                        flush_literals(&mut out, &input[lit_start..pos]);
                    }
                    out.push(0x80 | ((len - MIN_MATCH) as u8));
                    out.extend_from_slice(&(dist as u16).to_le_bytes());

                    // Actualiza la tabla hash para las posiciones intermedias (acelera matches en cadena).
                    let end = pos + len;
                    let mut p = pos + 1;
                    while p < end && p + MIN_MATCH <= input.len() {
                        head[hash3(input, p)] = p as u32;
                        p += 1;
                    }
                    pos = end;
                    lit_start = pos;
                    continue;
                }
            }
        }
        pos += 1;
    }

    if lit_start < input.len() {
        flush_literals(&mut out, &input[lit_start..]);
    }
    out
}

/// Descomprime exactamente un stream `LZ-Sello`.
pub fn decompress(data: &[u8]) -> Result<Vec<u8>, String> {
    if data.len() < 4 {
        return Err("Cabecera LZ-Sello truncada".into());
    }
    let orig_len = u32::from_le_bytes([data[0], data[1], data[2], data[3]]) as usize;
    let mut out = Vec::with_capacity(orig_len);
    let mut pos = 4usize;

    while pos < data.len() {
        let ctrl = data[pos];
        pos += 1;
        if ctrl < 0x80 {
            let count = (ctrl as usize) + 1;
            if pos + count > data.len() {
                return Err("Literales LZ-Sello truncados".into());
            }
            if out.len() + count > orig_len {
                return Err("Desbordamiento de literales LZ-Sello".into());
            }
            out.extend_from_slice(&data[pos..pos + count]);
            pos += count;
        } else {
            let len = ((ctrl & 0x7F) as usize) + MIN_MATCH;
            if pos + 2 > data.len() {
                return Err("Distancia LZ-Sello truncada".into());
            }
            let dist = u16::from_le_bytes([data[pos], data[pos + 1]]) as usize;
            pos += 2;
            if dist == 0 || dist > out.len() {
                return Err(format!("Distancia LZ-Sello inválida: {dist}"));
            }
            if out.len() + len > orig_len {
                return Err("Desbordamiento de coincidencia LZ-Sello".into());
            }
            // Copia byte a byte para soportar coincidencias solapadas (RLE implícito).
            for _ in 0..len {
                let b = out[out.len() - dist];
                out.push(b);
            }
        }
    }

    if out.len() != orig_len {
        return Err("Tamaño final LZ-Sello no coincide con la cabecera".into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lz_sello_comprime_y_revierte_exacto() {
        let mut src = Vec::new();
        for i in 0..40 {
            src.extend_from_slice(b"AAAAAAAAAAAAAAAAABBBBBBBBBBBBB");
            src.push(i as u8);
        }
        let c = compress(&src);
        assert!(c.len() < src.len() / 2);
        assert_eq!(decompress(&c).unwrap(), src);
    }
}
