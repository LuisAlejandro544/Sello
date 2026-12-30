//! Codificador y decodificador **rANS de 32 bits** (Range Asymmetric Numeral Systems).
//!
//! Implementación propia sin librerías externas:
//! - Escala de probabilidad `PROB_SCALE = 4096` (`2^12`).
//! - Límite inferior de normalización `RANS_L = 1 << 23`.
//! - Codificación en orden inverso y decodificación lineal en `O(N)` mediante una tabla
//!   de búsqueda de 4 KiB que cabe íntegramente en la caché L1 de CPUs de gama baja.

const PROB_BITS: u32 = 12;
const PROB_SCALE: u32 = 1 << PROB_BITS; // 4096
const RANS_L: u32 = 1 << 23;

/// Construye frecuencias normalizadas cuya suma es exactamente `PROB_SCALE` (4096),
/// asegurando que todo símbolo presente en `input` conserve frecuencia `>= 1`.
fn build_normalized_freqs(input: &[u8]) -> [u16; 256] {
    let mut counts = [0u64; 256];
    for &b in input {
        counts[b as usize] += 1;
    }

    let total = input.len() as u64;
    let mut freqs = [0u16; 256];
    let mut sum = 0u32;
    let mut max_sym = 0usize;
    let mut max_count = 0u64;

    for s in 0..256 {
        if counts[s] > 0 {
            if counts[s] > max_count {
                max_count = counts[s];
                max_sym = s;
            }
            let scaled = ((counts[s] * PROB_SCALE as u64) / total).max(1) as u16;
            freqs[s] = scaled;
            sum += scaled as u32;
        }
    }

    // Ajusta el redondeo en los símbolos de mayor frecuencia para garantizar suma == 4096.
    if sum < PROB_SCALE {
        freqs[max_sym] += (PROB_SCALE - sum) as u16;
    } else {
        let mut excess = sum - PROB_SCALE;
        while excess > 0 {
            // Busca el símbolo más grande mayor que 1 para recortar sin eliminar ningún símbolo.
            let mut best = max_sym;
            let mut best_f = 0u16;
            for s in 0..256 {
                if freqs[s] > best_f {
                    best_f = freqs[s];
                    best = s;
                }
            }
            if freqs[best] <= 1 {
                break;
            }
            let cut = excess.min((freqs[best] - 1) as u32) as u16;
            freqs[best] -= cut;
            excess -= cut as u32;
        }
    }

    freqs
}

fn build_cum_freqs(freqs: &[u16; 256]) -> [u16; 256] {
    let mut cum = [0u16; 256];
    let mut acc = 0u32;
    for s in 0..256 {
        cum[s] = acc as u16;
        acc += freqs[s] as u32;
    }
    cum
}

/// Precalcula el multiplicador recíproco entero exacto para dividir `x < 2^31` entre `f ∈ 1..=4096`.
///
/// Garantiza `((x as u64) * (rcp as u64)) >> shift == x / f` sin divisiones ni punto flotante,
/// produciendo exactamente el mismo resultado en arquitecturas de 32 y 64 bits.
#[inline]
fn build_reciprocal(f: u16) -> (u32, u8) {
    if f <= 1 {
        return (1u32 << 31, 31);
    }
    let l = 32 - ((f - 1) as u32).leading_zeros();
    let shift = 31 + l;
    let rcp = (((1u64 << shift) + f as u64 - 1) / f as u64) as u32;
    (rcp, shift as u8)
}

/// Codifica `input` usando rANS de 32 bits sin divisiones en el bucle caliente.
///
/// Formato de salida (100 % compatible con v1):
/// - `orig_len`: `u32` little-endian
/// - `sym_count`: `u16` little-endian (número de símbolos con frecuencia > 0)
/// - Tabla dispersa: `sym_count` entradas `(sym: u8, freq: u16)`
/// - `state`: `u32` little-endian (estado final)
/// - Flujo de bytes emitido en orden inverso (se lee hacia adelante al decodificar).
pub fn encode(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len() + 32);
    out.extend_from_slice(&(input.len() as u32).to_le_bytes());
    if input.is_empty() {
        return out;
    }

    let freqs = build_normalized_freqs(input);
    let cum = build_cum_freqs(&freqs);

    let mut active_syms = Vec::with_capacity(256);
    let mut rcp = [0u32; 256];
    let mut rcp_shift = [0u8; 256];
    let mut max_states = [0u32; 256];
    const RANS_NORM_SHIFT: u32 = (RANS_L >> PROB_BITS) << 8; // 1 << 19

    for s in 0..256 {
        let f = freqs[s];
        if f > 0 {
            active_syms.push(s);
            let (m, sh) = build_reciprocal(f);
            rcp[s] = m;
            rcp_shift[s] = sh;
            max_states[s] = RANS_NORM_SHIFT * (f as u32);
        }
    }

    out.extend_from_slice(&(active_syms.len() as u16).to_le_bytes());
    for &s in &active_syms {
        out.push(s as u8);
        out.extend_from_slice(&freqs[s].to_le_bytes());
    }

    let mut state: u32 = RANS_L;
    let mut stream_rev = Vec::with_capacity(input.len());

    for &byte in input.iter().rev() {
        let s = byte as usize;
        let f = freqs[s] as u32;
        let start = cum[s] as u32;
        let max_state = max_states[s];

        // Renormalización: mantiene `state` en `[RANS_L, 256 * RANS_L)` y `< 2^31`.
        while state >= max_state {
            stream_rev.push((state & 0xFF) as u8);
            state >>= 8;
        }

        // Paso rANS exacto sin división: `q = floor(state / f)` con recíproco precalculado.
        let q = (((state as u64) * (rcp[s] as u64)) >> rcp_shift[s]) as u32;
        let r = state - q * f;
        state = (q << PROB_BITS) + r + start;
    }

    out.extend_from_slice(&state.to_le_bytes());
    stream_rev.reverse();
    out.extend_from_slice(&stream_rev);
    out
}

/// Decodifica exactamente un flujo generado por `encode`.
pub fn decode(data: &[u8]) -> Result<Vec<u8>, String> {
    if data.len() < 4 {
        return Err("Cabecera rANS truncada".into());
    }
    let orig_len = u32::from_le_bytes([data[0], data[1], data[2], data[3]]) as usize;
    if orig_len == 0 {
        return Ok(Vec::new());
    }
    if data.len() < 6 {
        return Err("Tabla de frecuencias rANS truncada".into());
    }

    let sym_count = u16::from_le_bytes([data[4], data[5]]) as usize;
    let mut pos = 6usize;
    if pos + sym_count * 3 + 4 > data.len() {
        return Err("Flujo rANS truncado al leer tabla de símbolos".into());
    }

    let mut freqs = [0u16; 256];
    let mut sum = 0u32;
    for _ in 0..sym_count {
        let s = data[pos] as usize;
        let f = u16::from_le_bytes([data[pos + 1], data[pos + 2]]);
        pos += 3;
        if f == 0 {
            return Err("Frecuencia rANS cero inválida".into());
        }
        freqs[s] = f;
        sum += f as u32;
    }
    if sum != PROB_SCALE {
        return Err(format!("Suma de frecuencias rANS inválida: {sum}"));
    }

    let cum = build_cum_freqs(&freqs);
    // Tabla de búsqueda slot -> símbolo de 4 KiB (cabe en caché L1).
    let mut slot_to_sym = [0u8; PROB_SCALE as usize];
    for s in 0..256 {
        if freqs[s] > 0 {
            let start = cum[s] as usize;
            let end = start + freqs[s] as usize;
            slot_to_sym[start..end].fill(s as u8);
        }
    }

    let mut state = u32::from_le_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]);
    pos += 4;

    let mut out = Vec::with_capacity(orig_len);
    for _ in 0..orig_len {
        let slot = (state & (PROB_SCALE - 1)) as usize;
        let sym = slot_to_sym[slot];
        let f = freqs[sym as usize] as u32;
        let start = cum[sym as usize] as u32;

        // Paso inverso exacto de rANS.
        state = f * (state >> PROB_BITS) + (slot as u32 - start);
        while state < RANS_L {
            if pos >= data.len() {
                return Err("Flujo rANS truncado durante renormalización".into());
            }
            state = (state << 8) | (data[pos] as u32);
            pos += 1;
        }
        out.push(sym);
    }

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rans_reconstruye_exactamente_distribucion_sesgada() {
        let mut src = Vec::with_capacity(4096);
        for i in 0..4096 {
            let b = match i % 10 {
                0..=6 => 0,
                7..=8 => 1,
                _ => (i % 7) as u8,
            };
            src.push(b);
        }
        let enc = encode(&src);
        assert!(enc.len() < src.len() / 2);
        let dec = decode(&enc).unwrap();
        assert_eq!(dec, src);
    }

    #[test]
    fn rans_funciona_con_todos_los_256_simbolos() {
        let mut src = Vec::with_capacity(512);
        for i in 0..512 {
            src.push((i % 256) as u8);
        }
        let enc = encode(&src);
        let dec = decode(&enc).unwrap();
        assert_eq!(dec, src);
    }

    #[test]
    fn reciproco_rans_coincide_con_division_entera_exacta() {
        for &f in &[1u16, 2, 3, 5, 7, 15, 16, 127, 255, 256, 1023, 2048, 2049, 4095, 4096] {
            let (rcp, sh) = build_reciprocal(f);
            let max_state = ((RANS_L >> PROB_BITS) << 8) * (f as u32);
            let samples = [0u32, 1, f as u32 - 1, f as u32, f as u32 + 1, RANS_L, max_state - 1];
            for &x in &samples {
                if x < max_state {
                    let q = (((x as u64) * (rcp as u64)) >> sh) as u32;
                    let r = x - q * (f as u32);
                    assert_eq!(q, x / (f as u32), "fallo q para f={f}, x={x}");
                    assert_eq!(r, x % (f as u32), "fallo r para f={f}, x={x}");
                }
            }
        }
    }
}
