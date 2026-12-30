//! Codificador y decodificador **lossy propio** en aritmética entera exacta.
//!
//! Evolución compatible dentro del formato `.sllo` (sin WebP, JPEG, VP9 ni H.264,
//! y sin punto flotante):
//! - `submodo 3`: `YCoCg-R 4:2:0 + WHT 8×8` (lectura retrocompatible).
//! - `submodo 4`: `YCoCg-R + DCT 8×8 v1` (lectura retrocompatible).
//! - `submodo 5`: `YCoCg-R + DCT 8×8 v2` (sin doble redondeo, DC 2D MED, AC EOB+RLE zigzag).
//! - `submodo 6` (actual): `YCoCg-R + DCT 8×8 v3`, añade escala real de crominancia `Co`/`Cg`
//!   (`2×` respecto a `Y`), `rANS` multicontexto por banda de frecuencia AC, *dead-zone* suave
//!   en calidades altas, alpha binario `1 bit` y relleno de bordes transparentes (*edge padding*).
//!
//! Toda la matemática se ejecuta en enteros `i32`/`i16` para producir exactamente
//! los mismos píxeles en arquitecturas de 32 bits, 64 bits y WebAssembly.

use super::color::{rgb_to_ycocg_r, ycocg_r_to_rgb};

/// Tamaño fijo de bloque para la transformada `WHT 2D`.
pub const LOSSY_BLOCK: usize = 8;

/// Permutación que ordena los índices de la matriz Hadamard 8×8 por frecuencia (cambios de signo).
const SEQ_FROM_HAD: [usize; 8] = [0, 4, 6, 2, 3, 7, 5, 1];

/// Orden de escaneo zigzag para bloques de `8×8` `(fila_freq, col_freq)`.
pub(crate) const ZIGZAG_8X8: [(usize, usize); 64] = [
    (0, 0),
    (0, 1),
    (1, 0),
    (2, 0),
    (1, 1),
    (0, 2),
    (0, 3),
    (1, 2),
    (2, 1),
    (3, 0),
    (4, 0),
    (3, 1),
    (2, 2),
    (1, 3),
    (0, 4),
    (0, 5),
    (1, 4),
    (2, 3),
    (3, 2),
    (4, 1),
    (5, 0),
    (6, 0),
    (5, 1),
    (4, 2),
    (3, 3),
    (2, 4),
    (1, 5),
    (0, 6),
    (0, 7),
    (1, 6),
    (2, 5),
    (3, 4),
    (4, 3),
    (5, 2),
    (6, 1),
    (7, 0),
    (7, 1),
    (6, 2),
    (5, 3),
    (4, 4),
    (3, 5),
    (2, 6),
    (1, 7),
    (2, 7),
    (3, 6),
    (4, 5),
    (5, 4),
    (6, 3),
    (7, 2),
    (7, 3),
    (6, 4),
    (5, 5),
    (4, 6),
    (3, 7),
    (4, 7),
    (5, 6),
    (6, 5),
    (7, 4),
    (7, 5),
    (6, 6),
    (5, 7),
    (6, 7),
    (7, 6),
    (7, 7),
];

/// Planos cuantizados producidos por el codificador lossy propio.
pub struct LossyEncodedPlanes {
    pub y_coeffs: Vec<i16>,
    pub co_coeffs: Vec<i16>,
    pub cg_coeffs: Vec<i16>,
}

/// División entera con redondeo simétrico al entero más cercano.
#[inline]
pub(crate) fn div_round_i32(val: i32, divisor: i32) -> i32 {
    let half = divisor / 2;
    if val >= 0 {
        (val + half) / divisor
    } else {
        (val - half) / divisor
    }
}

/// Calcula el paso de cuantización entero para un coeficiente `(u + v = freq_sum)`.
#[inline]
pub fn quant_step(quality: u8, is_chroma: bool, freq_sum: usize) -> i32 {
    let q = quality.clamp(1, 100) as i32;
    let u = 100 - q;
    let luma_base = 16 + (u * 2) + ((u * u) * 3) / 100;
    let base = if is_chroma {
        (luma_base * 3) / 2
    } else {
        luma_base
    };
    if freq_sum == 0 {
        base.max(1)
    } else {
        ((base * (16 + freq_sum as i32 * 20)) / 16).max(1)
    }
}

/// Transformada rápida Walsh-Hadamard 1D de 8 puntos (simétrica: es su propia inversa).
#[inline]
fn fwht_1d_8(x: &mut [i32; 8]) {
    // Etapa 1 (salto 1)
    let t0 = x[0] + x[1];
    let t1 = x[0] - x[1];
    let t2 = x[2] + x[3];
    let t3 = x[2] - x[3];
    let t4 = x[4] + x[5];
    let t5 = x[4] - x[5];
    let t6 = x[6] + x[7];
    let t7 = x[6] - x[7];

    // Etapa 2 (salto 2)
    let u0 = t0 + t2;
    let u2 = t0 - t2;
    let u1 = t1 + t3;
    let u3 = t1 - t3;
    let u4 = t4 + t6;
    let u6 = t4 - t6;
    let u5 = t5 + t7;
    let u7 = t5 - t7;

    // Etapa 3 (salto 4)
    x[0] = u0 + u4;
    x[4] = u0 - u4;
    x[1] = u1 + u5;
    x[5] = u1 - u5;
    x[2] = u2 + u6;
    x[6] = u2 - u6;
    x[3] = u3 + u7;
    x[7] = u3 - u7;
}

/// Transformada 2D `WHT 8×8` directa ordenada por frecuencia (`escala = 64`).
fn wht_2d_forward(block: &mut [i32; 64]) {
    let mut tmp = [0i32; 8];
    for r in 0..8 {
        let off = r * 8;
        tmp.copy_from_slice(&block[off..off + 8]);
        fwht_1d_8(&mut tmp);
        for s in 0..8 {
            block[off + s] = tmp[SEQ_FROM_HAD[s]];
        }
    }
    for c in 0..8 {
        for r in 0..8 {
            tmp[r] = block[r * 8 + c];
        }
        fwht_1d_8(&mut tmp);
        for s in 0..8 {
            block[s * 8 + c] = tmp[SEQ_FROM_HAD[s]];
        }
    }
}

/// Transformada 2D `WHT 8×8` inversa desde orden por frecuencia.
fn wht_2d_inverse(block: &mut [i32; 64]) {
    let mut had = [0i32; 8];
    for c in 0..8 {
        for s in 0..8 {
            had[SEQ_FROM_HAD[s]] = block[s * 8 + c];
        }
        fwht_1d_8(&mut had);
        for r in 0..8 {
            block[r * 8 + c] = had[r];
        }
    }
    for r in 0..8 {
        let off = r * 8;
        for s in 0..8 {
            had[SEQ_FROM_HAD[s]] = block[off + s];
        }
        fwht_1d_8(&mut had);
        for c in 0..8 {
            block[off + c] = div_round_i32(had[c], 64);
        }
    }
}

/// Submuestreo cromático `4:2:0` entero promediando bloques `2×2` con borde replicado.
pub(crate) fn downsample_420(plane: &[i16], width: usize, height: usize) -> (Vec<i16>, usize, usize) {
    let cw = width.div_ceil(2);
    let ch = height.div_ceil(2);
    let mut out = Vec::with_capacity(cw * ch);
    for cy in 0..ch {
        let y0 = cy * 2;
        let y1 = (y0 + 1).min(height - 1);
        for cx in 0..cw {
            let x0 = cx * 2;
            let x1 = (x0 + 1).min(width - 1);
            let sum = plane[y0 * width + x0] as i32
                + plane[y0 * width + x1] as i32
                + plane[y1 * width + x0] as i32
                + plane[y1 * width + x1] as i32;
            out.push(div_round_i32(sum, 4) as i16);
        }
    }
    (out, cw, ch)
}

/// Reescalado `4:2:0 -> 4:4:4` bilineal entero simétrico para suavizar transiciones cromáticas.
pub(crate) fn upsample_420(chroma: &[i16], cw: usize, ch: usize, width: usize, height: usize) -> Vec<i16> {
    let mut out = Vec::with_capacity(width * height);
    for y in 0..height {
        let cy0 = y / 2;
        let cy1 = if (y & 1) == 0 {
            cy0.saturating_sub(1)
        } else {
            (cy0 + 1).min(ch - 1)
        };
        for x in 0..width {
            let cx0 = x / 2;
            let cx1 = if (x & 1) == 0 {
                cx0.saturating_sub(1)
            } else {
                (cx0 + 1).min(cw - 1)
            };
            let p00 = chroma[cy0 * cw + cx0] as i32;
            let p01 = chroma[cy0 * cw + cx1] as i32;
            let p10 = chroma[cy1 * cw + cx0] as i32;
            let p11 = chroma[cy1 * cw + cx1] as i32;
            let sum = 9 * p00 + 3 * p01 + 3 * p10 + p11;
            out.push(div_round_i32(sum, 16) as i16);
        }
    }
    out
}

/// Codifica un plano entero en coeficientes cuantizados `WHT 8×8` ordenados por banda zigzag.
fn encode_plane_wht(
    plane: &[i16],
    width: usize,
    height: usize,
    quality: u8,
    is_chroma: bool,
    bias: i32,
) -> Vec<i16> {
    let bx_count = width.div_ceil(LOSSY_BLOCK);
    let by_count = height.div_ceil(LOSSY_BLOCK);
    let num_blocks = bx_count * by_count;
    let mut bands = vec![0i16; num_blocks * 64];
    let mut block = [0i32; 64];
    let mut prev_dc = 0i32;

    for by in 0..by_count {
        for bx in 0..bx_count {
            let block_idx = by * bx_count + bx;
            for r in 0..LOSSY_BLOCK {
                let sy = (by * LOSSY_BLOCK + r).min(height - 1);
                for c in 0..LOSSY_BLOCK {
                    let sx = (bx * LOSSY_BLOCK + c).min(width - 1);
                    block[r * LOSSY_BLOCK + c] = plane[sy * width + sx] as i32 - bias;
                }
            }

            wht_2d_forward(&mut block);

            for (band_idx, &(fr, fc)) in ZIGZAG_8X8.iter().enumerate() {
                let step = quant_step(quality, is_chroma, fr + fc);
                let q = div_round_i32(block[fr * LOSSY_BLOCK + fc], step);
                if band_idx == 0 {
                    // DPCM en DC para aprovechar continuidad de brillo y color entre bloques.
                    let delta = (q - prev_dc).clamp(i16::MIN as i32, i16::MAX as i32);
                    bands[block_idx] = delta as i16;
                    prev_dc += delta;
                } else {
                    bands[band_idx * num_blocks + block_idx] =
                        q.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
                }
            }
        }
    }

    bands
}

/// Decodifica coeficientes `WHT 8×8` ordenados por banda zigzag a un plano entero.
fn decode_plane_wht(
    bands: &[i16],
    width: usize,
    height: usize,
    quality: u8,
    is_chroma: bool,
    bias: i32,
    min_val: i32,
    max_val: i32,
) -> Result<Vec<i16>, String> {
    let bx_count = width.div_ceil(LOSSY_BLOCK);
    let by_count = height.div_ceil(LOSSY_BLOCK);
    let num_blocks = bx_count * by_count;
    let expected = num_blocks * 64;
    if bands.len() != expected {
        return Err(format!(
            "Cantidad de coeficientes lossy inválida: {} (esperados {expected})",
            bands.len()
        ));
    }

    let mut out = vec![0i16; width * height];
    let mut block = [0i32; 64];
    let mut prev_dc = 0i32;

    for by in 0..by_count {
        for bx in 0..bx_count {
            let block_idx = by * bx_count + bx;
            for (band_idx, &(fr, fc)) in ZIGZAG_8X8.iter().enumerate() {
                let step = quant_step(quality, is_chroma, fr + fc);
                let q = if band_idx == 0 {
                    let dc = prev_dc + bands[block_idx] as i32;
                    prev_dc = dc;
                    dc
                } else {
                    bands[band_idx * num_blocks + block_idx] as i32
                };
                block[fr * LOSSY_BLOCK + fc] = q * step;
            }

            wht_2d_inverse(&mut block);

            for r in 0..LOSSY_BLOCK {
                let dy = by * LOSSY_BLOCK + r;
                if dy >= height {
                    break;
                }
                for c in 0..LOSSY_BLOCK {
                    let dx = bx * LOSSY_BLOCK + c;
                    if dx >= width {
                        break;
                    }
                    let val = (block[r * LOSSY_BLOCK + c] + bias).clamp(min_val, max_val);
                    out[dy * width + dx] = val as i16;
                }
            }
        }
    }

    Ok(out)
}

/// Calcula la cantidad exacta de coeficientes `i16` esperados para un plano dado.
pub fn lossy_plane_coeff_count(width: usize, height: usize) -> usize {
    width.div_ceil(LOSSY_BLOCK) * height.div_ceil(LOSSY_BLOCK) * 64
}

/// Codifica los canales RGB de una imagen `RGBA8` usando el lossy propio `YCoCg 4:2:0 + WHT 8×8`.
pub fn encode_lossy_ycocg_420(
    rgba: &[u8],
    width: usize,
    height: usize,
    quality: u8,
) -> LossyEncodedPlanes {
    let pixels = width * height;
    let mut y_plane = Vec::with_capacity(pixels);
    let mut co_plane = Vec::with_capacity(pixels);
    let mut cg_plane = Vec::with_capacity(pixels);

    for px in rgba.chunks_exact(4) {
        let (y, co, cg) = rgb_to_ycocg_r(px[0], px[1], px[2]);
        y_plane.push(y);
        co_plane.push(co);
        cg_plane.push(cg);
    }

    let (co_sub, cw, ch) = downsample_420(&co_plane, width, height);
    let (cg_sub, _, _) = downsample_420(&cg_plane, width, height);

    LossyEncodedPlanes {
        y_coeffs: encode_plane_wht(&y_plane, width, height, quality, false, 128),
        co_coeffs: encode_plane_wht(&co_sub, cw, ch, quality, true, 0),
        cg_coeffs: encode_plane_wht(&cg_sub, cw, ch, quality, true, 0),
    }
}

/// Reconstruye un buffer `RGBA8` a partir de planos `WHT 8×8` y un canal alpha opcional.
pub fn decode_lossy_ycocg_420(
    y_coeffs: &[i16],
    co_coeffs: &[i16],
    cg_coeffs: &[i16],
    alpha_plane: Option<&[i16]>,
    width: usize,
    height: usize,
    quality: u8,
) -> Result<Vec<u8>, String> {
    let cw = width.div_ceil(2);
    let ch = height.div_ceil(2);

    let y_plane = decode_plane_wht(y_coeffs, width, height, quality, false, 128, 0, 255)?;
    let co_sub = decode_plane_wht(co_coeffs, cw, ch, quality, true, 0, -255, 255)?;
    let cg_sub = decode_plane_wht(cg_coeffs, cw, ch, quality, true, 0, -255, 255)?;

    let co_full = upsample_420(&co_sub, cw, ch, width, height);
    let cg_full = upsample_420(&cg_sub, cw, ch, width, height);

    let pixels = width * height;
    let mut rgba = Vec::with_capacity(pixels * 4);
    for i in 0..pixels {
        let (r, g, b) = ycocg_r_to_rgb(y_plane[i], co_full[i], cg_full[i]);
        let a = match alpha_plane {
            Some(ap) => ap[i].clamp(0, 255) as u8,
            None => 255u8,
        };
        rgba.push(r);
        rgba.push(g);
        rgba.push(b);
        rgba.push(a);
    }

    Ok(rgba)
}

/// Modo de muestreo cromático para el codificador lossy `DCT 8×8` (`submodo 4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ChromaMode {
    /// Submuestreo `4:2:0` (mejor compresión para fotos/memes en calidad media/alta).
    Sub420 = 0,
    /// Sin submuestreo `4:4:4` (máxima nitidez en bordes duros, texto y `quality >= 90`).
    Full444 = 1,
}

impl ChromaMode {
    pub fn from_u8(v: u8) -> Result<Self, String> {
        match v {
            0 => Ok(Self::Sub420),
            1 => Ok(Self::Full444),
            _ => Err(format!("Modo de submuestreo cromático inválido: {v}")),
        }
    }

    /// Selección automática recomendada según la calidad solicitada.
    pub fn for_quality(quality: u8) -> Self {
        if quality >= 90 {
            Self::Full444
        } else {
            Self::Sub420
        }
    }
}

/// Matriz perceptual de cuantización para luminancia (`Y`) en bloques `8×8`.
const LUMA_QUANT_8X8: [u8; 64] = [
    16, 11, 10, 16, 24, 40, 51, 61,
    12, 12, 14, 19, 26, 58, 60, 55,
    14, 13, 16, 24, 40, 57, 69, 56,
    14, 17, 22, 29, 51, 87, 80, 62,
    18, 22, 37, 56, 68, 109, 103, 77,
    24, 35, 55, 64, 81, 104, 113, 92,
    49, 64, 78, 87, 103, 121, 120, 101,
    72, 92, 95, 98, 112, 100, 103, 99,
];

/// Matriz perceptual de cuantización para crominancia (`Co`, `Cg`) en bloques `8×8`.
const CHROMA_QUANT_8X8: [u8; 64] = [
    17, 18, 24, 47, 99, 99, 99, 99,
    18, 21, 26, 66, 99, 99, 99, 99,
    24, 26, 56, 99, 99, 99, 99, 99,
    47, 66, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99,
];

/// Paso de cuantización perceptual entero para la `DCT 8×8` (`escala 2D = 64`).
///
/// Usa escala entera clásica: `q = 50` corresponde a `100 %` de la matriz base;
/// `q = 100` fija paso mínimo `4` (~`0.06` px) para evitar desbordamiento `i16`.
#[inline]
pub fn dct_quant_step(quality: u8, is_chroma: bool, row_freq: usize, col_freq: usize) -> i32 {
    let q = quality.clamp(1, 100) as i32;
    let base = if is_chroma {
        CHROMA_QUANT_8X8[row_freq * 8 + col_freq] as i32
    } else {
        LUMA_QUANT_8X8[row_freq * 8 + col_freq] as i32
    };
    if q == 100 {
        return 4;
    }
    let scale_pct = if q < 50 { 5000 / q } else { 200 - 2 * q };
    ((base * scale_pct * 8 + 50) / 100).max(4)
}

/// Transformada discreta del coseno 1D entera de 8 puntos (mariposa ortogonal tipo DCT-II).
///
/// División final por `64` (`>> 6` con redondeo simétrico), escala neta `sqrt(8)` por pasada.
#[inline]
fn dct_1d_8_forward(x: &[i32; 8], out: &mut [i32; 8]) {
    let e0 = x[0] + x[7];
    let e1 = x[1] + x[6];
    let e2 = x[2] + x[5];
    let e3 = x[3] + x[4];

    let ee0 = e0 + e3;
    let ee1 = e1 + e2;
    let eo0 = e0 - e3;
    let eo1 = e1 - e2;

    let o0 = x[0] - x[7];
    let o1 = x[1] - x[6];
    let o2 = x[2] - x[5];
    let o3 = x[3] - x[4];

    out[0] = div_round_i32(64 * (ee0 + ee1), 64);
    out[4] = div_round_i32(64 * (ee0 - ee1), 64);
    out[2] = div_round_i32(83 * eo0 + 36 * eo1, 64);
    out[6] = div_round_i32(36 * eo0 - 83 * eo1, 64);
    out[1] = div_round_i32(89 * o0 + 75 * o1 + 50 * o2 + 18 * o3, 64);
    out[3] = div_round_i32(75 * o0 - 18 * o1 - 89 * o2 - 50 * o3, 64);
    out[5] = div_round_i32(50 * o0 - 89 * o1 + 18 * o2 + 75 * o3, 64);
    out[7] = div_round_i32(18 * o0 - 50 * o1 + 75 * o2 - 89 * o3, 64);
}

/// Transformada discreta del coseno 1D entera inversa de 8 puntos (transpuesta exacta).
///
/// División final por `512` (`32768 / 64`) para recuperar exactamente la escala original.
#[inline]
fn dct_1d_8_inverse(y: &[i32; 8], out: &mut [i32; 8]) {
    let e0 = 64 * (y[0] + y[4]) + 83 * y[2] + 36 * y[6];
    let e1 = 64 * (y[0] - y[4]) + 36 * y[2] - 83 * y[6];
    let e2 = 64 * (y[0] - y[4]) - 36 * y[2] + 83 * y[6];
    let e3 = 64 * (y[0] + y[4]) - 83 * y[2] - 36 * y[6];

    let o0 = 89 * y[1] + 75 * y[3] + 50 * y[5] + 18 * y[7];
    let o1 = 75 * y[1] - 18 * y[3] - 89 * y[5] - 50 * y[7];
    let o2 = 50 * y[1] - 89 * y[3] + 18 * y[5] + 75 * y[7];
    let o3 = 18 * y[1] - 50 * y[3] + 75 * y[5] - 89 * y[7];

    out[0] = div_round_i32(e0 + o0, 512);
    out[7] = div_round_i32(e0 - o0, 512);
    out[1] = div_round_i32(e1 + o1, 512);
    out[6] = div_round_i32(e1 - o1, 512);
    out[2] = div_round_i32(e2 + o2, 512);
    out[5] = div_round_i32(e2 - o2, 512);
    out[3] = div_round_i32(e3 + o3, 512);
    out[4] = div_round_i32(e3 - o3, 512);
}

/// Transformada 2D `DCT 8×8` directa entera (filas y luego columnas, `escala = 64`).
fn dct_2d_forward(block: &mut [i32; 64]) {
    let mut src = [0i32; 8];
    let mut dst = [0i32; 8];
    for r in 0..8 {
        let off = r * 8;
        src.copy_from_slice(&block[off..off + 8]);
        dct_1d_8_forward(&src, &mut dst);
        block[off..off + 8].copy_from_slice(&dst);
    }
    for c in 0..8 {
        for r in 0..8 {
            src[r] = block[r * 8 + c];
        }
        dct_1d_8_forward(&src, &mut dst);
        for r in 0..8 {
            block[r * 8 + c] = dst[r];
        }
    }
}

/// Transformada 2D `DCT 8×8` inversa entera (columnas y luego filas).
fn dct_2d_inverse(block: &mut [i32; 64]) {
    let mut src = [0i32; 8];
    let mut dst = [0i32; 8];
    for c in 0..8 {
        for r in 0..8 {
            src[r] = block[r * 8 + c];
        }
        dct_1d_8_inverse(&src, &mut dst);
        for r in 0..8 {
            block[r * 8 + c] = dst[r];
        }
    }
    for r in 0..8 {
        let off = r * 8;
        src.copy_from_slice(&block[off..off + 8]);
        dct_1d_8_inverse(&src, &mut dst);
        block[off..off + 8].copy_from_slice(&dst);
    }
}

/// Codifica un plano usando `DCT 8×8` entera, cuantización perceptual y predicción DC 2D.
fn encode_plane_dct(
    plane: &[i16],
    width: usize,
    height: usize,
    quality: u8,
    is_chroma: bool,
    bias: i32,
) -> Vec<i16> {
    let bx_count = width.div_ceil(LOSSY_BLOCK);
    let by_count = height.div_ceil(LOSSY_BLOCK);
    let num_blocks = bx_count * by_count;
    let mut bands = vec![0i16; num_blocks * 64];
    let mut dc_grid = vec![0i32; num_blocks];
    let mut block = [0i32; 64];

    for by in 0..by_count {
        for bx in 0..bx_count {
            let block_idx = by * bx_count + bx;
            for r in 0..LOSSY_BLOCK {
                let sy = (by * LOSSY_BLOCK + r).min(height - 1);
                for c in 0..LOSSY_BLOCK {
                    let sx = (bx * LOSSY_BLOCK + c).min(width - 1);
                    block[r * LOSSY_BLOCK + c] = plane[sy * width + sx] as i32 - bias;
                }
            }

            dct_2d_forward(&mut block);

            for (band_idx, &(fr, fc)) in ZIGZAG_8X8.iter().enumerate() {
                let step = dct_quant_step(quality, is_chroma, fr, fc);
                let q = div_round_i32(block[fr * LOSSY_BLOCK + fc], step);
                if band_idx == 0 {
                    // Predicción DC 2D: usa bloque izquierdo o superior para evitar saltos de fila.
                    let pred_dc = if bx > 0 {
                        dc_grid[block_idx - 1]
                    } else if by > 0 {
                        dc_grid[(by - 1) * bx_count]
                    } else {
                        0
                    };
                    let delta = (q - pred_dc).clamp(i16::MIN as i32, i16::MAX as i32);
                    bands[block_idx] = delta as i16;
                    dc_grid[block_idx] = pred_dc + delta;
                } else {
                    bands[band_idx * num_blocks + block_idx] =
                        q.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
                }
            }
        }
    }

    bands
}

/// Decodifica un plano codificado con `encode_plane_dct`.
#[allow(clippy::too_many_arguments)]
fn decode_plane_dct(
    bands: &[i16],
    width: usize,
    height: usize,
    quality: u8,
    is_chroma: bool,
    bias: i32,
    min_val: i32,
    max_val: i32,
) -> Result<Vec<i16>, String> {
    let bx_count = width.div_ceil(LOSSY_BLOCK);
    let by_count = height.div_ceil(LOSSY_BLOCK);
    let num_blocks = bx_count * by_count;
    let expected = num_blocks * 64;
    if bands.len() != expected {
        return Err(format!(
            "Cantidad de coeficientes DCT inválida: {} (esperados {expected})",
            bands.len()
        ));
    }

    let mut out = vec![0i16; width * height];
    let mut dc_grid = vec![0i32; num_blocks];
    let mut block = [0i32; 64];

    for by in 0..by_count {
        for bx in 0..bx_count {
            let block_idx = by * bx_count + bx;
            for (band_idx, &(fr, fc)) in ZIGZAG_8X8.iter().enumerate() {
                let step = dct_quant_step(quality, is_chroma, fr, fc);
                let q = if band_idx == 0 {
                    let pred_dc = if bx > 0 {
                        dc_grid[block_idx - 1]
                    } else if by > 0 {
                        dc_grid[(by - 1) * bx_count]
                    } else {
                        0
                    };
                    let dc = pred_dc + bands[block_idx] as i32;
                    dc_grid[block_idx] = dc;
                    dc
                } else {
                    bands[band_idx * num_blocks + block_idx] as i32
                };
                block[fr * LOSSY_BLOCK + fc] = q * step;
            }

            dct_2d_inverse(&mut block);

            for r in 0..LOSSY_BLOCK {
                let dy = by * LOSSY_BLOCK + r;
                if dy >= height {
                    break;
                }
                for c in 0..LOSSY_BLOCK {
                    let dx = bx * LOSSY_BLOCK + c;
                    if dx >= width {
                        break;
                    }
                    let val = (block[r * LOSSY_BLOCK + c] + bias).clamp(min_val, max_val);
                    out[dy * width + dx] = val as i16;
                }
            }
        }
    }

    Ok(out)
}

/// Codifica RGB usando `YCoCg-R` + `DCT 8×8` entera + cuantización perceptual (`4:2:0` o `4:4:4`).
pub fn encode_lossy_dct(
    rgba: &[u8],
    width: usize,
    height: usize,
    quality: u8,
    chroma: ChromaMode,
) -> LossyEncodedPlanes {
    let pixels = width * height;
    let mut y_plane = Vec::with_capacity(pixels);
    let mut co_plane = Vec::with_capacity(pixels);
    let mut cg_plane = Vec::with_capacity(pixels);

    for px in rgba.chunks_exact(4) {
        let (y, co, cg) = rgb_to_ycocg_r(px[0], px[1], px[2]);
        y_plane.push(y);
        co_plane.push(co);
        cg_plane.push(cg);
    }

    let y_coeffs = encode_plane_dct(&y_plane, width, height, quality, false, 128);
    let (co_coeffs, cg_coeffs) = match chroma {
        ChromaMode::Sub420 => {
            let (co_sub, cw, ch) = downsample_420(&co_plane, width, height);
            let (cg_sub, _, _) = downsample_420(&cg_plane, width, height);
            (
                encode_plane_dct(&co_sub, cw, ch, quality, true, 0),
                encode_plane_dct(&cg_sub, cw, ch, quality, true, 0),
            )
        }
        ChromaMode::Full444 => (
            encode_plane_dct(&co_plane, width, height, quality, true, 0),
            encode_plane_dct(&cg_plane, width, height, quality, true, 0),
        ),
    };

    LossyEncodedPlanes {
        y_coeffs,
        co_coeffs,
        cg_coeffs,
    }
}

/// Reconstruye `RGBA8` a partir de planos `DCT 8×8` y un canal alpha exacto opcional.
#[allow(clippy::too_many_arguments)]
pub fn decode_lossy_dct(
    y_coeffs: &[i16],
    co_coeffs: &[i16],
    cg_coeffs: &[i16],
    alpha_plane: Option<&[i16]>,
    width: usize,
    height: usize,
    quality: u8,
    chroma: ChromaMode,
) -> Result<Vec<u8>, String> {
    let y_plane = decode_plane_dct(y_coeffs, width, height, quality, false, 128, 0, 255)?;
    let (co_full, cg_full) = match chroma {
        ChromaMode::Sub420 => {
            let cw = width.div_ceil(2);
            let ch = height.div_ceil(2);
            let co_sub = decode_plane_dct(co_coeffs, cw, ch, quality, true, 0, -255, 255)?;
            let cg_sub = decode_plane_dct(cg_coeffs, cw, ch, quality, true, 0, -255, 255)?;
            (
                upsample_420(&co_sub, cw, ch, width, height),
                upsample_420(&cg_sub, cw, ch, width, height),
            )
        }
        ChromaMode::Full444 => (
            decode_plane_dct(co_coeffs, width, height, quality, true, 0, -255, 255)?,
            decode_plane_dct(cg_coeffs, width, height, quality, true, 0, -255, 255)?,
        ),
    };

    let pixels = width * height;
    let mut rgba = Vec::with_capacity(pixels * 4);
    for i in 0..pixels {
        let (r, g, b) = ycocg_r_to_rgb(y_plane[i], co_full[i], cg_full[i]);
        let a = match alpha_plane {
            Some(ap) => ap[i].clamp(0, 255) as u8,
            None => 255u8,
        };
        rgba.push(r);
        rgba.push(g);
        rgba.push(b);
        rgba.push(a);
    }

    Ok(rgba)
}

/// División entera con zona muerta (*dead-zone*) simétrica para coeficientes AC.
///
/// Cuando `offset == step / 2` equivale al redondeo simétrico normal.
/// Un `offset` menor (p. ej. `3/8` o `1/3` del paso) apaga coeficientes ruidosos `±1`
/// invisibles para el ojo humano, mejorando drásticamente la eficiencia entrópica.
#[inline]
fn div_deadzone_i32(val: i32, step: i32, offset: i32) -> i32 {
    if val >= 0 {
        (val + offset) / step
    } else {
        -((-val + offset) / step)
    }
}

/// Offset de zona muerta entero para coeficientes AC según la calidad solicitada.
#[inline]
fn ac_deadzone_offset(quality: u8, step: i32) -> i32 {
    if quality >= 95 {
        step / 2
    } else if quality >= 75 {
        // Dead-zone suave (3/8 del paso: umbral en 5/8 = 0.625×step).
        (step * 3) / 8
    } else {
        // Dead-zone estilo intra H.264/MPEG (1/3 del paso: umbral en 2/3 ≈ 0.667×step).
        step / 3
    }
}

/// Transformada DCT-II 1D entera sin división intermedia (escala `64 × sqrt(8)`).
#[inline]
fn dct_1d_8_forward_raw(x: &[i32; 8], out: &mut [i32; 8]) {
    let e0 = x[0] + x[7];
    let e1 = x[1] + x[6];
    let e2 = x[2] + x[5];
    let e3 = x[3] + x[4];

    let ee0 = e0 + e3;
    let ee1 = e1 + e2;
    let eo0 = e0 - e3;
    let eo1 = e1 - e2;

    let o0 = x[0] - x[7];
    let o1 = x[1] - x[6];
    let o2 = x[2] - x[5];
    let o3 = x[3] - x[4];

    out[0] = 64 * (ee0 + ee1);
    out[4] = 64 * (ee0 - ee1);
    out[2] = 83 * eo0 + 36 * eo1;
    out[6] = 36 * eo0 - 83 * eo1;
    out[1] = 89 * o0 + 75 * o1 + 50 * o2 + 18 * o3;
    out[3] = 75 * o0 - 18 * o1 - 89 * o2 - 50 * o3;
    out[5] = 50 * o0 - 89 * o1 + 18 * o2 + 75 * o3;
    out[7] = 18 * o0 - 50 * o1 + 75 * o2 - 89 * o3;
}

/// Transformada DCT-II 2D entera **sin doble redondeo** (`escala = 4096 × 64`).
///
/// Evita truncar entre la pasada de filas y la pasada de columnas; el resultado se
/// cuantiza directamente usando `step * 4096` para máxima precisión en bordes y texto.
pub(crate) fn dct_2d_forward_raw(block: &mut [i32; 64]) {
    let mut src = [0i32; 8];
    let mut dst = [0i32; 8];
    for r in 0..8 {
        let off = r * 8;
        src.copy_from_slice(&block[off..off + 8]);
        dct_1d_8_forward_raw(&src, &mut dst);
        block[off..off + 8].copy_from_slice(&dst);
    }
    for c in 0..8 {
        for r in 0..8 {
            src[r] = block[r * 8 + c];
        }
        dct_1d_8_forward_raw(&src, &mut dst);
        for r in 0..8 {
            block[r * 8 + c] = dst[r];
        }
    }
}

/// Transformada inversa DCT-II 1D entera con salida cruda (sin dividir por `512`).
#[inline]
fn dct_1d_8_inverse_raw(y: &[i32; 8], out: &mut [i32; 8]) {
    let e0 = 64 * (y[0] + y[4]) + 83 * y[2] + 36 * y[6];
    let e1 = 64 * (y[0] - y[4]) + 36 * y[2] - 83 * y[6];
    let e2 = 64 * (y[0] - y[4]) - 36 * y[2] + 83 * y[6];
    let e3 = 64 * (y[0] + y[4]) - 83 * y[2] - 36 * y[6];

    let o0 = 89 * y[1] + 75 * y[3] + 50 * y[5] + 18 * y[7];
    let o1 = 75 * y[1] - 18 * y[3] - 89 * y[5] - 50 * y[7];
    let o2 = 50 * y[1] - 89 * y[3] + 18 * y[5] + 75 * y[7];
    let o3 = 18 * y[1] - 50 * y[3] + 75 * y[5] - 89 * y[7];

    out[0] = e0 + o0;
    out[7] = e0 - o0;
    out[1] = e1 + o1;
    out[6] = e1 - o1;
    out[2] = e2 + o2;
    out[5] = e2 - o2;
    out[3] = e3 + o3;
    out[4] = e3 - o3;
}

/// Transformada inversa DCT-II 2D precisa sin doble redondeo severo.
///
/// Retiene 6 bits fraccionarios extra tras la pasada de columnas (`div 64` en lugar
/// de `div 512`) y divide entre `4096` al final (`64 × 4096 = 512 × 512`).
pub(crate) fn dct_2d_inverse_precise(block: &mut [i32; 64]) {
    let mut src = [0i32; 8];
    let mut dst = [0i32; 8];
    for c in 0..8 {
        for r in 0..8 {
            src[r] = block[r * 8 + c];
        }
        dct_1d_8_inverse_raw(&src, &mut dst);
        for r in 0..8 {
            block[r * 8 + c] = div_round_i32(dst[r], 64);
        }
    }
    for r in 0..8 {
        let off = r * 8;
        src.copy_from_slice(&block[off..off + 8]);
        dct_1d_8_inverse_raw(&src, &mut dst);
        for c in 0..8 {
            block[off + c] = div_round_i32(dst[c], 4096);
        }
    }
}

/// Predictor DC realmente 2D (MED / edge-aware) sobre la rejilla de bloques `8×8`.
///
/// Aprovecha los bloques izquierdo (`L`), superior (`U`) y diagonal (`UL`) para
/// reducir drásticamente la energía residual en gradientes y bordes rectos de texto.
#[inline]
fn predict_dc_2d(dc_grid: &[i32], bx: usize, by: usize, bx_count: usize) -> i32 {
    match (bx > 0, by > 0) {
        (true, true) => {
            let left = dc_grid[by * bx_count + bx - 1];
            let up = dc_grid[(by - 1) * bx_count + bx];
            let up_left = dc_grid[(by - 1) * bx_count + bx - 1];
            let mn = left.min(up);
            let mx = left.max(up);
            if up_left >= mx {
                mn
            } else if up_left <= mn {
                mx
            } else {
                left + up - up_left
            }
        }
        (true, false) => dc_grid[by * bx_count + bx - 1],
        (false, true) => dc_grid[(by - 1) * bx_count + bx],
        (false, false) => 0,
    }
}

/// Flujo compacto de coeficientes AC codificados con `EOB` + `(zero_run, cat)` en zigzag.
pub struct AcRleEncoded {
    /// Tokens de 1 byte (`0x00 = EOB`, `0xF0 = ZRL (16 ceros)`, `(run << 4) | cat`).
    pub tokens: Vec<u8>,
    /// Bits de signo y magnitud extra empaquetados densamente (`cat` bits por coeficiente).
    pub extra_bits: Vec<u8>,
}

/// Codifica los 63 coeficientes AC de cada bloque usando `EOB` y `(zero_run, cat)` en zigzag.
///
/// Formato de cada token (`u8`):
/// - `0x00`: **EOB** (fin de bloque: el resto hasta `k = 63` son ceros; se omite si `k == 63` fue no nulo).
/// - `0xF0`: **ZRL** (racha de 16 ceros consecutivos antes del siguiente coeficiente no nulo).
/// - `(run << 4) | cat` (`run ∈ 0..=15`, `cat ∈ 1..=15`): `run` ceros seguidos de un valor
///   con magnitud en `[2^(cat-1), 2^cat - 1]`. Los `cat` bits extra (1 bit signo + `cat-1`
///   bits de desplazamiento) se escriben en `extra_bits`.
pub fn encode_ac_rle_eob(ac_blocks: &[i16], num_blocks: usize) -> Result<AcRleEncoded, String> {
    let expected = num_blocks
        .checked_mul(63)
        .ok_or_else(|| "Desbordamiento al calcular cantidad de coeficientes AC".to_string())?;
    if ac_blocks.len() != expected {
        return Err(format!(
            "Cantidad inválida de coeficientes AC: {} (esperados {expected})",
            ac_blocks.len()
        ));
    }

    let mut tokens = Vec::with_capacity(num_blocks * 6);
    let mut bw = crate::entropy::bits::BitWriter::with_capacity(num_blocks * 4);

    for b in 0..num_blocks {
        let block = &ac_blocks[b * 63..(b + 1) * 63];
        // Encuentra el último coeficiente AC no nulo del bloque para cortar en `EOB`.
        let mut last_nz = None;
        for idx in (0..63).rev() {
            if block[idx] != 0 {
                last_nz = Some(idx);
                break;
            }
        }
        let Some(end_idx) = last_nz else {
            // Bloque completamente plano en AC: un único byte EOB.
            tokens.push(0x00);
            continue;
        };

        let mut zero_run = 0usize;
        for &raw_val in &block[..=end_idx] {
            if raw_val == 0 {
                zero_run += 1;
                continue;
            }
            while zero_run >= 16 {
                tokens.push(0xF0);
                zero_run -= 16;
            }
            // Asegura rango `[-32767, 32767]` para que `cat ∈ 1..=15`.
            let val = raw_val.max(-32767);
            let mag = val.unsigned_abs();
            let cat = (16 - mag.leading_zeros()) as u8;
            tokens.push(((zero_run as u8) << 4) | cat);
            zero_run = 0;

            let sign = if val < 0 { 1u32 } else { 0u32 };
            bw.write_bit(sign);
            if cat > 1 {
                let rem = (mag as u32) - (1u32 << (cat - 1));
                bw.write_bits(rem, (cat - 1) as u32);
            }
        }

        // Si el coeficiente 62 (último zigzag) no fue el último no nulo, emitimos EOB.
        if end_idx < 62 {
            tokens.push(0x00);
        }
    }

    Ok(AcRleEncoded {
        tokens,
        extra_bits: bw.finish(),
    })
}

/// Decodifica exactamente `num_blocks * 63` coeficientes AC en zigzag desde `tokens` + `extra_bits`.
pub fn decode_ac_rle_eob(
    tokens: &[u8],
    extra_bits: &[u8],
    num_blocks: usize,
) -> Result<Vec<i16>, String> {
    let total = num_blocks
        .checked_mul(63)
        .ok_or_else(|| "Desbordamiento al asignar coeficientes AC".to_string())?;
    let mut out = vec![0i16; total];
    let mut br = crate::entropy::bits::BitReader::new(extra_bits);
    let mut tpos = 0usize;

    for b in 0..num_blocks {
        let base = b * 63;
        let mut k = 0usize;
        while k < 63 {
            if tpos >= tokens.len() {
                return Err("Flujo de tokens AC truncado antes de completar el bloque".into());
            }
            let tok = tokens[tpos];
            tpos += 1;
            if tok == 0x00 {
                // EOB: el resto del bloque ya está inicializado en 0.
                break;
            }
            if tok == 0xF0 {
                if k + 16 > 63 {
                    return Err("Token ZRL excede el tamaño del bloque AC 8×8".into());
                }
                k += 16;
                continue;
            }
            let run = (tok >> 4) as usize;
            let cat = (tok & 0x0F) as u32;
            if cat == 0 || cat > 15 {
                return Err(format!("Categoría AC inválida en token 0x{tok:02X}"));
            }
            k += run;
            if k >= 63 {
                return Err("Run de ceros AC excede el límite del bloque 8×8".into());
            }
            let sign = br.read_bit()?;
            let rem = if cat > 1 { br.read_bits(cat - 1)? } else { 0 };
            let mag = ((1u32 << (cat - 1)) | rem) as i16;
            out[base + k] = if sign != 0 { -mag } else { mag };
            k += 1;
        }
    }

    Ok(out)
}

/// Planos codificados con `DCT 8×8` v2 (`submodo 5`: DC 2D separado y AC por bloque en zigzag).
pub struct LossyDctV2Plane {
    pub num_blocks: usize,
    pub dc_deltas: Vec<i16>,
    /// Coeficientes AC en orden por bloque (`num_blocks * 63`) listos para `encode_ac_rle_eob`.
    pub ac_blocks: Vec<i16>,
}

/// Resultado completo de `encode_lossy_dct_v2`.
pub struct LossyDctV2Encoded {
    pub y: LossyDctV2Plane,
    pub co: LossyDctV2Plane,
    pub cg: LossyDctV2Plane,
}

/// Codifica un plano con `DCT 8×8` sin doble redondeo, zona muerta en AC y predicción DC 2D (MED).
fn encode_plane_dct_v2(
    plane: &[i16],
    width: usize,
    height: usize,
    quality: u8,
    is_chroma: bool,
    bias: i32,
) -> LossyDctV2Plane {
    let bx_count = width.div_ceil(LOSSY_BLOCK);
    let by_count = height.div_ceil(LOSSY_BLOCK);
    let num_blocks = bx_count * by_count;
    let mut dc_deltas = Vec::with_capacity(num_blocks);
    let mut dc_grid = vec![0i32; num_blocks];
    let mut ac_blocks = vec![0i16; num_blocks * 63];
    let mut block = [0i32; 64];

    for by in 0..by_count {
        for bx in 0..bx_count {
            let block_idx = by * bx_count + bx;
            for r in 0..LOSSY_BLOCK {
                let sy = (by * LOSSY_BLOCK + r).min(height - 1);
                for c in 0..LOSSY_BLOCK {
                    let sx = (bx * LOSSY_BLOCK + c).min(width - 1);
                    block[r * LOSSY_BLOCK + c] = plane[sy * width + sx] as i32 - bias;
                }
            }

            dct_2d_forward_raw(&mut block);

            let ac_base = block_idx * 63;
            for (band_idx, &(fr, fc)) in ZIGZAG_8X8.iter().enumerate() {
                let step_raw = dct_quant_step(quality, is_chroma, fr, fc) * 4096;
                let coeff_raw = block[fr * LOSSY_BLOCK + fc];
                if band_idx == 0 {
                    // DC usa redondeo simétrico para evitar sesgo de brillo/color.
                    let q = div_round_i32(coeff_raw, step_raw);
                    let pred_dc = predict_dc_2d(&dc_grid, bx, by, bx_count);
                    let delta = (q - pred_dc).clamp(-32767, 32767);
                    dc_deltas.push(delta as i16);
                    dc_grid[block_idx] = pred_dc + delta;
                } else {
                    // AC usa zona muerta perceptual para anular ruido `±1` en zigzag.
                    let dz = ac_deadzone_offset(quality, step_raw);
                    let q = div_deadzone_i32(coeff_raw, step_raw, dz);
                    ac_blocks[ac_base + band_idx - 1] = q.clamp(-32767, 32767) as i16;
                }
            }
        }
    }

    LossyDctV2Plane {
        num_blocks,
        dc_deltas,
        ac_blocks,
    }
}

/// Decodifica un plano generado por `encode_plane_dct_v2` usando DCT inversa precisa.
#[allow(clippy::too_many_arguments)]
fn decode_plane_dct_v2(
    dc_deltas: &[i16],
    ac_blocks: &[i16],
    width: usize,
    height: usize,
    quality: u8,
    is_chroma: bool,
    bias: i32,
    min_val: i32,
    max_val: i32,
) -> Result<Vec<i16>, String> {
    let bx_count = width.div_ceil(LOSSY_BLOCK);
    let by_count = height.div_ceil(LOSSY_BLOCK);
    let num_blocks = bx_count * by_count;
    if dc_deltas.len() != num_blocks {
        return Err(format!(
            "Cantidad de coeficientes DC v2 inválida: {} (esperados {num_blocks})",
            dc_deltas.len()
        ));
    }
    if ac_blocks.len() != num_blocks * 63 {
        return Err(format!(
            "Cantidad de coeficientes AC v2 inválida: {} (esperados {})",
            ac_blocks.len(),
            num_blocks * 63
        ));
    }

    let mut out = vec![0i16; width * height];
    let mut dc_grid = vec![0i32; num_blocks];
    let mut block = [0i32; 64];

    for by in 0..by_count {
        for bx in 0..bx_count {
            let block_idx = by * bx_count + bx;
            let ac_base = block_idx * 63;
            for (band_idx, &(fr, fc)) in ZIGZAG_8X8.iter().enumerate() {
                let step = dct_quant_step(quality, is_chroma, fr, fc);
                let q = if band_idx == 0 {
                    let pred_dc = predict_dc_2d(&dc_grid, bx, by, bx_count);
                    let dc = pred_dc + dc_deltas[block_idx] as i32;
                    dc_grid[block_idx] = dc;
                    dc
                } else {
                    ac_blocks[ac_base + band_idx - 1] as i32
                };
                block[fr * LOSSY_BLOCK + fc] = q * step;
            }

            dct_2d_inverse_precise(&mut block);

            for r in 0..LOSSY_BLOCK {
                let dy = by * LOSSY_BLOCK + r;
                if dy >= height {
                    break;
                }
                for c in 0..LOSSY_BLOCK {
                    let dx = bx * LOSSY_BLOCK + c;
                    if dx >= width {
                        break;
                    }
                    let val = (block[r * LOSSY_BLOCK + c] + bias).clamp(min_val, max_val);
                    out[dy * width + dx] = val as i16;
                }
            }
        }
    }

    Ok(out)
}

/// Codifica los canales RGB usando `DCT 8×8` v2 (`submodo 5`: sin doble redondeo, zona muerta, DC 2D).
pub fn encode_lossy_dct_v2(
    rgba: &[u8],
    width: usize,
    height: usize,
    quality: u8,
    chroma: ChromaMode,
) -> LossyDctV2Encoded {
    let pixels = width * height;
    let mut y_plane = Vec::with_capacity(pixels);
    let mut co_plane = Vec::with_capacity(pixels);
    let mut cg_plane = Vec::with_capacity(pixels);

    for px in rgba.chunks_exact(4) {
        let (y, co, cg) = rgb_to_ycocg_r(px[0], px[1], px[2]);
        y_plane.push(y);
        co_plane.push(co);
        cg_plane.push(cg);
    }

    let y = encode_plane_dct_v2(&y_plane, width, height, quality, false, 128);
    let (co, cg) = match chroma {
        ChromaMode::Sub420 => {
            let (co_sub, cw, ch) = downsample_420(&co_plane, width, height);
            let (cg_sub, _, _) = downsample_420(&cg_plane, width, height);
            (
                encode_plane_dct_v2(&co_sub, cw, ch, quality, true, 0),
                encode_plane_dct_v2(&cg_sub, cw, ch, quality, true, 0),
            )
        }
        ChromaMode::Full444 => (
            encode_plane_dct_v2(&co_plane, width, height, quality, true, 0),
            encode_plane_dct_v2(&cg_plane, width, height, quality, true, 0),
        ),
    };

    LossyDctV2Encoded { y, co, cg }
}

/// Reconstruye `RGBA8` a partir de planos `DCT 8×8` v2 (`submodo 5`) y canal alpha opcional.
#[allow(clippy::too_many_arguments)]
pub fn decode_lossy_dct_v2(
    y_dc: &[i16],
    y_ac: &[i16],
    co_dc: &[i16],
    co_ac: &[i16],
    cg_dc: &[i16],
    cg_ac: &[i16],
    alpha_plane: Option<&[i16]>,
    width: usize,
    height: usize,
    quality: u8,
    chroma: ChromaMode,
) -> Result<Vec<u8>, String> {
    let y_plane = decode_plane_dct_v2(y_dc, y_ac, width, height, quality, false, 128, 0, 255)?;
    let (co_full, cg_full) = match chroma {
        ChromaMode::Sub420 => {
            let cw = width.div_ceil(2);
            let ch = height.div_ceil(2);
            let co_sub = decode_plane_dct_v2(co_dc, co_ac, cw, ch, quality, true, 0, -255, 255)?;
            let cg_sub = decode_plane_dct_v2(cg_dc, cg_ac, cw, ch, quality, true, 0, -255, 255)?;
            (
                upsample_420(&co_sub, cw, ch, width, height),
                upsample_420(&cg_sub, cw, ch, width, height),
            )
        }
        ChromaMode::Full444 => (
            decode_plane_dct_v2(co_dc, co_ac, width, height, quality, true, 0, -255, 255)?,
            decode_plane_dct_v2(cg_dc, cg_ac, width, height, quality, true, 0, -255, 255)?,
        ),
    };

    let pixels = width * height;
    let mut rgba = Vec::with_capacity(pixels * 4);
    for i in 0..pixels {
        let (r, g, b) = ycocg_r_to_rgb(y_plane[i], co_full[i], cg_full[i]);
        let a = match alpha_plane {
            Some(ap) => ap[i].clamp(0, 255) as u8,
            None => 255u8,
        };
        rgba.push(r);
        rgba.push(g);
        rgba.push(b);
        rgba.push(a);
    }

    Ok(rgba)
}

/// Número de contextos de frecuencia usados por `rANS` para tokens AC (`submodo 6`).
pub const AC_NUM_CTX: usize = 4;

/// Clasifica la posición zigzag `k ∈ 0..63` en una de las 4 bandas de contexto AC.
#[inline]
pub fn ac_token_ctx(k: usize) -> u8 {
    match k {
        0..=3 => 0,
        4..=11 => 1,
        12..=25 => 2,
        _ => 3,
    }
}

/// Paso de cuantización perceptual entero para `submodo 6` (`DCT 8×8 v3`).
///
/// Corrige el rango real de `YCoCg-R`: `Y ∈ [0, 255]`, mientras que `Co` y `Cg ∈ [-255, 255]`
/// (el doble de amplitud), aplicando factor `16` en crominancia frente a `8` en luminancia.
#[inline]
pub fn dct_quant_step_v3(quality: u8, is_chroma: bool, row_freq: usize, col_freq: usize) -> i32 {
    let q = quality.clamp(1, 100) as i32;
    if q == 100 {
        return if is_chroma { 8 } else { 4 };
    }
    let idx = row_freq * 8 + col_freq;
    let scale_pct = if q < 50 { 5000 / q } else { 200 - 2 * q };
    if is_chroma {
        let base = CHROMA_QUANT_8X8[idx] as i32;
        // Factor 16 (= 2 × 8) para compensar el doble rango dinámico de Co/Cg en YCoCg-R.
        ((base * scale_pct * 16 + 50) / 100).max(8)
    } else {
        let base = LUMA_QUANT_8X8[idx] as i32;
        ((base * scale_pct * 8 + 50) / 100).max(4)
    }
}

/// Zona muerta (*dead-zone*) suavizada para `submodo 6` (evita apagarla abruptamente en `q=95`).
#[inline]
fn ac_deadzone_offset_v3(quality: u8, step: i32) -> i32 {
    if quality >= 98 {
        step / 2
    } else if quality >= 88 {
        (step * 7) / 16
    } else if quality >= 70 {
        (step * 3) / 8
    } else {
        step / 3
    }
}

/// Rellena píxeles totalmente transparentes (`A == 0`) propagando colores opacos vecinos.
///
/// No modifica ningún píxel visible (`A > 0`) ni el canal alpha original. Al suavizar
/// la transición fuera de la silueta se evitan halos (*ringing*) de la `DCT 8×8` y
/// el submuestreo `4:2:0`, reduciendo drásticamente la energía AC en bloques de borde.
pub fn pad_transparent_rgb(rgba: &[u8], width: usize, height: usize) -> Vec<u8> {
    let pixels = width * height;
    let mut out = rgba.to_vec();
    let mut filled = vec![false; pixels];
    let mut sum_r = 0u64;
    let mut sum_g = 0u64;
    let mut sum_b = 0u64;
    let mut opaque_count = 0u64;

    for i in 0..pixels {
        let off = i * 4;
        if out[off + 3] > 0 {
            filled[i] = true;
            sum_r += out[off] as u64;
            sum_g += out[off + 1] as u64;
            sum_b += out[off + 2] as u64;
            opaque_count += 1;
        }
    }

    if opaque_count == pixels as u64 {
        return out;
    }

    let bg = if opaque_count > 0 {
        [
            (sum_r / opaque_count) as u8,
            (sum_g / opaque_count) as u8,
            (sum_b / opaque_count) as u8,
        ]
    } else {
        [0, 0, 0]
    };

    // 8 pasadas cubren todo un bloque DCT 8×8 alrededor de cualquier silueta visible.
    let mut next_filled = filled.clone();
    let mut updates: Vec<(usize, [u8; 3])> = Vec::new();
    for _ in 0..8 {
        updates.clear();
        for y in 0..height {
            let y0 = y.saturating_sub(1);
            let y1 = (y + 1).min(height - 1);
            for x in 0..width {
                let idx = y * width + x;
                if filled[idx] {
                    continue;
                }
                let x0 = x.saturating_sub(1);
                let x1 = (x + 1).min(width - 1);
                let mut sr = 0u32;
                let mut sg = 0u32;
                let mut sb = 0u32;
                let mut cnt = 0u32;
                for ny in y0..=y1 {
                    for nx in x0..=x1 {
                        if nx == x && ny == y {
                            continue;
                        }
                        let ni = ny * width + nx;
                        if filled[ni] {
                            let noff = ni * 4;
                            sr += out[noff] as u32;
                            sg += out[noff + 1] as u32;
                            sb += out[noff + 2] as u32;
                            cnt += 1;
                        }
                    }
                }
                if cnt > 0 {
                    updates.push((
                        idx,
                        [
                            ((sr + cnt / 2) / cnt) as u8,
                            ((sg + cnt / 2) / cnt) as u8,
                            ((sb + cnt / 2) / cnt) as u8,
                        ],
                    ));
                }
            }
        }
        if updates.is_empty() {
            break;
        }
        for &(idx, rgb) in &updates {
            let off = idx * 4;
            out[off] = rgb[0];
            out[off + 1] = rgb[1];
            out[off + 2] = rgb[2];
            next_filled[idx] = true;
        }
        filled.copy_from_slice(&next_filled);
    }

    // Relleno plano para áreas transparentes interiores lejanas (0 energía AC).
    for i in 0..pixels {
        if !filled[i] {
            let off = i * 4;
            out[off] = bg[0];
            out[off + 1] = bg[1];
            out[off + 2] = bg[2];
        }
    }

    out
}

/// Empaqueta un canal alpha binario (`0` o `255`) a `1 bit` por píxel (LSB-first).
pub fn pack_alpha_1bit(rgba: &[u8]) -> Vec<u8> {
    let pixels = rgba.len() / 4;
    let mut out = vec![0u8; pixels.div_ceil(8)];
    for (i, px) in rgba.chunks_exact(4).enumerate() {
        if px[3] != 0 {
            out[i >> 3] |= 1u8 << (i & 7);
        }
    }
    out
}

/// Desempaqueta un plano alpha binario `1 bit` a `Vec<i16>` con valores exactos `0` o `255`.
pub fn unpack_alpha_1bit(packed: &[u8], pixel_count: usize) -> Result<Vec<i16>, String> {
    let expected_bytes = pixel_count.div_ceil(8);
    if packed.len() != expected_bytes {
        return Err(format!(
            "Tamaño de alpha 1-bit inválido: {} bytes (esperados {expected_bytes})",
            packed.len()
        ));
    }
    let mut out = Vec::with_capacity(pixel_count);
    for i in 0..pixel_count {
        let bit = (packed[i >> 3] >> (i & 7)) & 1;
        out.push(if bit != 0 { 255i16 } else { 0i16 });
    }
    Ok(out)
}

/// Flujo de coeficientes AC en zigzag junto con el contexto de frecuencia de cada token.
pub struct AcRleCtxEncoded {
    pub tokens: Vec<u8>,
    pub contexts: Vec<u8>,
    pub extra_bits: Vec<u8>,
}

/// Codifica coeficientes AC `EOB`/`ZRL`/`(run, cat)` registrando la banda de frecuencia `0..4`.
pub fn encode_ac_rle_eob_ctx(ac_blocks: &[i16], num_blocks: usize) -> Result<AcRleCtxEncoded, String> {
    let expected = num_blocks
        .checked_mul(63)
        .ok_or_else(|| "Desbordamiento al calcular cantidad de coeficientes AC".to_string())?;
    if ac_blocks.len() != expected {
        return Err(format!(
            "Cantidad inválida de coeficientes AC: {} (esperados {expected})",
            ac_blocks.len()
        ));
    }

    let mut tokens = Vec::with_capacity(num_blocks * 6);
    let mut contexts = Vec::with_capacity(num_blocks * 6);
    let mut bw = crate::entropy::bits::BitWriter::with_capacity(num_blocks * 4);

    for b in 0..num_blocks {
        let block = &ac_blocks[b * 63..(b + 1) * 63];
        let mut last_nz = None;
        for idx in (0..63).rev() {
            if block[idx] != 0 {
                last_nz = Some(idx);
                break;
            }
        }
        let Some(end_idx) = last_nz else {
            tokens.push(0x00);
            contexts.push(ac_token_ctx(0));
            continue;
        };

        let mut k = 0usize;
        let mut zero_run = 0usize;
        let mut run_start_k = 0usize;
        for &raw_val in &block[..=end_idx] {
            if raw_val == 0 {
                if zero_run == 0 {
                    run_start_k = k;
                }
                zero_run += 1;
                k += 1;
                continue;
            }
            while zero_run >= 16 {
                tokens.push(0xF0);
                contexts.push(ac_token_ctx(run_start_k));
                run_start_k += 16;
                zero_run -= 16;
            }
            let ctx_pos = if zero_run > 0 { run_start_k } else { k };
            let val = raw_val.max(-32767);
            let mag = val.unsigned_abs();
            let cat = (16 - mag.leading_zeros()) as u8;
            tokens.push(((zero_run as u8) << 4) | cat);
            contexts.push(ac_token_ctx(ctx_pos));
            zero_run = 0;

            let sign = if val < 0 { 1u32 } else { 0u32 };
            bw.write_bit(sign);
            if cat > 1 {
                let rem = (mag as u32) - (1u32 << (cat - 1));
                bw.write_bits(rem, (cat - 1) as u32);
            }
            k += 1;
        }

        if end_idx < 62 {
            tokens.push(0x00);
            contexts.push(ac_token_ctx(end_idx + 1));
        }
    }

    Ok(AcRleCtxEncoded {
        tokens,
        contexts,
        extra_bits: bw.finish(),
    })
}

/// Decodifica coeficientes AC directamente desde un flujo `rANS` multicontexto (sin buffer intermedio).
pub fn decode_ac_rle_eob_ctx_rans(
    rans_data: &[u8],
    extra_bits: &[u8],
    num_blocks: usize,
) -> Result<Vec<i16>, String> {
    let total = num_blocks
        .checked_mul(63)
        .ok_or_else(|| "Desbordamiento al asignar coeficientes AC".to_string())?;
    let mut out = vec![0i16; total];
    let mut rdec = crate::entropy::rans::RansCtxDecoder::new(rans_data, AC_NUM_CTX)?;
    let mut br = crate::entropy::bits::BitReader::new(extra_bits);

    for b in 0..num_blocks {
        let base = b * 63;
        let mut k = 0usize;
        while k < 63 {
            let tok = rdec.decode_sym(ac_token_ctx(k) as usize)?;
            if tok == 0x00 {
                break;
            }
            if tok == 0xF0 {
                if k + 16 > 63 {
                    return Err("Token ZRL excede el tamaño del bloque AC 8×8".into());
                }
                k += 16;
                continue;
            }
            let run = (tok >> 4) as usize;
            let cat = (tok & 0x0F) as u32;
            if cat == 0 || cat > 15 {
                return Err(format!("Categoría AC inválida en token 0x{tok:02X}"));
            }
            k += run;
            if k >= 63 {
                return Err("Run de ceros AC excede el límite del bloque 8×8".into());
            }
            let sign = br.read_bit()?;
            let rem = if cat > 1 { br.read_bits(cat - 1)? } else { 0 };
            let mag = ((1u32 << (cat - 1)) | rem) as i16;
            out[base + k] = if sign != 0 { -mag } else { mag };
            k += 1;
        }
    }

    Ok(out)
}

/// Codifica un plano con `DCT 8×8 v3` (cuantización `Co`/`Cg` corregida y *dead-zone* suave).
fn encode_plane_dct_v3(
    plane: &[i16],
    width: usize,
    height: usize,
    quality: u8,
    is_chroma: bool,
    bias: i32,
) -> LossyDctV2Plane {
    let bx_count = width.div_ceil(LOSSY_BLOCK);
    let by_count = height.div_ceil(LOSSY_BLOCK);
    let num_blocks = bx_count * by_count;
    let mut dc_deltas = Vec::with_capacity(num_blocks);
    let mut dc_grid = vec![0i32; num_blocks];
    let mut ac_blocks = vec![0i16; num_blocks * 63];
    let mut block = [0i32; 64];

    for by in 0..by_count {
        for bx in 0..bx_count {
            let block_idx = by * bx_count + bx;
            for r in 0..LOSSY_BLOCK {
                let sy = (by * LOSSY_BLOCK + r).min(height - 1);
                for c in 0..LOSSY_BLOCK {
                    let sx = (bx * LOSSY_BLOCK + c).min(width - 1);
                    block[r * LOSSY_BLOCK + c] = plane[sy * width + sx] as i32 - bias;
                }
            }

            dct_2d_forward_raw(&mut block);

            let ac_base = block_idx * 63;
            for (band_idx, &(fr, fc)) in ZIGZAG_8X8.iter().enumerate() {
                let step_raw = dct_quant_step_v3(quality, is_chroma, fr, fc) * 4096;
                let coeff_raw = block[fr * LOSSY_BLOCK + fc];
                if band_idx == 0 {
                    let q = div_round_i32(coeff_raw, step_raw);
                    let pred_dc = predict_dc_2d(&dc_grid, bx, by, bx_count);
                    let delta = (q - pred_dc).clamp(-32767, 32767);
                    dc_deltas.push(delta as i16);
                    dc_grid[block_idx] = pred_dc + delta;
                } else {
                    let dz = ac_deadzone_offset_v3(quality, step_raw);
                    let q = div_deadzone_i32(coeff_raw, step_raw, dz);
                    ac_blocks[ac_base + band_idx - 1] = q.clamp(-32767, 32767) as i16;
                }
            }
        }
    }

    LossyDctV2Plane {
        num_blocks,
        dc_deltas,
        ac_blocks,
    }
}

/// Decodifica un plano generado por `encode_plane_dct_v3`.
#[allow(clippy::too_many_arguments)]
fn decode_plane_dct_v3(
    dc_deltas: &[i16],
    ac_blocks: &[i16],
    width: usize,
    height: usize,
    quality: u8,
    is_chroma: bool,
    bias: i32,
    min_val: i32,
    max_val: i32,
) -> Result<Vec<i16>, String> {
    let bx_count = width.div_ceil(LOSSY_BLOCK);
    let by_count = height.div_ceil(LOSSY_BLOCK);
    let num_blocks = bx_count * by_count;
    if dc_deltas.len() != num_blocks {
        return Err(format!(
            "Cantidad de coeficientes DC v3 inválida: {} (esperados {num_blocks})",
            dc_deltas.len()
        ));
    }
    if ac_blocks.len() != num_blocks * 63 {
        return Err(format!(
            "Cantidad de coeficientes AC v3 inválida: {} (esperados {})",
            ac_blocks.len(),
            num_blocks * 63
        ));
    }

    let mut out = vec![0i16; width * height];
    let mut dc_grid = vec![0i32; num_blocks];
    let mut block = [0i32; 64];

    for by in 0..by_count {
        for bx in 0..bx_count {
            let block_idx = by * bx_count + bx;
            let ac_base = block_idx * 63;
            for (band_idx, &(fr, fc)) in ZIGZAG_8X8.iter().enumerate() {
                let step = dct_quant_step_v3(quality, is_chroma, fr, fc);
                let q = if band_idx == 0 {
                    let pred_dc = predict_dc_2d(&dc_grid, bx, by, bx_count);
                    let dc = pred_dc + dc_deltas[block_idx] as i32;
                    dc_grid[block_idx] = dc;
                    dc
                } else {
                    ac_blocks[ac_base + band_idx - 1] as i32
                };
                block[fr * LOSSY_BLOCK + fc] = q * step;
            }

            dct_2d_inverse_precise(&mut block);

            for r in 0..LOSSY_BLOCK {
                let dy = by * LOSSY_BLOCK + r;
                if dy >= height {
                    break;
                }
                for c in 0..LOSSY_BLOCK {
                    let dx = bx * LOSSY_BLOCK + c;
                    if dx >= width {
                        break;
                    }
                    let val = (block[r * LOSSY_BLOCK + c] + bias).clamp(min_val, max_val);
                    out[dy * width + dx] = val as i16;
                }
            }
        }
    }

    Ok(out)
}

/// Codifica RGB usando `DCT 8×8 v3` (`submodo 6`: escala real `Co`/`Cg` en `YCoCg-R`).
pub fn encode_lossy_dct_v3(
    rgba: &[u8],
    width: usize,
    height: usize,
    quality: u8,
    chroma: ChromaMode,
) -> LossyDctV2Encoded {
    let pixels = width * height;
    let mut y_plane = Vec::with_capacity(pixels);
    let mut co_plane = Vec::with_capacity(pixels);
    let mut cg_plane = Vec::with_capacity(pixels);

    for px in rgba.chunks_exact(4) {
        let (y, co, cg) = rgb_to_ycocg_r(px[0], px[1], px[2]);
        y_plane.push(y);
        co_plane.push(co);
        cg_plane.push(cg);
    }

    let y = encode_plane_dct_v3(&y_plane, width, height, quality, false, 128);
    let (co, cg) = match chroma {
        ChromaMode::Sub420 => {
            let (co_sub, cw, ch) = downsample_420(&co_plane, width, height);
            let (cg_sub, _, _) = downsample_420(&cg_plane, width, height);
            (
                encode_plane_dct_v3(&co_sub, cw, ch, quality, true, 0),
                encode_plane_dct_v3(&cg_sub, cw, ch, quality, true, 0),
            )
        }
        ChromaMode::Full444 => (
            encode_plane_dct_v3(&co_plane, width, height, quality, true, 0),
            encode_plane_dct_v3(&cg_plane, width, height, quality, true, 0),
        ),
    };

    LossyDctV2Encoded { y, co, cg }
}

/// Reconstruye `RGBA8` a partir de planos `DCT 8×8 v3` (`submodo 6`) y canal alpha opcional.
#[allow(clippy::too_many_arguments)]
pub fn decode_lossy_dct_v3(
    y_dc: &[i16],
    y_ac: &[i16],
    co_dc: &[i16],
    co_ac: &[i16],
    cg_dc: &[i16],
    cg_ac: &[i16],
    alpha_plane: Option<&[i16]>,
    width: usize,
    height: usize,
    quality: u8,
    chroma: ChromaMode,
) -> Result<Vec<u8>, String> {
    let y_plane = decode_plane_dct_v3(y_dc, y_ac, width, height, quality, false, 128, 0, 255)?;
    let (co_full, cg_full) = match chroma {
        ChromaMode::Sub420 => {
            let cw = width.div_ceil(2);
            let ch = height.div_ceil(2);
            let co_sub = decode_plane_dct_v3(co_dc, co_ac, cw, ch, quality, true, 0, -255, 255)?;
            let cg_sub = decode_plane_dct_v3(cg_dc, cg_ac, cw, ch, quality, true, 0, -255, 255)?;
            (
                upsample_420(&co_sub, cw, ch, width, height),
                upsample_420(&cg_sub, cw, ch, width, height),
            )
        }
        ChromaMode::Full444 => (
            decode_plane_dct_v3(co_dc, co_ac, width, height, quality, true, 0, -255, 255)?,
            decode_plane_dct_v3(cg_dc, cg_ac, width, height, quality, true, 0, -255, 255)?,
        ),
    };

    let pixels = width * height;
    let mut rgba = Vec::with_capacity(pixels * 4);
    for i in 0..pixels {
        let (r, g, b) = ycocg_r_to_rgb(y_plane[i], co_full[i], cg_full[i]);
        let a = match alpha_plane {
            Some(ap) => ap[i].clamp(0, 255) as u8,
            None => 255u8,
        };
        rgba.push(r);
        rgba.push(g);
        rgba.push(b);
        rgba.push(a);
    }

    Ok(rgba)
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wht_2d_es_exactamente_reversible() {
        let mut orig = [0i32; 64];
        for i in 0..64 {
            orig[i] = ((i as i32 * 37) % 255) - 128;
        }
        let mut work = orig;
        wht_2d_forward(&mut work);
        wht_2d_inverse(&mut work);
        assert_eq!(work, orig);
    }

    #[test]
    fn dct_2d_es_exactamente_reversible() {
        let mut orig = [0i32; 64];
        for i in 0..64 {
            orig[i] = if (i % 8) < 4 { -128 } else { 127 };
        }
        let mut work = orig;
        dct_2d_forward(&mut work);
        dct_2d_inverse(&mut work);
        for (&a, &b) in orig.iter().zip(work.iter()) {
            assert!(a.abs_diff(b) <= 1, "DCT diff inesperado: {a} vs {b}");
        }
    }

    #[test]
    fn zigzag_cubre_las_64_posiciones_sin_duplicados() {
        let mut seen = [false; 64];
        for &(r, c) in &ZIGZAG_8X8 {
            assert!(r < 8 && c < 8);
            let idx = r * 8 + c;
            assert!(!seen[idx], "Posición duplicada en zigzag: ({r}, {c})");
            seen[idx] = true;
        }
        assert!(seen.iter().all(|&v| v));
    }

    #[test]
    fn lossy_ycocg_420_roundtrip_dimensiones_impares() {
        let w = 23usize;
        let h = 19usize;
        let mut rgba = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                rgba.push((x * 11) as u8);
                rgba.push((y * 13) as u8);
                rgba.push(((x + y) * 6) as u8);
                rgba.push(255u8);
            }
        }
        let encoded = encode_lossy_ycocg_420(&rgba, w, h, 85);
        let decoded = decode_lossy_ycocg_420(
            &encoded.y_coeffs,
            &encoded.co_coeffs,
            &encoded.cg_coeffs,
            None,
            w,
            h,
            85,
        )
        .unwrap();
        assert_eq!(decoded.len(), rgba.len());

        // Verifica que la reconstrucción mantiene fidelidad razonable en calidad alta.
        let max_err = rgba
            .iter()
            .zip(decoded.iter())
            .map(|(&a, &b)| a.abs_diff(b))
            .max()
            .unwrap();
        assert!(max_err <= 24, "Error máximo excesivo en q=85: {max_err}");
    }

    #[test]
    fn lossy_dct_420_y_444_roundtrip_preciso() {
        let w = 23usize;
        let h = 19usize;
        let mut rgba = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                rgba.push((x * 11) as u8);
                rgba.push((y * 13) as u8);
                rgba.push(((x + y) * 6) as u8);
                rgba.push(255u8);
            }
        }
        for mode in [ChromaMode::Sub420, ChromaMode::Full444] {
            let encoded = encode_lossy_dct(&rgba, w, h, 95, mode);
            let decoded = decode_lossy_dct(
                &encoded.y_coeffs,
                &encoded.co_coeffs,
                &encoded.cg_coeffs,
                None,
                w,
                h,
                95,
                mode,
            )
            .unwrap();
            let max_err = rgba
                .iter()
                .zip(decoded.iter())
                .map(|(&a, &b)| a.abs_diff(b))
                .max()
                .unwrap();
            let limit = if mode == ChromaMode::Full444 { 6 } else { 14 };
            assert!(
                max_err <= limit,
                "Error DCT excesivo en {mode:?}: {max_err} > {limit}"
            );
        }
    }

    #[test]
    fn dct_2d_raw_sin_doble_redondeo_preciso() {
        let mut orig = [0i32; 64];
        for i in 0..64 {
            orig[i] = ((i as i32 * 29) % 255) - 128;
        }
        let mut raw = orig;
        dct_2d_forward_raw(&mut raw);
        for v in &mut raw {
            *v = div_round_i32(*v, 4096);
        }
        dct_2d_inverse_precise(&mut raw);
        for (&a, &b) in orig.iter().zip(raw.iter()) {
            assert!(a.abs_diff(b) <= 1, "DCT v2 diff inesperado: {a} vs {b}");
        }
    }

    #[test]
    fn predict_dc_2d_med_funciona_en_bordes() {
        // Rejilla 3x2: fila 0 = [10, 20, 30], fila 1 = [40, ?, ?]
        let grid = [10, 20, 30, 40, 0, 0];
        assert_eq!(predict_dc_2d(&grid, 0, 0, 3), 0);
        assert_eq!(predict_dc_2d(&grid, 1, 0, 3), 10);
        assert_eq!(predict_dc_2d(&grid, 0, 1, 3), 10);
        // UL=10 <= min(40, 20)=20 -> max(40, 20) = 40
        assert_eq!(predict_dc_2d(&grid, 1, 1, 3), 40);
        // Rama planar: L=40, U=20, UL=30 (entre 20 y 40) -> 40 + 20 - 30 = 30
        let planar_grid = [30, 20, 40, 0];
        assert_eq!(predict_dc_2d(&planar_grid, 1, 1, 2), 30);
        // Rama borde clamp: L=10, U=10, UL=50 (>= mx) -> mn = 10
        let edge_grid = [50, 10, 10, 0];
        assert_eq!(predict_dc_2d(&edge_grid, 1, 1, 2), 10);
    }

    #[test]
    fn ac_rle_eob_roundtrip_completo() {
        let num_blocks = 4usize;
        let mut ac = vec![0i16; num_blocks * 63];
        // Bloque 0: todo ceros (solo 1 token EOB).
        // Bloque 1: racha > 16 ceros (ZRL) + valores negativos/positivos pequeños.
        ac[63 + 20] = -1;
        ac[63 + 21] = 3;
        ac[63 + 45] = -32767;
        // Bloque 2: último coeficiente k=62 no nulo (sin EOB final).
        ac[2 * 63] = 1;
        ac[2 * 63 + 62] = 32767;
        // Bloque 3: valores extremos en el borde (i16::MIN se recorta a -32767).
        ac[3 * 63 + 16] = i16::MIN;

        let encoded = encode_ac_rle_eob(&ac, num_blocks).unwrap();
        assert_eq!(encoded.tokens[0], 0x00, "Bloque vacío debe ser un único EOB");
        let decoded = decode_ac_rle_eob(&encoded.tokens, &encoded.extra_bits, num_blocks).unwrap();

        let mut expected = ac.clone();
        expected[3 * 63 + 16] = -32767;
        assert_eq!(decoded, expected);
    }

    #[test]
    fn lossy_dct_v2_420_y_444_roundtrip_preciso() {
        let w = 23usize;
        let h = 19usize;
        let mut rgba = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                rgba.push((x * 11) as u8);
                rgba.push((y * 13) as u8);
                rgba.push(((x + y) * 6) as u8);
                rgba.push(255u8);
            }
        }
        for mode in [ChromaMode::Sub420, ChromaMode::Full444] {
            let encoded = encode_lossy_dct_v2(&rgba, w, h, 95, mode);
            let y_rle = encode_ac_rle_eob(&encoded.y.ac_blocks, encoded.y.num_blocks).unwrap();
            let co_rle = encode_ac_rle_eob(&encoded.co.ac_blocks, encoded.co.num_blocks).unwrap();
            let cg_rle = encode_ac_rle_eob(&encoded.cg.ac_blocks, encoded.cg.num_blocks).unwrap();

            let y_ac = decode_ac_rle_eob(&y_rle.tokens, &y_rle.extra_bits, encoded.y.num_blocks).unwrap();
            let co_ac = decode_ac_rle_eob(&co_rle.tokens, &co_rle.extra_bits, encoded.co.num_blocks).unwrap();
            let cg_ac = decode_ac_rle_eob(&cg_rle.tokens, &cg_rle.extra_bits, encoded.cg.num_blocks).unwrap();

            let decoded = decode_lossy_dct_v2(
                &encoded.y.dc_deltas,
                &y_ac,
                &encoded.co.dc_deltas,
                &co_ac,
                &encoded.cg.dc_deltas,
                &cg_ac,
                None,
                w,
                h,
                95,
                mode,
            )
            .unwrap();
            let max_err = rgba
                .iter()
                .zip(decoded.iter())
                .map(|(&a, &b)| a.abs_diff(b))
                .max()
                .unwrap();
            let limit = if mode == ChromaMode::Full444 { 6 } else { 14 };
            assert!(
                max_err <= limit,
                "Error DCT v2 excesivo en {mode:?}: {max_err} > {limit}"
            );
        }
    }

    #[test]
    fn lossy_dct_v3_ctx_rans_alpha_1bit_y_padding() {
        let w = 24usize;
        let h = 24usize;
        let mut rgba = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                let opaque = x >= 6 && x < 18 && y >= 6 && y < 18;
                if opaque {
                    rgba.extend_from_slice(&[200, (x * 8) as u8, (y * 8) as u8, 255]);
                } else {
                    // Ruido oculto detrás de alpha=0 que el padding debe neutralizar.
                    rgba.extend_from_slice(&[(x * 37) as u8, (y * 53) as u8, 255, 0]);
                }
            }
        }
        let packed = pack_alpha_1bit(&rgba);
        assert_eq!(packed.len(), (w * h).div_ceil(8));
        let unpacked = unpack_alpha_1bit(&packed, w * h).unwrap();
        for (i, px) in rgba.chunks_exact(4).enumerate() {
            assert_eq!(unpacked[i], px[3] as i16);
        }

        let padded = pad_transparent_rgb(&rgba, w, h);
        // Los píxeles visibles no deben alterarse nunca.
        for (orig, pad) in rgba.chunks_exact(4).zip(padded.chunks_exact(4)) {
            if orig[3] > 0 {
                assert_eq!(orig, pad);
            }
        }
        // Un píxel transparente pegado al borde debe heredar color cercano al rojo/opaco, no negro/ruido.
        let border_off = (6 * w + 5) * 4;
        assert!(padded[border_off] > 150);

        let enc = encode_lossy_dct_v3(&padded, w, h, 85, ChromaMode::Sub420);
        let y_ctx = encode_ac_rle_eob_ctx(&enc.y.ac_blocks, enc.y.num_blocks).unwrap();
        let rans_blob = crate::entropy::rans::encode_ctx(&y_ctx.tokens, &y_ctx.contexts, AC_NUM_CTX).unwrap();
        let y_ac = decode_ac_rle_eob_ctx_rans(&rans_blob, &y_ctx.extra_bits, enc.y.num_blocks).unwrap();
        assert_eq!(y_ac, enc.y.ac_blocks);

        let dec = decode_lossy_dct_v3(
            &enc.y.dc_deltas,
            &y_ac,
            &enc.co.dc_deltas,
            &enc.co.ac_blocks,
            &enc.cg.dc_deltas,
            &enc.cg.ac_blocks,
            Some(&unpacked),
            w,
            h,
            85,
            ChromaMode::Sub420,
        )
        .unwrap();
        assert_eq!(dec.len(), rgba.len());
        assert_eq!(dec[3], 0);
        assert_eq!(dec[(10 * w + 10) * 4 + 3], 255);
    }
}
