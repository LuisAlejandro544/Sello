//! Codificación `RLE0 + Golomb-Rice adaptativo` para residuos enteros no negativos.
//!
//! Especialmente veloz y efectiva cuando abundan los ceros (p. ej. deltas temporales
//! de stickers y predicción LPC de audio). Si un cociente unario alcanza `ESCAPE_Q`
//! (`24`), emite un escape seguido del valor exacto en 32 bits para impedir explosiones
//! de longitud ante picos aislados.

use super::bits::{BitReader, BitWriter};

const ESCAPE_Q: u32 = 24;

/// Calcula el parámetro óptimo `k ∈ 0..=14` a partir de la media de magnitudes.
fn choose_rice_k(values: &[u32]) -> u32 {
    let mut sum = 0u64;
    let mut count = 0u64;
    for &v in values {
        if v > 0 {
            sum += v as u64;
            count += 1;
        }
    }
    if count == 0 {
        return 0;
    }
    let avg = sum / count;
    let mut k = 0u32;
    let mut thresh = 1u64;
    while k < 14 && thresh < avg {
        thresh <<= 1;
        k += 1;
    }
    k
}

#[inline]
fn write_rice_value(bw: &mut BitWriter, v: u32, k: u32) {
    let q = v >> k;
    if q < ESCAPE_Q {
        for _ in 0..q {
            bw.write_bit(1);
        }
        bw.write_bit(0);
        if k > 0 {
            bw.write_bits(v & ((1u32 << k) - 1), k);
        }
    } else {
        for _ in 0..ESCAPE_Q {
            bw.write_bit(1);
        }
        bw.write_bit(0);
        bw.write_bits(v, 32);
    }
}

#[inline]
fn read_rice_value(br: &mut BitReader<'_>, k: u32) -> Result<u32, String> {
    let mut q = 0u32;
    while q < ESCAPE_Q {
        let bit = br.read_bit()?;
        if bit == 0 {
            break;
        }
        q += 1;
    }
    if q == ESCAPE_Q {
        // Consume el delimitador `0` y lee el entero crudo de 32 bits.
        let delim = br.read_bit()?;
        if delim != 0 {
            return Err("Delimitador de escape Golomb-Rice inválido".into());
        }
        return br.read_bits(32);
    }
    let rem = if k > 0 { br.read_bits(k)? } else { 0 };
    Ok((q << k) | rem)
}

/// Codifica `values` con RLE para rachas de ceros y Golomb-Rice para valores distintos de cero.
///
/// Formato de stream:
/// - Primer byte: `k` (`0..=14`)
/// - Tokens:
///   - `0` + Rice(`run - 1`, `k_run = 3`): racha de `run` ceros (`run >= 1`)
///   - `1` + Rice(`value - 1`, `k`): valor no nulo exacto
pub fn encode_rle_rice(values: &[u32]) -> Vec<u8> {
    let k = choose_rice_k(values);
    let mut bw = BitWriter::with_capacity(1 + values.len() / 2);
    bw.write_bits(k, 8);

    let mut i = 0usize;
    while i < values.len() {
        if values[i] == 0 {
            let start = i;
            while i < values.len() && values[i] == 0 {
                i += 1;
            }
            let run = (i - start) as u32;
            bw.write_bit(0);
            write_rice_value(&mut bw, run - 1, 3);
        } else {
            bw.write_bit(1);
            write_rice_value(&mut bw, values[i] - 1, k);
            i += 1;
        }
    }

    bw.finish()
}

/// Decodifica exactamente `expected_len` valores desde un stream `encode_rle_rice`.
pub fn decode_rle_rice(data: &[u8], expected_len: usize) -> Result<Vec<u32>, String> {
    let mut br = BitReader::new(data);
    let k = br.read_bits(8)?;
    if k > 14 {
        return Err(format!("Parámetro Rice inválido: {k}"));
    }

    let mut out = Vec::with_capacity(expected_len);
    while out.len() < expected_len {
        let is_nonzero = br.read_bit()?;
        if is_nonzero == 0 {
            let run = read_rice_value(&mut br, 3)? + 1;
            let remaining = expected_len - out.len();
            if run as usize > remaining {
                return Err("Racha RLE0 excede la longitud esperada".into());
            }
            out.resize(out.len() + run as usize, 0);
        } else {
            let v = read_rice_value(&mut br, k)? + 1;
            out.push(v);
        }
    }

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rle_rice_soporta_ceros_y_valores_extremos() {
        let mut vals = vec![0u32; 120];
        vals.push(1);
        vals.push(u32::MAX);
        vals.push(0);
        vals.push(42);
        vals.extend(vec![0u32; 50]);
        vals.push(100_000);

        let enc = encode_rle_rice(&vals);
        assert!(enc.len() < vals.len());
        let dec = decode_rle_rice(&enc, vals.len()).unwrap();
        assert_eq!(dec, vals);
    }
}
