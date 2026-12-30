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

const CHAIN_DEPTH: usize = 4;

/// Comprime `input` usando `LZ-Sello` sin pérdida con cadena hash corta.
pub fn compress(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len() + 8);
    // Cabecera de 4 bytes: tamaño original sin comprimir (permite pre-alocar en decode).
    out.extend_from_slice(&(input.len() as u32).to_le_bytes());
    if input.is_empty() {
        return out;
    }

    let mut head = vec![u32::MAX; HASH_SIZE];
    let mut prev_chain = vec![u32::MAX; input.len()];
    let mut pos = 0usize;
    let mut lit_start = 0usize;

    while pos + MIN_MATCH <= input.len() {
        let h = hash3(input, pos);
        let mut cand = head[h];
        prev_chain[pos] = cand;
        head[h] = pos as u32;

        let max_len = (input.len() - pos).min(MAX_MATCH);
        let mut best_len = 0usize;
        let mut best_dist = 0usize;
        let mut steps = 0usize;

        while cand != u32::MAX && steps < CHAIN_DEPTH {
            let prev_idx = cand as usize;
            let dist = pos - prev_idx;
            if dist == 0 || dist > WINDOW_SIZE {
                break;
            }
            if input[prev_idx] == input[pos]
                && input[prev_idx + 1] == input[pos + 1]
                && input[prev_idx + 2] == input[pos + 2]
            {
                let mut len = 3usize;
                while len < max_len && input[prev_idx + len] == input[pos + len] {
                    len += 1;
                }
                if len > best_len {
                    best_len = len;
                    best_dist = dist;
                    if best_len == max_len {
                        break;
                    }
                }
            }
            cand = prev_chain[prev_idx];
            steps += 1;
        }

        // Solo emite coincidencia si ahorra espacio o empata frente a literales.
        if best_len >= 4 || (best_len == 3 && lit_start == pos) {
            if lit_start < pos {
                flush_literals(&mut out, &input[lit_start..pos]);
            }
            out.push(0x80 | ((best_len - MIN_MATCH) as u8));
            out.extend_from_slice(&(best_dist as u16).to_le_bytes());

            // Enlaza la tabla hash para las posiciones intermedias.
            let end = pos + best_len;
            let mut p = pos + 1;
            while p < end && p + MIN_MATCH <= input.len() {
                let hp = hash3(input, p);
                prev_chain[p] = head[hp];
                head[hp] = p as u32;
                p += 1;
            }
            pos = end;
            lit_start = pos;
            continue;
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
            if dist >= len {
                // Copia en bloque rápida cuando no existe solapamiento.
                let src_start = out.len() - dist;
                out.extend_from_within(src_start..src_start + len);
            } else {
                // Copia byte a byte para coincidencias solapadas (RLE implícito).
                for _ in 0..len {
                    let b = out[out.len() - dist];
                    out.push(b);
                }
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
